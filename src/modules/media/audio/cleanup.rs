//! Automatic cleanup of stale `[Multi]` sidecars after 14 days.

use colored::Colorize;
use std::fs;

use super::decisions::{self, DecisionRecord, DecisionStore, PendingDecision};

const AUTO_REMOVE_DAYS: u64 = 14;

/// Removes `[Multi]` sidecars for decisions that have been pending (or
/// resolved) for at least 14 days. Only distinct sidecars are deleted; a
/// preserved `[Multi]` that is the only copy of a file is left on disk but
/// stops being prompted about.
///
/// Returns the number of sidecars removed.
pub fn cleanup_stale_multis() -> usize {
    let Ok(mut store) = decisions::load() else {
        return 0;
    };
    let now = decisions::now_secs();
    let mut removed = prune_expired_pending(&mut store, now);
    removed += prune_expired_history(&mut store.history, now);
    let _ = decisions::save(&store);
    removed
}

fn prune_expired_pending(store: &mut DecisionStore, now: u64) -> usize {
    let mut removed = 0usize;
    let mut drop_indices: Vec<usize> = Vec::new();

    for (i, entry) in store.pending.iter().enumerate() {
        if decisions::days_pending(entry) < AUTO_REMOVE_DAYS {
            continue;
        }
        let mp = decisions::locate_media_path(&entry.multi_path)
            .unwrap_or_else(|| entry.multi_path.clone());
        let distinct = entry.stripped_path != entry.multi_path;
        if distinct && mp.exists() {
            let _ = fs::remove_file(&mp);
            println!(
                "  {} Auto-removed stale [Multi] ({} days): {}",
                "🧹".cyan(),
                decisions::days_pending(entry),
                mp.display()
            );
            removed += 1;
        }
        drop_indices.push(i);
    }

    for i in drop_indices.into_iter().rev() {
        let entry = store.pending.remove(i);
        record_removed_pending(&mut store.history, &entry, now);
    }
    removed
}

fn record_removed_pending(history: &mut Vec<DecisionRecord>, entry: &PendingDecision, now: u64) {
    let id = entry.id.clone();
    if let Some(rec) = history.iter_mut().find(|r| r.id == id) {
        rec.chosen = "removed [Multi]".to_string();
        rec.decided_secs = now;
        rec.auto = true;
        rec.silenced = true;
        if rec.created_secs == 0 {
            rec.created_secs = entry.created_secs;
        }
        rec.multi_path = Some(entry.multi_path.clone());
        return;
    }

    history.push(DecisionRecord {
        id,
        title: entry.title.clone(),
        chosen: "removed [Multi]".to_string(),
        decided_secs: now,
        auto: true,
        silenced: true,
        created_secs: entry.created_secs,
        multi_path: Some(entry.multi_path.clone()),
    });
}

fn prune_expired_history(history: &mut [DecisionRecord], now: u64) -> usize {
    let mut removed = 0usize;
    for rec in history {
        let Some(mp) = rec.multi_path.clone() else {
            continue;
        };
        let base_secs = if rec.created_secs > 0 {
            rec.created_secs
        } else {
            rec.decided_secs
        };
        if base_secs == 0
            || now.saturating_sub(base_secs) < AUTO_REMOVE_DAYS * decisions::SECS_PER_DAY
        {
            continue;
        }
        let is_sidecar = mp
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().contains("[multi]"));
        if !is_sidecar {
            continue;
        }
        let mp = decisions::locate_media_path(&mp).unwrap_or(mp);
        if mp.exists() {
            let _ = fs::remove_file(&mp);
            println!(
                "  {} Auto-removed stale [Multi]: {}",
                "🧹".cyan(),
                mp.display()
            );
            removed += 1;
        }
        rec.multi_path = None;
    }
    removed
}
