use super::{build_trash_header_line, build_trash_line, trash_title_width};
use crate::modules::media::trash::entry::{now_secs, TrashOrigin};
use crate::modules::media::trash::{TrashEntry, TrashKind};
use ratatui::text::Line;
use std::path::PathBuf;

fn line_text(line: &Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

fn col_of(haystack: &str, needle: &str) -> Option<usize> {
    haystack.find(needle).map(|i| haystack[..i].chars().count())
}

fn sample_entry(title: &str, size_bytes: u64) -> TrashEntry {
    TrashEntry {
        id: "1".to_string(),
        kind: TrashKind::File,
        origin: TrashOrigin::GDrive,
        title: title.to_string(),
        size_bytes,
        original_path: None,
        original_remote: None,
        trash_path: PathBuf::new(),
        trashed_at: now_secs(),
    }
}

#[test]
fn title_width_expands_with_terminal() {
    assert_eq!(trash_title_width(40), 20);
    assert!(trash_title_width(120) > 70);
    assert_eq!(trash_title_width(160) - trash_title_width(120), 40);
}

#[test]
fn columns_stay_aligned_with_large_mib_size() {
    let width = trash_title_width(120);
    let header = line_text(&build_trash_header_line(width));
    let row_short = line_text(&build_trash_line(
        &sample_entry("Short", 1_024 * 1_024),
        false,
        width,
        0,
    ));
    let row_wide = line_text(&build_trash_line(
        &sample_entry("The Bads of Bollywood - S01E03", 1011 * 1_024 * 1_024),
        true,
        width,
        0,
    ));
    assert_eq!(col_of(&header, "Origin"), col_of(&row_short, "GDrive"));
    assert_eq!(col_of(&header, "Origin"), col_of(&row_wide, "GDrive"));
    assert_eq!(col_of(&header, "Size"), col_of(&row_wide, "1011.0 MiB"));
    assert_eq!(col_of(&header, "Expires"), col_of(&row_short, "7d left"));
    assert_eq!(col_of(&header, "Expires"), col_of(&row_wide, "7d left"));
}

#[test]
fn selected_long_title_scrolls_left_from_start() {
    let long = "Special Ops - S01E03 [Multi] [1080p].mkv";
    let width = 20;
    let row0 = line_text(&build_trash_line(&sample_entry(long, 0), true, width, 0));
    let row7 = line_text(&build_trash_line(&sample_entry(long, 0), true, width, 7));
    let row_idle = line_text(&build_trash_line(&sample_entry(long, 0), false, width, 7));
    assert!(row0.contains("Special Ops - S01E03"));
    assert!(row7.contains("ecial Ops - S01E03 ["));
    assert!(row_idle.contains("Special Ops - S01..."));
}
