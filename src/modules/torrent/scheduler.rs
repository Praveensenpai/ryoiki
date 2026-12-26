//! Seedr single-slot scheduling: queue promotion, space guard, and race resolution.

mod preempt;

#[cfg(test)]
pub(crate) use preempt::demote_active_for_priority;
pub(crate) use preempt::{cancel_seedr_item, delete_seedr_cloud};
pub use preempt::{preempt_and_start, PreemptOutcome};

use super::api;
use super::queue::{self, QueueEntry, QueuePolicy, QueueState};
use super::seedr;
use crate::notify::config::TelegramConfig;

/// Maximum torrent size eligible for Seedr, capped by both config and account limit.
#[must_use]
pub(crate) fn hard_cap_bytes(config: &TelegramConfig, space_max: Option<u64>) -> u64 {
    let max_cfg = config.seedr_max_torrent_mb.saturating_mul(1_048_576);
    space_max.map_or(max_cfg, |max| max.min(max_cfg))
}

/// Fills in a missing or hash-only queue entry name from qBittorrent metadata.
pub(crate) fn enrich_entry_name(entry: &mut QueueEntry, qb_url: &str) -> bool {
    let needs_name = entry.name.trim().is_empty() || entry.name.eq_ignore_ascii_case(&entry.hash);
    if !needs_name {
        return false;
    }
    let Some(info) = api::get_torrent_info(&entry.hash, qb_url) else {
        return false;
    };
    let resolved = info.name.trim();
    if resolved.is_empty() {
        return false;
    }
    entry.name = resolved.to_string();
    true
}
/// Result of submitting a magnet to the Seedr pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitOutcome {
    Started,
    Queued(usize),
    Duplicate,
    FailedStart,
}

/// Decision produced by [`pick_promotion`].
pub enum Promotion {
    Start(String),
    SpaceBlocked {
        name: String,
        needed: u64,
        free: u64,
    },
    Idle,
}

/// Picks the next magnet to run under the policy, honoring the single slot and
/// the Seedr free-space guard. Pure so it can be unit tested without I/O.
#[must_use]
pub fn pick_promotion(
    entries: &[QueueEntry],
    policy: QueuePolicy,
    free_bytes: Option<u64>,
    needed_bytes: Option<u64>,
) -> Promotion {
    if entries.iter().any(|e| e.state == QueueState::Active) {
        return Promotion::Idle;
    }
    let mut queued: Vec<&QueueEntry> = entries
        .iter()
        .filter(|e| e.state == QueueState::Queued)
        .collect();
    queued.sort_by_key(|e| e.seq);
    let next = match policy {
        QueuePolicy::Fifo => queued.first().copied(),
        QueuePolicy::Lifo => queued.last().copied(),
    };
    let Some(entry) = next else {
        return Promotion::Idle;
    };
    if let (Some(free), Some(needed)) = (free_bytes, needed_bytes) {
        if needed > free {
            return Promotion::SpaceBlocked {
                name: entry.name.clone(),
                needed,
                free,
            };
        }
    }
    Promotion::Start(entry.hash.clone())
}

/// Records a magnet and starts it in Seedr when the slot is free.
#[must_use]
pub fn submit(hash: &str, magnet: &str, name: &str, config: &TelegramConfig) -> SubmitOutcome {
    queue::with_lock(|| submit_locked(hash, magnet, name, config))
}

fn submit_locked(hash: &str, magnet: &str, name: &str, config: &TelegramConfig) -> SubmitOutcome {
    let mut q = queue::load();
    q.prune_terminal();
    prune_stale_entries(&mut q);
    let _ = queue::save(&q);

    if q.is_tracked(hash) {
        return SubmitOutcome::Duplicate;
    }
    q.enqueue(hash, magnet, name);

    // A sustained-slow active download yields the slot to this newer magnet.
    if q.has_active() && preempt_slow_active(&mut q, config) {
        if start_entry_now(&mut q, hash, magnet, config) {
            return SubmitOutcome::Started;
        }
        let pos = q.position(hash);
        let _ = queue::save(&q);
        return if pos == 0 {
            SubmitOutcome::FailedStart
        } else {
            SubmitOutcome::Queued(pos)
        };
    }

    if !q.has_active() {
        let space_snap = super::seedr_tasks::seedr_space_snapshot();
        if let Some(needed) = seedr::extract_magnet_size(magnet) {
            if needed > hard_cap_bytes(config, space_snap.map(|(_, max)| max)) {
                q.remove(hash);
                let _ = queue::save(&q);
                return SubmitOutcome::FailedStart;
            }
        }
        let space_tight = seedr::extract_magnet_size(magnet)
            .is_some_and(|needed| space_snap.is_some_and(|(free, _)| free < needed));
        if !space_tight {
            if start_entry_now(&mut q, hash, magnet, config) {
                return SubmitOutcome::Started;
            }
            return SubmitOutcome::FailedStart;
        }
    }

    let pos = q.position(hash);
    let _ = queue::save(&q);
    SubmitOutcome::Queued(pos)
}

/// Activates one queued entry and spawns its Seedr worker. Caller holds the lock.
fn start_entry_now(
    q: &mut queue::SeedrQueue,
    hash: &str,
    magnet: &str,
    config: &TelegramConfig,
) -> bool {
    if !q.activate(hash) {
        return false;
    }
    let _ = queue::save(q);
    if seedr::spawn_seedr_download(magnet, config.api_port).is_ok() {
        true
    } else {
        q.finish(hash, QueueState::Failed);
        let _ = queue::save(q);
        false
    }
}

/// Demotes the active download when it has been slow past the grace window.
///
/// Returns true when the slot was freed for the incoming magnet.
fn preempt_slow_active(q: &mut queue::SeedrQueue, config: &TelegramConfig) -> bool {
    let Some(active) = q.active_entry().cloned() else {
        return false;
    };
    let Some(since) = active.slow_since else {
        return false;
    };
    if queue::now_secs().saturating_sub(since) < config.seedr_slow_grace_secs {
        return false;
    }
    cancel_seedr_item(&active);
    q.demote_to_queued(&active.hash);
    notify_telegram(
        "⚡ <b>SEEDR SLOW — PREEMPTED</b>",
        &active.name,
        "Newer magnet took the slot; slow download requeued at the front",
    );
    true
}

fn reap_before_promote(entries: &[QueueEntry]) -> std::collections::HashSet<String> {
    let tracked = super::seedr_reaper::tracked_names_from(entries);
    if let Some(removed) = super::seedr_reaper::reap_untracked_cloud_with(&tracked) {
        if !removed.is_empty() {
            super::seedr_reaper::notify_reaped(&removed);
        }
    }
    tracked
}

fn handle_space_blocked(
    q: &mut queue::SeedrQueue,
    tracked: &std::collections::HashSet<String>,
    blocked: (&str, u64, u64),
    config: &TelegramConfig,
) -> Option<String> {
    let (name, needed, free) = blocked;
    let policy = QueuePolicy::parse(&config.seedr_queue_policy);
    let freed = super::seedr_eviction::free_space_for_with(tracked, needed);
    if freed.is_some_and(|bytes| bytes >= needed) {
        if let Promotion::Start(hash) = pick_promotion(&q.entries, policy, freed, Some(needed)) {
            return start_entry(q, &hash, config);
        }
    }
    notify_space_blocked(name, needed, freed.unwrap_or(free));
    None
}

/// Starts the next queued magnet once the slot frees. Returns its hash if started.
///
/// The queue lock is held across the space probe and process spawn so the
/// single-slot decision stays atomic. Callers must not already hold the lock;
/// internal callers use [`promote_next_locked`].
pub(crate) fn promote_next_locked(config: &TelegramConfig) -> Option<String> {
    let mut q = queue::load();
    let policy = QueuePolicy::parse(&config.seedr_queue_policy);
    // Queue lock is already held, so derive tracked names from `q` directly.
    let tracked = reap_before_promote(&q.entries);

    loop {
        let Promotion::Start(candidate) = pick_promotion(&q.entries, policy, None, None) else {
            return None;
        };
        if let Some(slot) = q.entries.iter_mut().find(|e| e.hash == candidate) {
            if enrich_entry_name(slot, &config.qbittorrent_url) {
                let _ = queue::save(&q);
            }
        }

        let needed = api::get_torrent_size(&candidate, &config.qbittorrent_url);
        let snap = super::seedr_tasks::seedr_space_snapshot();
        let cap = hard_cap_bytes(config, snap.map(|(_, max)| max));
        if let Some(bytes) = needed.filter(|&b| b > cap) {
            let name = q
                .entries
                .iter()
                .find(|e| e.hash == candidate)
                .map_or_else(|| candidate.clone(), |e| e.name.clone());
            q.remove(&candidate);
            let _ = queue::save(&q);
            notify_too_large(&name, bytes, cap);
            continue;
        }

        let free = snap.map(|(avail, _)| avail);
        return match pick_promotion(&q.entries, policy, free, needed) {
            Promotion::Start(hash) => start_entry(&mut q, &hash, config),
            Promotion::SpaceBlocked { name, needed, free } => {
                handle_space_blocked(&mut q, &tracked, (&name, needed, free), config)
            }
            Promotion::Idle => None,
        };
    }
}

/// Activates and spawns one entry. Caller holds the queue lock.
fn start_entry(q: &mut queue::SeedrQueue, hash: &str, config: &TelegramConfig) -> Option<String> {
    let entry = q.entries.iter().find(|e| e.hash == hash).cloned()?;
    if !q.activate(hash) {
        return None;
    }
    let _ = queue::save(q);
    if seedr::spawn_seedr_download(&entry.magnet, config.api_port).is_ok() {
        notify_telegram(
            "🚀 <b>SEEDR QUEUE PROMOTED</b>",
            &entry.name,
            "Started in Seedr cloud",
        );
        Some(entry.hash)
    } else {
        q.finish(hash, QueueState::Queued);
        let _ = queue::save(q);
        None
    }
}

/// Resolves the qBittorrent-wins race: cancel Seedr, drop the entry, promote next.
pub fn handle_qb_completion(hash: &str, config: &TelegramConfig) {
    queue::with_lock(|| {
        let mut q = queue::load();
        let Some(entry) = q.entries.iter().find(|e| e.hash == hash).cloned() else {
            return;
        };
        if entry.state == QueueState::Done {
            return;
        }
        delete_seedr_cloud(&entry);
        q.remove(hash);
        let _ = queue::save(&q);
        let _ = promote_next_locked(config);
    });
}

/// Marks a Seedr download complete and promotes the next queued magnet.
pub fn handle_seedr_done(hash: &str, config: &TelegramConfig) {
    queue::with_lock(|| finish_seedr_locked(hash, QueueState::Done, config));
}

/// Marks a Seedr download failed and promotes the next queued magnet.
pub fn handle_seedr_failure(hash: &str, config: &TelegramConfig) {
    queue::with_lock(|| finish_seedr_locked(hash, QueueState::Failed, config));
}

fn finish_seedr_locked(hash: &str, state: QueueState, config: &TelegramConfig) {
    let mut q = queue::load();
    if q.entries.iter().any(|e| e.hash == hash) {
        q.finish(hash, state);
        let _ = queue::save(&q);
    }
    let _ = promote_next_locked(config);
}

pub(crate) fn prune_stale_entries(q: &mut queue::SeedrQueue) {
    let keep: Vec<QueueEntry> = q
        .entries
        .iter()
        .filter(|e| {
            e.state != QueueState::Active
                || super::seedr_tasks::cloud_contains(&e.name) != Some(false)
                || super::seedr_tasks::worker_alive_by_name(&e.name)
        })
        .cloned()
        .collect();
    q.entries = keep;
}

pub(crate) fn notify_telegram(badge: &str, name: &str, detail: &str) {
    let Ok(config) = crate::notify::config::TelegramConfig::load() else {
        return;
    };
    let clean = crate::notify::client::escape_html(name);
    let card = crate::notify::client::format_card(
        "Seedr Queue",
        badge,
        &[("File:", &clean), ("Status:", detail)],
    );
    let _ = crate::notify::client::send_alert(&config.bot_token, &config.chat_id, &card);
}

fn notify_too_large(name: &str, needed: u64, cap: u64) {
    let mb = |b: u64| b / 1_048_576;
    let clean = crate::notify::client::escape_html(name);
    let detail = format!(
        "Exceeds Seedr cap ({} MB > {} MB); continuing in qBittorrent",
        mb(needed),
        mb(cap)
    );
    notify_telegram("⏭ <b>SEEDR SKIPPED — TOO LARGE</b>", &clean, &detail);
}

fn notify_space_blocked(name: &str, needed: u64, free: u64) {
    let mb = |b: u64| b / 1_048_576;
    let clean = crate::notify::client::escape_html(name);
    let detail = format!(
        "Waiting for space — needs {} MB, {} MB free",
        mb(needed),
        mb(free)
    );
    notify_telegram("⏳ <b>SEEDR QUEUE HELD</b>", &clean, &detail);
}

#[cfg(test)]
mod tests;
