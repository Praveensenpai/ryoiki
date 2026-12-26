//! Ratatui rendering for the `[Multi]` cleanup picker.

mod modal;

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

use std::fmt::Write as _;

use modal::render_confirm_modal;

use super::model::{summarize_group, MultiFile, OrigStatus, Origin};
use super::{AppState, ViewMode};
use crate::modules::media::disk::format_bytes;
use crate::modules::media::interactive::ui::{render_scrollbar, truncate_str};

/// Renders the active view plus optional confirmation modal.
pub fn render_ui(f: &mut Frame, state: &AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(6),
            Constraint::Length(3),
        ])
        .split(f.area());

    render_header(f, chunks[0], state);
    match state.view_mode {
        ViewMode::Main => render_main_list(f, chunks[1], state),
        ViewMode::Detail { group_idx, cursor } => {
            render_detail_list(f, chunks[1], state, group_idx, cursor);
        }
    }
    render_footer(f, chunks[2], state);

    if state.confirm_open {
        render_confirm_modal(f, state);
    }
}

fn render_header(f: &mut Frame, area: Rect, state: &AppState) {
    let lines = vec![build_header_line1(state), build_header_line2(state)];
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn build_header_line1(state: &AppState) -> Line<'_> {
    let (mode_tag, mode_color) = if state.permanent {
        ("PERMANENT", Color::Red)
    } else {
        ("TRASH 7d", Color::Green)
    };
    Line::from(vec![
        Span::styled(
            " [Multi] Cleanup ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" │ Scope: "),
        Span::styled(
            state.scope.label(),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" │ Filter: "),
        Span::styled(
            state.filter.label(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" │ Mode: "),
        Span::styled(
            mode_tag,
            Style::default().fg(mode_color).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn build_header_line2(state: &AppState) -> Line<'static> {
    let (sel_local, sel_local_b, sel_drive, sel_drive_b) = state.selected_totals();
    let mut spans = vec![Span::raw(format!(
        " Selected: {sel_local} SSD ({})  ·  {sel_drive} DRV ({})",
        format_bytes(sel_local_b),
        format_bytes(sel_drive_b)
    ))];
    if let Some(warn) = &state.cloud_warning {
        spans.push(Span::styled(
            format!("  │ Cloud: {}", truncate_str(warn, 40)),
            Style::default().fg(Color::Yellow),
        ));
    } else if let Some(msg) = &state.status_msg {
        spans.push(Span::styled(
            format!("  │ {}", truncate_str(msg, 44)),
            Style::default().fg(Color::DarkGray),
        ));
    }
    Line::from(spans)
}

fn render_main_list(f: &mut Frame, area: Rect, state: &AppState) {
    let visible = state.visible_group_indices();
    let title = format!(" Shows & Movies ({}) ", visible.len());
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    if visible.is_empty() {
        let empty = Paragraph::new("  No [Multi] files match the active scope/filter.")
            .style(Style::default().fg(Color::DarkGray))
            .block(block);
        f.render_widget(empty, area);
        return;
    }

    let viewport = area.height.saturating_sub(2) as usize;
    let offset = compute_offset(state.cursor, viewport, visible.len());
    let title_width = usize::from(area.width).saturating_sub(48).max(16);

    let items: Vec<ListItem> = visible
        .iter()
        .enumerate()
        .skip(offset)
        .take(viewport.max(1))
        .map(|(row_idx, &g_idx)| {
            let group = &state.groups[g_idx];
            let sum = summarize_group(group, &state.files, state.scope, state.filter);
            let is_cur = row_idx == state.cursor;
            build_group_row(group, &sum, is_cur, title_width)
        })
        .collect();

    f.render_widget(List::new(items).block(block), area);
    render_scrollbar(f, area, visible.len(), viewport, offset);
}

fn build_group_row<'a>(
    group: &super::model::MultiGroup,
    sum: &super::model::GroupSummary,
    is_cur: bool,
    title_width: usize,
) -> ListItem<'a> {
    let cursor_mark = if is_cur { "▸ " } else { "  " };
    let badge = sum.origin_badge();
    let badge_color = match badge {
        "BOTH" => Color::Magenta,
        "SSD" => Color::Cyan,
        "DRV" => Color::Blue,
        _ => Color::DarkGray,
    };

    let orig_text = format_group_orig_summary(sum);
    let orig_color = if sum.missing_count > 0 {
        Color::Red
    } else if sum.other_count > 0 {
        Color::Yellow
    } else {
        Color::Green
    };

    let mut row_style = Style::default();
    if is_cur {
        row_style = row_style
            .bg(Color::Rgb(30, 42, 54))
            .add_modifier(Modifier::BOLD);
    }

    let line = Line::from(vec![
        Span::styled(cursor_mark, Style::default().fg(Color::Cyan)),
        Span::styled(
            format!("{} ", sum.checkbox()),
            Style::default().fg(Color::White),
        ),
        Span::styled(format!("[{badge:<4}] "), Style::default().fg(badge_color)),
        Span::styled(
            format!("{:<5} ", group.category.as_str()),
            Style::default().fg(Color::DarkGray),
        ),
        Span::raw(format!(
            "{:<width$} ",
            truncate_str(&group.title, title_width),
            width = title_width
        )),
        Span::styled(
            format!(
                "{:>2}f {:>8}  ",
                sum.visible_count,
                format_bytes(sum.total_bytes)
            ),
            Style::default().fg(Color::White),
        ),
        Span::styled(orig_text, Style::default().fg(orig_color)),
    ]);

    ListItem::new(line).style(row_style)
}

fn format_group_orig_summary(sum: &super::model::GroupSummary) -> String {
    if sum.missing_count > 0 {
        format!("{}/{} NO ORIG", sum.missing_count, sum.visible_count)
    } else if sum.other_count > 0 {
        format!("{}/{} OTHER SIDE", sum.other_count, sum.visible_count)
    } else if let Some(lang) = &sum.primary_lang {
        format!("{}/{} [{lang}]", sum.safe_count, sum.visible_count)
    } else {
        format!("{}/{} OK", sum.safe_count, sum.visible_count)
    }
}

fn render_detail_list(
    f: &mut Frame,
    area: Rect,
    state: &AppState,
    group_idx: usize,
    cursor: usize,
) {
    let Some(group) = state.groups.get(group_idx) else {
        return;
    };
    let visible = state.visible_file_indices(group_idx);
    let title = format!(" {} ({} files) ", group.title, visible.len());
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let viewport = area.height.saturating_sub(2) as usize;
    let offset = compute_offset(cursor, viewport, visible.len());
    let name_width = usize::from(area.width).saturating_sub(54).max(20);

    let items: Vec<ListItem> = visible
        .iter()
        .enumerate()
        .skip(offset)
        .take(viewport.max(1))
        .map(|(row_idx, &f_idx)| build_file_row(&state.files[f_idx], row_idx == cursor, name_width))
        .collect();

    f.render_widget(List::new(items).block(block), area);
    render_scrollbar(f, area, visible.len(), viewport, offset);
}

fn build_file_row<'a>(file: &MultiFile, is_cur: bool, name_width: usize) -> ListItem<'a> {
    let cursor_mark = if is_cur { "▸ " } else { "  " };
    let check = if file.selected { "[x]" } else { "[ ]" };
    let badge_color = match file.origin {
        Origin::Local => Color::Cyan,
        Origin::Drive => Color::Blue,
    };
    let status_color = match file.status {
        OrigStatus::Safe => Color::Green,
        OrigStatus::OtherSide => Color::Yellow,
        OrigStatus::Missing => Color::Red,
    };

    let mut orig_desc = format!(
        "{} {}",
        file.status.label(),
        file.matching_sibling_summary()
    );
    if let Some(hint) = file.hint_label() {
        let _ = write!(orig_desc, " ({hint})");
    }
    if let Some(tracks) = &file.probed_tracks {
        let _ = write!(orig_desc, " tracks:{}", tracks.join("/"));
    }

    let mut row_style = Style::default();
    if is_cur {
        row_style = row_style
            .bg(Color::Rgb(30, 42, 54))
            .add_modifier(Modifier::BOLD);
    }

    let line = Line::from(vec![
        Span::styled(cursor_mark, Style::default().fg(Color::Cyan)),
        Span::styled(format!("{check} "), Style::default().fg(Color::White)),
        Span::styled(
            format!("[{}] ", file.origin.badge()),
            Style::default().fg(badge_color),
        ),
        Span::raw(format!(
            "{:<width$} ",
            truncate_str(&file.file_name, name_width),
            width = name_width
        )),
        Span::styled(
            format!("{:>8}  ", format_bytes(file.size_bytes)),
            Style::default().fg(Color::White),
        ),
        Span::styled(orig_desc, Style::default().fg(status_color)),
    ]);

    ListItem::new(line).style(row_style)
}

fn render_footer(f: &mut Frame, area: Rect, state: &AppState) {
    let text = match state.view_mode {
        ViewMode::Main => {
            " ↑/↓ move · Space toggle · Enter files · a all-safe · u clear · f filter · Tab scope · r rescan · d delete · q quit "
        }
        ViewMode::Detail { .. } => {
            " ↑/↓ move · Space toggle · i probe local · a all-safe · Esc back · d delete · q quit "
        }
    };
    let widget = Paragraph::new(text)
        .style(Style::default().fg(Color::DarkGray))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray)),
        );
    f.render_widget(widget, area);
}

fn compute_offset(cursor: usize, viewport: usize, len: usize) -> usize {
    if viewport == 0 || len <= viewport {
        return 0;
    }
    if cursor >= viewport {
        (cursor + 1 - viewport).min(len - viewport)
    } else {
        0
    }
}
