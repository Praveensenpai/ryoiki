pub mod events;
pub mod selection;
pub mod trash;
pub mod ui;

pub use trash::ConfirmState;

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MARQUEE_TICK_MS: u64 = 200;

use super::disk::DiskUsage;
use super::transfer::{MediaCategory, MediaFile, MediaItem, TransferDirection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemFilter {
    All,
    Movies,
    Shows,
}

impl ItemFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Movies,
            Self::Movies => Self::Shows,
            Self::Shows => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All Media",
            Self::Movies => "Movies Only",
            Self::Shows => "Series / Anime",
        }
    }

    pub fn matches(self, cat: MediaCategory) -> bool {
        match self {
            Self::All => true,
            Self::Movies => cat == MediaCategory::Movie,
            Self::Shows => cat == MediaCategory::Show || cat == MediaCategory::Anime,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Main,
    SubView {
        item_idx: usize,
        cursor: usize,
    },
    FilesView {
        item_idx: usize,
        season_idx: Option<usize>,
        cursor: usize,
    },
}

/// Everything needed to open one interactive media manager session.
pub struct MediaManagerInput {
    pub local_items: Vec<MediaItem>,
    pub remote_items: Vec<MediaItem>,
    pub direction: TransferDirection,
    pub local_disk: Option<DiskUsage>,
    pub home_path: PathBuf,
    pub cloud_warning: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub home_path: PathBuf,
    pub direction: TransferDirection,
    pub local_items: Vec<MediaItem>,
    pub remote_items: Vec<MediaItem>,
    pub local_selected: Vec<bool>,
    pub remote_selected: Vec<bool>,
    pub filter: ItemFilter,
    pub cursor: usize,
    pub view_mode: ViewMode,
    pub local_disk: Option<DiskUsage>,
    pub warning_msg: Option<String>,
    /// Cloud access problem that stays visible until the next successful scan.
    pub cloud_warning: Option<String>,
    /// True while the third tab (Trash) is showing.
    pub trash_open: bool,
    pub trash_entries: Vec<crate::modules::media::trash::TrashEntry>,
    pub trash_cursor: usize,
    pub trash_marquee_tick: usize,
    pub modal: Option<ConfirmState>,
}

impl AppState {
    pub fn new(input: MediaManagerInput) -> Self {
        let local_len = input.local_items.len();
        let remote_len = input.remote_items.len();
        Self {
            home_path: input.home_path,
            direction: input.direction,
            local_items: input.local_items,
            remote_items: input.remote_items,
            local_selected: vec![false; local_len],
            remote_selected: vec![false; remote_len],
            filter: ItemFilter::All,
            cursor: 0,
            view_mode: ViewMode::Main,
            local_disk: input.local_disk,
            warning_msg: None,
            cloud_warning: input.cloud_warning,
            trash_open: false,
            trash_entries: crate::modules::media::trash::list_all(),
            trash_cursor: 0,
            trash_marquee_tick: 0,
            modal: None,
        }
    }

    /// Reloads lists, disk usage and trash after a destructive action.
    pub fn refresh_after_mutation(&mut self) {
        self.reload_libraries();
        self.trash_entries = crate::modules::media::trash::list_all();
        self.trash_cursor = self
            .trash_cursor
            .min(self.trash_entries.len().saturating_sub(1));
        let media_base = self.home_path.join("jellyfin/media");
        let probe = if media_base.exists() {
            media_base
        } else {
            self.home_path.clone()
        };
        self.local_disk = super::disk::get_disk_usage(&probe).ok();
    }

    pub fn current_items(&self) -> &[MediaItem] {
        match self.direction {
            TransferDirection::Push => &self.local_items,
            TransferDirection::Pull => &self.remote_items,
        }
    }

    pub fn current_items_mut(&mut self) -> &mut [MediaItem] {
        match self.direction {
            TransferDirection::Push => &mut self.local_items,
            TransferDirection::Pull => &mut self.remote_items,
        }
    }

    pub fn is_selected(&self, idx: usize) -> bool {
        let mask = match self.direction {
            TransferDirection::Push => &self.local_selected,
            TransferDirection::Pull => &self.remote_selected,
        };
        mask.get(idx).copied().unwrap_or(false)
    }

    pub fn current_selected(&mut self) -> &mut [bool] {
        match self.direction {
            TransferDirection::Push => &mut self.local_selected,
            TransferDirection::Pull => &mut self.remote_selected,
        }
    }

    pub fn filtered_indices(&self) -> Vec<usize> {
        let items = self.current_items();
        items
            .iter()
            .enumerate()
            .filter(|(_, it)| self.filter.matches(it.category))
            .map(|(idx, _)| idx)
            .collect()
    }

    pub fn total_selected_bytes(&self) -> u64 {
        let (items, selected_mask) = match self.direction {
            TransferDirection::Push => (&self.local_items, &self.local_selected),
            TransferDirection::Pull => (&self.remote_items, &self.remote_selected),
        };
        items
            .iter()
            .enumerate()
            .map(|(idx, it)| it.selected_bytes(selected_mask.get(idx).copied().unwrap_or(false)))
            .sum()
    }

    pub fn total_needed_pull_bytes(&self) -> u64 {
        self.remote_items
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                it.selected_needed_bytes(self.remote_selected.get(idx).copied().unwrap_or(false))
            })
            .sum()
    }

    pub fn can_add_bytes(&self, additional_bytes: u64) -> bool {
        if self.direction != TransferDirection::Pull {
            return true;
        }
        let Some(disk) = self.local_disk else {
            return true;
        };
        self.total_needed_pull_bytes()
            .saturating_add(additional_bytes)
            <= disk.free_bytes
    }

    pub fn remaining_free_bytes(&self) -> Option<u64> {
        let disk = self.local_disk?;
        match self.direction {
            TransferDirection::Push => {
                Some(disk.free_bytes.saturating_add(self.total_selected_bytes()))
            }
            TransferDirection::Pull => Some(
                disk.free_bytes
                    .saturating_sub(self.total_needed_pull_bytes()),
            ),
        }
    }

    pub fn reload_libraries(&mut self) {
        let scan = super::transfer::rescan_libraries(&self.home_path);
        let local_len = scan.local.len();
        let remote_len = scan.remote.len();
        self.local_items = scan.local;
        self.remote_items = scan.remote;
        self.local_selected = vec![false; local_len];
        self.remote_selected = vec![false; remote_len];
        self.cursor = 0;
        self.cloud_warning = scan.cloud_warning;
        self.warning_msg = Some("✨ Cache refreshed from disk and cloud".to_string());
    }

    pub fn toggle_main_item(&mut self, real_idx: usize) {
        selection::toggle_main_item(self, real_idx);
    }

    pub fn collect_transfer_items(&self) -> Vec<MediaItem> {
        selection::collect_transfer_items(self)
    }
}

pub fn run_interactive_tui(
    input: MediaManagerInput,
) -> Result<Option<(TransferDirection, Vec<MediaItem>)>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut state = AppState::new(input);
    // Purge anything past the 7-day retention window before showing the UI.
    if let Ok(purged) = crate::modules::media::trash::purge_expired() {
        if purged > 0 {
            state.warning_msg = Some(format!("🧹 Auto-purged {purged} expired trash item(s)"));
        }
    }
    let confirmed = run_event_loop(&mut terminal, &mut state)?;

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if !confirmed {
        return Ok(None);
    }

    let chosen = state.collect_transfer_items();
    if chosen.is_empty() {
        Ok(None)
    } else {
        Ok(Some((state.direction, chosen)))
    }
}

fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut AppState,
) -> Result<bool> {
    let tick_rate = Duration::from_millis(MARQUEE_TICK_MS);
    let mut last_tick = Instant::now();
    loop {
        terminal.draw(|f| ui::render_ui(f, state))?;

        if let Some(res) = poll_next_event(state, tick_rate, &mut last_tick)? {
            return Ok(res);
        }
    }
}

fn poll_next_event(
    state: &mut AppState,
    tick_rate: Duration,
    last_tick: &mut Instant,
) -> Result<Option<bool>> {
    let animate = state.trash_open && state.modal.is_none() && !state.trash_entries.is_empty();
    if !animate {
        return read_key_event(state, last_tick);
    }

    let timeout = tick_rate.saturating_sub(last_tick.elapsed());
    if event::poll(timeout)? {
        return read_key_event(state, last_tick);
    }
    state.trash_marquee_tick = state.trash_marquee_tick.wrapping_add(1);
    *last_tick = Instant::now();
    Ok(None)
}

fn read_key_event(state: &mut AppState, last_tick: &mut Instant) -> Result<Option<bool>> {
    let Event::Key(key) = event::read()? else {
        return Ok(None);
    };
    if key.kind != KeyEventKind::Press {
        return Ok(None);
    }
    let result = events::handle_key(key.code, state);
    if state.trash_marquee_tick == 0 {
        *last_tick = Instant::now();
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_cycle() {
        assert_eq!(ItemFilter::All.next(), ItemFilter::Movies);
        assert_eq!(ItemFilter::Movies.next(), ItemFilter::Shows);
        assert_eq!(ItemFilter::Shows.next(), ItemFilter::All);
    }

    #[test]
    fn test_filter_matches() {
        assert!(ItemFilter::All.matches(MediaCategory::Movie));
        assert!(ItemFilter::All.matches(MediaCategory::Show));
        assert!(ItemFilter::Movies.matches(MediaCategory::Movie));
        assert!(!ItemFilter::Movies.matches(MediaCategory::Show));
        assert!(ItemFilter::Shows.matches(MediaCategory::Anime));
    }
}
