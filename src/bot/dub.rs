//! Interactive Telegram `/dub` (and `/strip dub`) command for inspecting
//! `[Multi]` media files, viewing original-language hints, and stripping the
//! `[Multi]` sidecar down to one chosen audio track.

use reqwest::blocking::Client;
use std::path::Path;

use super::client::edit_message;
use super::types::InlineKeyboardMarkup;
use crate::modules::media::audio::assign::{find_multi_entry, strip_or_assign_multi};
use crate::modules::media::organizer::pathing::get_jellyfin_media_dir;
use crate::notify::client::escape_html;
use crate::notify::config::TelegramConfig;
use crate::notify::style;

mod render;
pub use render::{render_dub_detail, render_dub_list};

/// Renders the `/dub` command reply for an optional search filter.
#[must_use]
pub fn render_dub_command(filter: &str) -> (String, InlineKeyboardMarkup) {
    let root = get_jellyfin_media_dir();
    render_dub_list(&root, 1, filter)
}

/// Handles `cb:dub:...` inline button callbacks. Returns true if handled.
pub fn handle_dub_callback(
    client: &Client,
    config: &TelegramConfig,
    data: &str,
    msg_id: i64,
) -> bool {
    let Some(rest) = data.strip_prefix("cb:dub:") else {
        return false;
    };
    let root = get_jellyfin_media_dir();
    let Some((text, kb)) = dispatch_dub_action(&root, rest) else {
        return false;
    };
    let _ = edit_message(
        client,
        &config.bot_token,
        &config.chat_id,
        msg_id,
        &text,
        Some(&kb),
    );
    true
}

fn dispatch_dub_action(root: &Path, rest: &str) -> Option<(String, InlineKeyboardMarkup)> {
    if let Some(page_str) = rest.strip_prefix("list:") {
        let page = page_str.parse::<usize>().unwrap_or(1);
        return Some(render_dub_list(root, page, ""));
    }
    if let Some(id) = rest.strip_prefix("pick:") {
        return Some(render_dub_detail(root, id));
    }
    if let Some(payload) = rest.strip_prefix("set:") {
        let (id, lang) = payload.split_once(':')?;
        return Some(apply_dub_selection(root, id, lang));
    }
    None
}

fn apply_dub_selection(root: &Path, id: &str, lang: &str) -> (String, InlineKeyboardMarkup) {
    let Some(entry) = find_multi_entry(root, id) else {
        return render::render_missing_entry();
    };

    match strip_or_assign_multi(&entry, lang) {
        Ok(report) => {
            let kept_name = report
                .kept_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&entry.file_name);
            let mode = if report.remuxed {
                "remuxed from [Multi]"
            } else {
                "kept existing copy"
            };
            let multi_state = if report.deleted_multi {
                "deleted"
            } else {
                "still present"
            };
            let card = style::card(&format!(
                "{}\n{}\n{}",
                style::row("KEPT", &format!("<code>{}</code>", escape_html(kept_name))),
                style::row("ACTION", mode),
                style::row(
                    "CLEANUP",
                    &format!(
                        "[Multi] {multi_state}, {} sibling(s) removed",
                        report.removed_siblings
                    )
                ),
            ));
            let text = format!(
                "{}\n\n{}",
                style::accent(
                    "✓",
                    &format!("Stripped to [{}]", escape_html(&report.chosen))
                ),
                card
            );
            (text, render::back_to_list_keyboard())
        }
        Err(e) => {
            let text = format!(
                "{}\n\n<code>{}</code>",
                style::accent("!", "Strip failed"),
                escape_html(&e.to_string())
            );
            (text, render::back_to_list_keyboard())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_render_dub_list_and_detail_with_multi_and_sibling() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("ryoiki-dub-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        let multi = dir.join("Scene (2026) [Multi] [1080p].mkv");
        let tamil = dir.join("Scene (2026) [Tamil] [1080p].mkv");
        fs::write(&multi, b"m")?;
        fs::write(&tamil, b"t")?;

        let (list_text, list_kb) = render_dub_list(&dir, 1, "");
        assert!(list_text.contains("Scene (2026) [Multi] [1080p].mkv"));
        assert!(list_text.contains("on disk: [Tamil]"));
        let Some(pick_cb) = list_kb.inline_keyboard[0][0].callback_data.as_deref() else {
            anyhow::bail!("missing pick callback");
        };
        let Some(id) = pick_cb.strip_prefix("cb:dub:pick:") else {
            anyhow::bail!("unexpected callback prefix: {pick_cb}");
        };

        let (detail_text, detail_kb) = render_dub_detail(&dir, id);
        assert!(detail_text.contains("Multi-Audio Detail"));
        assert!(detail_text.contains("[Tamil]"));
        let btn_cbs: Vec<&str> = detail_kb
            .inline_keyboard
            .iter()
            .flatten()
            .filter_map(|b| b.callback_data.as_deref())
            .collect();
        assert!(btn_cbs.contains(&format!("cb:dub:set:{id}:Tamil").as_str()));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
