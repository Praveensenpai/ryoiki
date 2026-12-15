pub mod access;
pub mod actions;
pub mod callbacks;
pub mod client;
pub mod dub;
pub mod gate;
pub mod keyboards;
pub mod maintenance;
pub mod prompts;
pub mod router;
pub mod services;
pub mod system;
pub mod torrents;
pub mod types;
pub mod ui;

#[cfg(test)]
mod smoke_tests;

use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::notify::config::TelegramConfig;

const MAX_INFLIGHT_WORKERS: usize = 16;

#[derive(Clone)]
struct BotContext {
    client: Client,
    config: TelegramConfig,
    prompts: prompts::Prompts,
    access: access::AccessControl,
    inflight: Arc<AtomicUsize>,
}

struct WorkerGuard(Arc<AtomicUsize>);

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct OffsetState {
    bot_id: String,
    offset: i64,
}

/// Runs the long-polling Telegram bot loop and background monitors.
///
/// # Errors
/// Returns an error if the Telegram configuration or HTTP client cannot be initialized.
pub fn run_bot() -> Result<()> {
    let config = TelegramConfig::load()?;
    let client = Client::builder()
        .timeout(Duration::from_secs(40))
        .build()
        .context("Failed to initialize HTTP client for bot")?;

    println!("  ⚡ Ryoiki Pure-Rust Command Center & Bot active (Listening for commands)...");
    let _ = client::set_commands(&client, &config.bot_token);
    crate::notify::server::spawn_background_server(config.clone(), config.api_port);
    torrents::start_torrent_monitor(config.clone());
    maintenance::start_trash_reaper();
    maintenance::start_zombie_reaper(config.clone());

    let ctx = BotContext {
        client,
        config,
        prompts: prompts::new_registry(),
        access: access::AccessControl::load(),
        inflight: Arc::new(AtomicUsize::new(0)),
    };

    let state_path = offset_state_path();
    let bot_id = bot_id_prefix(&ctx.config.bot_token).to_string();
    let mut offset = load_offset(&state_path, &bot_id);

    loop {
        let updates = match client::fetch_updates(&ctx.client, &ctx.config.bot_token, offset) {
            Ok(updates) => updates,
            Err(err) => {
                eprintln!("  ⚠ Telegram getUpdates error: {err:#}");
                std::thread::sleep(Duration::from_secs(3));
                continue;
            }
        };

        if updates.is_empty() {
            continue;
        }

        if let Some(max_id) = updates.iter().map(|u| u.id).max() {
            offset = max_id + 1;
            save_offset(&state_path, &bot_id, offset);
        }

        for update in updates {
            dispatch_update(&ctx, update);
        }
    }
}

fn dispatch_update(ctx: &BotContext, update: types::Update) {
    if ctx.inflight.load(Ordering::SeqCst) >= MAX_INFLIGHT_WORKERS {
        run_update(ctx, update);
        return;
    }

    ctx.inflight.fetch_add(1, Ordering::SeqCst);
    let worker_ctx = ctx.clone();
    let pending = Arc::new(std::sync::Mutex::new(Some(update)));
    let worker_pending = Arc::clone(&pending);
    let spawned = std::thread::Builder::new()
        .name("ryoiki-bot-worker".to_string())
        .spawn(move || {
            let _guard = WorkerGuard(Arc::clone(&worker_ctx.inflight));
            if let Ok(mut guard) = worker_pending.lock() {
                if let Some(u) = guard.take() {
                    run_update(&worker_ctx, u);
                }
            }
        });

    if let Err(err) = spawned {
        ctx.inflight.fetch_sub(1, Ordering::SeqCst);
        eprintln!("  ⚠ Failed to spawn bot worker thread: {err}");
        if let Ok(mut guard) = pending.lock() {
            if let Some(u) = guard.take() {
                run_update(ctx, u);
            }
        }
    }
}

fn run_update(ctx: &BotContext, update: types::Update) {
    if let Some(msg) = update.message {
        router::route_message(&ctx.client, &ctx.config, &ctx.prompts, &ctx.access, msg);
    }
    if let Some(cb) = update.callback_query {
        router::route_callback(&ctx.client, &ctx.config, &ctx.prompts, &ctx.access, cb);
    }
}

fn bot_id_prefix(token: &str) -> &str {
    token.split(':').next().unwrap_or("")
}

fn offset_state_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_STATE_HOME") {
        return Path::new(&dir).join("ryoiki/bot_offset.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    Path::new(&home).join(".local/state/ryoiki/bot_offset.json")
}

fn load_offset(path: &Path, bot_id: &str) -> i64 {
    let Ok(raw) = fs::read_to_string(path) else {
        return 0;
    };
    let Ok(state) = serde_json::from_str::<OffsetState>(&raw) else {
        return 0;
    };
    if state.bot_id == bot_id && state.offset > 0 {
        state.offset
    } else {
        0
    }
}

fn save_offset(path: &Path, bot_id: &str, offset: i64) {
    let state = OffsetState {
        bot_id: bot_id.to_string(),
        offset,
    };
    let Ok(json) = serde_json::to_string(&state) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(err) = fs::write(path, json) {
        eprintln!("  ⚠ Failed to persist bot offset: {err}");
    }
}

/// Sweeps orphaned incomplete downloads against live qBittorrent torrents.
///
/// # Errors
/// Returns an error if configuration fails to load or qBittorrent cannot be queried.
pub fn handle_zombie(dry_run: bool) -> Result<()> {
    let config = TelegramConfig::load()?;
    let report = maintenance::sweep_incomplete_live(&config, dry_run)?;
    let verb = if dry_run { "Would remove" } else { "Removed" };

    if report.removed.is_empty() && report.errors.is_empty() {
        println!("  ✓ No orphaned incomplete downloads found.");
    } else {
        for name in &report.removed {
            println!("  🧹 {verb}: {name}");
        }
        for err in &report.errors {
            eprintln!("  ⚠ Error: {err}");
        }
    }
    println!(
        "  Summary: {} {}, {} kept active, {} errors.",
        report.removed.len(),
        if dry_run { "would remove" } else { "removed" },
        report.kept.len(),
        report.errors.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_offset_path(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        std::env::temp_dir().join(format!(
            "ryoiki-offset-{tag}-{}-{nanos}.json",
            std::process::id()
        ))
    }

    #[test]
    fn test_offset_roundtrip_and_bot_id_mismatch() {
        let path = temp_offset_path("roundtrip");
        assert_eq!(load_offset(&path, "9173873812"), 0);

        save_offset(&path, "9173873812", 288_392_730);
        assert_eq!(load_offset(&path, "9173873812"), 288_392_730);
        assert_eq!(load_offset(&path, "1111111111"), 0);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_bot_id_prefix() {
        assert_eq!(bot_id_prefix("9173873812:ABCdef"), "9173873812");
        assert_eq!(bot_id_prefix("no_colon"), "no_colon");
    }
}
