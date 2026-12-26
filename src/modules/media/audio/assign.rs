//! Manually assign an original language to a `[Multi]` file.
//!
//! Remuxes the `[Multi]` sidecar down to one chosen language, removes any
//! wrong-language siblings produced by an earlier (false) selection, and by
//! default deletes the `[Multi]` sidecar so only the clean single-language
//! file remains.

use anyhow::{Context, Result};
use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};

use super::decisions;
use super::remux::apply_language;
use crate::modules::media::audio::decisions::DecisionRecord;
use crate::modules::media::organizer::pathing::{get_jellyfin_media_dir, is_video_file};
use crate::modules::media::probe;

mod interactive;
mod multi;
pub use interactive::interactive_assign;
pub use multi::{
    collect_language_options, find_multi_entry, list_multi_entries, resolve_original_hint,
    strip_or_assign_multi, MultiEntry,
};

struct AssignPlan {
    multi_path: PathBuf,
    multi_name: String,
    base_key: String,
    target_path: PathBuf,
    wrong_siblings: Vec<PathBuf>,
}

/// Entry point for `ryoiki audio assign`.
pub fn handle_assign(
    path: &str,
    language: &str,
    keep_multi: bool,
    keep_siblings: bool,
    dry_run: bool,
) -> Result<()> {
    let plan = build_assign_plan(path, language)?;
    print_assign_plan(&plan, language, keep_multi, keep_siblings);
    if dry_run {
        println!("  {} Dry run — no changes made.", "•".dimmed());
        return Ok(());
    }
    execute_assign(&plan, language, keep_multi, keep_siblings)
}

fn build_assign_plan(path: &str, language: &str) -> Result<AssignPlan> {
    let given = PathBuf::from(path);
    let multi_path = find_multi_sidecar(&given)?;
    let multi_path = multi_path.canonicalize().unwrap_or(multi_path);
    let parent = multi_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let multi_name = multi_path
        .file_name()
        .and_then(|n| n.to_str())
        .context("multi file has no name")?
        .to_string();

    let base_key = decisions::decision_key(&multi_name);
    let target_name =
        crate::modules::media::ai::ensure_language_in_clean_name(&multi_name, language);
    let target_path = parent.join(&target_name);
    let wrong_siblings: Vec<PathBuf> = multi::collect_siblings(parent, &base_key)
        .into_iter()
        .filter(|(lang, p)| {
            p != &multi_path && p != &target_path && !lang.eq_ignore_ascii_case(language)
        })
        .map(|(_, p)| p)
        .collect();

    Ok(AssignPlan {
        multi_path,
        multi_name,
        base_key,
        target_path,
        wrong_siblings,
    })
}

fn print_assign_plan(plan: &AssignPlan, language: &str, keep_multi: bool, keep_siblings: bool) {
    println!("  {} Assigning language {}", "🗡️".cyan(), language.bold());
    println!("    Source [Multi]: {}", plan.multi_path.display());
    println!("    Output:         {}", plan.target_path.display());
    if !keep_siblings && !plan.wrong_siblings.is_empty() {
        println!("    Remove wrong-language siblings:");
        for w in &plan.wrong_siblings {
            println!("      - {}", w.display());
        }
    }
    if keep_multi {
        println!("    Delete [Multi] after remux: no (kept)");
    } else {
        println!("    Delete [Multi] after remux: yes");
    }
}

fn execute_assign(
    plan: &AssignPlan,
    language: &str,
    keep_multi: bool,
    keep_siblings: bool,
) -> Result<()> {
    if !keep_siblings {
        for w in &plan.wrong_siblings {
            if fs::remove_file(w).is_ok() {
                println!("  {} Removed {}", "✔".green(), w.display());
            }
        }
    }

    if plan.target_path.exists() && plan.target_path != plan.multi_path {
        let _ = fs::remove_file(&plan.target_path);
    }

    let applied = apply_language(&plan.multi_path, language)
        .with_context(|| format!("failed to remux {}", plan.multi_path.display()))?;
    println!("  {} Created {}", "✔".green().bold(), applied.display());

    if !keep_multi && plan.multi_path.exists() {
        let _ = fs::remove_file(&plan.multi_path);
        println!(
            "  {} Deleted [Multi]: {}",
            "✔".green(),
            plan.multi_path.display()
        );
    }

    let stored_multi = if keep_multi {
        Some(plan.multi_path.as_path())
    } else {
        None
    };
    update_decision_store(&plan.base_key, language, &plan.multi_name, stored_multi);
    Ok(())
}

fn find_multi_sidecar(given: &Path) -> Result<PathBuf> {
    if given.is_file() {
        let name = given.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.to_ascii_lowercase().contains("[multi]") {
            return Ok(given.to_path_buf());
        }
        let parent = given
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let key = decisions::decision_key(name);
        return pick_candidate(collect_matching_multis(parent, Some(&key)), parent);
    }

    if given.is_dir() {
        return pick_candidate(collect_matching_multis(given, None), given);
    }

    anyhow::bail!("path does not exist: {}", given.display());
}

fn collect_matching_multis(dir: &Path, key_filter: Option<&str>) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| is_matching_multi(p, key_filter))
        .collect()
}

fn is_matching_multi(path: &Path, key_filter: Option<&str>) -> bool {
    if !path.is_file() {
        return false;
    }
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if !name.to_ascii_lowercase().contains("[multi]") {
        return false;
    }
    key_filter.is_none_or(|key| decisions::decision_key(name) == key)
}

fn pick_candidate(candidates: Vec<PathBuf>, dir: &Path) -> Result<PathBuf> {
    match candidates.len() {
        0 => anyhow::bail!(
            "no [Multi] sidecar found in {} — nothing to assign from",
            dir.display()
        ),
        1 => Ok(candidates.into_iter().next().context("no candidate")?),
        _ => {
            let list = candidates
                .iter()
                .map(|p| format!("  - {}", p.display()))
                .collect::<Vec<_>>()
                .join("\n");
            anyhow::bail!("multiple [Multi] files found; pass one explicitly:\n{list}");
        }
    }
}

pub fn language_tag_of(name: &str) -> Option<String> {
    for &known in probe::KNOWN_LANGUAGES {
        let tag = format!("[{known}]");
        if name.contains(&tag) {
            return Some(known.to_string());
        }
    }
    // Also accept arbitrary bracketed single words that look like a language tag
    // positioned where a language would be, but keep it conservative: only known.
    None
}

fn update_decision_store(base_key: &str, language: &str, title: &str, multi_path: Option<&Path>) {
    let Ok(mut store) = decisions::load() else {
        return;
    };
    let id = decisions::short_id(base_key);
    let now = decisions::now_secs();

    // Remove any pending entry for this title.
    store.pending.retain(|p| p.id != id);

    if let Some(rec) = store.history.iter_mut().find(|r| r.id == id) {
        rec.chosen = language.to_string();
        rec.decided_secs = now;
        rec.auto = false;
        rec.silenced = false;
        rec.multi_path = multi_path.map(Path::to_path_buf);
    } else {
        store.history.push(DecisionRecord {
            id,
            title: title.to_string(),
            chosen: language.to_string(),
            decided_secs: now,
            auto: false,
            silenced: false,
            created_secs: now,
            multi_path: multi_path.map(Path::to_path_buf),
        });
    }
    let _ = decisions::save(&store);
}
