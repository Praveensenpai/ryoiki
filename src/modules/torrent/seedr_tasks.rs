//! Seedr task polling, formatting, and stale-state reconciliation.

use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct SeedrTaskState {
    pub file_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub eta_seconds: u64,
    pub status: String,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct SeedrCloudList {
    #[serde(default)]
    pub(crate) torrents: Vec<SeedrCloudTorrent>,
    #[serde(default)]
    pub(crate) folders: Vec<SeedrCloudNamed>,
    #[serde(default)]
    pub(crate) files: Vec<SeedrCloudNamed>,
    #[serde(default)]
    pub(crate) space_max: Option<u64>,
    #[serde(default)]
    pub(crate) space_used: Option<u64>,
}

/// Remaining and total Seedr cloud space in bytes, or `None` when unreachable.
#[must_use]
pub fn seedr_space_snapshot() -> Option<(u64, u64)> {
    let list = fetch_live_list()?;
    let max = list.space_max?;
    let used = list.space_used.unwrap_or(0);
    Some((max.saturating_sub(used), max))
}

/// Remaining Seedr cloud space in bytes, or `None` when the account is unreachable.
#[must_use]
pub fn seedr_available_bytes() -> Option<u64> {
    seedr_space_snapshot().map(|(avail, _)| avail)
}

#[derive(Deserialize)]
pub(crate) struct SeedrCloudNamed {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) name: String,
}

#[derive(Deserialize)]
pub(crate) struct SeedrCloudTorrent {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) progress: Option<f64>,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    download_rate: Option<u64>,
    #[serde(default)]
    pub(crate) hash: Option<String>,
}

/// Decision on whether a locally-tracked task should survive reconciliation.
enum TaskVerdict {
    Keep,
    Prune { reason: String },
}

pub(crate) fn tasks_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    Path::new(&home).join(".cache/seedr-dl/tasks")
}

/// Loads all local task JSON files paired with their on-disk paths.
pub(crate) fn load_local_tasks(dir: &Path) -> Vec<(PathBuf, SeedrTaskState)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(task) = serde_json::from_str::<SeedrTaskState>(&content) {
                out.push((path, task));
            }
        }
    }
    out
}

/// Queries the Seedr CLI once. Returns `None` on any failure.
fn query_seedr_once() -> Option<SeedrCloudList> {
    let output = std::process::Command::new("seedr-dl")
        .args(["list", "--json"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice::<SeedrCloudList>(&output.stdout).ok()
}

/// Queries Seedr with bounded retries so transient API blips never prune state.
pub(crate) fn fetch_live_list() -> Option<SeedrCloudList> {
    const BACKOFF_SECS: [u64; 2] = [1, 2];
    for attempt in 0..=BACKOFF_SECS.len() {
        if let Some(list) = query_seedr_once() {
            return Some(list);
        }
        if let Some(&delay) = BACKOFF_SECS.get(attempt) {
            std::thread::sleep(std::time::Duration::from_secs(delay));
        }
    }
    None
}

pub(crate) mod index;

pub(crate) use index::{base_key, normalize, LiveIndex};

/// Returns true when the background worker process is still alive.
pub(crate) fn worker_alive(pid: Option<u32>) -> bool {
    pid.is_some_and(|p| Path::new(&format!("/proc/{p}")).exists())
}

/// Whether a live Seedr cloud entry matches this name.
///
/// `None` means the cloud list could not be fetched (never prune on a blip).
#[must_use]
pub(crate) fn cloud_contains(name: &str) -> Option<bool> {
    let list = fetch_live_list()?;
    Some(LiveIndex::from_list(&list).contains(name))
}

/// Whether any torrent is actively caching in the Seedr cloud.
#[must_use]
pub(crate) fn cloud_has_active_torrents() -> Option<bool> {
    let list = fetch_live_list()?;
    Some(!list.torrents.is_empty())
}

/// Whether any local task matching this name has a live worker process.
#[must_use]
pub(crate) fn worker_alive_by_name(name: &str) -> bool {
    let target = normalize(name);
    if target.is_empty() {
        return false;
    }
    let target_title =
        normalize(&crate::modules::media::heuristic::classify_media_heuristic(name).title);
    load_local_tasks(&tasks_dir()).iter().any(|(_, task)| {
        let candidate = normalize(&task.file_name);
        if candidate.is_empty() {
            return false;
        }
        let cand_title = normalize(
            &crate::modules::media::heuristic::classify_media_heuristic(&task.file_name).title,
        );
        let matches = candidate == target
            || candidate.contains(&target)
            || target.contains(&candidate)
            || (!target_title.is_empty()
                && (cand_title == target_title || candidate.contains(&target_title)));
        matches && worker_alive(task.pid)
    })
}

fn terminate_worker(pid: Option<u32>) {
    let Some(pid) = pid.filter(|&p| worker_alive(Some(p))) else {
        return;
    };
    if let Ok(raw_pid) = libc::pid_t::try_from(pid) {
        // Safety: `pid` was verified live under `/proc/<pid>`.
        unsafe { libc::kill(raw_pid, libc::SIGTERM) };
    }
}

/// Terminates any live local `seedr-dl` worker processes and clears task JSONs.
pub(crate) fn kill_active_workers() {
    for (path, task) in load_local_tasks(&tasks_dir()) {
        terminate_worker(task.pid);
        let _ = std::fs::remove_file(&path);
    }
}

/// Decides whether a local task should be kept or pruned.
fn verdict(task: &SeedrTaskState, index: &LiveIndex) -> TaskVerdict {
    if worker_alive(task.pid) {
        TaskVerdict::Keep
    } else if index.contains(&task.file_name) {
        if task.status.eq_ignore_ascii_case("failed") {
            let reason = task.error.as_deref().filter(|e| !e.is_empty()).map_or_else(
                || "Local download worker failed".to_string(),
                |e| format!("Worker failed: {e}"),
            );
            TaskVerdict::Prune { reason }
        } else {
            TaskVerdict::Keep
        }
    } else {
        TaskVerdict::Prune {
            reason: "No longer present in Seedr cloud".to_string(),
        }
    }
}

/// Alerts the user before a stale task's local state is removed.
fn notify_stale(task: &SeedrTaskState, reason: &str) {
    use crate::notify::client::{format_card, send_alert};

    let Ok(config) = crate::notify::config::TelegramConfig::load() else {
        return;
    };
    let name = crate::notify::client::escape_html(&task.file_name);
    let size = format!("{} MB", task.total_bytes / 1_048_576);
    let card = format_card(
        "Seedr",
        "🧹 <b>STALE SEEDR TASK REMOVED</b>",
        &[("File:", &name), ("Size:", &size), ("Reason:", reason)],
    );
    let _ = send_alert(&config.bot_token, &config.chat_id, &card);
}

#[must_use]
pub fn get_active_seedr_tasks() -> Vec<SeedrTaskState> {
    let dir = tasks_dir();
    let local = load_local_tasks(&dir);
    let live = fetch_live_list();

    if local.is_empty() {
        return live.as_ref().map_or_else(Vec::new, synthesize_from_live);
    }

    // Network trouble: keep local state intact rather than guessing.
    let Some(live) = live else {
        return local.into_iter().map(|(_, task)| task).collect();
    };

    let index = LiveIndex::from_list(&live);
    let mut kept = Vec::with_capacity(local.len());
    for (path, task) in local {
        match verdict(&task, &index) {
            TaskVerdict::Keep => kept.push(task),
            TaskVerdict::Prune { reason } => {
                notify_stale(&task, &reason);
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    kept
}

/// Builds display tasks from the live Seedr list when no local state exists.
fn synthesize_from_live(list: &SeedrCloudList) -> Vec<SeedrTaskState> {
    list.torrents.iter().map(task_from_live).collect()
}

fn downloaded_from_progress(total: u64, pct: f64) -> u64 {
    if total == 0 || !pct.is_finite() || pct <= 0.0 {
        return 0;
    }
    if pct >= 100.0 {
        return total;
    }
    let scaled = format!("{:.0}", pct * 10_000.0)
        .parse::<u128>()
        .unwrap_or(0)
        .min(1_000_000);
    let bytes = u128::from(total).saturating_mul(scaled) / 1_000_000;
    u64::try_from(bytes).unwrap_or(total)
}

fn task_from_live(t: &SeedrCloudTorrent) -> SeedrTaskState {
    let total = t.size.unwrap_or(0);
    let downloaded = downloaded_from_progress(total, t.progress.unwrap_or(0.0));
    let speed = t.download_rate.unwrap_or(0);
    let eta = if speed > 0 && total > downloaded {
        (total - downloaded) / speed
    } else {
        0
    };
    SeedrTaskState {
        file_name: t.name.clone(),
        downloaded_bytes: downloaded,
        total_bytes: total,
        speed_bps: speed,
        eta_seconds: eta,
        status: "Caching".to_string(),
        pid: None,
        error: None,
    }
}

fn format_task_card(t: &SeedrTaskState) -> String {
    let pct_tenths = if t.total_bytes > 0 {
        let total = u128::from(t.total_bytes);
        let raw = (u128::from(t.downloaded_bytes).saturating_mul(1000) + total / 2) / total;
        u64::try_from(raw).unwrap_or(1000)
    } else {
        0
    };
    let blocks = usize::try_from((pct_tenths + 50) / 100)
        .unwrap_or(10)
        .min(10);
    let bar = format!(
        "[{}{}] {}.{}%",
        "█".repeat(blocks),
        "░".repeat(10 - blocks),
        pct_tenths / 10,
        pct_tenths % 10
    );
    let dl_mb = t.downloaded_bytes / 1_048_576;
    let tot_mb = t.total_bytes / 1_048_576;
    let spd_x100 = (u128::from(t.speed_bps).saturating_mul(100) + 524_288) / 1_048_576;
    let clean_name = crate::notify::client::escape_html(&t.file_name);
    let label = if t.status.eq_ignore_ascii_case("caching") {
        "caching in Seedr cloud"
    } else if t.status.eq_ignore_ascii_case("organizing") {
        "organizing media"
    } else {
        "downloading to disk"
    };
    let key = crate::notify::style::key("SIZE");
    crate::notify::style::card(&format!(
        "<b>{clean_name}</b>\n<code>{bar}</code>  {label}\n{key}{dl_mb}/{tot_mb} MB  ↓ {}.{:02} MB/s  η {}s",
        spd_x100 / 100,
        spd_x100 % 100,
        t.eta_seconds
    ))
}

#[must_use]
pub fn format_seedr_tasks_section(tasks: &[SeedrTaskState]) -> String {
    tasks
        .iter()
        .map(format_task_card)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
