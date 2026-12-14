use std::path::{Component, Path};

use crate::modules::media::probe::MediaProbe;
use crate::modules::media::{MediaInfo, MediaType};

/// Filename fragments that mark a non-episode anime extra (creditless OP/ED,
/// menus, commercials, bumpers, previews, scans).
const SKIP_MARKERS: [&str; 18] = [
    "ncop",
    "nced",
    "creditless",
    "textless",
    "non-credit",
    "noncredit",
    "tv-cm",
    "tvcm",
    "bd scan",
    "scan",
    "preview",
    "commercial",
    "menu",
    "warning",
    "trailer",
    "teaser",
    "opening",
    "ending",
];

fn has_trailer_dir(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    parent.components().any(|comp| match comp {
        Component::Normal(seg) => seg.to_str().is_some_and(|name| {
            let lower = name.trim().to_ascii_lowercase();
            matches!(
                lower.as_str(),
                "trailer" | "trailers" | "teaser" | "teasers"
            )
        }),
        _ => false,
    })
}

fn has_trailer_token(text: &str) -> bool {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| matches!(token, "trailer" | "trailers" | "teaser" | "teasers"))
}

/// Returns true when a video should be excluded from the Jellyfin library.
///
/// Trailers and teasers are skipped across all media types (movies, shows, and
/// anime), guarded against false positives on real titles such as
/// `Trailer Park Boys`. Creditless openings/endings, menus, commercials,
/// bumpers, previews, and scans are skipped for anime extras.
pub fn is_skippable_extra(info: &MediaInfo, raw_path: &str, probe: Option<&MediaProbe>) -> bool {
    let path = Path::new(raw_path);
    if has_trailer_dir(path) {
        return true;
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(raw_path);
    if has_trailer_token(file_name) {
        let short_non_episode = probe
            .and_then(|p| p.duration_mins)
            .is_some_and(|mins| mins <= 10)
            && info.episode.is_none_or(|e| e == 0);
        if info.is_extra || info.season == Some(0) || short_non_episode {
            return true;
        }
    }

    if !info.is_extra || info.media_type != MediaType::Anime {
        return false;
    }
    let lower = raw_path.to_ascii_lowercase();
    if SKIP_MARKERS.iter().any(|m| lower.contains(m)) {
        return true;
    }
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| matches!(token, "op" | "ed"))
}

/// Returns true if a path matches skippable extra patterns (trailers, teasers,
/// creditless OP/ED, menus, scans, previews) regardless of whether full
/// `MediaInfo` is available.
pub fn is_skippable_extra_name(path: &Path) -> bool {
    if has_trailer_dir(path) {
        return true;
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if SKIP_MARKERS.iter().any(|m| lower.contains(m)) {
        return true;
    }
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| matches!(token, "op" | "ed"))
}

#[cfg(test)]
mod tests {
    use super::{is_skippable_extra, is_skippable_extra_name};
    use crate::modules::media::probe::MediaProbe;
    use crate::modules::media::{ClassificationEngine, MediaInfo, MediaType};
    use std::path::Path;

    fn info(media_type: MediaType, is_extra: bool, raw: &str) -> (MediaInfo, String) {
        (
            MediaInfo {
                media_type,
                title: "Show".to_string(),
                franchise: None,
                year: None,
                season: Some(0),
                episode: Some(1),
                resolution: Some("1080p".to_string()),
                language: Some("Japanese".to_string()),
                clean_name: format!("Show - S00E01 - {raw}.mkv"),
                is_extra,
                engine: ClassificationEngine::Ai,
            },
            raw.to_string(),
        )
    }

    #[test]
    fn test_is_skippable_extra_drops_creditless_and_bumpers() {
        for raw in [
            "[Moozzi2] Show [SP01] NCOP [Kirikirisu]",
            "[Moozzi2] Show [SP02] NCED - 01",
            "[Moozzi2] Show [SP00] Menu",
            "[Moozzi2] Show [SP03] Warning - 01",
            "[Moozzi2] Show [SP07] TV-CM",
            "Show Creditless Opening",
            "Show BD Scans",
        ] {
            let (i, name) = info(MediaType::Anime, true, raw);
            assert!(
                is_skippable_extra(&i, &name, None),
                "{raw} should be skipped"
            );
        }
    }

    #[test]
    fn test_is_skippable_extra_drops_trailers_and_teasers_for_all_types() {
        for media_type in [MediaType::Movie, MediaType::Show, MediaType::Anime] {
            let (trailer, name) = info(media_type, true, "Sample - Official Trailer.mkv");
            assert!(
                is_skippable_extra(&trailer, &name, None),
                "trailer should be skipped for {media_type:?}"
            );

            let (teaser, name) = info(media_type, true, "Sample - Teaser 01.mp4");
            assert!(
                is_skippable_extra(&teaser, &name, None),
                "teaser should be skipped for {media_type:?}"
            );
        }

        let (dir_trailer, _) = info(MediaType::Movie, false, "/torrents/Movie/Trailers/clip.mkv");
        assert!(is_skippable_extra(
            &dir_trailer,
            "/torrents/Movie/Trailers/clip.mkv",
            None
        ));

        let short_probe = MediaProbe {
            duration_mins: Some(2),
            ..Default::default()
        };
        let mut unlabeled_trailer = info(MediaType::Movie, false, "Movie.2024.Trailer.mkv").0;
        unlabeled_trailer.season = None;
        unlabeled_trailer.episode = None;
        assert!(is_skippable_extra(
            &unlabeled_trailer,
            "Movie.2024.Trailer.mkv",
            Some(&short_probe)
        ));
    }

    #[test]
    fn test_is_skippable_extra_keeps_real_episodes_ovas_and_non_trailer_extras() {
        let (episode, name) = info(MediaType::Anime, false, "Show - 01");
        assert!(
            !is_skippable_extra(&episode, &name, None),
            "main episode kept"
        );

        let (ova, name) = info(MediaType::Anime, true, "Show OVA - 01");
        assert!(!is_skippable_extra(&ova, &name, None), "real OVA kept");

        let (movie_featurette, name) = info(MediaType::Movie, true, "Show Deleted Scenes");
        assert!(
            !is_skippable_extra(&movie_featurette, &name, None),
            "non-trailer movie extras untouched"
        );

        let mut trailer_park_boys =
            info(MediaType::Show, false, "Trailer Park Boys - S01E01.mkv").0;
        trailer_park_boys.season = Some(1);
        trailer_park_boys.episode = Some(1);
        let long_probe = MediaProbe {
            duration_mins: Some(22),
            ..Default::default()
        };
        assert!(
            !is_skippable_extra(
                &trailer_park_boys,
                "Trailer Park Boys - S01E01.mkv",
                Some(&long_probe)
            ),
            "real show containing Trailer in title must be kept"
        );

        // Gated on is_extra for non-trailer anime markers.
        let (not_extra, name) = info(MediaType::Anime, false, "Show NCOP");
        assert!(
            !is_skippable_extra(&not_extra, &name, None),
            "must require is_extra"
        );
    }

    #[test]
    fn test_is_skippable_extra_name_recognizes_trailer_folders() {
        assert!(is_skippable_extra_name(Path::new(
            "/torrents/Movie (2024)/Trailers/clip01.mkv"
        )));
        assert!(is_skippable_extra_name(Path::new(
            "/torrents/Show/Teasers/promo.mp4"
        )));
        assert!(!is_skippable_extra_name(Path::new(
            "/torrents/Movie (2024)/Movie.2024.1080p.mkv"
        )));
    }
}
