use crossterm::event::KeyCode;

use super::ui::files_view::handle_files_key;
use super::ui::trash_view::handle_trash_key;
use super::{trash, AppState, MediaItem, TransferDirection, ViewMode};
use crate::modules::media::disk;

pub fn handle_key(code: KeyCode, state: &mut AppState) -> Option<bool> {
    if state.modal.is_some() {
        return trash::handle_modal_key(code, state);
    }
    if state.trash_open {
        return handle_trash_key(code, state);
    }
    match state.view_mode {
        ViewMode::FilesView {
            item_idx,
            season_idx,
            cursor,
        } => handle_files_key(code, state, item_idx, season_idx, cursor),
        ViewMode::SubView { item_idx, cursor } => handle_subview_key(code, state, item_idx, cursor),
        ViewMode::Main => handle_main_key(code, state),
    }
}

fn wrap_cursor(cursor: usize, len: usize, down: bool) -> usize {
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

fn transfer_cost(is_pull: bool, missing: u64, size: u64) -> u64 {
    if is_pull {
        missing
    } else {
        size
    }
}

fn handle_subview_key(
    code: KeyCode,
    state: &mut AppState,
    item_idx: usize,
    cursor: usize,
) -> Option<bool> {
    let len = state
        .current_items()
        .get(item_idx)
        .map_or(0, |it| it.seasons.len());
    match code {
        KeyCode::Up | KeyCode::Char('k') if len > 0 => {
            move_subview_cursor(state, item_idx, wrap_cursor(cursor, len, false));
        }
        KeyCode::Down | KeyCode::Char('j') if len > 0 => {
            move_subview_cursor(state, item_idx, wrap_cursor(cursor, len, true));
        }
        KeyCode::Char(' ') => toggle_subview_season(state, item_idx, cursor),
        KeyCode::Char('a') => select_all_subview_seasons(state, item_idx),
        KeyCode::Char('n') => clear_subview_seasons(state, item_idx),
        KeyCode::Char('v' | 'i') => {
            state.warning_msg = None;
            state.view_mode = ViewMode::FilesView {
                item_idx,
                season_idx: Some(cursor),
                cursor: 0,
            };
        }
        KeyCode::Char('d') => trash::request_from_current(state),
        KeyCode::Enter | KeyCode::Esc | KeyCode::Left | KeyCode::Char('q') => {
            state.warning_msg = None;
            state.view_mode = ViewMode::Main;
        }
        _ => {}
    }
    None
}

fn move_subview_cursor(state: &mut AppState, item_idx: usize, cursor: usize) {
    state.warning_msg = None;
    state.view_mode = ViewMode::SubView { item_idx, cursor };
}

fn clear_subview_seasons(state: &mut AppState, item_idx: usize) {
    if let Some(item) = state.current_items_mut().get_mut(item_idx) {
        for s in &mut item.seasons {
            s.is_selected = false;
        }
    }
    state.warning_msg = None;
}

fn set_season_selected(state: &mut AppState, item_idx: usize, s_idx: usize, val: bool) {
    if let Some(s) = state
        .current_items_mut()
        .get_mut(item_idx)
        .and_then(|it| it.seasons.get_mut(s_idx))
    {
        s.is_selected = val;
    }
}

fn toggle_subview_season(state: &mut AppState, item_idx: usize, cursor: usize) {
    let is_pull = state.direction == TransferDirection::Pull;
    let Some(season) = state
        .current_items()
        .get(item_idx)
        .and_then(|it| it.seasons.get(cursor))
    else {
        return;
    };
    let is_selected = season.is_selected;
    let cost = transfer_cost(is_pull, season.sync_status.missing_bytes, season.size_bytes);

    if is_selected {
        set_season_selected(state, item_idx, cursor, false);
        state.warning_msg = None;
        return;
    }
    if !state.can_add_bytes(cost) {
        let free = state.remaining_free_bytes().unwrap_or(0);
        state.warning_msg = Some(format!(
            "⚠️ Season exceeds free storage (free: {}, need: {})",
            disk::format_bytes(free),
            disk::format_bytes(cost)
        ));
        return;
    }
    set_season_selected(state, item_idx, cursor, true);
    state.warning_msg = None;
}

fn select_all_subview_seasons(state: &mut AppState, item_idx: usize) {
    let is_pull = state.direction == TransferDirection::Pull;
    let Some(item) = state.current_items().get(item_idx) else {
        return;
    };
    let unselected: Vec<(usize, u64)> = item
        .seasons
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_selected)
        .map(|(i, s)| {
            (
                i,
                transfer_cost(is_pull, s.sync_status.missing_bytes, s.size_bytes),
            )
        })
        .collect();

    let (mut hit_limit, mut to_select, mut accumulated) = (false, Vec::new(), 0u64);
    for (s_idx, sz) in unselected {
        let needed = accumulated.saturating_add(sz);
        if state.can_add_bytes(needed) {
            accumulated = needed;
            to_select.push(s_idx);
        } else {
            hit_limit = true;
            break;
        }
    }
    for s_idx in to_select {
        set_season_selected(state, item_idx, s_idx, true);
    }
    state.warning_msg =
        hit_limit.then(|| "⚠️ Limit reached: remaining seasons exceed free storage".to_string());
}

fn handle_main_key(code: KeyCode, state: &mut AppState) -> Option<bool> {
    let indices = state.filtered_indices();
    match code {
        KeyCode::Up | KeyCode::Char('k') => move_main_cursor(state, indices.len(), false),
        KeyCode::Down | KeyCode::Char('j') => move_main_cursor(state, indices.len(), true),
        KeyCode::Char(' ') => {
            if let Some(&real_idx) = indices.get(state.cursor) {
                state.toggle_main_item(real_idx);
            }
        }
        KeyCode::Enter | KeyCode::Right | KeyCode::Char('o') => open_main_item(state, &indices),
        KeyCode::Char('v' | 'i') => open_main_files(state, &indices),
        KeyCode::Char('p') => return Some(true),
        KeyCode::Tab => cycle_tab(state),
        KeyCode::Char('t') => {
            state.trash_open = true;
            state.trash_marquee_tick = 0;
            state.warning_msg = None;
        }
        KeyCode::Char('d') => trash::request_from_current(state),
        KeyCode::Char('a') => select_all_main_items(state, &indices),
        KeyCode::Char('n') => deselect_all_main_items(state, &indices),
        KeyCode::Char('f') => {
            state.filter = state.filter.next();
            state.cursor = 0;
            state.warning_msg = None;
        }
        KeyCode::Char('r' | 'R') => state.reload_libraries(),
        KeyCode::Char('q') | KeyCode::Esc => return Some(false),
        _ => {}
    }
    None
}

fn move_main_cursor(state: &mut AppState, total: usize, down: bool) {
    state.warning_msg = None;
    if total > 0 {
        state.cursor = wrap_cursor(state.cursor, total, down);
    }
}

fn open_main_item(state: &mut AppState, indices: &[usize]) {
    let Some(&real_idx) = indices.get(state.cursor) else {
        return;
    };
    let has_seasons = state
        .current_items()
        .get(real_idx)
        .is_some_and(MediaItem::has_seasons);
    state.view_mode = if has_seasons {
        ViewMode::SubView {
            item_idx: real_idx,
            cursor: 0,
        }
    } else {
        ViewMode::FilesView {
            item_idx: real_idx,
            season_idx: None,
            cursor: 0,
        }
    };
}

fn open_main_files(state: &mut AppState, indices: &[usize]) {
    if let Some(&real_idx) = indices.get(state.cursor) {
        state.view_mode = ViewMode::FilesView {
            item_idx: real_idx,
            season_idx: None,
            cursor: 0,
        };
    }
}

/// Cycles Push → Pull → Trash → Push, resetting the cursor each time.
fn cycle_tab(state: &mut AppState) {
    match state.direction {
        TransferDirection::Push => state.direction = TransferDirection::Pull,
        TransferDirection::Pull => {
            state.trash_open = true;
            state.trash_marquee_tick = 0;
        }
    }
    state.cursor = 0;
    state.warning_msg = None;
}

#[derive(Default)]
struct SelectPlan {
    accumulated: u64,
    hit_limit: bool,
    items: Vec<usize>,
    seasons: Vec<(usize, usize)>,
}

impl SelectPlan {
    fn try_add(&mut self, state: &AppState, cost: u64) -> bool {
        let needed = self.accumulated.saturating_add(cost);
        if state.can_add_bytes(needed) {
            self.accumulated = needed;
            true
        } else {
            self.hit_limit = true;
            false
        }
    }
}

fn queue_main_item(state: &AppState, idx: usize, plan: &mut SelectPlan) {
    let Some(item) = state.current_items().get(idx) else {
        return;
    };
    let is_pull = state.direction == TransferDirection::Pull;
    if item.has_seasons() {
        for (s_idx, s) in item
            .seasons
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.is_selected)
        {
            let cost = transfer_cost(is_pull, s.sync_status.missing_bytes, s.size_bytes);
            if !plan.try_add(state, cost) {
                break;
            }
            plan.seasons.push((idx, s_idx));
        }
        return;
    }
    if state.is_selected(idx) {
        return;
    }
    let cost = transfer_cost(is_pull, item.sync_status.missing_bytes, item.size_bytes);
    if plan.try_add(state, cost) {
        plan.items.push(idx);
    }
}

fn select_all_main_items(state: &mut AppState, indices: &[usize]) {
    let mut plan = SelectPlan::default();
    for &idx in indices {
        queue_main_item(state, idx, &mut plan);
    }
    for (item_idx, s_idx) in plan.seasons {
        set_season_selected(state, item_idx, s_idx, true);
    }
    for idx in plan.items {
        if let Some(val) = state.current_selected().get_mut(idx) {
            *val = true;
        }
    }
    state.warning_msg = plan
        .hit_limit
        .then(|| "⚠️ Limit reached: selected items up to available storage".to_string());
}

fn deselect_all_main_items(state: &mut AppState, indices: &[usize]) {
    for &idx in indices {
        if let Some(item) = state.current_items_mut().get_mut(idx) {
            for s in &mut item.seasons {
                s.is_selected = false;
            }
        }
        if let Some(val) = state.current_selected().get_mut(idx) {
            *val = false;
        }
    }
    state.warning_msg = None;
}
