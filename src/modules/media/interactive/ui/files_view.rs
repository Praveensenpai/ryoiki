use crossterm::event::KeyCode;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

use super::truncate_str;
use crate::modules::media::disk;
use crate::modules::media::interactive::{selection, trash, AppState, ViewMode};
use crate::modules::media::transfer::{MediaFile, SyncStatus, TransferDirection};

pub fn render_files_ui(
    f: &mut Frame,
    state: &AppState,
    item_idx: usize,
    season_idx: Option<usize>,
    cursor: usize,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(f.area());

    let Some(item) = state.current_items().get(item_idx) else {
        return;
    };

    let (title, files, sync_status) = if let Some(s_idx) = season_idx {
        if let Some(season) = item.seasons.get(s_idx) {
            (
                format!("{} > {}", item.title, season.title),
                &season.files,
                season.sync_status,
            )
        } else {
            return;
        }
    } else {
        (item.title.clone(), &item.files, item.sync_status)
    };

    render_files_header(f, chunks[0], &title, files, sync_status, state.direction);
    render_files_body(f, chunks[1], &title, files, cursor, state.direction);
    render_files_footer(f, chunks[2]);
}

fn render_files_header(
    f: &mut Frame,
    area: Rect,
    title: &str,
    files: &[MediaFile],
    sync_status: SyncStatus,
    dir: TransferDirection,
) {
    let line1 = build_files_summary_line(files.len(), sync_status, dir);
    let line2 = build_files_selected_line(files);

    let block = Block::default()
        .title(format!(" 📄 Files in {title} "))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan));

    let para = Paragraph::new(vec![line1, line2])
        .alignment(Alignment::Center)
        .block(block);
    f.render_widget(para, area);
}

fn build_files_summary_line(
    total_files: usize,
    sync_status: SyncStatus,
    dir: TransferDirection,
) -> Line<'static> {
    let total_sz = disk::format_bytes(sync_status.total_bytes);
    let missing_files = total_files.saturating_sub(sync_status.other_files);
    let (other_lbl, miss_lbl, miss_text, miss_style) = match dir {
        TransferDirection::Push => (
            " │ In Cloud: ",
            " │ Local Only: ",
            format!("{missing_files} files"),
            Style::default().fg(Color::Cyan),
        ),
        TransferDirection::Pull => (
            " │ On SSD: ",
            " │ Need Download: ",
            format!(
                "{missing_files} files ({})",
                disk::format_bytes(sync_status.missing_bytes)
            ),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        ),
    };
    Line::from(vec![
        Span::raw(" Total: "),
        Span::styled(
            format!("{total_files} files ({total_sz})"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(other_lbl),
        Span::styled(
            format!("{} files", sync_status.other_files),
            Style::default().fg(Color::Green),
        ),
        Span::raw(miss_lbl),
        Span::styled(miss_text, miss_style),
    ])
}

fn build_files_selected_line(files: &[MediaFile]) -> Line<'static> {
    let (count, sel_bytes) = files
        .iter()
        .filter(|f| f.is_selected)
        .fold((0usize, 0u64), |(c, b), f| (c + 1, b + f.size_bytes));
    if count == 0 {
        return Line::from(vec![Span::styled(
            " Selected: none  ·  press [Space] to pick individual files",
            Style::default().fg(Color::DarkGray),
        )]);
    }
    Line::from(vec![
        Span::raw(" Selected: "),
        Span::styled(
            format!("{count} file(s) ({})", disk::format_bytes(sel_bytes)),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "  ·  press [p] to transfer",
            Style::default().fg(Color::DarkGray),
        ),
    ])
}

fn render_files_body(
    f: &mut Frame,
    area: Rect,
    title: &str,
    files: &[MediaFile],
    cursor: usize,
    dir: TransferDirection,
) {
    let inner_height = area.height.saturating_sub(3) as usize;
    let scroll_offset = if cursor >= inner_height {
        cursor - inner_height + 1
    } else {
        0
    };

    let mut lines = Vec::new();
    lines.push(build_file_header_line());

    let visible = files
        .iter()
        .enumerate()
        .skip(scroll_offset)
        .take(inner_height);

    for (vis_idx, (abs_idx, file)) in visible.enumerate() {
        let is_cursor = (scroll_offset + vis_idx) == cursor;
        lines.push(build_file_line(file, is_cursor, abs_idx + 1, dir));
    }

    if lines.len() == 1 {
        lines.push(Line::from(vec![Span::styled(
            "   (No media files found in this folder)",
            Style::default().fg(Color::DarkGray),
        )]));
    }

    let block = Block::default()
        .title(format!(" Breakdown for {title} "))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::White));

    let body = Paragraph::new(lines).block(block);
    f.render_widget(body, area);

    super::render_scrollbar(f, area, files.len(), inner_height, scroll_offset);
}

fn build_file_header_line() -> Line<'static> {
    Line::from(vec![Span::styled(
        "       Filename                                     Size      Presence Status",
        Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )])
}

fn build_file_line(file: &MediaFile, cursor: bool, num: usize, dir: TransferDirection) -> Line<'_> {
    let pointer = if cursor {
        Span::styled(
            " ▶ ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::raw("   ")
    };

    let check = if file.is_selected {
        Span::styled(
            "[✓] ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled("[ ] ", Style::default().fg(Color::DarkGray))
    };

    let badge = match dir {
        TransferDirection::Push => {
            if file.exists_in_other {
                Span::styled("[☁️ In Cloud] ", Style::default().fg(Color::Green))
            } else {
                Span::styled("[💾 SSD Only] ", Style::default().fg(Color::Cyan))
            }
        }
        TransferDirection::Pull => {
            if file.exists_in_other {
                Span::styled("[💾 On SSD]   ", Style::default().fg(Color::Green))
            } else {
                Span::styled("[☁️ Missing]  ", Style::default().fg(Color::Yellow))
            }
        }
    };

    let title_style = if cursor {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Gray)
    };
    let title = Span::styled(
        format!("{num:02}. {:<50} ", truncate_str(&file.name, 50)),
        title_style,
    );

    let sz_str = disk::format_bytes(file.size_bytes);
    let size = Span::styled(format!("{sz_str:<10}"), Style::default().fg(Color::Cyan));

    Line::from(vec![pointer, check, badge, title, size])
}

fn render_files_footer(f: &mut Frame, area: Rect) {
    let shortcuts = [
        ("[Space]", "Select file"),
        ("[a]", "Select all"),
        ("[n]", "Clear"),
        ("[p]", "Transfer"),
        ("[↑/k, ↓/j]", "Navigate"),
        ("[d]", "Trash"),
        ("[Esc]/[q]/[Enter]", "Back"),
    ];
    super::footer::render_footer(f, area, &shortcuts);
}

pub fn handle_files_key(
    code: KeyCode,
    state: &mut AppState,
    item_idx: usize,
    season_idx: Option<usize>,
    cursor: usize,
) -> Option<bool> {
    let files_len = {
        let item = state.current_items().get(item_idx)?;
        match season_idx {
            Some(s_idx) => item.seasons.get(s_idx).map_or(0, |s| s.files.len()),
            None => item.files.len(),
        }
    };

    match code {
        KeyCode::Up | KeyCode::Char('k') if files_len > 0 => {
            let next = wrap_files_cursor(cursor, files_len, false);
            state.view_mode = ViewMode::FilesView {
                item_idx,
                season_idx,
                cursor: next,
            };
        }
        KeyCode::Down | KeyCode::Char('j') if files_len > 0 => {
            let next = wrap_files_cursor(cursor, files_len, true);
            state.view_mode = ViewMode::FilesView {
                item_idx,
                season_idx,
                cursor: next,
            };
        }
        KeyCode::Char(' ') => selection::toggle_file(state, item_idx, season_idx, cursor),
        KeyCode::Char('a') => selection::select_all_files(state, item_idx, season_idx),
        KeyCode::Char('n') => selection::clear_all_files(state, item_idx, season_idx),
        KeyCode::Char('p') => return Some(true),
        KeyCode::Char('d') => trash::request_from_current(state),
        KeyCode::Enter | KeyCode::Esc | KeyCode::Left | KeyCode::Char('q') => {
            state.view_mode = match season_idx {
                Some(s_idx) => ViewMode::SubView {
                    item_idx,
                    cursor: s_idx,
                },
                None => ViewMode::Main,
            };
        }
        _ => {}
    }
    None
}

fn wrap_files_cursor(cursor: usize, len: usize, down: bool) -> usize {
    if down {
        if cursor + 1 < len {
            cursor + 1
        } else {
            0
        }
    } else if cursor > 0 {
        cursor - 1
    } else {
        len - 1
    }
}
