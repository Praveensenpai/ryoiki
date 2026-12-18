//! Unified Local SSD + Google Drive scanner for `[Multi]` files and siblings.

use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::model::{MultiFile, MultiGroup, OrigStatus, Origin, SiblingInfo};
use crate::modules::media::audio::assign::language_tag_of;
use crate::modules::media::audio::decisions;
use crate::modules::media::organizer::find_videos_recursive;
use crate::modules::media::organizer::pathing::is_video_file;
use crate::modules::media::transfer::cloud::is_active_mount;
use crate::modules::media::transfer::MediaCategory;
use crate::modules::rclone::describe_error;

/// Output of a unified scan across local SSD and Google Drive.
#[derive(Debug, Default)]
pub struct ScanOutput {
    pub files: Vec<MultiFile>,
    pub groups: Vec<MultiGroup>,
    pub cloud_warning: Option<String>,
}

#[derive(Debug, Clone)]
struct RawEntry {
    origin: Origin,
    category: MediaCategory,
    group_title: String,
    season: Option<String>,
    file_name: String,
    size_bytes: u64,
    local_path: Option<PathBuf>,
    remote_rel: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RcloneJsonItem {
    #[serde(rename = "Path")]
    path: String,
    #[serde(rename = "Size", default)]
    size: i64,
}

/// Scans Local SSD and/or Google Drive for `[Multi]` files and matches originals.
#[must_use]
pub fn scan_all(home: &Path, include_local: bool, include_drive: bool) -> ScanOutput {
    let mut raw: Vec<RawEntry> = Vec::new();
    let mut cloud_warning = None;

    if include_local {
        let local_root = home.join("jellyfin/media");
        raw.extend(scan_dir_root(&local_root, Origin::Local));
    }

    if include_drive {
        let gdrive_root = home.join("gdrive");
        let gdrive_media = gdrive_root.join("media");
        if is_active_mount(&gdrive_root) && gdrive_media.exists() {
            raw.extend(scan_dir_root(&gdrive_media, Origin::Drive));
        } else {
            match scan_rclone_media() {
                Ok(entries) => raw.extend(entries),
                Err(msg) => cloud_warning = Some(msg),
            }
        }
    }

    let mut out = build_scan_output(raw);
    out.cloud_warning = cloud_warning;
    out
}

fn scan_dir_root(root: &Path, origin: Origin) -> Vec<RawEntry> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut paths = Vec::new();
    let _ = find_videos_recursive(root, &mut paths);
    let mut out = Vec::new();
    for path in paths {
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let size_bytes = fs::metadata(&path).map_or(0, |m| m.len());
        let Some((category, group_title, season, file_name)) = parse_media_rel(&rel_str) else {
            continue;
        };
        let (local_path, remote_rel) = match origin {
            Origin::Local => (Some(path), None),
            Origin::Drive => (None, Some(format!("media/{rel_str}"))),
        };
        out.push(RawEntry {
            origin,
            category,
            group_title,
            season,
            file_name,
            size_bytes,
            local_path,
            remote_rel,
        });
    }
    out
}

fn scan_rclone_media() -> Result<Vec<RawEntry>, String> {
    let output = Command::new("rclone")
        .args(["lsjson", "--recursive", "--files-only", "gdrive:media"])
        .output()
        .map_err(|err| format!("rclone not available: {err}"))?;

    if !output.status.success() {
        let raw = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(describe_error(&raw));
    }

    let json = String::from_utf8_lossy(&output.stdout);
    parse_rclone_lsjson(&json)
}

fn parse_rclone_lsjson(json: &str) -> Result<Vec<RawEntry>, String> {
    let items: Vec<RcloneJsonItem> =
        serde_json::from_str(json).map_err(|err| format!("failed to parse rclone JSON: {err}"))?;
    let mut out = Vec::new();
    for item in items {
        let rel_str = item.path.replace('\\', "/");
        if !is_video_file(Path::new(&rel_str)) {
            continue;
        }
        let Some((category, group_title, season, file_name)) = parse_media_rel(&rel_str) else {
            continue;
        };
        let size_bytes = u64::try_from(item.size.max(0)).unwrap_or(0);
        out.push(RawEntry {
            origin: Origin::Drive,
            category,
            group_title,
            season,
            file_name,
            size_bytes,
            local_path: None,
            remote_rel: Some(format!("media/{rel_str}")),
        });
    }
    Ok(out)
}

/// Parses a path relative to `<root>/media/` into category, group title, season, and filename.
fn parse_media_rel(rel: &str) -> Option<(MediaCategory, String, Option<String>, String)> {
    let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() < 2 {
        return None;
    }
    let file_name = (*parts.last()?).to_string();
    let cat_seg = parts[0].to_ascii_lowercase();
    let (category, offset) = match cat_seg.as_str() {
        "movie" | "movies" => (MediaCategory::Movie, 1),
        "shows" | "show" | "tv" => (MediaCategory::Show, 1),
        "anime" => {
            if parts.len() >= 3
                && matches!(parts[1].to_ascii_lowercase().as_str(), "movie" | "movies")
            {
                (MediaCategory::Anime, 2)
            } else {
                (MediaCategory::Anime, 1)
            }
        }
        _ => return None,
    };

    if parts.len() <= offset + 1 {
        let title = Path::new(&file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&file_name)
            .to_string();
        return Some((category, title, None, file_name));
    }

    let group_title = parts[offset].to_string();
    let season = if parts.len() > offset + 2 {
        Some(parts[offset + 1..parts.len() - 1].join("/"))
    } else {
        None
    };
    Some((category, group_title, season, file_name))
}

type MatchKey = (MediaCategory, String, Option<String>, String);

fn build_scan_output(raw: Vec<RawEntry>) -> ScanOutput {
    let store = decisions::load().unwrap_or_default();
    let mut siblings_map: HashMap<MatchKey, Vec<SiblingInfo>> = HashMap::new();
    let mut multis: Vec<(MatchKey, String, RawEntry)> = Vec::new();

    for entry in raw {
        let base_key = decisions::decision_key(&entry.file_name);
        let key = (
            entry.category,
            entry.group_title.to_ascii_lowercase(),
            entry.season.as_deref().map(str::to_ascii_lowercase),
            base_key.clone(),
        );
        if is_multi_name(&entry.file_name) {
            multis.push((key, base_key, entry));
        } else if let Some(lang) = single_lang_tag(&entry.file_name) {
            siblings_map.entry(key).or_default().push(SiblingInfo {
                lang,
                size_bytes: entry.size_bytes,
                origin: entry.origin,
            });
        }
    }

    let mut files: Vec<MultiFile> = multis
        .into_iter()
        .map(|(key, base_key, entry)| to_multi_file(&key, &base_key, entry, &siblings_map, &store))
        .collect();

    files.sort_by(|a, b| {
        a.category
            .as_str()
            .cmp(b.category.as_str())
            .then_with(|| {
                a.group_title
                    .to_lowercase()
                    .cmp(&b.group_title.to_lowercase())
            })
            .then_with(|| a.season.cmp(&b.season))
            .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
            .then_with(|| a.origin.cmp(&b.origin))
    });

    let groups = build_groups(&files);
    ScanOutput {
        files,
        groups,
        cloud_warning: None,
    }
}

fn to_multi_file(
    key: &MatchKey,
    base_key: &str,
    entry: RawEntry,
    siblings_map: &HashMap<MatchKey, Vec<SiblingInfo>>,
    store: &decisions::DecisionStore,
) -> MultiFile {
    let mut siblings = siblings_map.get(key).cloned().unwrap_or_default();
    siblings.sort_by(|a, b| {
        (a.origin != entry.origin)
            .cmp(&(b.origin != entry.origin))
            .then_with(|| a.lang.cmp(&b.lang))
    });

    let has_same = siblings.iter().any(|s| s.origin == entry.origin);
    let status = if has_same {
        OrigStatus::Safe
    } else if !siblings.is_empty() {
        OrigStatus::OtherSide
    } else {
        OrigStatus::Missing
    };

    let id = decisions::short_id(base_key);
    let decided_lang = decisions::find_history(store, &id).and_then(|rec| {
        if rec.silenced || rec.chosen == "kept [Multi]" || rec.chosen == "removed [Multi]" {
            None
        } else {
            Some(rec.chosen.clone())
        }
    });
    let recommended_lang = store
        .pending
        .iter()
        .find(|p| p.id == id)
        .and_then(|p| p.recommended.clone());

    MultiFile {
        id,
        file_name: entry.file_name,
        category: entry.category,
        group_title: entry.group_title,
        season: entry.season,
        origin: entry.origin,
        local_path: entry.local_path,
        remote_rel: entry.remote_rel,
        size_bytes: entry.size_bytes,
        status,
        siblings,
        decided_lang,
        recommended_lang,
        selected: false,
        probed_tracks: None,
    }
}

fn build_groups(files: &[MultiFile]) -> Vec<MultiGroup> {
    let mut buckets: BTreeMap<(String, String), MultiGroup> = BTreeMap::new();
    for (idx, file) in files.iter().enumerate() {
        let key = (
            file.category.as_str().to_string(),
            file.group_title.to_ascii_lowercase(),
        );
        buckets
            .entry(key)
            .or_insert_with(|| MultiGroup {
                title: file.group_title.clone(),
                category: file.category,
                file_indices: Vec::new(),
            })
            .file_indices
            .push(idx);
    }
    buckets.into_values().collect()
}

fn is_multi_name(name: &str) -> bool {
    name.to_ascii_lowercase().contains("[multi]")
}

fn single_lang_tag(name: &str) -> Option<String> {
    if let Some(lang) = language_tag_of(name) {
        if !lang.eq_ignore_ascii_case("multi") {
            return Some(lang);
        }
    }
    if name.to_ascii_lowercase().contains("[original]") {
        return Some("Original".to_string());
    }
    None
}

#[cfg(test)]
mod tests;
