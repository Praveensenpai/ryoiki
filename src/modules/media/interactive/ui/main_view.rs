use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

use super::truncate_str;
use crate::modules::media::disk;
use crate::modules::media::interactive::AppState;
use crate::modules::media::transfer::{MediaCategory, MediaItem, TransferDirection};

pub fn render_main_ui(f: &mut Frame, state: &AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(f.area());

    render_main_header(f, chunks[0], state);
    render_main_body(f, chunks[1], state);
    render_main_footer(f, chunks[2]);
}

fn render_main_header(f: &mut Frame, area: Rect, state: &AppState) {
    let mut header_lines = vec![build_tab_line(state), build_storage_line(state)];
    if let Some((icon, warn)) = super::active_warning(state) {
        header_lines.push(Line::from(vec![Span::styled(
            format!(" {icon} {warn} "),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )]));
    }

    let block = Block::default()
        .title(" 🌸 領域 (Ryoiki) — Interactive Media Manager ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan));

    let para = Paragraph::new(header_lines)
        .alignment(Alignment::Center)
        .block(block);
    f.render_widget(para, area);
}

fn build_tab_line(state: &AppState) -> Line<'static> {
    let dim = Style::default().fg(Color::DarkGray);
    let bold_cyan = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let bold_green = Style::default()
        .fg(Color::Green)
        .add_modifier(Modifier::BOLD);
    let (push_style, pull_style, push_lbl, pull_lbl) = if state.direction == TransferDirection::Push
    {
        (
            bold_cyan,
            dim,
            " ● [Tab] 📤 Push to Cloud ",
            " ○ [Tab] 📥 Pull from Cloud ",
        )
    } else {
        (
            dim,
            bold_green,
            " ○ [Tab] 📤 Push to Cloud ",
            " ● [Tab] 📥 Pull from Cloud ",
        )
    };

    Line::from(vec![
        Span::styled(push_lbl, push_style),
        Span::raw(" │ "),
        Span::styled(pull_lbl, pull_style),
        Span::raw("   "),
        Span::styled(
            format!(" Filter: [f] {} ", state.filter.label()),
            Style::default().fg(Color::Yellow),
        ),
    ])
}

fn build_storage_line(state: &AppState) -> Line<'static> {
    let Some(disk) = state.local_disk else {
        return Line::from(vec![Span::styled(
            " 💾 Local SSD: storage info unavailable ",
            Style::default().fg(Color::DarkGray),
        )]);
    };

    let total_str = disk::format_bytes(disk.total_bytes);
    let free_str = disk::format_bytes(disk.free_bytes);
    let sel_bytes = state.total_selected_bytes();
    let sel_str = disk::format_bytes(sel_bytes);
    let prefix = Span::styled(
        format!(
            " 💾 Local SSD: {free_str} free / {total_str} ({}% used) │ ",
            disk.used_pct
        ),
        Style::default().fg(Color::Cyan),
    );

    match state.direction {
        TransferDirection::Push => Line::from(vec![
            prefix,
            Span::styled(
                format!("Selected to Offload: {sel_str} (+{sel_str} freed) "),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        TransferDirection::Pull => {
            let needed_bytes = state.total_needed_pull_bytes();
            let needed_str = disk::format_bytes(needed_bytes);
            let rem = disk.free_bytes.saturating_sub(needed_bytes);
            let rem_color = if rem < 10 * 1024 * 1024 * 1024 {
                Color::Red
            } else {
                Color::Green
            };
            let dl_info = if needed_bytes < sel_bytes {
                format!("Selected: {sel_str} ({needed_str} new) │ ")
            } else {
                format!("Selected: {sel_str} │ ")
            };
            Line::from(vec![
                prefix,
                Span::styled(dl_info, Style::default().fg(Color::Yellow)),
                Span::styled(
                    format!("Remaining Free: {} ", disk::format_bytes(rem)),
                    Style::default().fg(rem_color).add_modifier(Modifier::BOLD),
                ),
            ])
        }
    }
}

fn render_main_body(f: &mut Frame, area: Rect, state: &AppState) {
    let indices = state.filtered_indices();
    let total = indices.len();
    let items = state.current_items();
    let selected_mask = match state.direction {
        TransferDirection::Push => &state.local_selected,
        TransferDirection::Pull => &state.remote_selected,
    };

    let total_selected_bytes = state.total_selected_bytes();
    let title = format!(
        " {} ({} titles) — Selected: {} ",
        if state.direction == TransferDirection::Push {
            "Local SSD Media"
        } else {
            "Google Drive Archive"
        },
        total,
        disk::format_bytes(total_selected_bytes)
    );

    let inner_height = area.height.saturating_sub(3) as usize;
    let scroll_offset = if state.cursor >= inner_height {
        state.cursor - inner_height + 1
    } else {
        0
    };

    let mut lines = Vec::new();
    lines.push(build_main_header_line());

    let visible_indices = indices.iter().skip(scroll_offset).take(inner_height);
    for (vis_pos, &idx) in visible_indices.enumerate() {
        let abs_pos = scroll_offset + vis_pos;
        let is_cursor = abs_pos == state.cursor;
        let is_checked = selected_mask.get(idx).copied().unwrap_or(false);
        if let Some(item) = items.get(idx) {
            lines.push(build_main_item_line(item, is_checked, is_cursor, state));
        }
    }

    if lines.len() == 1 {
        lines.push(Line::from(vec![Span::styled(
            "   (No media items found matching current filter)",
            Style::default().fg(Color::DarkGray),
        )]));
    }

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::White));

    let body = Paragraph::new(lines).block(block);
    f.render_widget(body, area);

    super::render_scrollbar(f, area, total, inner_height, scroll_offset);
}

fn build_main_header_line() -> Line<'static> {
    Line::from(vec![Span::styled(
        "       Type    Title                        Seasons      Size      Sync Status     Status",
        Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )])
}

fn build_main_item_line<'a>(
    item: &'a MediaItem,
    checked: bool,
    cursor: bool,
    state: &AppState,
) -> Line<'a> {
    let pointer = cursor_pointer_span(cursor);
    let check = build_check_span(item, checked);
    let (badge_text, badge_color) = match item.category {
        MediaCategory::Movie => ("[Movie] ", Color::Cyan),
        MediaCategory::Show => ("[Show]  ", Color::Yellow),
        MediaCategory::Anime => ("[Anime] ", Color::Magenta),
    };
    let badge = Span::styled(badge_text, Style::default().fg(badge_color));
    let title = Span::styled(
        format!("{:<28} ", truncate_str(&item.title, 28)),
        item_title_style(cursor),
    );
    let season_badge = build_season_badge_span(item);
    let size_bytes = match item.selected_bytes(checked) {
        0 => item.size_bytes,
        bytes => bytes,
    };
    let size = Span::styled(
        format!("{:<9} ", disk::format_bytes(size_bytes)),
        Style::default().fg(Color::Cyan),
    );
    let sync_badge = build_main_sync_badge(item, state.direction);
    let status = build_status_span(item, state);
    Line::from(vec![
        pointer,
        check,
        badge,
        title,
        season_badge,
        size,
        sync_badge,
        Span::raw(" "),
        status,
    ])
}

fn cursor_pointer_span(cursor: bool) -> Span<'static> {
    if !cursor {
        return Span::raw("   ");
    }
    Span::styled(
        " ▶ ",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )
}

fn item_title_style(cursor: bool) -> Style {
    if cursor {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Gray)
    }
}

fn build_season_badge_span(item: &MediaItem) -> Span<'static> {
    if !item.has_seasons() {
        return Span::raw("             ");
    }
    Span::styled(
        format!(
            "[📁 {}/{} ssn] ",
            item.selected_seasons_count(),
            item.seasons.len()
        ),
        Style::default().fg(Color::LightYellow),
    )
}

fn build_main_sync_badge(item: &MediaItem, dir: TransferDirection) -> Span<'static> {
    let (all_badge, none_badge, is_push) = match dir {
        TransferDirection::Push => ("[☁️ In Cloud] ", "[💾 SSD Only] ", true),
        TransferDirection::Pull => ("[💾 On SSD]   ", "[☁️ Cloud Only] ", false),
    };

    if item.sync_status.is_all_in_other() {
        Span::styled(all_badge, Style::default().fg(Color::Green))
    } else if item.sync_status.is_partial() {
        let icon = if is_push { "☁️" } else { "💾" };
        let badge = if item.has_seasons() {
            let total = item.seasons.len();
            let syn = item
                .seasons
                .iter()
                .filter(|s| s.sync_status.is_all_in_other())
                .count();
            format!("[{icon} Part {syn}/{total}s] ")
        } else {
            let f = item.sync_status.other_files;
            let t = item.sync_status.total_files;
            format!("[{icon} Part {f}/{t}f] ")
        };
        Span::styled(badge, Style::default().fg(Color::Yellow))
    } else {
        let col = if is_push {
            Color::Cyan
        } else {
            Color::DarkGray
        };
        Span::styled(none_badge, Style::default().fg(col))
    }
}

fn build_check_span(item: &MediaItem, checked: bool) -> Span<'static> {
    let green = Style::default()
        .fg(Color::Green)
        .add_modifier(Modifier::BOLD);
    if item.has_seasons() {
        if item.are_all_seasons_selected() {
            Span::styled("[✓] ", green)
        } else if item.are_some_seasons_selected() {
            Span::styled(
                "[~] ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("[ ] ", Style::default().fg(Color::DarkGray))
        }
    } else if checked {
        Span::styled("[✓] ", green)
    } else {
        Span::styled("[ ] ", Style::default().fg(Color::DarkGray))
    }
}

fn build_status_span(item: &MediaItem, state: &AppState) -> Span<'static> {
    if state.direction == TransferDirection::Pull {
        if let Some(disk) = state.local_disk {
            if item.sync_status.missing_bytes > disk.free_bytes {
                return Span::styled(
                    "🚫 No Space",
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                );
            }
        }
    }

    if item.is_watched {
        Span::styled("👀 watched", Style::default().fg(Color::Green))
    } else {
        Span::styled("📦 unwatched", Style::default().fg(Color::DarkGray))
    }
}

fn render_main_footer(f: &mut Frame, area: Rect) {
    let shortcuts = [
        ("[Space]", "Toggle"),
        ("[Enter]", "Open"),
        ("[v]", "Files"),
        ("[d]", "Trash"),
        ("[r]", "Refresh"),
        ("[p]", "Transfer"),
        ("[Tab]", "Mode"),
        ("[f]", "Filter"),
        ("[q]", "Quit"),
    ];
    super::footer::render_footer(f, area, &shortcuts);
}
