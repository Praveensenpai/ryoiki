//! Priority preemption and Seedr cloud/worker cancellation helpers.

use std::path::{Path, PathBuf};

use super::super::queue::{self, QueueEntry, QueueState};
use super::super::{seedr, seedr_eviction, seedr_tasks};
use super::{enrich_entry_name, hard_cap_bytes, start_entry_now};
use crate::notify::config::TelegramConfig;

/// Result of promoting a queued magnet to immediate Seedr priority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreemptOutcome {
    Started {
        preempted: Option<String>,
        cleared_count: usize,
    },
    TooLarge {
        name: String,
        needed_mb: u64,
        cap_mb: u64,
    },
    NoSpace {
        needed_mb: u64,
        free_mb: u64,
    },
    ClearFailed(String),
    MovedToFront,
    NotQueued,
}

/// Demotes the currently active entry back to the front of the waiting queue.
pub(crate) fn demote_active_for_priority(q: &mut queue::SeedrQueue) -> Option<QueueEntry> {
    let active = q.active_entry().cloned()?;
    q.demote_to_queued(&active.hash);
    Some(active)
}

/// Discards all active/orphaned Seedr cloud downloads (re-queueing any active
/// queue entry for later) and starts `hash` in Seedr immediately.
#[must_use]
pub fn preempt_and_start(hash: &str, config: &TelegramConfig) -> PreemptOutcome {
    queue::with_lock(|| preempt_and_start_locked(hash, config))
}

fn preempt_and_start_locked(hash: &str, config: &TelegramConfig) -> PreemptOutcome {
    let mut q = queue::load();
    q.prune_terminal();
    let Some(mut entry) = q.entries.iter().find(|e| e.hash == hash).cloned() else {
        return PreemptOutcome::NotQueued;
    };
    if entry.state != QueueState::Queued {
        return PreemptOutcome::NotQueued;
    }

    if enrich_entry_name(&mut entry, &config.qbittorrent_url) {
        if let Some(slot) = q.entries.iter_mut().find(|e| e.hash == hash) {
            slot.name.clone_from(&entry.name);
        }
        let _ = queue::save(&q);
    }

    let needed = seedr::extract_magnet_size(&entry.magnet)
        .or_else(|| super::super::api::get_torrent_size(&entry.hash, &config.qbittorrent_url));
    let snap = seedr_tasks::seedr_space_snapshot();
    let cap = hard_cap_bytes(config, snap.map(|(_, max)| max));

    if let Some(bytes) = needed {
        if bytes > cap {
            q.remove(hash);
            let _ = queue::save(&q);
            return PreemptOutcome::TooLarge {
                name: entry.name,
                needed_mb: bytes / 1_048_576,
                cap_mb: cap / 1_048_576,
            };
        }
    }

    clear_and_start_priority(&mut q, &entry, needed, config)
}

fn clear_and_start_priority(
    q: &mut queue::SeedrQueue,
    entry: &QueueEntry,
    needed: Option<u64>,
    config: &TelegramConfig,
) -> PreemptOutcome {
    let mut preempted = demote_active_for_priority(q);
    if let Some(ref mut active) = preempted {
        if enrich_entry_name(active, &config.qbittorrent_url) {
            if let Some(slot) = q.entries.iter_mut().find(|e| e.hash == active.hash) {
                slot.name.clone_from(&active.name);
            }
        }
        remove_partial(&active.name);
    }

    let cleared = match seedr_eviction::clear_all_cloud_items() {
        Ok(items) => items,
        Err(reason) => {
            q.promote_front(&entry.hash);
            let _ = queue::save(q);
            return PreemptOutcome::ClearFailed(reason);
        }
    };

    if let (Some(bytes), Some(avail)) = (needed, seedr_tasks::seedr_available_bytes()) {
        if avail < bytes {
            q.promote_front(&entry.hash);
            let _ = queue::save(q);
            return PreemptOutcome::NoSpace {
                needed_mb: bytes / 1_048_576,
                free_mb: avail / 1_048_576,
            };
        }
    }

    if start_entry_now(q, &entry.hash, &entry.magnet, config) {
        return PreemptOutcome::Started {
            preempted: preempted.map(|a| a.name).filter(|n| !n.is_empty()),
            cleared_count: cleared.len(),
        };
    }

    q.promote_front(&entry.hash);
    let _ = queue::save(q);
    PreemptOutcome::MovedToFront
}

/// Stops Seedr's background *download task* for a preempted magnet.
///
/// The cloud item is intentionally left in place so a later run can resume it.
pub(crate) fn cancel_seedr_item(entry: &QueueEntry) {
    if let Some(id) = seedr::resolve_cloud_id_for(Some(&entry.hash), &entry.name) {
        let _ = std::process::Command::new("seedr-dl")
            .args(["cancel", &id.to_string()])
            .output();
    }
    remove_partial(&entry.name);
}

/// Deletes Seedr's copy of a magnet qBittorrent already finished locally.
///
/// Matches by info-hash first, then normalized name, and removes both
/// folder/file items (`seedr-dl delete`) and active/caching torrents (Seedr API).
pub(crate) fn delete_seedr_cloud(entry: &QueueEntry) {
    if let Some(id) = seedr::resolve_cloud_id_for(Some(&entry.hash), &entry.name) {
        let _ = seedr_eviction::delete_cloud_torrent(id);
        let _ = seedr::run_seedr_delete(id);
    }
    remove_partial(&entry.name);
}

fn remove_partial(name: &str) {
    if name.trim().is_empty() {
        return;
    }
    let Ok(home) = std::env::var("HOME") else {
        return;
    };
    let safe = Path::new(name)
        .file_name()
        .map_or_else(|| name.to_string(), |n| n.to_string_lossy().to_string());
    let base = Path::new(&home).join("torrents").join(&safe);
    let part = PathBuf::from(format!("{}.part", base.display()));
    let _ = std::fs::remove_file(&part);
}
