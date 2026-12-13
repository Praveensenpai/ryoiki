use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use super::model::Settings;

/// Returns `~/.config/ryoiki`.
#[must_use]
pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    Path::new(&home).join(".config/ryoiki")
}

/// Returns the canonical settings path.
#[must_use]
pub fn path() -> PathBuf {
    config_dir().join("settings.json")
}

/// Candidate `settings.json` paths, starting with `$HOME`, then `/etc`, then `/home/*`.
#[must_use]
pub fn candidate_paths() -> Vec<PathBuf> {
    candidate_paths_with(path(), Path::new("/etc/ryoiki"), Path::new("/home"))
}

fn candidate_paths_with(primary: PathBuf, etc_dir: &Path, home_root: &Path) -> Vec<PathBuf> {
    let mut paths = vec![primary, etc_dir.join("settings.json")];
    let mut user_dirs: Vec<PathBuf> = fs::read_dir(home_root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join(".config/ryoiki/settings.json"))
        .collect();
    user_dirs.sort();
    for p in user_dirs {
        if !paths.contains(&p) {
            paths.push(p);
        }
    }
    paths
}

fn legacy_charge_path() -> Option<PathBuf> {
    let user_path = config_dir().join("charge_limit");
    if user_path.exists() {
        return Some(user_path);
    }
    let system_path = PathBuf::from("/etc/ryoiki/charge_limit");
    if system_path.exists() {
        return Some(system_path);
    }
    let mut home_candidates: Vec<PathBuf> = fs::read_dir("/home")
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join(".config/ryoiki/charge_limit"))
        .filter(|p| p.exists())
        .collect();
    home_candidates.sort();
    home_candidates.into_iter().next()
}

fn load_from_path(target: &Path) -> Result<Settings> {
    let raw = fs::read_to_string(target)
        .with_context(|| format!("failed to read {}", target.display()))?;
    let settings: Settings = serde_json::from_str(&raw)
        .with_context(|| format!("failed to parse {}", target.display()))?;
    settings.validate()?;
    Ok(settings)
}

/// Loads settings from disk, falling back to `/etc/ryoiki` or `/home/*` if primary is absent.
pub fn load() -> Result<Settings> {
    load_from_candidates(&candidate_paths())
}

fn load_from_candidates(candidates: &[PathBuf]) -> Result<Settings> {
    let Some(primary) = candidates.first() else {
        anyhow::bail!("no settings candidate paths");
    };
    if primary.exists() {
        return load_from_path(primary);
    }
    for fallback in candidates.iter().skip(1) {
        if fallback.exists() {
            return load_from_path(fallback);
        }
    }
    load_from_path(primary)
}

/// Loads settings, falling back to defaults and migrating the legacy charge file.
#[must_use]
pub fn load_or_default() -> Settings {
    if let Ok(settings) = load() {
        return settings;
    }
    let mut settings = Settings::default();
    if let Some(value) = legacy_charge_percent() {
        settings.battery.max_charge_percent = value;
    }
    settings
}

fn legacy_charge_percent() -> Option<u8> {
    let raw = fs::read_to_string(legacy_charge_path()?).ok()?;
    let value = raw.trim().parse::<u8>().ok()?;
    (super::MIN_CHARGE..=super::MAX_CHARGE)
        .contains(&value)
        .then_some(value)
}

/// Atomically writes settings after validating them.
pub fn save(settings: &Settings) -> Result<PathBuf> {
    settings.validate()?;
    let dir = config_dir();
    fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let target = dir.join("settings.json");
    let staging = dir.join("settings.json.tmp");
    let json = serde_json::to_string_pretty(settings).context("failed to encode settings")?;
    fs::write(&staging, json).with_context(|| format!("failed to write {}", staging.display()))?;
    fs::rename(&staging, &target)
        .with_context(|| format!("failed to replace {}", target.display()))?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        std::env::temp_dir().join(format!("ryoiki_store_{label}_{nanos}"))
    }

    #[test]
    fn test_paths_include_ryoiki() {
        assert!(path().to_string_lossy().contains("ryoiki"));
        assert!(config_dir().to_string_lossy().contains("ryoiki"));
    }

    #[test]
    fn test_load_from_candidates_falls_back_to_user_home() -> Result<(), Box<dyn std::error::Error>>
    {
        let root = unique_temp_dir("fallback");
        let missing_primary = root.join("root/.config/ryoiki/settings.json");
        let etc_dir = root.join("etc/ryoiki");
        let home_root = root.join("home");
        let user_cfg = home_root.join("neko/.config/ryoiki");
        fs::create_dir_all(&user_cfg)?;

        let mut custom = Settings::default();
        custom.power.poweroff_on_low = true;
        custom.power.poweroff_percent = 40;
        fs::write(
            user_cfg.join("settings.json"),
            serde_json::to_string_pretty(&custom)?,
        )?;

        let candidates = candidate_paths_with(missing_primary, &etc_dir, &home_root);
        let loaded = load_from_candidates(&candidates)?;
        assert!(loaded.power.poweroff_on_low);
        assert_eq!(loaded.power.poweroff_percent, 40);

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
