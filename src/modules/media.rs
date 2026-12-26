pub mod ai;
pub mod audio;
pub mod config;
pub mod disk;
pub mod heuristic;
pub mod interactive;
pub mod library;
pub mod multi_clean;
pub mod organizer;
pub mod probe;
pub mod prune_timer;
pub mod pruner;
pub mod status;
pub mod sync;
pub mod transfer;
pub mod trash;

use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaType {
    Movie,
    Show,
    Anime,
}

impl std::fmt::Display for MediaType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Movie => write!(f, "Movie"),
            Self::Show => write!(f, "TV Show"),
            Self::Anime => write!(f, "Anime"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassificationEngine {
    Ai,
    Heuristic,
}

impl std::fmt::Display for ClassificationEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ai => write!(f, "🤖 Gemini AI"),
            Self::Heuristic => write!(f, "⚡ Heuristic Fallback"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub media_type: MediaType,
    pub title: String,
    #[serde(default)]
    pub franchise: Option<String>,
    pub year: Option<u32>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub resolution: Option<String>,
    pub language: Option<String>,
    pub clean_name: String,
    pub is_extra: bool,
    pub engine: ClassificationEngine,
}

#[derive(Debug, Clone)]
pub struct OrganizeResult {
    pub source_path: PathBuf,
    pub dest_path: PathBuf,
    pub multi_path: Option<PathBuf>,
    pub media_info: MediaInfo,
    pub audio_summary: audio::AudioStripSummary,
}

/// Runs the interactive media manager TUI to push or pull media between SSD and Google Drive.
pub fn handle_media_cli(action: Option<&str>) -> anyhow::Result<()> {
    if action == Some("assign") {
        return run_assign_subcommand();
    }
    if !std::io::stdin().is_terminal() {
        println!(
            "\n  {} Interactive media manager requires an interactive terminal (TTY).\n",
            "✖".red().bold()
        );
        return Ok(());
    }

    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let home_path = Path::new(&home);
    let default_dir = match action {
        Some("pull") => transfer::TransferDirection::Pull,
        _ => transfer::TransferDirection::Push,
    };

    let input = build_media_manager_input(home_path, default_dir);
    let Some((dir, selected)) = interactive::run_interactive_tui(input)? else {
        println!("\n  {} Transfer cancelled.\n", "•".dimmed());
        return Ok(());
    };

    if let Err(msg) = crate::modules::rclone::probe_remote() {
        println!("\n  {} {msg}\n", "✖".red().bold());
        anyhow::bail!("{msg}");
    }

    if transfer::confirm_transfer(dir, &selected) {
        transfer::execute_transfer(dir, &selected, home_path)?;
    } else {
        println!("\n  {} Transfer cancelled by user.\n", "•".dimmed());
    }
    Ok(())
}

fn run_assign_subcommand() -> anyhow::Result<()> {
    audio::handle_cli(audio::AudioSubcommand::Assign {
        path: None,
        language: None,
        keep_multi: false,
        keep_siblings: false,
        dry_run: false,
    })
}

fn build_media_manager_input(
    home_path: &Path,
    direction: transfer::TransferDirection,
) -> interactive::MediaManagerInput {
    println!(
        "\n  {} Scanning local and cloud media libraries...",
        "▶".cyan().bold()
    );
    let scan = transfer::scan_libraries(home_path);
    if let Some(warning) = &scan.cloud_warning {
        println!("  {} {}\n", "⚠".yellow().bold(), warning.yellow());
    }
    let media_base = home_path.join("jellyfin/media");
    let check_path = if media_base.exists() {
        &media_base
    } else {
        home_path
    };
    let local_disk = disk::get_disk_usage(check_path).ok();
    interactive::MediaManagerInput {
        local_items: scan.local,
        remote_items: scan.remote,
        direction,
        local_disk,
        home_path: home_path.to_path_buf(),
        cloud_warning: scan.cloud_warning,
    }
}

/// Hidden marker placed in empty Jellyfin library roots so Jellyfin scans them instead
/// of skipping them as unmounted drives.
pub const CATEGORY_KEEP_FILE: &str = ".keep";

/// Prunes empty media directories under `media_base` without removing category roots.
///
/// Category roots (`~/jellyfin/media/{movies,shows,anime,music}`) are preserved and receive
/// a `.keep` marker when empty so Jellyfin continues validating and pruning stale entries.
pub fn clean_empty_media_parents(path: &Path, media_base: &Path) {
    if path.is_dir() && path.parent() == Some(media_base) {
        ensure_category_keep_if_empty(path);
        return;
    }

    if path.is_dir() && path != media_base && is_dir_empty(path) {
        let _ = std::fs::remove_dir(path);
    }

    let mut curr = path.parent();
    while let Some(dir) = curr {
        if dir == media_base || !dir.starts_with(media_base) {
            break;
        }
        if dir.parent() == Some(media_base) {
            ensure_category_keep_if_empty(dir);
            break;
        }
        if !is_dir_empty(dir) || std::fs::remove_dir(dir).is_err() {
            break;
        }
        curr = dir.parent();
    }
}

/// Ensures an empty Jellyfin category directory contains `.keep` so Jellyfin does not skip it.
pub fn ensure_category_keep_if_empty(category_dir: &Path) {
    if category_dir.is_dir() && is_dir_empty(category_dir) {
        let _ = std::fs::write(category_dir.join(CATEGORY_KEEP_FILE), b"");
    }
}

fn is_dir_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_empty_media_parents_keeps_category_root_with_marker() -> anyhow::Result<()> {
        let tmp = std::env::temp_dir().join(format!("ryoiki-media-clean-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let media_base = tmp.join("jellyfin/media");
        let show_dir = media_base.join("shows/Dhindora");
        let season_dir = show_dir.join("Season 01");
        std::fs::create_dir_all(&season_dir)?;

        clean_empty_media_parents(&season_dir.join("ep01.mkv"), &media_base);

        assert!(!season_dir.exists());
        assert!(!show_dir.exists());
        assert!(media_base.join("shows").is_dir());
        assert!(media_base.join("shows").join(CATEGORY_KEEP_FILE).is_file());

        let _ = std::fs::remove_dir_all(&tmp);
        Ok(())
    }

    #[test]
    fn clean_empty_media_parents_removes_empty_leaf_dir_and_keeps_siblings() -> anyhow::Result<()> {
        let tmp = std::env::temp_dir().join(format!("ryoiki-media-sib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let media_base = tmp.join("jellyfin/media");
        let pushed_show = media_base.join("shows/Dhindora");
        let kept_show = media_base.join("shows/Other Show");
        std::fs::create_dir_all(&pushed_show)?;
        std::fs::create_dir_all(&kept_show)?;

        clean_empty_media_parents(&pushed_show, &media_base);

        assert!(!pushed_show.exists());
        assert!(kept_show.is_dir());
        assert!(!media_base.join("shows").join(CATEGORY_KEEP_FILE).exists());

        let _ = std::fs::remove_dir_all(&tmp);
        Ok(())
    }
}
