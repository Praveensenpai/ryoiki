use anyhow::Result;
use std::fs;
use std::path::Path;

use super::telegram;

const BT_DEFAULTS: &[&str] = &[
    "Session\\DefaultSavePath=/downloads/",
    "Session\\TempPath=/downloads/incomplete/",
    "Session\\TempPathEnabled=true",
    "Session\\Preallocation=true",
    "Session\\AddExtensionToIncompleteFiles=true",
    "Session\\UseUnwantedFolder=true",
    "Session\\DisableAutoTMMByDefault=false",
    "Session\\DisableAutoTMMTriggers\\CategoryChanged=false",
    "Session\\DisableAutoTMMTriggers\\DefaultSavePathChanged=false",
    "Session\\DisableAutoTMMTriggers\\CategorySavePathChanged=false",
    "Session\\UseCategoryPathsInManualMode=false",
    "Session\\TorrentBackupEnabled=false",
    "Session\\FinishedTorrentBackupDirectoryEnabled=false",
    "Session\\DiskCacheSize=64",
    "Session\\BTProtocol=TCP",
    "Session\\MaxConnections=100",
    "Session\\MaxConnectionsPerTorrent=30",
    "Session\\MaxUploads=16",
    "Session\\MaxUploadsPerTorrent=4",
];

const PREF_DEFAULTS: &[&str] = &[
    "Downloads\\PreAllocation=true",
    "Downloads\\SavePath=/downloads/",
    "Downloads\\TempPath=/downloads/incomplete/",
    "Downloads\\TempPathEnabled=true",
    "Downloads\\UseIncompleteExtension=true",
    "WebUI\\AuthSubnetWhitelist=127.0.0.1/32, ::1/128, 172.17.0.1/32",
    "WebUI\\AuthSubnetWhitelistEnabled=true",
    "MemoryWorkingSetLimit=256",
];

const APP_DEFAULTS: &[&str] = &["MemoryWorkingSetLimit=256"];

/// Inserts or appends INI key/value lines inside `section`.
pub(crate) fn insert_into_section(lines: &mut Vec<String>, section: &str, entries: &[&str]) {
    if let Some(idx) = lines.iter().position(|l| l.trim() == section) {
        for (offset, entry) in entries.iter().enumerate() {
            lines.insert(idx + 1 + offset, (*entry).to_string());
        }
    } else {
        lines.push(section.to_string());
        for entry in entries {
            lines.push((*entry).to_string());
        }
    }
}

fn matches_any_key(line: &str, entries: &[&str]) -> bool {
    entries.iter().any(|entry| {
        let prefix = entry.split('=').next().unwrap_or("");
        line.starts_with(prefix)
    })
}

/// Writes router-safe default qBittorrent preferences into `qBittorrent.conf`.
pub(crate) fn apply_default_preferences(config_dir: &Path, tg_installed: bool) -> Result<()> {
    let conf_dir = config_dir.join("qBittorrent");
    fs::create_dir_all(&conf_dir)?;
    let conf_path = conf_dir.join("qBittorrent.conf");
    let existing = fs::read_to_string(&conf_path).unwrap_or_default();

    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| {
            !matches_any_key(l, BT_DEFAULTS)
                && !matches_any_key(l, PREF_DEFAULTS)
                && !matches_any_key(l, APP_DEFAULTS)
        })
        .map(ToString::to_string)
        .collect();

    insert_into_section(&mut lines, "[Application]", APP_DEFAULTS);
    insert_into_section(&mut lines, "[BitTorrent]", BT_DEFAULTS);
    insert_into_section(&mut lines, "[Preferences]", PREF_DEFAULTS);
    telegram::configure_autorun(&mut lines, tg_installed);

    fs::write(&conf_path, lines.join("\n") + "\n")?;
    Ok(())
}

/// Writes `WebUI` username and PBKDF2 password hash into `qBittorrent.conf`.
pub(crate) fn apply_credentials(
    config_dir: &Path,
    username: &str,
    password_hash: &str,
) -> Result<()> {
    let conf_dir = config_dir.join("qBittorrent");
    fs::create_dir_all(&conf_dir)?;
    let conf_path = conf_dir.join("qBittorrent.conf");
    let existing = fs::read_to_string(&conf_path).unwrap_or_default();

    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| !l.starts_with("WebUI\\Username=") && !l.starts_with("WebUI\\Password_PBKDF2="))
        .map(ToString::to_string)
        .collect();

    let u_entry = format!("WebUI\\Username={username}");
    let p_entry = format!("WebUI\\Password_PBKDF2=\"{password_hash}\"");
    insert_into_section(&mut lines, "[Preferences]", &[&u_entry, &p_entry]);

    fs::write(&conf_path, lines.join("\n") + "\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_apply_default_preferences_caps_connections_and_disables_utp() -> Result<()> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("ryoiki_qbt_prefs_{nanos}"));
        apply_default_preferences(&dir, false)?;
        let content = fs::read_to_string(dir.join("qBittorrent/qBittorrent.conf"))?;
        assert!(content.contains("Session\\BTProtocol=TCP"));
        assert!(content.contains("Session\\MaxConnections=100"));
        assert!(content.contains("Session\\MaxConnectionsPerTorrent=30"));
        assert!(content.contains("Session\\MaxUploads=16"));
        assert!(content.contains("Session\\MaxUploadsPerTorrent=4"));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
