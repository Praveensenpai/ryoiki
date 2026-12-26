//! Confirmation modal for `[Multi]` cleanup.

use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};

use super::super::model::{MultiFile, OrigStatus};
use super::super::AppState;
use crate::modules::media::disk::format_bytes;
use crate::modules::media::interactive::ui::truncate_str;

/// Draws the centered confirmation modal showing totals and missing-original warnings.
pub fn render_confirm_modal(f: &mut Frame, state: &AppState) {
    let missing: Vec<&MultiFile> = state
        .files
        .iter()
        .filter(|f| f.selected && f.status == OrigStatus::Missing)
        .collect();
    let lines = build_modal_lines(state, &missing);
    let height = 13.max(u16::try_from(lines.len() + 2).unwrap_or(14));
    let popup = centered_rect(72, height, f.area());
    f.render_widget(Clear, popup);
    let border_color = if missing.is_empty() {
        Color::Cyan
    } else {
        Color::Red
    };
    let widget = Paragraph::new(lines).wrap(Wrap { trim: false }).block(
        Block::default()
            .title(" Confirm [Multi] Cleanup ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border_color)),
    );
    f.render_widget(widget, popup);
}

fn build_modal_lines(state: &AppState, missing: &[&MultiFile]) -> Vec<Line<'static>> {
    let (local_n, local_b, drive_n, drive_b) = state.selected_totals();
    let (mode_text, mode_color) = if state.permanent {
        ("PERMANENT DELETE (cannot undo)", Color::Red)
    } else {
        ("Move to 7-day ryoiki trash (recoverable)", Color::Green)
    };

    let mut lines = vec![
        Line::from(vec![
            Span::raw(" Action: "),
            Span::styled(
                mode_text,
                Style::default().fg(mode_color).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(format!(
            " Local:  {local_n} file(s) ({})",
            format_bytes(local_b)
        )),
        Line::from(format!(
            " Drive:  {drive_n} file(s) ({})",
            format_bytes(drive_b)
        )),
    ];
    append_missing_warning(&mut lines, missing);
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        " y/Enter confirm  ·  p toggle Trash/Permanent  ·  Esc cancel ",
        Style::default().fg(Color::Cyan),
    )));
    lines
}

fn append_missing_warning(lines: &mut Vec<Line<'static>>, missing: &[&MultiFile]) {
    if missing.is_empty() {
        return;
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!(" WARNING: {} file(s) have NO ORIGINAL copy:", missing.len()),
        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
    )));
    for item in missing.iter().take(4) {
        lines.push(Line::from(Span::styled(
            format!(
                "   - [{}] {}",
                item.origin.badge(),
                truncate_str(&item.file_name, 52)
            ),
            Style::default().fg(Color::Red),
        )));
    }
    if missing.len() > 4 {
        lines.push(Line::from(Span::styled(
            format!("   ... and {} more", missing.len() - 4),
            Style::default().fg(Color::Red),
        )));
    }
}

fn centered_rect(width_pct: u16, height: u16, area: Rect) -> Rect {
    let w = area.width.saturating_mul(width_pct) / 100;
    let width = w.max(50).min(area.width);
    let h = height.min(area.height);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, width, h)
}
