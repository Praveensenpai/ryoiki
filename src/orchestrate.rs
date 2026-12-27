use crate::modules::{self, execute_module, get_available_modules};
use crate::runner::{self, Runner};
use crate::{state, summary};
use anyhow::Result;
use colored::Colorize;
use std::io::IsTerminal;

fn print_dependency_notes(chosen: &[String], resolved: &[String]) {
    if resolved.len() > chosen.len() {
        let added: Vec<&str> = resolved
            .iter()
            .filter(|id| !chosen.contains(id))
            .map(String::as_str)
            .collect();
        println!("  ℹ Auto-included: {}\n", added.join(", ").bold());
    }
}

pub fn run_selected(selected: &[String], runner: &mut Runner, yes: bool) -> Result<()> {
    let resolved = modules::resolve_dependencies(selected);
    if modules::requires_sudo(&resolved) {
        runner.ensure_sudo()?;
    }
    let (total_dur, timings) = run_modules(&resolved, runner, yes, &mut None)?;
    summary::print_summary(&resolved, total_dur, &timings);
    Ok(())
}

pub fn run_all_modules(runner: &mut Runner, all: bool, yes: bool) -> Result<()> {
    let chosen: Vec<String> = get_available_modules()
        .into_iter()
        .map(|module| module.id.to_string())
        .collect();
    let resolved = modules::resolve_dependencies(&chosen);
    print_dependency_notes(&chosen, &resolved);

    if modules::requires_sudo(&resolved) {
        runner.ensure_sudo()?;
    }

    let non_interactive = all || yes || !std::io::stdin().is_terminal();
    let (to_run, run_state) = state::resolve_resume(resolved.clone(), non_interactive)?;

    if to_run.is_empty() {
        println!(
            "  {} All selected modules are completed.",
            "✔".green().bold()
        );
        state::RunState::clear();
        return Ok(());
    }

    println!(
        "\n  {} Running {} selected modules...\n",
        "▶".cyan().bold(),
        to_run.len()
    );
    let mut state_opt = Some(run_state);
    let (total_dur, timings) = run_modules(&to_run, runner, non_interactive, &mut state_opt)?;
    state::RunState::clear();
    summary::print_summary(&resolved, total_dur, &timings);
    Ok(())
}

fn run_modules(
    module_ids: &[String],
    runner: &mut Runner,
    non_interactive: bool,
    run_state: &mut Option<state::RunState>,
) -> Result<(std::time::Duration, Vec<(String, std::time::Duration)>)> {
    let all_mods = get_available_modules();
    let total = module_ids.len();
    let total_start = std::time::Instant::now();
    let mut timings = Vec::new();

    for (i, id) in module_ids.iter().enumerate() {
        if let Some(meta) = all_mods.iter().find(|m| m.id == id) {
            println!("  [{}/{}] {}", i + 1, total, meta.title.bold());
            let mod_start = std::time::Instant::now();
            execute_module(id, runner, non_interactive)?;
            let mod_dur = mod_start.elapsed();
            let mod_dur_str = runner::format_duration(mod_dur);
            timings.push((meta.title.to_string(), mod_dur));
            if let Some(state) = run_state {
                let _ = state.mark_done(id);
            }
            println!(
                "  {}\n",
                format!("── completed in {mod_dur_str} ──").dimmed()
            );
        }
    }

    Ok((total_start.elapsed(), timings))
}
