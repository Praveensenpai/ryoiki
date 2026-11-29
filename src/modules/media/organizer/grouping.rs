use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Directory names that describe a structural subfolder of a release rather
/// than a separate series. Videos inside them belong to their parent series.
pub fn is_structural_dir(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.starts_with("season")
        || matches!(
            lower.as_str(),
            "extra"
                | "extras"
                | "special"
                | "specials"
                | "sp"
                | "menu"
                | "menus"
                | "ncop"
                | "nced"
                | "scan"
                | "scans"
                | "bonus"
                | "creditless"
                | "ost"
                | "soundtrack"
                | "cm"
                | "cms"
                | "pv"
                | "pvs"
                | "trailer"
                | "trailers"
                | "teaser"
                | "teasers"
        )
}

/// Resolves the series directory a video belongs to.
///
/// The series directory is the top-level folder directly under the release root,
/// or the release root itself. Structural subfolders (`EXTRA`, `Specials`,
/// `Season N`) do not start a new series: videos inside them stay with their
/// parent, so an abbreviated filename cannot spawn a phantom sibling show.
fn series_dir_for(target: &Path, file: &Path) -> PathBuf {
    let fallback = || file.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(rel) = file.strip_prefix(target) else {
        return fallback();
    };
    let mut comps = rel.components();
    let Some(first) = comps.next() else {
        return target.to_path_buf();
    };
    if comps.next().is_none() {
        return target.to_path_buf();
    }
    let name = first.as_os_str().to_string_lossy();
    if is_structural_dir(&name) {
        target.to_path_buf()
    } else {
        target.join(first.as_os_str())
    }
}

/// Groups video files by the series they belong to.
///
/// Distinct series (a show and its spin-off) end up in separate groups so they
/// are classified in separate AI batches. A flat torrent, and a series with
/// structural subfolders, collapse into a single group.
pub fn group_videos_by_series(
    target: &Path,
    files: Vec<PathBuf>,
) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut groups: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for file in files {
        let key = series_dir_for(target, &file);
        groups.entry(key).or_default().push(file);
    }
    groups
}
