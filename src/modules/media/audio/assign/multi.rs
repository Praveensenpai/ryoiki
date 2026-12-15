//! Discovery, track inspection, and fast strip/assign helpers for `[Multi]` files.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use super::super::approval;
use super::super::decisions;
use super::super::remux::apply_language;
use super::{language_tag_of, update_decision_store};
use crate::modules::media::organizer::find_videos_recursive;
use crate::modules::media::organizer::pathing::is_video_file;
use crate::modules::media::probe::{self, MediaProbe};

/// Summary of one `[Multi]` video file and its known siblings/decisions.
#[derive(Debug, Clone)]
pub struct MultiEntry {
    pub id: String,
    pub multi_path: PathBuf,
    pub file_name: String,
    pub base_key: String,
    pub siblings: Vec<(String, PathBuf)>,
    pub decided_lang: Option<String>,
    pub recommended_lang: Option<String>,
}

/// Result of keeping/remuxing one language and stripping the `[Multi]` sidecar.
#[derive(Debug, Clone)]
pub struct StripMultiReport {
    pub chosen: String,
    pub kept_path: PathBuf,
    pub remuxed: bool,
    pub removed_siblings: usize,
    pub deleted_multi: bool,
}

/// Lists all `[Multi]` video files under `root`, sorted by path.
#[must_use]
pub fn collect_multi_files(root: &Path) -> Vec<PathBuf> {
    let mut videos = Vec::new();
    if root.is_dir() {
        let _ = find_videos_recursive(root, &mut videos);
    } else if is_video_file(root) {
        videos.push(root.to_path_buf());
    }
    let mut multis: Vec<PathBuf> = videos
        .into_iter()
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase().contains("[multi]"))
        })
        .collect();
    multis.sort();
    multis
}

/// Lists single-language siblings in `parent` sharing `base_key`.
#[must_use]
pub fn collect_siblings(parent: &Path, base_key: &str) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(parent) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() || !is_video_file(&p) {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if decisions::decision_key(name) != base_key {
            continue;
        }
        if name.to_ascii_lowercase().contains("[multi]") {
            continue;
        }
        if let Some(lang) = language_tag_of(name) {
            if !lang.eq_ignore_ascii_case("multi") && !lang.eq_ignore_ascii_case("original") {
                out.push((lang, p));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Collects candidate languages from `ffprobe` and existing siblings.
#[must_use]
pub fn collect_language_options(multi_path: &Path, parent: &Path, base_key: &str) -> Vec<String> {
    let mut langs: Vec<String> = Vec::new();
    if let Some(probe) = probe::probe_media_file(multi_path) {
        for l in &probe.audio_languages {
            if !langs.iter().any(|x| x.eq_ignore_ascii_case(l)) {
                langs.push(l.clone());
            }
        }
    }
    for (lang, _) in collect_siblings(parent, base_key) {
        if !langs.iter().any(|x| x.eq_ignore_ascii_case(&lang)) {
            langs.push(lang);
        }
    }
    langs
}

/// Fast scan of `[Multi]` files under `root` paired with sibling/decision state.
#[must_use]
pub fn list_multi_entries(root: &Path) -> Vec<MultiEntry> {
    let store = decisions::load().unwrap_or_default();
    collect_multi_files(root)
        .into_iter()
        .filter_map(|raw_path| build_entry(&raw_path, &store))
        .collect()
}

/// Finds a single `[Multi]` entry by its 12-char `short_id`.
#[must_use]
pub fn find_multi_entry(root: &Path, id: &str) -> Option<MultiEntry> {
    list_multi_entries(root).into_iter().find(|e| e.id == id)
}

fn build_entry(raw_path: &Path, store: &decisions::DecisionStore) -> Option<MultiEntry> {
    let multi_path = raw_path
        .canonicalize()
        .unwrap_or_else(|_| raw_path.to_path_buf());
    let file_name = multi_path.file_name()?.to_str()?.to_string();
    let base_key = decisions::decision_key(&file_name);
    let id = decisions::short_id(&base_key);
    let parent = multi_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let siblings = collect_siblings(parent, &base_key);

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

    Some(MultiEntry {
        id,
        multi_path,
        file_name,
        base_key,
        siblings,
        decided_lang,
        recommended_lang,
    })
}

/// Determines the likely original language (history -> pending -> AI fallback).
#[must_use]
pub fn resolve_original_hint(entry: &MultiEntry, tracks: &[String]) -> Option<String> {
    if let Some(ref lang) = entry.decided_lang {
        return Some(lang.clone());
    }
    if let Some(ref lang) = entry.recommended_lang {
        return Some(lang.clone());
    }
    if tracks.is_empty() {
        return None;
    }
    let probe = MediaProbe {
        audio_languages: tracks.to_vec(),
        ..MediaProbe::default()
    };
    approval::recommend(&entry.file_name, Some(&probe))
}

/// Ensures `language` is the kept single-language copy and strips `[Multi]`.
///
/// If a non-empty sibling for `language` already exists on disk, skips
/// re-remuxing and removes any wrong-language siblings plus the `[Multi]` copy.
pub fn strip_or_assign_multi(entry: &MultiEntry, language: &str) -> Result<StripMultiReport> {
    let report = strip_multi_files_only(entry, language)?;
    update_decision_store(
        &entry.base_key,
        language,
        &entry.file_name,
        if report.deleted_multi {
            None
        } else {
            Some(&entry.multi_path)
        },
    );
    Ok(report)
}

fn strip_multi_files_only(entry: &MultiEntry, language: &str) -> Result<StripMultiReport> {
    let parent = entry
        .multi_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let target_name =
        crate::modules::media::ai::ensure_language_in_clean_name(&entry.file_name, language);
    let target_path = parent.join(&target_name);

    let mut removed_siblings = 0usize;
    for (lang, sib_path) in &entry.siblings {
        if sib_path == &target_path || lang.eq_ignore_ascii_case(language) {
            continue;
        }
        if fs::remove_file(sib_path).is_ok() {
            removed_siblings += 1;
        }
    }

    let existing_valid = target_path.exists()
        && target_path != entry.multi_path
        && fs::metadata(&target_path).is_ok_and(|m| m.len() > 0);

    let (kept_path, remuxed) = if existing_valid {
        (target_path, false)
    } else {
        if target_path.exists() && target_path != entry.multi_path {
            let _ = fs::remove_file(&target_path);
        }
        let applied = apply_language(&entry.multi_path, language)
            .with_context(|| format!("failed to remux {}", entry.multi_path.display()))?;
        (applied, true)
    };

    let deleted_multi = if entry.multi_path.exists() && entry.multi_path != kept_path {
        fs::remove_file(&entry.multi_path).is_ok()
    } else {
        false
    };

    Ok(StripMultiReport {
        chosen: language.to_string(),
        kept_path,
        remuxed,
        removed_siblings,
        deleted_multi,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_collect_siblings_and_strip_existing_copy() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("ryoiki-multi-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        let multi = dir.join("Scene (2026) [Multi] [1080p].mkv");
        let tamil = dir.join("Scene (2026) [Tamil] [1080p].mkv");
        let hindi = dir.join("Scene (2026) [Hindi] [1080p].mkv");
        fs::write(&multi, b"multi-data")?;
        fs::write(&tamil, b"tamil-data")?;
        fs::write(&hindi, b"hindi-data")?;

        let base_key = decisions::decision_key("Scene (2026) [Multi] [1080p].mkv");
        let siblings = collect_siblings(&dir, &base_key);
        assert_eq!(siblings.len(), 2);

        let entry = MultiEntry {
            id: decisions::short_id(&base_key),
            multi_path: multi.clone(),
            file_name: "Scene (2026) [Multi] [1080p].mkv".to_string(),
            base_key,
            siblings,
            decided_lang: Some("Tamil".to_string()),
            recommended_lang: None,
        };

        let report = strip_multi_files_only(&entry, "Tamil")?;
        assert!(!report.remuxed);
        assert!(report.deleted_multi);
        assert_eq!(report.removed_siblings, 1);
        assert!(tamil.exists());
        assert!(!multi.exists());
        assert!(!hindi.exists());
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
