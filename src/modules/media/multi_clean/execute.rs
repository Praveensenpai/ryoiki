//! Trash / permanent deletion execution for selected `[Multi]` files.

use anyhow::Result;
use colored::Colorize;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;

use super::model::{MultiFile, Origin};
use crate::modules::media::audio::decisions;
use crate::modules::media::disk::format_bytes;
use crate::modules::media::trash::{trash_local, trash_remote, TrashKind};

/// Outcome counts returned after executing a cleanup batch.
#[derive(Debug, Default)]
pub struct DeleteReport {
    pub local_removed: usize,
    pub drive_removed: usize,
    pub failed: usize,
    pub local_bytes: u64,
    pub drive_bytes: u64,
}

/// Removes selected `[Multi]` files via 7-day trash (default) or permanent delete.
pub fn execute_deletions(
    selected: &[&MultiFile],
    permanent: bool,
    dry_run: bool,
    home: &Path,
) -> DeleteReport {
    let mut report = DeleteReport::default();
    let mut cleared_ids = HashSet::new();
    let total = selected.len();

    if dry_run {
        print_dry_run(selected, permanent);
        return report;
    }

    let drive_permanent: Vec<&MultiFile> = if permanent {
        selected
            .iter()
            .copied()
            .filter(|f| f.origin == Origin::Drive)
            .collect()
    } else {
        Vec::new()
    };

    if !drive_permanent.is_empty() {
        run_drive_permanent_batch(&drive_permanent, &mut report);
    }

    for (idx, file) in selected.iter().enumerate() {
        if permanent && file.origin == Origin::Drive {
            continue;
        }
        let step = idx + 1;
        match remove_one(file, permanent, home) {
            Ok(()) => {
                println!(
                    "  {} [{step}/{total}] {} [{}] {}",
                    "✔".green().bold(),
                    if permanent { "Deleted" } else { "Trashed" },
                    file.origin.badge(),
                    file.file_name
                );
                match file.origin {
                    Origin::Local => {
                        report.local_removed += 1;
                        report.local_bytes = report.local_bytes.saturating_add(file.size_bytes);
                        cleared_ids.insert(file.id.clone());
                    }
                    Origin::Drive => {
                        report.drive_removed += 1;
                        report.drive_bytes = report.drive_bytes.saturating_add(file.size_bytes);
                    }
                }
            }
            Err(err) => {
                eprintln!(
                    "  {} [{step}/{total}] Failed [{}] {}: {err}",
                    "✖".red().bold(),
                    file.origin.badge(),
                    file.file_name,
                    err = err
                );
                report.failed += 1;
            }
        }
    }

    if !cleared_ids.is_empty() {
        clear_decision_multi_paths(&cleared_ids);
    }

    if report.local_removed > 0 {
        if let Err(err) = crate::modules::jellyfin::api::refresh_library_auto() {
            eprintln!("  {} Jellyfin refresh skipped: {err}", "⚠".yellow());
        } else {
            println!("  {} Triggered Jellyfin library refresh", "✔".green());
        }
    }

    report
}

fn remove_one(file: &MultiFile, permanent: bool, home: &Path) -> Result<()> {
    match file.origin {
        Origin::Local => {
            let Some(path) = file.local_path.as_deref() else {
                anyhow::bail!("missing local path");
            };
            if permanent {
                fs::remove_file(path)?;
                let media_base = home.join("jellyfin/media");
                if path.starts_with(&media_base) {
                    crate::modules::media::clean_empty_media_parents(path, &media_base);
                }
            } else {
                trash_local(path, TrashKind::File, &file.file_name, home)?;
            }
            Ok(())
        }
        Origin::Drive => {
            let Some(rel) = file.remote_rel.as_deref() else {
                anyhow::bail!("missing remote path");
            };
            trash_remote(rel, TrashKind::File, &file.file_name, file.size_bytes)?;
            Ok(())
        }
    }
}

fn run_drive_permanent_batch(files: &[&MultiFile], report: &mut DeleteReport) {
    let rels: Vec<String> = files
        .iter()
        .filter_map(|f| {
            f.remote_rel
                .as_deref()
                .map(|r| r.strip_prefix("media/").unwrap_or(r).to_string())
        })
        .collect();
    if rels.is_empty() {
        return;
    }

    let tmp_path =
        std::env::temp_dir().join(format!("ryoiki-multi-del-{}.txt", std::process::id()));
    let write_res = fs::File::create(&tmp_path).and_then(|mut f| {
        for r in &rels {
            writeln!(f, "{r}")?;
        }
        Ok(())
    });
    if let Err(err) = write_res {
        eprintln!("  {} Failed to write rclone delete list: {err}", "✖".red());
        report.failed += files.len();
        return;
    }

    let status = Command::new("rclone")
        .args(["delete", "gdrive:media", "--files-from"])
        .arg(&tmp_path)
        .status();
    let _ = fs::remove_file(&tmp_path);

    match status {
        Ok(s) if s.success() => {
            for f in files {
                println!("  {} Deleted [DRV] {}", "✔".green().bold(), f.file_name);
                report.drive_removed += 1;
                report.drive_bytes = report.drive_bytes.saturating_add(f.size_bytes);
            }
        }
        Ok(s) => {
            eprintln!(
                "  {} rclone delete exited with status {s}",
                "✖".red().bold()
            );
            report.failed += files.len();
        }
        Err(err) => {
            eprintln!(
                "  {} Failed to invoke rclone delete: {err}",
                "✖".red().bold()
            );
            report.failed += files.len();
        }
    }
}

fn clear_decision_multi_paths(ids: &HashSet<String>) {
    let Ok(mut store) = decisions::load() else {
        return;
    };
    let mut changed = false;
    for rec in &mut store.history {
        if ids.contains(&rec.id) && rec.multi_path.is_some() {
            rec.multi_path = None;
            changed = true;
        }
    }
    if changed {
        let _ = decisions::save(&store);
    }
}

fn print_dry_run(selected: &[&MultiFile], permanent: bool) {
    let verb = if permanent { "DELETE" } else { "TRASH" };
    println!();
    for file in selected {
        println!(
            "  • [dry-run] {verb} [{}] {} ({}) — orig: {}",
            file.origin.badge(),
            file.file_name,
            format_bytes(file.size_bytes),
            file.matching_sibling_summary()
        );
    }
    println!();
}

/// Prints a plain-text summary for `--dry-run` or non-TTY invocations.
pub fn print_report(report: &DeleteReport, permanent: bool) {
    let verb = if permanent { "Deleted" } else { "Trashed" };
    println!();
    println!(
        "  {} {verb}: {} local ({}), {} Drive ({}), {} failed",
        "✔".green().bold(),
        report.local_removed,
        format_bytes(report.local_bytes),
        report.drive_removed,
        format_bytes(report.drive_bytes),
        report.failed
    );
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::media::multi_clean::model::OrigStatus;
    use crate::modules::media::transfer::MediaCategory;

    #[test]
    fn execute_deletions_dry_run_preserves_file() -> Result<()> {
        let tmp = std::env::temp_dir().join(format!("ryoiki-multi-dry-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp)?;
        let fpath = tmp.join("Show - S01E01 [Multi] [1080p].mkv");
        fs::write(&fpath, b"abc")?;

        let mf = MultiFile {
            id: "id1".into(),
            file_name: "Show - S01E01 [Multi] [1080p].mkv".into(),
            category: MediaCategory::Show,
            group_title: "Show".into(),
            season: Some("Season 01".into()),
            origin: Origin::Local,
            local_path: Some(fpath.clone()),
            remote_rel: None,
            size_bytes: 3,
            status: OrigStatus::Safe,
            siblings: Vec::new(),
            decided_lang: None,
            recommended_lang: None,
            selected: true,
            probed_tracks: None,
        };

        let report = execute_deletions(&[&mf], false, true, &tmp);
        assert_eq!(report.local_removed, 0);
        assert!(fpath.exists());
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }
}
