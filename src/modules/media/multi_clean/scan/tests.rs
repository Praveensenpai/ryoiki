use super::*;

#[test]
fn parse_media_rel_normalizes_movie_and_movies() {
    let local = parse_media_rel("movies/Epic (2025)/Epic (2025) [Multi] [1080p].mkv");
    let drive = parse_media_rel("movie/Epic (2025)/Epic (2025) [Hindi] [1080p].mkv");
    assert_eq!(
        local.map(|(c, t, s, _)| (c, t, s)),
        drive.map(|(c, t, s, _)| (c, t, s))
    );
}

#[test]
fn parse_media_rel_handles_shows_and_anime_movies() {
    let show = parse_media_rel("shows/Special Ops/Season 01/Special Ops - S01E01 [Multi].mkv");
    assert_eq!(
        show.map(|(c, t, s, _)| (c, t, s)),
        Some((
            MediaCategory::Show,
            "Special Ops".to_string(),
            Some("Season 01".to_string())
        ))
    );
    let anime = parse_media_rel("anime/movie/Akira (1988)/Akira (1988) [Multi].mkv");
    assert_eq!(
        anime.map(|(c, t, s, _)| (c, t, s)),
        Some((MediaCategory::Anime, "Akira (1988)".to_string(), None))
    );
}

#[test]
fn build_scan_output_classifies_safe_other_and_missing() {
    let raw = vec![
        RawEntry {
            origin: Origin::Local,
            category: MediaCategory::Show,
            group_title: "Special Ops".into(),
            season: Some("Season 01".into()),
            file_name: "Special Ops - S01E01 [Multi] [1080p].mkv".into(),
            size_bytes: 100,
            local_path: Some(PathBuf::from("/tmp/s1e1-multi.mkv")),
            remote_rel: None,
        },
        RawEntry {
            origin: Origin::Local,
            category: MediaCategory::Show,
            group_title: "Special Ops".into(),
            season: Some("Season 01".into()),
            file_name: "Special Ops - S01E01 [Hindi] [1080p].mkv".into(),
            size_bytes: 80,
            local_path: Some(PathBuf::from("/tmp/s1e1-hi.mkv")),
            remote_rel: None,
        },
        RawEntry {
            origin: Origin::Drive,
            category: MediaCategory::Show,
            group_title: "Special Ops".into(),
            season: Some("Season 01".into()),
            file_name: "Special Ops - S01E02 [Multi] [1080p].mkv".into(),
            size_bytes: 120,
            local_path: None,
            remote_rel: Some("media/shows/Special Ops/Season 01/s1e2-multi.mkv".into()),
        },
        RawEntry {
            origin: Origin::Local,
            category: MediaCategory::Show,
            group_title: "Special Ops".into(),
            season: Some("Season 01".into()),
            file_name: "Special Ops - S01E02 [Hindi] [1080p].mkv".into(),
            size_bytes: 90,
            local_path: Some(PathBuf::from("/tmp/s1e2-hi.mkv")),
            remote_rel: None,
        },
        RawEntry {
            origin: Origin::Drive,
            category: MediaCategory::Show,
            group_title: "Solo".into(),
            season: Some("Season 01".into()),
            file_name: "Solo - S01E01 [Multi] [1080p].mkv".into(),
            size_bytes: 50,
            local_path: None,
            remote_rel: Some("media/shows/Solo/Season 01/solo.mkv".into()),
        },
    ];

    let out = build_scan_output(raw);
    assert_eq!(out.groups.len(), 2);
    assert_eq!(out.files.len(), 3);
    let ep1 = out
        .files
        .iter()
        .find(|f| f.file_name.contains("S01E01") && f.group_title == "Special Ops");
    assert_eq!(ep1.map(|f| f.status), Some(OrigStatus::Safe));
    let ep2 = out.files.iter().find(|f| f.file_name.contains("S01E02"));
    assert_eq!(ep2.map(|f| f.status), Some(OrigStatus::OtherSide));
    let solo = out.files.iter().find(|f| f.group_title == "Solo");
    assert_eq!(solo.map(|f| f.status), Some(OrigStatus::Missing));
}

#[test]
fn parse_rclone_lsjson_filters_videos_only() -> Result<(), String> {
    let sample = r#"[
        {"Path": "shows/A/Season 01/A - S01E01 [Multi] [1080p].mkv", "Size": 1024},
        {"Path": "shows/A/Season 01/A - S01E01 [Hindi] [1080p].srt", "Size": 12}
    ]"#;
    let parsed = parse_rclone_lsjson(sample)?;
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].size_bytes, 1024);
    assert_eq!(parsed[0].origin, Origin::Drive);
    Ok(())
}
