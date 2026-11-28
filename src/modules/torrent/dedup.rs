//! Deduplication and cloud restoration based on exact magnet-to-file mapping.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Local {
        paths: Vec<PathBuf>,
        title: String,
    },
    Cloud {
        pairs: Vec<(PathBuf, PathBuf)>,
        title: String,
    },
    NotAvailable {
        hash: Option<String>,
        display_name: Option<String>,
    },
}

/// Extracts the BTIH hash and display name (`dn=`) from a magnet URI or info-hash.
#[must_use]
pub fn parse_magnet(target: &str) -> (Option<String>, Option<String>) {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return (None, None);
    }

    let hash = if trimmed.len() == 40 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(trimmed.to_lowercase())
    } else {
        super::seedr::extract_btih_hash(trimmed)
    };

    let dn = extract_dn_param(trimmed).or_else(|| {
        if !trimmed.starts_with("magnet:")
            && Path::new(trimmed).extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("mkv") || ext.eq_ignore_ascii_case("mp4")
            })
        {
            Some(trimmed.to_string())
        } else {
            None
        }
    });

    (hash, dn)
}

/// Extracts and URL-decodes a non-empty `dn=` query parameter from a magnet URI.
fn extract_dn_param(magnet: &str) -> Option<String> {
    let query = magnet.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some(raw) = pair.strip_prefix("dn=") {
            let decoded = url_decode(raw).trim().to_string();
            if !decoded.is_empty() {
                return Some(decoded);
            }
        }
    }
    None
}

fn url_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            if let (Some(c1), Some(c2)) = (bytes.next(), bytes.next()) {
                if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&[c1, c2]).unwrap_or(""), 16)
                {
                    out.push(v as char);
                }
            }
        } else if b == b'+' {
            out.push(' ');
        } else {
            out.push(b as char);
        }
    }
    out
}

/// Checks whether media for this exact torrent magnet is available locally or in Google Drive.
#[must_use]
pub fn check_already_available(magnet_or_url: &str) -> Availability {
    let (hash, dn) = parse_magnet(magnet_or_url);
    let Some(ref h) = hash else {
        return Availability::NotAvailable {
            hash: None,
            display_name: dn,
        };
    };

    let history = super::history::load_history();
    let Some(record) = history.entries.get(h) else {
        return Availability::NotAvailable {
            hash,
            display_name: dn,
        };
    };

    let tracked_files: Vec<PathBuf> = if record.files.is_empty() {
        record.paths.clone()
    } else {
        record.files.iter().map(|f| f.path.clone()).collect()
    };

    if tracked_files.is_empty() {
        return Availability::NotAvailable {
            hash,
            display_name: dn,
        };
    }

    let mut local_paths = Vec::new();
    let mut missing = Vec::new();
    let mut healed: Vec<(PathBuf, PathBuf)> = Vec::new();
    for path in &tracked_files {
        if path.exists() {
            local_paths.push(path.clone());
        } else if let Some(found) = find_renamed_sibling(path) {
            local_paths.push(found.clone());
            healed.push((path.clone(), found));
        } else {
            missing.push(path.clone());
        }
    }

    if !healed.is_empty() {
        let _ = super::history::heal_record_paths(h, &healed);
    }

    if !local_paths.is_empty() {
        // Complete a partial set: pull any missing variants back from Drive so
        // the library is whole instead of silently shipping one variant.
        let pairs: Vec<(PathBuf, PathBuf)> = missing
            .iter()
            .filter_map(|p| find_in_google_drive(p).map(|cloud| (cloud, p.clone())))
            .collect();
        if !pairs.is_empty() {
            let _ = restore_from_cloud(&pairs);
            for (_, dest) in &pairs {
                if dest.exists() {
                    local_paths.push(dest.clone());
                }
            }
        }
        return Availability::Local {
            paths: local_paths,
            title: record.title.clone(),
        };
    }

    let mut cloud_pairs = Vec::new();
    for local_path in &tracked_files {
        if let Some(cloud_path) = find_in_google_drive(local_path) {
            cloud_pairs.push((cloud_path, local_path.clone()));
        }
    }

    if !cloud_pairs.is_empty() {
        return Availability::Cloud {
            pairs: cloud_pairs,
            title: record.title.clone(),
        };
    }

    Availability::NotAvailable {
        hash,
        display_name: dn,
    }
}

/// Returns the first bracket tag that denotes a language, if any.
///
/// Only these tags are interchangeable across a retag: `[1080p]` must stay part
/// of the comparison key so a 720p sibling never stands in for a 1080p file.
fn language_tag(name: &str) -> Option<&str> {
    let mut rest = name;
    while let Some(start) = rest.find('[') {
        let after = &rest[start + 1..];
        let end = after.find(']')?;
        let tag = &after[..end];
        if is_language_tag(tag) {
            return Some(tag);
        }
        rest = &after[end + 1..];
    }
    None
}

fn is_language_tag(tag: &str) -> bool {
    tag == "Multi"
        || tag == "Original"
        || super::super::media::probe::KNOWN_LANGUAGES.contains(&tag)
}

/// Removes language tags so two names can be compared on their stable parts.
///
/// Non-language tags such as `[1080p]` survive, which keeps a 720p sibling from
/// ever matching a 1080p record.
fn without_language_tags(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let tagged = &rest[start..];
        let Some(end) = tagged.find(']') else {
            out.push_str(tagged);
            rest = "";
            break;
        };
        if !is_language_tag(&tagged[1..end]) {
            out.push_str(&tagged[..=end]);
        }
        rest = &tagged[end + 1..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Finds the file that `path` was renamed to after its tags changed.
///
/// Returns `Some` only for an unambiguous match in the same directory. The
/// candidate must carry a language tag too, so an untagged sibling (a separate
/// variant) is never claimed, and non-language tags stay in the comparison key.
fn find_renamed_sibling(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    let name = path.file_name()?.to_str()?;
    // A name with no language tag was never retagged, so nothing to heal.
    language_tag(name)?;
    let target = without_language_tags(name);

    let mut matches = fs::read_dir(parent)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|candidate| {
                language_tag(candidate).is_some() && without_language_tags(candidate) == target
            })
        })
        .map(|entry| entry.path());

    let first = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(first)
}

/// Google Drive mount root.
///
/// Honors `RYOIKI_GDRIVE_DIR` so tests can point at a sandbox tree instead of
/// the real mounted drive.
fn gdrive_root() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("RYOIKI_GDRIVE_DIR") {
        return Some(PathBuf::from(dir));
    }
    let home = std::env::var("HOME").ok()?;
    Some(Path::new(&home).join("gdrive"))
}

#[must_use]
pub fn find_in_google_drive(local_path: &Path) -> Option<PathBuf> {
    let gdrive = gdrive_root()?;
    if !gdrive.exists() {
        return None;
    }
    let rel = extract_rel_media_subpath(local_path)?;
    find_under_base(&gdrive.join("media"), &rel)
}

/// Resolves a media-relative path under an archive base, tolerating the
/// `movies/` ↔ `movie/` category remap.
fn find_under_base(base: &Path, rel: &Path) -> Option<PathBuf> {
    let direct = base.join(rel);
    if direct.exists() {
        return Some(direct);
    }
    let rel_str = rel.to_str().unwrap_or("");
    if let Some(rest) = rel_str.strip_prefix("movies/") {
        let alt = base.join("movie").join(rest);
        if alt.exists() {
            return Some(alt);
        }
    } else if let Some(rest) = rel_str.strip_prefix("movie/") {
        let alt = base.join("movies").join(rest);
        if alt.exists() {
            return Some(alt);
        }
    }
    None
}

#[must_use]
pub fn extract_rel_media_subpath(path: &Path) -> Option<PathBuf> {
    let path_str = path.to_str()?;
    for marker in &["jellyfin/media/", "media/"] {
        if let Some(idx) = path_str.find(marker) {
            let sub = &path_str[idx + marker.len()..];
            if !sub.is_empty() {
                return Some(PathBuf::from(sub));
            }
        }
    }
    None
}

/// Restores files from Google Drive to local Jellyfin media destination paths.
///
/// # Errors
/// Returns an error if directory creation or file copying fails.
pub fn restore_from_cloud(pairs: &[(PathBuf, PathBuf)]) -> Result<Vec<PathBuf>> {
    let mut restored = Vec::new();
    for (src, dest) in pairs {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create parent dir {}", parent.display()))?;
        }
        fs::copy(src, dest).with_context(|| {
            format!(
                "Failed to copy from {} to {}",
                src.display(),
                dest.display()
            )
        })?;
        restored.push(dest.clone());
    }

    let _ = crate::modules::jellyfin::api::refresh_library_auto();
    Ok(restored)
}

#[cfg(test)]
mod tests;
