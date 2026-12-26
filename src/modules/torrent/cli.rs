use crate::modules::torrent::{api, dedup, queue, scheduler, seedr};
use crate::notify::TelegramConfig;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::time::Duration;

/// Structured result of adding a magnet through the dual pipeline.
#[derive(Debug, Clone, Serialize)]
pub struct MagnetResult {
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue_position: Option<usize>,
}

fn availability_result(avail: dedup::Availability) -> Result<Option<MagnetResult>> {
    let (status, message, paths) = match avail {
        dedup::Availability::Local { paths, title } => (
            "already_available",
            format!("Already available locally: {title}"),
            paths,
        ),
        dedup::Availability::Cloud { pairs, title } => (
            "restored",
            format!("Restored from Google Drive: {title}"),
            dedup::restore_from_cloud(&pairs)?,
        ),
        dedup::Availability::NotAvailable { .. } => return Ok(None),
    };
    Ok(Some(MagnetResult {
        status: status.to_string(),
        message,
        hash: None,
        paths: paths.into_iter().map(|p| p.display().to_string()).collect(),
        queue_position: None,
    }))
}

fn submit_result(outcome: scheduler::SubmitOutcome, hash: String) -> MagnetResult {
    let hash = (!hash.is_empty()).then_some(hash);
    let (status, message, queue_position) = match outcome {
        scheduler::SubmitOutcome::Started => (
            "started",
            "Magnet started in Seedr; qBittorrent added as fallback.".to_string(),
            None,
        ),
        scheduler::SubmitOutcome::Duplicate => (
            "duplicate",
            "Magnet already tracked in the Seedr queue.".to_string(),
            None,
        ),
        scheduler::SubmitOutcome::Queued(pos) => (
            "queued",
            format!("Seedr slot busy — queued at position #{pos}."),
            Some(pos),
        ),
        scheduler::SubmitOutcome::FailedStart => (
            "fallback",
            "Seedr cloud unavailable/rejected — downloading directly in qBittorrent.".to_string(),
            None,
        ),
    };
    MagnetResult {
        status: status.to_string(),
        message,
        hash,
        paths: Vec::new(),
        queue_position,
    }
}

/// Runs the full dual-pipeline for a magnet (dedup, qBittorrent, Seedr).
///
/// Shared by the CLI and the HTTP API endpoint so both paths stay in sync.
pub fn add_magnet_pipeline(target: &str, config: &TelegramConfig) -> Result<MagnetResult> {
    let target = target.trim();
    if target.is_empty() {
        anyhow::bail!("magnet is required");
    }
    if let Some(res) = availability_result(dedup::check_already_available(target))? {
        return Ok(res);
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;
    let _ = api::add_magnet(&client, &config.qbittorrent_url, target);

    let hash = seedr::extract_btih_hash(target).unwrap_or_default();
    let name = dedup::parse_magnet(target)
        .1
        .unwrap_or_else(|| hash.clone());
    Ok(submit_result(
        scheduler::submit(&hash, target, &name, config),
        hash,
    ))
}

fn print_seedr_status() {
    let tasks = seedr::get_active_seedr_tasks();
    let sec = seedr::format_seedr_tasks_section(&tasks);
    let pending = queue::load().pending_count();
    if sec.is_empty() && pending == 0 {
        println!("  🌱 No active Seedr downloads.");
        return;
    }
    if !sec.is_empty() {
        println!("{sec}");
    }
    if pending > 0 {
        println!("  ⏳ {pending} magnet(s) waiting in the Seedr queue.");
    }
}

fn print_magnet_result(result: &MagnetResult) {
    match result.status.as_str() {
        "already_available" => {
            println!(
                "  {} Already available locally: {}",
                "✔".green().bold(),
                result
                    .message
                    .trim_start_matches("Already available locally: ")
                    .cyan()
            );
            for p in &result.paths {
                println!("  📁 {p}");
            }
        }
        "restored" => {
            println!(
                "  ☁️ Found in Google Drive archive: {}",
                result
                    .message
                    .trim_start_matches("Restored from Google Drive: ")
                    .cyan()
            );
            println!("  {} Restored from Drive:", "✔".green().bold());
            for p in &result.paths {
                println!("  📍 {p}");
            }
        }
        "started" => println!(
            "  {} Magnet started in Seedr; qBittorrent added as fallback.",
            "✔".green().bold()
        ),
        "duplicate" => println!(
            "  {} Magnet already tracked in the Seedr queue.",
            "•".dimmed()
        ),
        "queued" => println!(
            "  {} Seedr slot busy — queued at position #{}.",
            "⏳".cyan().bold(),
            result.queue_position.unwrap_or(0)
        ),
        "fallback" => println!(
            "  {} Seedr cloud unavailable/rejected — downloading directly in qBittorrent.",
            "✔".green().bold()
        ),
        _ => println!("  {}", result.message),
    }
}

/// Handles the `ryoiki seedr <target>` CLI command.
pub fn handle_seedr_cli(target: &str) -> Result<()> {
    let config = TelegramConfig::load()?;
    if target.is_empty() || target == "status" {
        print_seedr_status();
        return Ok(());
    }
    let result = add_magnet_pipeline(target, &config)?;
    print_magnet_result(&result);
    Ok(())
}
