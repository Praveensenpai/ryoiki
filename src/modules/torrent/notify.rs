use anyhow::{Context, Result};
use reqwest::blocking::Client;
use std::thread::sleep;
use std::time::Duration;

use super::api::{self, TorrentInfo};
use super::telegram::TelegramConfig;
use crate::modules::media::OrganizeResult;
use crate::modules::torrent::cli::MagnetResult;
use crate::modules::torrent::dedup;

pub fn execute(event: &str, hash: &str) -> Result<()> {
    let config = TelegramConfig::load()?;
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .context("Failed to build HTTP client")?;

    let base_url = &config.qbittorrent_url;
    let torrent = resolve_torrent_data(&client, base_url, event, hash);
    let (ts_ip, host) = super::get_access_urls();

    let text = render_message(event, torrent.as_ref(), &host, &ts_ip);
    let _ = send_telegram_alert(&client, &config.bot_token, &config.chat_id, &text);

    if event == "completed" {
        let (organized, qb_cleared) = process_completed_media(
            &client,
            base_url,
            torrent.as_ref(),
            config.gemini_api_key.as_deref(),
        );

        if let Some(org) = organized.as_ref() {
            let org_text = render_organized_message(org, &host, &ts_ip, qb_cleared);
            let _ = send_telegram_alert(&client, &config.bot_token, &config.chat_id, &org_text);
        }
    }

    Ok(())
}

fn process_completed_media(
    client: &Client,
    base_url: &str,
    torrent: Option<&TorrentInfo>,
    gemini_key: Option<&str>,
) -> (Option<OrganizeResult>, bool) {
    let Some(t) = torrent else {
        return (None, false);
    };

    let organized =
        match crate::modules::media::organizer::organize_completed_torrent(client, t, gemini_key) {
            Ok(res) => res,
            Err(e) => {
                eprintln!("  ⚠️ Failed to organize completed torrent {}: {e}", t.name);
                None
            }
        };

    if let Some(ref org) = organized {
        let mut tracked_files = vec![super::history::create_tracked_file(
            org.dest_path.clone(),
            "original",
        )];
        if let Some(ref mp) = org.multi_path {
            tracked_files.push(super::history::create_tracked_file(mp.clone(), "multi"));
        }
        let _ =
            super::history::record_download_history(Some(&t.hash), &org.media_info, tracked_files);
    }

    let cleared = if organized.is_some() {
        api::delete_torrent(client, base_url, &t.hash, true).is_ok()
    } else {
        false
    };

    (organized, cleared)
}

fn resolve_torrent_data(
    client: &Client,
    url: &str,
    event: &str,
    hash: &str,
) -> Option<TorrentInfo> {
    if hash.is_empty() {
        return None;
    }

    let is_started = event == "started";
    let max_attempts = if is_started { 30 } else { 3 };
    for _ in 0..max_attempts {
        let ready = api::get_torrents(client, url, Some(hash))
            .ok()
            .and_then(|t| t.into_iter().next())
            .filter(|t| !is_started || (t.has_metadata && t.total_size > 0));
        if ready.is_some() {
            return ready;
        }
        if !is_started {
            break;
        }
        sleep(Duration::from_secs(2));
    }
    None
}

pub fn format_size(bytes: u64) -> String {
    let mut b = bytes;
    let mut rem = 0;
    let mut unit = "B";
    for u in ["KB", "MB", "GB", "TB"] {
        if b < 1024 {
            break;
        }
        rem = (b % 1024) * 100 / 1024;
        b /= 1024;
        unit = u;
    }
    if unit == "B" {
        format!("{b} B")
    } else {
        format!("{b}.{rem:02} {unit}")
    }
}
use crate::notify::client::escape_html;
use crate::notify::style;

pub(crate) fn render_message(
    event: &str,
    torrent: Option<&TorrentInfo>,
    host: &str,
    ts_ip: &str,
) -> String {
    let badge = if event == "started" {
        "🚀 <b>DOWNLOAD INITIATED</b>"
    } else if event == "completed" {
        "✅ <b>DOWNLOAD COMPLETED</b>"
    } else {
        "🧲 <b>TORRENT EVENT</b>"
    };

    let (name, size_str, category) = match torrent {
        Some(t) => (
            escape_html(&t.name),
            match u64::try_from(t.total_size) {
                Ok(sz) => format_size(sz),
                Err(_) => "Unknown".to_string(),
            },
            if t.category.is_empty() {
                "Default".to_string()
            } else {
                escape_html(&t.category)
            },
        ),
        None => (
            "Unknown Torrent".to_string(),
            "Unknown".to_string(),
            "Default".to_string(),
        ),
    };

    let webui_url = if ts_ip.is_empty() {
        "http://localhost:6881".to_string()
    } else {
        format!("http://{ts_ip}:6881")
    };

    let card_body = style::card(&format!(
        "{}<code>{name}</code>\n{}<code>{size_str}</code>\n{}<code>{category}</code>\n{}<code>{host}</code> · {ts_ip}",
        style::key("FILE"),
        style::key("SIZE"),
        style::key("CATEGORY"),
        style::key("HOST"),
    ));

    format!(
        "{}\n\n{badge}\n\n{card_body}\n\n<a href=\"{webui_url}\">Open WebUI</a> · <i>Tailscale</i>",
        style::alert("qBittorrent"),
    )
}

pub(crate) fn render_organized_message(
    org: &OrganizeResult,
    host: &str,
    ts_ip: &str,
    qb_cleared: bool,
) -> String {
    // Derive the title from the file that actually landed on disk. `clean_name`
    // is the pre-strip classification and can be stale when the audio stage
    // retags a file, which previously let the card disagree with the filesystem.
    let final_name = org
        .dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&org.media_info.clean_name);
    let clean_name = escape_html(final_name);
    let dest = escape_html(&org.dest_path.display().to_string());
    let qb_status = if qb_cleared {
        "History cleared"
    } else {
        "Kept in client"
    };
    let audio_line = org
        .audio_summary
        .render_html_line()
        .map_or(String::new(), |l| format!("{l}\n"));

    let card_body = style::card(&format!(
        "{}<code>{clean_name}</code>\n{}<i>{}</i>\n{}<i>{}</i>\n{}<code>{dest}</code>\n{audio_line}{}<i>{qb_status}</i>\n{}<code>{host}</code> · {ts_ip}",
        style::key("TITLE"),
        style::key("TYPE"),
        org.media_info.media_type,
        style::key("ENGINE"),
        org.media_info.engine,
        style::key("DEST"),
        style::key("QBITTORRENT"),
        style::key("HOST"),
    ));

    format!(
        "{}\n\n🎬 <b>MEDIA ORGANIZED & MOVED</b>\n\n{card_body}",
        style::alert("Media Organizer"),
    )
}

/// Fires a Telegram card when a magnet is accepted via the HTTP API.
///
/// Skipped for `duplicate` and `already_available` outcomes — those return
/// HTTP 409 to the caller and produce no notification.
pub fn notify_magnet_queued(result: &MagnetResult, magnet: &str, config: &TelegramConfig) {
    let Ok(client) = Client::builder().timeout(Duration::from_secs(10)).build() else {
        return;
    };

    let (ts_ip, host) = super::get_access_urls();
    let (_, dn) = dedup::parse_magnet(magnet);
    let name = escape_html(dn.as_deref().unwrap_or("Unknown Torrent"));

    let badge = match result.status.as_str() {
        "started" => "<b>QUEUED VIA API</b> · Seedr active",
        "queued" => "<b>QUEUED VIA API</b> · Seedr busy",
        "fallback" => "<b>QUEUED VIA API</b> · qBittorrent direct",
        "restored" => "<b>RESTORED FROM DRIVE</b>",
        _ => "<b>QUEUED VIA API</b>",
    };

    let status_detail = escape_html(&result.message);

    let webui_url = if ts_ip.is_empty() {
        "http://localhost:6881".to_string()
    } else {
        format!("http://{ts_ip}:6881")
    };

    let text = format!(
        "{}\n\n{badge}\n\n{}<code>{name}</code>\n{}<code>{status_detail}</code>\n{}<code>{host}</code> · {ts_ip}\n\n<a href=\"{webui_url}\">Open WebUI</a> · <i>Tailscale</i>",
        style::alert("qBittorrent"),
        style::key("FILE"),
        style::key("STATUS"),
        style::key("HOST"),
    );

    let _ = send_telegram_alert(&client, &config.bot_token, &config.chat_id, &text);
}

pub(crate) fn send_telegram_alert(
    client: &Client,
    token: &str,
    chat_id: &str,
    text: &str,
) -> Result<()> {
    crate::notify::client::send_telegram_alert(client, token, chat_id, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::media::audio::AudioStripSummary;
    use crate::modules::media::{ClassificationEngine, MediaInfo, MediaType};
    use std::path::PathBuf;

    fn result(clean_name: &str, dest: &str) -> OrganizeResult {
        OrganizeResult {
            source_path: PathBuf::from("/src/input.mkv"),
            dest_path: PathBuf::from(dest),
            multi_path: None,
            media_info: MediaInfo {
                media_type: MediaType::Movie,
                title: "Video".to_string(),
                franchise: None,
                year: Some(2026),
                season: None,
                episode: None,
                resolution: Some("1080p".to_string()),
                language: Some("Multi".to_string()),
                clean_name: clean_name.to_string(),
                is_extra: false,
                engine: ClassificationEngine::Ai,
            },
            audio_summary: AudioStripSummary::default(),
        }
    }

    /// The audio stage can retag a file after classification. The card must
    /// report the name that actually landed on disk, never the stale one.
    #[test]
    fn test_card_title_uses_final_destination_name() {
        let org = result(
            "Video (2026) [Multi] [1080p].mkv",
            "/media/movies/Video (2026)/Video (2026) [Kannada] [1080p].mkv",
        );
        let msg = render_organized_message(&org, "mochi", "10.0.0.1", false);

        assert!(msg.contains("Video (2026) [Kannada] [1080p].mkv"));
        assert!(!msg.contains("[Multi]"));
    }
}
