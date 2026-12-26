//! Interactive `[Multi]` cleanup manager across Local SSD and Google Drive.

pub mod events;
pub mod execute;
pub mod model;
pub mod scan;
pub mod ui;

use anyhow::Result;
use clap::Args;
use colored::Colorize;
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::{self, IsTerminal};
use std::path::PathBuf;

use model::{summarize_group, MultiFile, MultiGroup, MultiScope, OrigStatus, Origin, StatusFilter};

/// Source flags for `ryoiki multi`.
#[derive(Args, Debug, Clone)]
pub struct MultiSourceFlags {
    /// Scan only the local Jellyfin library (`~/jellyfin/media`)
    #[arg(long, conflicts_with = "drive")]
    pub local: bool,

    /// Scan only Google Drive (`gdrive:media`)
    #[arg(long, conflicts_with = "local")]
    pub drive: bool,
}

/// CLI arguments for `ryoiki multi`.
#[derive(Args, Debug, Clone)]
pub struct MultiArgs {
    #[command(flatten)]
    pub source: MultiSourceFlags,

    /// Show only `[Multi]` files that already have an original on the same side
    #[arg(long)]
    pub safe_only: bool,

    /// Delete selected files permanently instead of moving to 7-day trash
    #[arg(long)]
    pub permanent: bool,

    /// Preview matching `[Multi]` files without deleting or moving anything
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Main,
    Detail { group_idx: usize, cursor: usize },
}

/// Interactive state for `ryoiki multi`.
pub struct AppState {
    pub home_path: PathBuf,
    pub scan_scope: MultiScope,
    pub files: Vec<MultiFile>,
    pub groups: Vec<MultiGroup>,
    pub scope: MultiScope,
    pub filter: StatusFilter,
    pub view_mode: ViewMode,
    pub cursor: usize,
    pub permanent: bool,
    pub confirm_open: bool,
    pub cloud_warning: Option<String>,
    pub status_msg: Option<String>,
}

impl AppState {
    #[must_use]
    pub fn visible_group_indices(&self) -> Vec<usize> {
        self.groups
            .iter()
            .enumerate()
            .filter(|(_, g)| {
                summarize_group(g, &self.files, self.scope, self.filter).visible_count > 0
            })
            .map(|(i, _)| i)
            .collect()
    }

    #[must_use]
    pub fn visible_file_indices(&self, group_idx: usize) -> Vec<usize> {
        let Some(group) = self.groups.get(group_idx) else {
            return Vec::new();
        };
        group
            .file_indices
            .iter()
            .copied()
            .filter(|&i| {
                self.files
                    .get(i)
                    .is_some_and(|f| self.scope.includes(f.origin) && self.filter.matches(f.status))
            })
            .collect()
    }

    pub fn clamp_cursor(&mut self) {
        let len = self.visible_group_indices().len();
        self.cursor = self.cursor.min(len.saturating_sub(1));
    }

    pub fn toggle_group(&mut self, group_idx: usize) {
        let indices = self.visible_file_indices(group_idx);
        if indices.is_empty() {
            return;
        }
        let all_selected = indices.iter().all(|&i| self.files[i].selected);
        for i in indices {
            self.files[i].selected = !all_selected;
        }
    }

    pub fn select_all_safe(&mut self) {
        let mut count = 0usize;
        for file in &mut self.files {
            if self.scope.includes(file.origin)
                && self.filter.matches(file.status)
                && file.status == OrigStatus::Safe
            {
                file.selected = true;
                count += 1;
            }
        }
        self.status_msg = Some(format!("Selected {count} safe [Multi] file(s)"));
    }

    pub fn select_all_safe_in_group(&mut self, group_idx: usize) {
        let mut count = 0usize;
        for i in self.visible_file_indices(group_idx) {
            if self.files[i].status == OrigStatus::Safe {
                self.files[i].selected = true;
                count += 1;
            }
        }
        self.status_msg = Some(format!("Selected {count} safe file(s) in group"));
    }

    pub fn clear_selection(&mut self) {
        for file in &mut self.files {
            file.selected = false;
        }
        self.status_msg = Some("Cleared selection".to_string());
    }

    pub fn open_confirm_if_selected(&mut self) {
        if self.files.iter().any(|f| f.selected) {
            self.confirm_open = true;
        } else {
            self.status_msg = Some("Select at least one file first (Space or a)".to_string());
        }
    }

    pub fn rescan(&mut self) {
        let scan = scan::scan_all(
            &self.home_path,
            self.scan_scope.includes(Origin::Local),
            self.scan_scope.includes(Origin::Drive),
        );
        self.files = scan.files;
        self.groups = scan.groups;
        self.cloud_warning = scan.cloud_warning;
        self.view_mode = ViewMode::Main;
        self.cursor = 0;
        self.status_msg = Some("Rescanned SSD and Drive".to_string());
    }

    #[must_use]
    pub fn selected_totals(&self) -> (usize, u64, usize, u64) {
        let (mut ln, mut lb, mut dn, mut db) = (0usize, 0u64, 0usize, 0u64);
        for file in &self.files {
            if !file.selected {
                continue;
            }
            match file.origin {
                Origin::Local => {
                    ln += 1;
                    lb = lb.saturating_add(file.size_bytes);
                }
                Origin::Drive => {
                    dn += 1;
                    db = db.saturating_add(file.size_bytes);
                }
            }
        }
        (ln, lb, dn, db)
    }
}

/// Entrypoint for `ryoiki multi`.
pub fn handle_cli(args: &MultiArgs) -> Result<()> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let home_path = PathBuf::from(home);
    let include_local = !args.source.drive;
    let include_drive = !args.source.local;
    print_scan_header(include_local, include_drive);

    let scan = scan::scan_all(&home_path, include_local, include_drive);
    if let Some(warn) = &scan.cloud_warning {
        println!("  {} {}\n", "⚠".yellow().bold(), warn.yellow());
    }
    let (scope, filter) = resolve_scope_filter(args, include_local, include_drive);

    if args.dry_run || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        print_plain_summary(&scan.files, scope, filter);
        return Ok(());
    }
    if scan.files.is_empty() {
        println!("  {} No [Multi] files found.\n", "✔".green().bold());
        return Ok(());
    }

    let mut state = AppState {
        home_path: home_path.clone(),
        scan_scope: scope,
        files: scan.files,
        groups: scan.groups,
        scope,
        filter,
        view_mode: ViewMode::Main,
        cursor: 0,
        permanent: args.permanent,
        confirm_open: false,
        cloud_warning: scan.cloud_warning,
        status_msg: None,
    };
    if !run_tui(&mut state)? {
        println!("\n  {} Cancelled.\n", "•".dimmed());
        return Ok(());
    }

    let selected: Vec<&MultiFile> = state.files.iter().filter(|f| f.selected).collect();
    let report = execute::execute_deletions(&selected, state.permanent, args.dry_run, &home_path);
    execute::print_report(&report, state.permanent);
    Ok(())
}

fn print_scan_header(include_local: bool, include_drive: bool) {
    let target = match (include_local, include_drive) {
        (true, true) => "Local SSD + Google Drive",
        (true, false) => "Local SSD",
        (false, true) => "Google Drive",
        (false, false) => "none",
    };
    println!(
        "\n  {} Scanning [Multi] files ({target})...",
        "▶".cyan().bold()
    );
}

fn resolve_scope_filter(
    args: &MultiArgs,
    include_local: bool,
    include_drive: bool,
) -> (MultiScope, StatusFilter) {
    let filter = if args.safe_only {
        StatusFilter::SafeOnly
    } else {
        StatusFilter::All
    };
    let scope = match (include_local, include_drive) {
        (true, false) => MultiScope::Local,
        (false, true) => MultiScope::Drive,
        _ => MultiScope::Both,
    };
    (scope, filter)
}

fn run_tui(state: &mut AppState) -> Result<bool> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = event_loop(&mut terminal, state);

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();
    res
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut AppState,
) -> Result<bool> {
    loop {
        terminal.draw(|f| ui::render_ui(f, state))?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if let Some(done) = events::handle_key(key.code, state) {
            return Ok(done);
        }
    }
}

fn print_plain_summary(files: &[MultiFile], scope: MultiScope, filter: StatusFilter) {
    let matching: Vec<&MultiFile> = files
        .iter()
        .filter(|f| scope.includes(f.origin) && filter.matches(f.status))
        .collect();
    if matching.is_empty() {
        println!(
            "  {} No matching [Multi] files found.\n",
            "✔".green().bold()
        );
        return;
    }
    println!();
    for file in &matching {
        println!(
            "  • [{}] [{}] {} ({}) — orig: {}",
            file.origin.badge(),
            file.status.label(),
            file.file_name,
            crate::modules::media::disk::format_bytes(file.size_bytes),
            file.matching_sibling_summary()
        );
    }
    let total_bytes: u64 = matching.iter().map(|f| f.size_bytes).sum();
    println!(
        "\n  {} {} [Multi] file(s) ({})\n",
        "•".cyan(),
        matching.len(),
        crate::modules::media::disk::format_bytes(total_bytes)
    );
}
