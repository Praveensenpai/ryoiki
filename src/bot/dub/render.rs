//! Rendering helpers for the Telegram `/dub` multi-audio views.

use std::path::Path;

use super::super::types::{InlineKeyboardButton, InlineKeyboardMarkup};
use crate::modules::media::audio::assign::{
    collect_language_options, find_multi_entry, list_multi_entries, resolve_original_hint,
    MultiEntry,
};
use crate::notify::client::escape_html;
use crate::notify::style;

const PAGE_SIZE: usize = 6;
const MAX_LANG_BUTTONS: usize = 8;

/// Renders a paginated list of `[Multi]` files under `root`.
#[must_use]
pub fn render_dub_list(root: &Path, page: usize, filter: &str) -> (String, InlineKeyboardMarkup) {
    let query = filter.trim().to_ascii_lowercase();
    let entries: Vec<MultiEntry> = list_multi_entries(root)
        .into_iter()
        .filter(|e| query.is_empty() || e.file_name.to_ascii_lowercase().contains(&query))
        .collect();

    if entries.is_empty() {
        return render_empty_list(filter);
    }

    let total_pages = entries.len().div_ceil(PAGE_SIZE).max(1);
    let current = page.clamp(1, total_pages);
    let start = (current - 1) * PAGE_SIZE;
    let slice = &entries[start..entries.len().min(start + PAGE_SIZE)];
    let (rows, mut buttons) = build_list_rows(slice, start);

    append_pager_buttons(&mut buttons, current, total_pages);
    buttons.push(vec![
        InlineKeyboardButton::primary("🏠 Overview", "cb:status"),
        InlineKeyboardButton::primary("🧰 Maintenance", "cb:maintenance"),
        InlineKeyboardButton::success("🔄 Refresh", &format!("cb:dub:list:{current}")),
    ]);

    let title = format!(
        "Multi-Audio ({} file{}, page {current}/{total_pages})",
        entries.len(),
        if entries.len() == 1 { "" } else { "s" }
    );
    let text = format!(
        "{}\n\n{}",
        style::view(&title),
        style::card(&rows.join("\n\n"))
    );
    (
        text,
        InlineKeyboardMarkup {
            inline_keyboard: buttons,
        },
    )
}

fn render_empty_list(filter: &str) -> (String, InlineKeyboardMarkup) {
    let trimmed = filter.trim();
    let note = if trimmed.is_empty() {
        "No <code>[Multi]</code> files found in the media library.".to_string()
    } else {
        format!(
            "No <code>[Multi]</code> files matching <code>{}</code>.",
            escape_html(trimmed)
        )
    };
    let text = format!(
        "{}\n\n{}",
        style::view("Multi-Audio Strip"),
        style::card(&note)
    );
    let kb = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            InlineKeyboardButton::primary("🏠 Overview", "cb:status"),
            InlineKeyboardButton::primary("🧰 Maintenance", "cb:maintenance"),
            InlineKeyboardButton::success("🔄 Refresh", "cb:dub:list:1"),
        ]],
    };
    (text, kb)
}

fn build_list_rows(
    slice: &[MultiEntry],
    start: usize,
) -> (Vec<String>, Vec<Vec<InlineKeyboardButton>>) {
    let mut rows = Vec::new();
    let mut buttons = Vec::new();
    for (offset, entry) in slice.iter().enumerate() {
        let num = start + offset + 1;
        let status = entry_status_label(entry);
        rows.push(format!(
            "<b>{num}.</b> <code>{}</code>\n    <i>{status}</i>",
            escape_html(&entry.file_name)
        ));
        let label = format!("{num}. {}", compact_title(&entry.file_name, 34));
        buttons.push(vec![InlineKeyboardButton::primary(
            &label,
            &format!("cb:dub:pick:{}", entry.id),
        )]);
    }
    (rows, buttons)
}

/// Renders the detail & language-selection view for one `[Multi]` entry.
#[must_use]
pub fn render_dub_detail(root: &Path, id: &str) -> (String, InlineKeyboardMarkup) {
    let Some(entry) = find_multi_entry(root, id) else {
        return render_missing_entry();
    };

    let parent = entry.multi_path.parent().unwrap_or_else(|| Path::new("."));
    let tracks = collect_language_options(&entry.multi_path, parent, &entry.base_key);
    let original = resolve_original_hint(&entry, &tracks);

    let orig_display = format_original_display(&entry, original.as_deref());
    let tracks_display = if tracks.is_empty() {
        "<i>none detected</i>".to_string()
    } else {
        format!("<code>{}</code>", escape_html(&tracks.join(", ")))
    };
    let disk_display = format_disk_siblings(&entry);

    let card = style::card(&format!(
        "{}\n{}\n{}\n{}",
        style::row(
            "FILE",
            &format!("<code>{}</code>", escape_html(&entry.file_name))
        ),
        style::row("ORIGINAL", &orig_display),
        style::row("TRACKS", &tracks_display),
        style::row("ON DISK", &disk_display),
    ));
    let text = format!(
        "{}\n\n{card}\n\n<i>Select a language to keep; the [Multi] sidecar and other dubs will be deleted.</i>",
        style::view("Multi-Audio Detail")
    );
    (text, detail_keyboard(&entry, &tracks, original.as_deref()))
}

pub(super) fn render_missing_entry() -> (String, InlineKeyboardMarkup) {
    let text = format!(
        "{}\n\n{}",
        style::view("Multi-Audio Strip"),
        style::accent("✓", "File already stripped or not found.")
    );
    (text, back_to_list_keyboard())
}

pub(super) fn back_to_list_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            InlineKeyboardButton::primary("🎛 Multi List", "cb:dub:list:1"),
            InlineKeyboardButton::primary("🏠 Overview", "cb:status"),
        ]],
    }
}

fn format_disk_siblings(entry: &MultiEntry) -> String {
    if entry.siblings.is_empty() {
        return "<i>[Multi] only</i>".to_string();
    }
    let tags: Vec<String> = entry
        .siblings
        .iter()
        .map(|(l, _)| format!("[{}]", escape_html(l)))
        .collect();
    format!("<code>{}</code>", tags.join(", "))
}

fn entry_status_label(entry: &MultiEntry) -> String {
    let sib = if entry.siblings.is_empty() {
        String::new()
    } else {
        let langs: Vec<&str> = entry.siblings.iter().map(|(l, _)| l.as_str()).collect();
        format!("on disk: [{}]", langs.join(", "))
    };
    if let Some(ref lang) = entry.decided_lang {
        return join_status(&format!("original: [{lang}] (decided)"), &sib);
    }
    if let Some(ref rec) = entry.recommended_lang {
        return join_status(&format!("original: [{rec}] (AI)"), &sib);
    }
    if sib.is_empty() {
        "undecided".to_string()
    } else {
        sib
    }
}

fn join_status(head: &str, sib: &str) -> String {
    if sib.is_empty() {
        head.to_string()
    } else {
        format!("{head} · {sib}")
    }
}

fn format_original_display(entry: &MultiEntry, original: Option<&str>) -> String {
    match original {
        Some(lang) if entry.decided_lang.is_some() => {
            format!("<b>{}</b> <i>(decided)</i>", escape_html(lang))
        }
        Some(lang) if entry.recommended_lang.is_some() => {
            format!("<b>{}</b> <i>(AI pending)</i>", escape_html(lang))
        }
        Some(lang) => format!("<b>{}</b> <i>(AI guess)</i>", escape_html(lang)),
        None => "<i>unknown</i>".to_string(),
    }
}

fn detail_keyboard(
    entry: &MultiEntry,
    tracks: &[String],
    original: Option<&str>,
) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for lang in tracks.iter().take(MAX_LANG_BUTTONS) {
        if lang.len() > 38 {
            continue;
        }
        let is_orig = original.is_some_and(|o| o.eq_ignore_ascii_case(lang));
        let on_disk = entry
            .siblings
            .iter()
            .any(|(s, _)| s.eq_ignore_ascii_case(lang));
        let label = match (is_orig, on_disk) {
            (true, true) => format!("✂️ ★ Keep {lang} & Strip [Multi]"),
            (false, true) => format!("✂️ Keep {lang} & Strip [Multi]"),
            (true, false) => format!("★ Keep {lang} (original) & Strip [Multi]"),
            (false, false) => format!("🎵 Switch to {lang} & Strip [Multi]"),
        };
        let cb = format!("cb:dub:set:{}:{lang}", entry.id);
        let btn = if is_orig || on_disk {
            InlineKeyboardButton::success(&label, &cb)
        } else {
            InlineKeyboardButton::primary(&label, &cb)
        };
        rows.push(vec![btn]);
    }
    rows.push(vec![
        InlineKeyboardButton::primary("‹ Back", "cb:dub:list:1"),
        InlineKeyboardButton::primary("🏠 Overview", "cb:status"),
    ]);
    InlineKeyboardMarkup {
        inline_keyboard: rows,
    }
}

fn append_pager_buttons(
    rows: &mut Vec<Vec<InlineKeyboardButton>>,
    page: usize,
    total_pages: usize,
) {
    if total_pages <= 1 {
        return;
    }
    let mut pager = Vec::new();
    if page > 1 {
        pager.push(InlineKeyboardButton::primary(
            "‹ Prev",
            &format!("cb:dub:list:{}", page - 1),
        ));
    }
    if page < total_pages {
        pager.push(InlineKeyboardButton::primary(
            "Next ›",
            &format!("cb:dub:list:{}", page + 1),
        ));
    }
    rows.push(pager);
}

fn compact_title(name: &str, max_chars: usize) -> String {
    let trimmed = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{prefix}…")
}
