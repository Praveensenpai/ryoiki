//! Subtitle stream probing and lossless removal of non-English / non-`und` tracks.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitlePlan {
    pub total: usize,
    pub kept_indices: Vec<u32>,
}

impl SubtitlePlan {
    #[must_use]
    pub fn needs_strip(&self) -> bool {
        self.total > self.kept_indices.len()
    }
}

#[derive(Debug, Deserialize, Default)]
struct FfprobeSubOutput {
    #[serde(default)]
    streams: Vec<FfprobeSubStream>,
}

#[derive(Debug, Deserialize, Default)]
struct FfprobeSubStream {
    index: Option<u32>,
    tags: Option<FfprobeSubTags>,
}

#[derive(Debug, Deserialize, Default)]
struct FfprobeSubTags {
    language: Option<String>,
}

/// Keeps English (`eng`, `en`, `english`), `und`, and untagged subtitle streams.
#[must_use]
pub fn is_kept_subtitle_language(tag: Option<&str>) -> bool {
    let Some(raw) = tag else {
        return true;
    };
    let lower = raw.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower == "und"
        || lower == "eng"
        || lower == "en"
        || lower == "english"
        || lower.starts_with("en-")
        || lower.starts_with("en_")
        || lower.starts_with("eng-")
}

/// Parses `ffprobe -select_streams s` JSON into a [`SubtitlePlan`].
#[must_use]
pub fn parse_subtitle_plan(raw_json: &[u8]) -> Option<SubtitlePlan> {
    let parsed: FfprobeSubOutput = serde_json::from_slice(raw_json).ok()?;
    let mut total = 0usize;
    let mut kept_indices = Vec::new();
    for stream in parsed.streams {
        let Some(index) = stream.index else {
            continue;
        };
        total += 1;
        let lang = stream.tags.as_ref().and_then(|t| t.language.as_deref());
        if is_kept_subtitle_language(lang) {
            kept_indices.push(index);
        }
    }
    Some(SubtitlePlan {
        total,
        kept_indices,
    })
}

/// Probes subtitle streams in `path` via `ffprobe`.
#[must_use]
pub fn probe_subtitle_plan(path: &Path) -> Option<SubtitlePlan> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "s",
            "-show_entries",
            "stream=index:stream_tags=language",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_subtitle_plan(&output.stdout)
}

/// Strips non-English / non-`und` subtitle streams from `path` in place.
///
/// Returns `Ok(true)` if the file was remuxed, `Ok(false)` when all subtitle
/// streams were already kept (or none exist).
pub fn strip_unwanted_subtitles(path: &Path) -> Result<bool> {
    let Some(plan) = probe_subtitle_plan(path) else {
        return Ok(false);
    };
    if !plan.needs_strip() {
        return Ok(false);
    }

    let parent = path.parent().context("media file has no parent dir")?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("media file has no name")?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("mkv");
    let temp = parent.join(format!(".{name}.sub_tmp.{ext}"));

    run_subtitle_ffmpeg(path, &plan.kept_indices, &temp)?;

    if let Err(err) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(err).context("Failed to replace media file after subtitle strip");
    }
    Ok(true)
}

fn run_subtitle_ffmpeg(input: &Path, kept_sub_indices: &[u32], temp: &Path) -> Result<()> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-v", "error", "-i"])
        .arg(input)
        .args(["-map", "0:v?", "-map", "0:a?"]);
    for &idx in kept_sub_indices {
        cmd.args(["-map", &format!("0:{idx}")]);
    }
    let status = cmd
        .args(["-map", "0:t?", "-c", "copy"])
        .arg(temp)
        .status()
        .context("Failed to spawn ffmpeg for subtitle stripping")?;

    if !status.success() {
        let _ = std::fs::remove_file(temp);
        anyhow::bail!("ffmpeg subtitle strip failed for {}", input.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_is_kept_subtitle_language() {
        for kept in [
            None,
            Some(""),
            Some("  "),
            Some("und"),
            Some("UND"),
            Some("eng"),
            Some("ENG"),
            Some("en"),
            Some("English"),
            Some("en-US"),
            Some("en_GB"),
        ] {
            assert!(is_kept_subtitle_language(kept), "{kept:?} should be kept");
        }
        for dropped in [
            Some("spa"),
            Some("fre"),
            Some("jpn"),
            Some("chi"),
            Some("ara"),
            Some("hin"),
            Some("tam"),
        ] {
            assert!(
                !is_kept_subtitle_language(dropped),
                "{dropped:?} should be dropped"
            );
        }
    }

    #[test]
    fn test_parse_subtitle_plan_filters_non_english() {
        let json = br#"{
            "streams": [
                { "index": 2, "tags": { "language": "eng" } },
                { "index": 3, "tags": { "language": "spa" } },
                { "index": 4, "tags": { "language": "und" } },
                { "index": 5 },
                { "index": 6, "tags": { "language": "jpn" } }
            ]
        }"#;
        let plan = parse_subtitle_plan(json).unwrap_or(SubtitlePlan {
            total: 0,
            kept_indices: Vec::new(),
        });
        assert_eq!(plan.total, 5);
        assert_eq!(plan.kept_indices, vec![2, 4, 5]);
        assert!(plan.needs_strip());
    }

    #[test]
    fn test_parse_subtitle_plan_noop_when_all_kept() {
        let json = br#"{
            "streams": [
                { "index": 2, "tags": { "language": "eng" } },
                { "index": 3, "tags": { "language": "und" } }
            ]
        }"#;
        let plan = parse_subtitle_plan(json).unwrap_or(SubtitlePlan {
            total: 0,
            kept_indices: Vec::new(),
        });
        assert!(!plan.needs_strip());
    }

    fn work_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ryoiki-subs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn make_sub_fixture(dir: &Path, name: &str, langs: &[Option<&str>]) -> Option<PathBuf> {
        let srt = dir.join("sample.srt");
        std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:00,500\nhello\n").ok()?;
        let out = dir.join(name);

        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=128x72:rate=5",
        ]);
        for _ in langs {
            cmd.args(["-i"]).arg(&srt);
        }
        cmd.args(["-map", "0:v"]);
        for i in 0..langs.len() {
            cmd.args(["-map", &format!("{}:s:0", i + 1)]);
        }
        for (i, lang) in langs.iter().enumerate() {
            if let Some(code) = lang {
                cmd.args([&format!("-metadata:s:s:{i}"), &format!("language={code}")]);
            }
        }
        let status = cmd
            .args(["-c:v", "mpeg4", "-c:s", "srt", "-shortest"])
            .arg(&out)
            .status()
            .ok()?;
        status.success().then_some(out)
    }

    #[test]
    fn test_strip_unwanted_subtitles_keeps_eng_und_untagged_live() {
        let dir = work_dir("mixed");
        let Some(mkv) = make_sub_fixture(
            &dir,
            "movie.mkv",
            &[Some("eng"), Some("spa"), Some("und"), None, Some("jpn")],
        ) else {
            return;
        };

        let changed = strip_unwanted_subtitles(&mkv)
            .unwrap_or_else(|e| panic!("strip_unwanted_subtitles failed: {e}"));
        assert!(changed);

        let after = probe_subtitle_plan(&mkv).unwrap_or(SubtitlePlan {
            total: 0,
            kept_indices: Vec::new(),
        });
        assert_eq!(after.total, 3);
        assert_eq!(after.kept_indices.len(), 3);
        assert!(!after.needs_strip());

        let changed_again =
            strip_unwanted_subtitles(&mkv).unwrap_or_else(|e| panic!("second pass failed: {e}"));
        assert!(!changed_again, "already-clean file must be a no-op");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_strip_unwanted_subtitles_drops_all_when_none_kept_live() {
        let dir = work_dir("all_dropped");
        let Some(mkv) = make_sub_fixture(&dir, "spa_only.mkv", &[Some("spa"), Some("fre")]) else {
            return;
        };

        let changed = strip_unwanted_subtitles(&mkv)
            .unwrap_or_else(|e| panic!("strip_unwanted_subtitles failed: {e}"));
        assert!(changed);

        let after = probe_subtitle_plan(&mkv).unwrap_or(SubtitlePlan {
            total: 99,
            kept_indices: Vec::new(),
        });
        assert_eq!(after.total, 0);
        assert_eq!(after.kept_indices, Vec::<u32>::new());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
