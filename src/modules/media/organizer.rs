pub mod cleanup;
pub mod cli;
pub mod grouping;
pub mod junk;
pub mod pathing;
pub mod resolution;
pub mod specials;

pub use cleanup::{cleanup_torrent_source, resolve_torrent_source};
pub use cli::{run_organize_cli, setup};
use grouping::group_videos_by_series;
#[cfg(test)]
pub use grouping::is_structural_dir;
use junk::is_skippable_extra;
pub use pathing::{calculate_dest_dir, is_video_file, perform_move, resolve_unique_dest_path};
use specials::assign_unique_special_numbers;

use anyhow::{Context, Result};
use colored::Colorize;
use reqwest::blocking::Client;
use std::fs;
use std::path::{Path, PathBuf};

use super::ai::{classify_media_ai, classify_media_batch};
use super::heuristic::classify_media_heuristic;
use super::probe::MediaProbe;
use super::{MediaType, OrganizeResult};
use crate::modules::torrent::api::TorrentInfo;
use std::collections::HashMap;

fn classify_video_files(
    files: &[PathBuf],
    client: &Client,
    api_key: Option<&str>,
    series_context: Option<&str>,
) -> Vec<(PathBuf, super::MediaInfo, Option<MediaProbe>)> {
    if files.is_empty() {
        return Vec::new();
    }

    let probes: Vec<Option<MediaProbe>> = files
        .iter()
        .map(|f| super::probe::probe_media_file(f))
        .collect();
    let names: Vec<&str> = files
        .iter()
        .map(|f| f.file_name().and_then(|n| n.to_str()).unwrap_or(""))
        .collect();

    let use_ai = super::config::is_ai_enabled() || api_key.is_some_and(|k| !k.is_empty());

    let batch_ai_map: HashMap<String, super::MediaInfo> = if use_ai && files.len() > 1 {
        let items: Vec<(&str, Option<&MediaProbe>)> = names
            .iter()
            .zip(probes.iter())
            .map(|(n, p)| (*n, p.as_ref()))
            .collect();
        classify_media_batch(client, api_key, &items, series_context).unwrap_or_default()
    } else {
        HashMap::new()
    };

    let mut out = Vec::with_capacity(files.len());
    for (i, file_path) in files.iter().enumerate() {
        let name = names[i];
        let probe = probes[i].clone();

        let mut media_info = if let Some(info) = batch_ai_map.get(name) {
            info.clone()
        } else if use_ai {
            classify_media_ai(client, api_key, name, probe.as_ref())
                .unwrap_or_else(|_| classify_media_heuristic(name))
        } else {
            classify_media_heuristic(name)
        };

        adjust_media_info_post_classify(&mut media_info, probe.as_ref());
        out.push((file_path.clone(), media_info, probe));
    }

    out
}

fn adjust_media_info_post_classify(info: &mut super::MediaInfo, probe: Option<&MediaProbe>) {
    if let Some(p) = probe {
        if super::probe::needs_language_decision(p) {
            info.language = Some("Multi".to_string());
            info.clean_name = super::ai::ensure_language_in_clean_name(&info.clean_name, "Multi");
        } else {
            let lang = p
                .primary_language
                .as_deref()
                .filter(|l| !l.is_empty() && *l != "Multi")
                .map(std::string::ToString::to_string)
                .or_else(|| {
                    info.language
                        .as_deref()
                        .filter(|l| *l != "Multi")
                        .map(std::string::ToString::to_string)
                })
                .unwrap_or_else(|| "Original".to_string());

            info.clean_name = super::ai::ensure_language_in_clean_name(&info.clean_name, &lang);
            info.language = Some(lang);
        }

        if let Some(res) = &p.resolution {
            info.resolution = Some(res.clone());
        }
    }

    resolution::apply_canonical_resolution(info);

    if info.media_type != MediaType::Anime {
        let is_japanese = probe.is_some_and(|p| {
            p.audio_languages
                .iter()
                .any(|l| l.eq_ignore_ascii_case("japanese"))
                || p.primary_language
                    .as_deref()
                    .is_some_and(|l| l.eq_ignore_ascii_case("japanese"))
        }) || info
            .language
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case("japanese"));

        if is_japanese {
            info.media_type = MediaType::Anime;
        }
    }
}

pub fn execute_file_organize(
    file_path: &Path,
    media_info: super::MediaInfo,
    probe: Option<&MediaProbe>,
    dry_run: bool,
) -> Result<OrganizeResult> {
    let dest_dir = calculate_dest_dir(&media_info);
    let dest_path = resolve_unique_dest_path(file_path, &dest_dir, &media_info, dry_run);

    if dry_run {
        println!(
            "  • [dry-run] {} -> {}",
            file_path.display(),
            dest_path.display().to_string().cyan()
        );
        println!("    Engine: {}", media_info.engine);
        return Ok(OrganizeResult {
            source_path: file_path.to_path_buf(),
            dest_path,
            multi_path: None,
            media_info,
            audio_summary: super::audio::AudioStripSummary::default(),
        });
    }

    fs::create_dir_all(&dest_dir)
        .with_context(|| format!("Failed to create destination dir: {}", dest_dir.display()))?;

    perform_move(file_path, &dest_path)?;

    if let Err(err) = super::audio::subtitles::strip_unwanted_subtitles(&dest_path) {
        eprintln!(
            "  ⚠️ Subtitle filter skipped for {}: {err}",
            dest_path.display()
        );
    }

    let has_multiple_audio = probe.is_none_or(super::probe::needs_language_decision);
    let is_anime = matches!(media_info.media_type, MediaType::Anime);
    let (final_dest, multi_path, audio_summary) = if has_multiple_audio {
        strip_multi_audio_if_present(&dest_path, &dest_dir, is_anime)
    } else {
        (dest_path, None, super::audio::AudioStripSummary::default())
    };

    Ok(OrganizeResult {
        source_path: file_path.to_path_buf(),
        dest_path: final_dest,
        multi_path,
        media_info,
        audio_summary,
    })
}

fn strip_multi_audio_if_present(
    dest_path: &Path,
    dest_dir: &Path,
    is_anime: bool,
) -> (PathBuf, Option<PathBuf>, super::audio::AudioStripSummary) {
    // Check if the [Multi] sidecar actually exists on disk before trying to strip
    let (_, has_multi_sidecar) = find_multi_sidecar(dest_path, dest_dir);
    if !has_multi_sidecar {
        return (
            dest_path.to_path_buf(),
            None,
            super::audio::AudioStripSummary::default(),
        );
    }

    let outcome = super::audio::strip_audio_auto(dest_path, !is_anime);
    let mut summary = super::audio::AudioStripSummary::default();
    summary.record(&outcome);
    match outcome {
        super::audio::StripOutcome::Stripped {
            original_path,
            multi_path,
            ..
        } => (original_path, multi_path, summary),
        super::audio::StripOutcome::Preserved { path } => (path, None, summary),
        super::audio::StripOutcome::Failed => (dest_path.to_path_buf(), None, summary),
    }
}

pub fn organize_path(
    target: &Path,
    client: &Client,
    api_key: Option<&str>,
    dry_run: bool,
) -> Result<Vec<OrganizeResult>> {
    if target.is_file() {
        return organize_single_file(target, client, api_key, dry_run);
    }
    if !target.is_dir() {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    let mut video_files = Vec::new();
    find_videos_recursive(target, &mut video_files)?;

    // Classify each series directory as its own batch. Sibling folders often hold
    // distinct series (a show and its spin-off, bundled companion shorts), and
    // mixing them lets the model merge them under one franchise title. Structural
    // subfolders (EXTRA, Specials, Season N) stay with their parent series so an
    // abbreviated filename inside them cannot spawn a phantom sibling show.
    for (series_dir, group) in group_videos_by_series(target, video_files) {
        let context = series_dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.trim().is_empty());
        let mut classified = classify_video_files(&group, client, api_key, context);
        classified.retain(|(vf, info, probe)| {
            !is_skippable_extra(info, &vf.to_string_lossy(), probe.as_ref())
        });
        assign_unique_special_numbers(&mut classified);
        for (vf, info, probe) in classified {
            match execute_file_organize(&vf, info, probe.as_ref(), dry_run) {
                Ok(res) => results.push(res),
                Err(e) => eprintln!("  ⚠️ Error organizing {}: {e}", vf.display()),
            }
        }
    }

    if !results.is_empty() && !dry_run {
        crate::modules::jellyfin::api::refresh_library_async();
    }

    Ok(results)
}

fn organize_single_file(
    target: &Path,
    client: &Client,
    api_key: Option<&str>,
    dry_run: bool,
) -> Result<Vec<OrganizeResult>> {
    if !is_video_file(target) {
        return Ok(Vec::new());
    }
    let classified = classify_video_files(&[target.to_path_buf()], client, api_key, None);
    let Some((vf, info, probe)) = classified.into_iter().next() else {
        return Ok(Vec::new());
    };
    if is_skippable_extra(&info, &vf.to_string_lossy(), probe.as_ref()) {
        return Ok(Vec::new());
    }
    let res = execute_file_organize(&vf, info, probe.as_ref(), dry_run)?;
    if !dry_run {
        crate::modules::jellyfin::api::refresh_library_async();
    }
    Ok(vec![res])
}

pub fn find_videos_recursive(dir: &Path, list: &mut Vec<PathBuf>) -> Result<()> {
    let entries = fs::read_dir(dir).with_context(|| format!("Cannot read {}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.eq_ignore_ascii_case("incomplete") || name.starts_with('.') {
                continue;
            }
            find_videos_recursive(&path, list)?;
        } else if is_video_file(&path) {
            list.push(path);
        }
    }
    Ok(())
}

/// Checks if the [Multi] sidecar exists for a given media file.
///
/// Returns (`sidecar_name`, `exists_bool`). Used to skip stripping when the multi
/// sidecar has been deleted or never existed.
fn find_multi_sidecar(file_path: &Path, dest_dir: &Path) -> (Option<String>, bool) {
    let Some(filename) = file_path.file_name().and_then(|n| n.to_str()) else {
        return (None, false);
    };

    // Construct the [Multi] filename using the same logic as strip.rs
    let multi_name = super::ai::ensure_language_in_clean_name(filename, "Multi");

    let multi_path = dest_dir.join(&multi_name);
    (Some(multi_name), multi_path.exists())
}

pub fn organize_torrent(
    torrent: &TorrentInfo,
    client: &Client,
    api_key: Option<&str>,
    dry_run: bool,
) -> Result<Vec<OrganizeResult>> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let default_dl = Path::new(&home).join("torrents");
    let source = resolve_torrent_source(torrent, &default_dl);

    if !source.exists() {
        return Ok(Vec::new());
    }

    let results = organize_path(&source, client, api_key, dry_run)?;
    if !dry_run && !results.is_empty() {
        cleanup_torrent_source(&source, &default_dl);
    }
    Ok(results)
}

pub fn organize_completed_torrent(
    client: &Client,
    torrent: &TorrentInfo,
    api_key: Option<&str>,
) -> Result<Option<OrganizeResult>> {
    let results = organize_torrent(torrent, client, api_key, false)?;
    Ok(results.into_iter().next())
}

#[cfg(test)]
mod tests;
