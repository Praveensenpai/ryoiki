use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::junk::is_skippable_extra_name;
use crate::modules::media::organizer::find_videos_recursive;
use crate::modules::torrent::api::TorrentInfo;

/// Resolves the filesystem source path for a torrent.
pub fn resolve_torrent_source(torrent: &TorrentInfo, default_dl: &Path) -> PathBuf {
    if let Some(content_path) = &torrent.content_path {
        if !content_path.trim().is_empty() {
            let rel = content_path
                .trim_start_matches("/downloads/")
                .trim_start_matches('/');
            let p = default_dl.join(rel);
            if p.exists() {
                return p;
            }
        }
    }

    if let Some(save_path) = &torrent.save_path {
        if !save_path.trim().is_empty() {
            let rel = save_path
                .trim_start_matches("/downloads/")
                .trim_start_matches('/');
            let p = default_dl.join(rel).join(&torrent.name);
            if p.exists() {
                return p;
            }
        }
    }

    default_dl.join(&torrent.name)
}

/// Cleans up leftover directories and extra files from an organized torrent download.
///
/// Once media files (episodes, movies) have been moved to the library, leftover
/// extras (soundtracks, scans, artwork, .nfo) and empty folders remain orphaned
/// on disk. This function removes the source directory if all legitimate media has
/// been organized.
pub fn cleanup_torrent_source(source: &Path, default_dl: &Path) {
    let incomplete = default_dl.join("incomplete");
    if !source.exists()
        || source == default_dl
        || source == incomplete
        || !source.starts_with(default_dl)
    {
        return;
    }

    if source.is_file() {
        let _ = fs::remove_file(source);
        return;
    }

    if !source.is_dir() {
        return;
    }

    if has_unorganized_videos(source) {
        eprintln!(
            "  ⚠️ Keeping leftover torrent dir {}: unorganized video files remain",
            source.display()
        );
        return;
    }

    if let Err(e) = fs::remove_dir_all(source) {
        eprintln!(
            "  ⚠️ Failed to remove leftover torrent dir {}: {e}",
            source.display()
        );
        return;
    }

    prune_empty_parents(source, default_dl);
}

/// Checks whether any non-extra video files remain in the directory.
pub fn has_unorganized_videos(dir: &Path) -> bool {
    let mut videos = Vec::new();
    if find_videos_recursive(dir, &mut videos).is_err() {
        return true;
    }
    videos.into_iter().any(|p| !is_skippable_extra_name(&p))
}

/// Ascends up the directory tree and prunes any empty parent directories
/// up to (but excluding) `default_dl`.
fn prune_empty_parents(source: &Path, default_dl: &Path) {
    let mut curr = source.parent();
    while let Some(parent) = curr {
        if parent == default_dl || !parent.starts_with(default_dl) {
            break;
        }
        if fs::remove_dir(parent).is_err() {
            break;
        }
        curr = parent.parent();
    }
}

/// Result of sweeping the incomplete directory for orphaned partial downloads.
#[derive(Debug, Default)]
pub struct ZombieReport {
    pub removed: Vec<String>,
    pub kept: Vec<String>,
    pub errors: Vec<String>,
}

/// Sweeps `incomplete_dir` and removes any entry whose name does not match a
/// live qBittorrent torrent.
///
/// qBittorrent stores partial downloads as `<name>.!qB` (files) or bare
/// directories inside the `incomplete/` temp path. When a torrent is removed
/// from qBittorrent without deleting its files those partials become orphans.
///
/// Safety rules:
/// - Only entries directly inside `incomplete_dir` are considered (not recursive).
/// - An entry is kept if its stem (name stripped of `.!qB` suffix) matches any
///   live torrent name in `active`.
/// - `incomplete_dir` itself is never removed.
pub fn sweep_incomplete_orphans(
    incomplete_dir: &Path,
    active: &[TorrentInfo],
    dry_run: bool,
) -> ZombieReport {
    let mut report = ZombieReport::default();

    let Ok(entries) = fs::read_dir(incomplete_dir) else {
        return report;
    };

    let active_names: HashSet<String> = build_active_name_set(active);

    for entry in entries.flatten() {
        let path = entry.path();
        let raw_name = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) => n.to_owned(),
            None => continue,
        };

        // Strip the .!qB suffix qBittorrent appends to in-progress files.
        let stem = raw_name
            .strip_suffix(".!qB")
            .or_else(|| raw_name.strip_suffix(".!qb"))
            .unwrap_or(raw_name.as_str())
            .to_lowercase();

        if active_names.contains(&stem) {
            report.kept.push(raw_name);
            continue;
        }

        if dry_run {
            report.removed.push(raw_name);
            continue;
        }

        // Not owned by any live torrent — delete it.
        let result = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };

        match result {
            Ok(()) => report.removed.push(raw_name),
            Err(e) => report.errors.push(format!("{raw_name}: {e}")),
        }
    }

    report
}

/// Builds a set of lowercase name stems from live qBittorrent torrents so both
/// the full torrent name and the content-path leaf can match incomplete entries.
fn build_active_name_set(active: &[TorrentInfo]) -> HashSet<String> {
    let mut names = HashSet::new();
    for t in active {
        names.insert(t.name.to_lowercase());
        if let Some(cp) = &t.content_path {
            if let Some(leaf) = Path::new(cp.trim()).file_name().and_then(|n| n.to_str()) {
                names.insert(leaf.to_lowercase());
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::SystemTime;

    fn make_test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "ryoiki_cleanup_{tag}_{}_{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn test_cleanup_guards_against_default_dl() {
        let dl = make_test_dir("guard_default");
        cleanup_torrent_source(&dl, &dl);
        assert!(dl.exists(), "default_dl must never be deleted");
        let _ = fs::remove_dir_all(&dl);
    }

    #[test]
    fn test_cleanup_guards_against_incomplete() {
        let dl = make_test_dir("guard_inc");
        let inc = dl.join("incomplete");
        let _ = fs::create_dir(&inc);
        cleanup_torrent_source(&inc, &dl);
        assert!(inc.exists(), "incomplete must never be deleted");
        let _ = fs::remove_dir_all(&dl);
    }

    #[test]
    fn test_cleanup_guards_against_outside_path() {
        let dl = make_test_dir("dl_out");
        let outside = make_test_dir("outside");
        let child = outside.join("external");
        let _ = fs::create_dir(&child);
        cleanup_torrent_source(&child, &dl);
        assert!(child.exists(), "paths outside default_dl must be untouched");
        let _ = fs::remove_dir_all(&dl);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn test_cleanup_removes_leftovers_and_extras() {
        let dl = make_test_dir("leftovers");
        let torrent_dir = dl.join("Heya Camp BD");
        let bonus_dir = torrent_dir.join("Bonus");
        let _ = fs::create_dir_all(&bonus_dir);

        let _ = File::create(torrent_dir.join("soundtrack.flac"));
        let _ = File::create(bonus_dir.join("scan.jpg"));
        let _ = File::create(bonus_dir.join("Heya Camp S00 - OP.mkv"));

        cleanup_torrent_source(&torrent_dir, &dl);
        assert!(
            !torrent_dir.exists(),
            "torrent_dir should be completely removed"
        );
        let _ = fs::remove_dir_all(&dl);
    }

    #[test]
    fn test_cleanup_preserves_dir_with_unorganized_videos() {
        let dl = make_test_dir("preserve");
        let torrent_dir = dl.join("Heya Camp BD");
        let _ = fs::create_dir_all(&torrent_dir);

        let _ = File::create(torrent_dir.join("Heya Camp - S01E01.mkv"));

        cleanup_torrent_source(&torrent_dir, &dl);
        assert!(
            torrent_dir.exists(),
            "torrent_dir must be preserved when real videos remain"
        );
        let _ = fs::remove_dir_all(&dl);
    }

    #[test]
    fn test_prune_empty_parents() {
        let dl = make_test_dir("prune");
        let sub = dl.join("anime").join("subfolder");
        let _ = fs::create_dir_all(&sub);
        let target = sub.join("release");
        let _ = fs::create_dir(&target);

        cleanup_torrent_source(&target, &dl);
        assert!(
            !dl.join("anime").exists(),
            "empty parent directories should be pruned up to dl"
        );
        assert!(dl.exists(), "default_dl must remain");
        let _ = fs::remove_dir_all(&dl);
    }

    fn dummy_torrent(name: &str, content_path: Option<&str>) -> TorrentInfo {
        TorrentInfo {
            name: name.to_string(),
            total_size: 1_000_000,
            progress: 0.5,
            dlspeed: 1024,
            upspeed: 0,
            eta: 3600,
            state: "downloading".to_string(),
            category: String::new(),
            has_metadata: true,
            hash: "aabbcc".to_string(),
            content_path: content_path.map(std::string::ToString::to_string),
            save_path: None,
        }
    }

    #[test]
    fn test_sweep_removes_orphan_qb_file() {
        let inc = make_test_dir("sweep_orphan");
        let orphan = inc.join("Dead.Movie.2024.mkv.!qB");
        let _ = File::create(&orphan);

        let report = sweep_incomplete_orphans(&inc, &[], false);
        assert!(report
            .removed
            .contains(&"Dead.Movie.2024.mkv.!qB".to_string()));
        assert!(!orphan.exists());
        let _ = fs::remove_dir_all(&inc);
    }

    #[test]
    fn test_sweep_keeps_active_torrent_file() {
        let inc = make_test_dir("sweep_active");
        let active_file = inc.join("Active.Show.S01E01.mkv.!qB");
        let _ = File::create(&active_file);

        let active = vec![dummy_torrent("Active.Show.S01E01.mkv", None)];
        let report = sweep_incomplete_orphans(&inc, &active, false);
        assert!(
            report.removed.is_empty(),
            "active torrent file must not be removed"
        );
        assert!(active_file.exists());
        let _ = fs::remove_dir_all(&inc);
    }

    #[test]
    fn test_sweep_removes_orphan_dir() {
        let inc = make_test_dir("sweep_orphan_dir");
        let orphan_dir = inc.join("Old.Show.Season.1");
        let _ = fs::create_dir_all(orphan_dir.join("subs"));
        let _ = File::create(orphan_dir.join("ep1.mkv.!qB"));

        let report = sweep_incomplete_orphans(&inc, &[], false);
        assert!(report.removed.contains(&"Old.Show.Season.1".to_string()));
        assert!(!orphan_dir.exists());
        let _ = fs::remove_dir_all(&inc);
    }

    #[test]
    fn test_sweep_matches_via_content_path_leaf() {
        let inc = make_test_dir("sweep_content_path");
        let active_file = inc.join("show.ep1.mkv.!qB");
        let _ = File::create(&active_file);

        let active = vec![dummy_torrent(
            "Some Show Pack",
            Some("/downloads/incomplete/show.ep1.mkv"),
        )];
        let report = sweep_incomplete_orphans(&inc, &active, false);
        assert!(
            report.removed.is_empty(),
            "content_path leaf must protect the entry"
        );
        assert!(active_file.exists());
        let _ = fs::remove_dir_all(&inc);
    }

    #[test]
    fn test_sweep_dry_run_preserves_files() {
        let inc = make_test_dir("sweep_dry_run");
        let orphan = inc.join("DryRun.Movie.2024.mkv.!qB");
        let _ = File::create(&orphan);

        let report = sweep_incomplete_orphans(&inc, &[], true);
        assert!(report
            .removed
            .contains(&"DryRun.Movie.2024.mkv.!qB".to_string()));
        assert!(orphan.exists(), "dry_run must not delete files");
        let _ = fs::remove_dir_all(&inc);
    }
}
