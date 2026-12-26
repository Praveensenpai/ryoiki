//! Direct `rclone lsjson` scanning for unmounted Google Drive libraries.

use std::collections::BTreeMap;
use std::process::Command;

use serde::Deserialize;

use super::super::{MediaCategory, MediaFile, MediaItem, MediaSeason, SyncStatus};

#[derive(Debug, Deserialize)]
struct RcloneEntry {
    #[serde(rename = "Path")]
    path: String,
    #[serde(rename = "Size")]
    size: i64,
}

#[derive(Default)]
struct ItemAcc {
    flat_files: Vec<MediaFile>,
    seasons: BTreeMap<String, Vec<MediaFile>>,
}

pub(super) fn list_remote_items(
    remote_dir: &str,
    cat: MediaCategory,
) -> Result<Vec<MediaItem>, String> {
    let out = Command::new("rclone")
        .args([
            "lsjson",
            "--recursive",
            "--files-only",
            &format!("gdrive:{remote_dir}"),
        ])
        .output()
        .map_err(|err| format!("rclone not available: {err}"))?;

    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }

    let json = String::from_utf8_lossy(&out.stdout);
    parse_remote_items(remote_dir, cat, &json)
}

pub(super) fn parse_remote_items(
    remote_dir: &str,
    cat: MediaCategory,
    json: &str,
) -> Result<Vec<MediaItem>, String> {
    let entries: Vec<RcloneEntry> =
        serde_json::from_str(json).map_err(|err| format!("failed to parse rclone JSON: {err}"))?;
    let mut grouped: BTreeMap<String, ItemAcc> = BTreeMap::new();

    for entry in entries {
        record_entry(remote_dir, cat, &entry, &mut grouped);
    }

    let items = grouped
        .into_iter()
        .map(|(title, acc)| build_media_item(remote_dir, cat, title, acc))
        .collect();
    Ok(items)
}

fn record_entry(
    remote_dir: &str,
    cat: MediaCategory,
    entry: &RcloneEntry,
    grouped: &mut BTreeMap<String, ItemAcc>,
) {
    let rel = entry.path.replace('\\', "/");
    let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() || parts.iter().any(|seg| seg.starts_with('.')) {
        return;
    }

    let title = parts[0];
    if remote_dir.ends_with("anime") && matches!(title, "movie" | "movies") {
        return;
    }

    let Some(file_name) = parts.last() else {
        return;
    };
    let size_bytes = u64::try_from(entry.size.max(0)).unwrap_or(0);
    let acc = grouped.entry(title.to_string()).or_default();

    if cat != MediaCategory::Movie && parts.len() >= 3 {
        let rel_path = parts[2..].join("/");
        let file = make_media_file((*file_name).to_string(), rel_path, size_bytes);
        acc.seasons
            .entry(parts[1].to_string())
            .or_default()
            .push(file);
        return;
    }

    let rel_path = if parts.len() == 1 {
        (*file_name).to_string()
    } else {
        parts[1..].join("/")
    };
    acc.flat_files.push(make_media_file(
        (*file_name).to_string(),
        rel_path,
        size_bytes,
    ));
}

fn make_media_file(name: String, rel_path: String, size_bytes: u64) -> MediaFile {
    MediaFile {
        name,
        rel_path,
        size_bytes,
        exists_in_other: false,
        is_selected: false,
    }
}

fn build_media_item(
    remote_dir: &str,
    cat: MediaCategory,
    title: String,
    mut acc: ItemAcc,
) -> MediaItem {
    let remote_path = format!("{remote_dir}/{title}");
    acc.flat_files.sort_by_key(|f| f.name.to_lowercase());
    let flat_size: u64 = acc.flat_files.iter().map(|f| f.size_bytes).sum();

    if cat == MediaCategory::Movie || acc.seasons.is_empty() {
        return MediaItem {
            title,
            category: cat,
            size_bytes: flat_size,
            is_watched: false,
            local_path: None,
            remote_path,
            seasons: Vec::new(),
            files: acc.flat_files,
            sync_status: SyncStatus::default(),
        };
    }

    let mut seasons: Vec<MediaSeason> = acc
        .seasons
        .into_iter()
        .map(|(season_title, mut files)| {
            files.sort_by_key(|f| f.name.to_lowercase());
            let size_bytes = files.iter().map(|f| f.size_bytes).sum();
            MediaSeason {
                remote_path: format!("{remote_path}/{season_title}"),
                title: season_title,
                size_bytes,
                local_path: None,
                is_selected: false,
                files,
                sync_status: SyncStatus::default(),
            }
        })
        .collect();
    seasons.sort_by_key(|s| s.title.to_lowercase());
    let season_size: u64 = seasons.iter().map(|s| s.size_bytes).sum();

    MediaItem {
        title,
        category: cat,
        size_bytes: season_size + flat_size,
        is_watched: false,
        local_path: None,
        remote_path,
        seasons,
        files: acc.flat_files,
        sync_status: SyncStatus::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_movie_sizes_and_ignores_hidden_files() -> Result<(), String> {
        let json = r#"[
            {"Path": "Article 370 (2024)/Article 370 (2024).mkv", "Size": 2147483648},
            {"Path": "Article 370 (2024)/.hidden", "Size": 50},
            {"Path": "Solo.mkv", "Size": 1000}
        ]"#;
        let items = parse_remote_items("media/movie", MediaCategory::Movie, json)?;
        assert_eq!(items.len(), 2);

        let article = items
            .iter()
            .find(|i| i.title == "Article 370 (2024)")
            .ok_or("missing Article 370")?;
        assert_eq!(article.size_bytes, 2_147_483_648);
        assert_eq!(article.files.len(), 1);
        assert_eq!(article.files[0].rel_path, "Article 370 (2024).mkv");
        assert!(article.seasons.is_empty());

        let solo = items
            .iter()
            .find(|i| i.title == "Solo.mkv")
            .ok_or("missing Solo.mkv")?;
        assert_eq!(solo.size_bytes, 1000);
        Ok(())
    }

    #[test]
    fn groups_show_seasons_and_skips_anime_movie_dir() -> Result<(), String> {
        let json = r#"[
            {"Path": "Heya Camp/Season 01/E01.mkv", "Size": 300},
            {"Path": "Heya Camp/Season 01/E02.mkv", "Size": 700},
            {"Path": "Heya Camp/Season 02/E01.mkv", "Size": 500},
            {"Path": "movie/Kimi no Na wa/file.mkv", "Size": 9000}
        ]"#;
        let items = parse_remote_items("media/anime", MediaCategory::Anime, json)?;
        assert_eq!(items.len(), 1);
        let show = &items[0];
        assert_eq!(show.title, "Heya Camp");
        assert_eq!(show.size_bytes, 1500);
        assert_eq!(show.seasons.len(), 2);
        assert_eq!(show.seasons[0].title, "Season 01");
        assert_eq!(show.seasons[0].size_bytes, 1000);
        assert_eq!(show.seasons[0].files.len(), 2);
        assert_eq!(show.seasons[0].files[0].rel_path, "E01.mkv");
        assert_eq!(show.seasons[1].title, "Season 02");
        assert_eq!(show.seasons[1].size_bytes, 500);
        Ok(())
    }
}
