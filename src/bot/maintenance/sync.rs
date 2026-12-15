//! Asynchronous bot cloud sync handler with duplicate-run protection.

use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use crate::notify::client::escape_html;
use crate::notify::config::TelegramConfig;
use crate::notify::style;

static SYNC_IN_PROGRESS: OnceLock<Arc<AtomicBool>> = OnceLock::new();

fn global_sync_lock() -> Arc<AtomicBool> {
    Arc::clone(SYNC_IN_PROGRESS.get_or_init(|| Arc::new(AtomicBool::new(false))))
}

struct SyncGuard(Arc<AtomicBool>);

impl Drop for SyncGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Triggers Jellyfin library refresh immediately and starts cloud media sync
/// in the background so the Telegram polling loop never blocks.
#[must_use]
pub fn handle_bot_sync() -> String {
    handle_bot_sync_with(
        &global_sync_lock(),
        crate::modules::jellyfin::api::refresh_library_auto,
        crate::modules::media::sync::run_media_sync,
        notify_sync_failure,
    )
}

fn handle_bot_sync_with<J, S, E>(
    lock: &Arc<AtomicBool>,
    refresh_jf: J,
    run_sync: S,
    on_error: E,
) -> String
where
    J: FnOnce() -> Result<()>,
    S: FnOnce() -> Result<()> + Send + 'static,
    E: FnOnce(&anyhow::Error) + Send + 'static,
{
    let mut messages: Vec<String> = Vec::new();
    match refresh_jf() {
        Ok(()) => messages.push("Jellyfin library scan triggered.".to_string()),
        Err(e) => messages.push(format!("{} {e}", style::accent("!", "Scan failed"))),
    }

    if lock
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        messages.push("Cloud media sync is already running in the background.".to_string());
        return format!("{}\n\n{}", style::view("Media Sync"), messages.join("\n"));
    }

    let guard_lock = Arc::clone(lock);
    let spawned = std::thread::Builder::new()
        .name("ryoiki-media-sync".to_string())
        .spawn(move || {
            let _guard = SyncGuard(guard_lock);
            if let Err(err) = run_sync() {
                eprintln!("  ⚠ Background media sync failed: {err:#}");
                on_error(&err);
            }
        });

    if spawned.is_err() {
        lock.store(false, Ordering::SeqCst);
        messages.push(style::accent(
            "!",
            "Failed to spawn background sync thread.",
        ));
    } else {
        messages.push(
            "Cloud media sync started in background. Notification will arrive on completion."
                .to_string(),
        );
    }

    format!("{}\n\n{}", style::view("Media Sync"), messages.join("\n"))
}

fn notify_sync_failure(err: &anyhow::Error) {
    let Ok(cfg) = TelegramConfig::load() else {
        return;
    };
    let text = format!(
        "{}\n\n{}\n<code>{}</code>",
        style::view("Media Sync"),
        style::accent("!", "Background cloud sync failed"),
        escape_html(&format!("{err:#}"))
    );
    let _ = crate::notify::client::send_alert(&cfg.bot_token, &cfg.chat_id, &text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn test_sync_starts_in_background_and_guards_duplicates() {
        let lock = Arc::new(AtomicBool::new(false));
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();

        let first = handle_bot_sync_with(
            &lock,
            || Ok(()),
            move || {
                let _ = started_tx.send(());
                let _ = release_rx.recv();
                Ok(())
            },
            |_| {},
        );
        assert!(first.contains("Jellyfin library scan triggered."));
        assert!(first.contains("Cloud media sync started in background."));
        assert!(started_rx.recv().is_ok());

        let second = handle_bot_sync_with(&lock, || Ok(()), || Ok(()), |_| {});
        assert!(second.contains("already running in the background"));

        let _ = release_tx.send(());
        // Wait briefly for SyncGuard drop
        for _ in 0..50 {
            if !lock.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!lock.load(Ordering::SeqCst));
    }

    #[test]
    fn test_sync_failure_releases_guard_and_reports_error() {
        let lock = Arc::new(AtomicBool::new(false));
        let (err_tx, err_rx) = mpsc::channel();

        let msg = handle_bot_sync_with(
            &lock,
            || Err(anyhow::anyhow!("offline")),
            || anyhow::bail!("rclone failed"),
            move |e| {
                let _ = err_tx.send(e.to_string());
            },
        );
        assert!(msg.contains("Scan failed"));
        assert!(msg.contains("started in background"));
        let received = err_rx.recv_timeout(std::time::Duration::from_secs(2));
        assert_eq!(received.as_deref(), Ok("rclone failed"));

        for _ in 0..50 {
            if !lock.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!lock.load(Ordering::SeqCst));
    }
}
