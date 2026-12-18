//! Keyboard input handling for the `[Multi]` cleanup TUI.

use crossterm::event::KeyCode;

use super::{AppState, ViewMode};
use crate::modules::media::probe;

/// Handles one key press. Returns `Some(true)` to confirm delete, `Some(false)` to quit.
pub fn handle_key(code: KeyCode, state: &mut AppState) -> Option<bool> {
    if state.confirm_open {
        return handle_confirm_key(code, state);
    }

    match state.view_mode {
        ViewMode::Main => handle_main_key(code, state),
        ViewMode::Detail { group_idx, cursor } => handle_detail_key(code, state, group_idx, cursor),
    }
}

fn handle_confirm_key(code: KeyCode, state: &mut AppState) -> Option<bool> {
    match code {
        KeyCode::Char('y' | 'Y') | KeyCode::Enter => {
            state.confirm_open = false;
            Some(true)
        }
        KeyCode::Char('p' | 'P') => {
            state.permanent = !state.permanent;
            None
        }
        KeyCode::Esc | KeyCode::Char('n' | 'N' | 'q') => {
            state.confirm_open = false;
            None
        }
        _ => None,
    }
}

fn handle_main_key(code: KeyCode, state: &mut AppState) -> Option<bool> {
    let visible = state.visible_group_indices();
    match code {
        KeyCode::Char('q') | KeyCode::Esc => return Some(false),
        KeyCode::Up | KeyCode::Char('k') => {
            state.cursor = state.cursor.saturating_sub(1);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if !visible.is_empty() {
                state.cursor = (state.cursor + 1).min(visible.len() - 1);
            }
        }
        KeyCode::Char(' ') => {
            if let Some(&g_idx) = visible.get(state.cursor) {
                state.toggle_group(g_idx);
            }
        }
        KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
            if let Some(&g_idx) = visible.get(state.cursor) {
                state.view_mode = ViewMode::Detail {
                    group_idx: g_idx,
                    cursor: 0,
                };
            }
        }
        KeyCode::Tab => {
            state.scope = state.scope.next();
            state.clamp_cursor();
        }
        KeyCode::Char('f') => {
            state.filter = state.filter.next();
            state.clamp_cursor();
        }
        KeyCode::Char('a') => state.select_all_safe(),
        KeyCode::Char('u') => state.clear_selection(),
        KeyCode::Char('r') => state.rescan(),
        KeyCode::Char('d') => state.open_confirm_if_selected(),
        _ => {}
    }
    None
}

fn handle_detail_key(
    code: KeyCode,
    state: &mut AppState,
    group_idx: usize,
    cursor: usize,
) -> Option<bool> {
    let visible = state.visible_file_indices(group_idx);
    match code {
        KeyCode::Char('q') => return Some(false),
        KeyCode::Esc | KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => {
            state.view_mode = ViewMode::Main;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            state.view_mode = ViewMode::Detail {
                group_idx,
                cursor: cursor.saturating_sub(1),
            };
        }
        KeyCode::Down | KeyCode::Char('j') => {
            let next = if visible.is_empty() {
                0
            } else {
                (cursor + 1).min(visible.len() - 1)
            };
            state.view_mode = ViewMode::Detail {
                group_idx,
                cursor: next,
            };
        }
        KeyCode::Char(' ') => {
            if let Some(&f_idx) = visible.get(cursor) {
                state.files[f_idx].selected = !state.files[f_idx].selected;
            }
        }
        KeyCode::Char('i') => {
            if let Some(&f_idx) = visible.get(cursor) {
                probe_local_file(state, f_idx);
            }
        }
        KeyCode::Char('a') => state.select_all_safe_in_group(group_idx),
        KeyCode::Char('d') => state.open_confirm_if_selected(),
        _ => {}
    }
    None
}

fn probe_local_file(state: &mut AppState, f_idx: usize) {
    let Some(file) = state.files.get_mut(f_idx) else {
        return;
    };
    let Some(path) = file.local_path.as_deref() else {
        state.status_msg = Some("Track probe only available on local SSD files".to_string());
        return;
    };
    if let Some(info) = probe::probe_media_file(path) {
        file.probed_tracks = Some(info.audio_languages);
        state.status_msg = Some("Probed local audio tracks".to_string());
    } else {
        state.status_msg = Some("ffprobe returned no audio tracks".to_string());
    }
}
