//! Seedr active-download health watchdog.
//!
//! Two guards run against the single active slot:
//! 1. A whole-lifecycle deadline (`seedr_max_active_secs`, default 2h30m). On
//!    expiry the item is cancelled and handed to qBittorrent.
//! 2. A sustained slow-speed floor (`seedr_slow_speed_bps` held for
//!    `seedr_slow_grace_secs`). Recording the slow window lets [`super::scheduler`]
//!    preempt the slot when a newer magnet arrives.

use anyhow::Context;
use reqwest::blocking::Client;
use std::time::Duration;

use super::api;
use super::queue::{self, QueueState};
use super::scheduler;
use super::seedr::{load_pending_magnet, remove_pending_magnet};
use super::seedr_tasks;
use crate::notify::config::TelegramConfig;

/// Samples the active download: enforces the deadline and records slow periods.
pub fn record_active_health(config: &TelegramConfig) {
    queue::with_lock(|| record_active_health_locked(config));
}

fn record_active_health_locked(config: &TelegramConfig) {
    let mut q = queue::load();
    let Some(active) = q.active_entry().cloned() else {
        return;
    };
    let now = queue::now_secs();

    if is_expired(&active, now, config.seedr_max_active_secs) {
        expire_active(&mut q, &active, config);
        return;
    }

    let elapsed = active.activated_at.map_or(0, |s| now.saturating_sub(s));
    if elapsed >= config.seedr_missing_grace_secs
        && !seedr_tasks::worker_alive_by_name(&active.name)
        && seedr_tasks::cloud_contains(&active.name) == Some(false)
        && seedr_tasks::cloud_has_active_torrents() == Some(false)
    {
        expire_missing(&mut q, &active, config);
        return;
    }

    if let Some(speed) = download_speed_for(&active.name) {
        if speed < config.seedr_slow_speed_bps {
            q.set_slow_since(&active.hash, now);
        } else {
            q.clear_slow_since(&active.hash);
        }
    }
    let _ = queue::save(&q);
}

/// Live download speed (bytes/sec) for a named local Seedr task.
///
/// Reads only local task JSON, so the watchdog never triggers a network probe.
fn download_speed_for(name: &str) -> Option<u64> {
    let target = seedr_tasks::normalize(name);
    if target.is_empty() {
        return None;
    }
    let target_title = seedr_tasks::normalize(
        &crate::modules::media::heuristic::classify_media_heuristic(name).title,
    );
    seedr_tasks::load_local_tasks(&seedr_tasks::tasks_dir())
        .into_iter()
        .map(|(_, task)| task)
        .find(|task| {
            let candidate = seedr_tasks::normalize(&task.file_name);
            if candidate.is_empty() {
                return false;
            }
            let cand_title = seedr_tasks::normalize(
                &crate::modules::media::heuristic::classify_media_heuristic(&task.file_name).title,
            );
            candidate == target
                || candidate.contains(&target)
                || target.contains(&candidate)
                || (!target_title.is_empty()
                    && (cand_title == target_title || candidate.contains(&target_title)))
        })
        .map(|task| task.speed_bps)
}

fn is_expired(entry: &queue::QueueEntry, now: u64, max_secs: u64) -> bool {
    entry
        .activated_at
        .is_some_and(|started| now.saturating_sub(started) >= max_secs)
}

/// Cancels an active Seedr item whose cloud transfer stopped or disappeared.
fn expire_missing(q: &mut queue::SeedrQueue, active: &queue::QueueEntry, config: &TelegramConfig) {
    scheduler::delete_seedr_cloud(active);
    let fallback_ok = forward_to_qbittorrent(active, config);
    q.finish(&active.hash, QueueState::Failed);
    let _ = queue::save(q);

    let detail = if fallback_ok {
        "Seedr download stopped or missing — forwarded to qBittorrent"
    } else {
        "Seedr download stopped or missing — qBittorrent fallback failed"
    };
    scheduler::notify_telegram(
        "⚠️ <b>SEEDR DOWNLOAD STOPPED — FALLBACK</b>",
        &active.name,
        detail,
    );
    let _ = scheduler::promote_next_locked(config);
}

/// Cancels an expired Seedr item, forwards it to qBittorrent, and promotes next.
fn expire_active(q: &mut queue::SeedrQueue, active: &queue::QueueEntry, config: &TelegramConfig) {
    // Expired for good: drop the cloud copy instead of leaving it behind.
    scheduler::delete_seedr_cloud(active);
    let fallback_ok = forward_to_qbittorrent(active, config);
    q.finish(&active.hash, QueueState::Failed);
    let _ = queue::save(q);

    let detail = if fallback_ok {
        "Exceeded max Seedr time — forwarded to qBittorrent"
    } else {
        "Exceeded max Seedr time — qBittorrent fallback failed"
    };
    scheduler::notify_telegram("⏰ <b>SEEDR TIMEOUT — FALLBACK</b>", &active.name, detail);
    let _ = scheduler::promote_next_locked(config);
}

fn forward_to_qbittorrent(active: &queue::QueueEntry, config: &TelegramConfig) -> bool {
    let Ok(client) = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .context("Failed to build qBittorrent fallback client")
    else {
        return false;
    };
    let magnet = load_pending_magnet(&active.hash)
        .unwrap_or_else(|| format!("magnet:?xt=urn:btih:{}", active.hash));
    let outcome = api::ensure_torrent(&client, &config.qbittorrent_url, &active.hash, &magnet);
    if outcome != api::QbEnsure::Failed {
        remove_pending_magnet(&active.hash);
    }
    outcome != api::QbEnsure::Failed
}
