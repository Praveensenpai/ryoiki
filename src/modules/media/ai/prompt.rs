use super::super::probe::MediaProbe;
use std::fmt::Write;

#[must_use]
pub fn build_single_prompt(raw_name: &str, probe: Option<&MediaProbe>) -> String {
    let probe_context = format_probe_context(probe);
    format!(
        "You are an expert media organizer for Jellyfin and AniList/MAL-style anime libraries. Given this messy torrent/file name:\n\
        \"{raw_name}\"\n\
        {probe_context}\
        CRITICAL INSTRUCTIONS:\n\
        1. Identify remakes/versions: If multiple movies exist with this title, use audio language and duration to identify the EXACT film version.\n\
        2. Release Year is MANDATORY for movies: Provide 4-digit release year for movies in 'year' and in 'clean_name' (e.g. \"Title (YEAR) [Language] [1080p].ext\").\n\
        3. Anime classification: If Japanese anime, animation, OVA, or anime movie, classify 'media_type' as \"anime\".\n\
        4. Clean title: Strip release groups, websites, resolution, and year from 'title' and 'franchise'.\n\
        5. Anime entry-based structure (NO Season 00 / Season 01 folders for anime):\n\
           - For \"anime\", set 'title' to the EXACT AniList/MAL entry title (e.g. \"K-ON!\", \"K-ON!!\", \"K-ON!: Ura-On!\", \"K-ON!!: Ura-On!!\", \"K-ON!: Live House!\", \"K-ON!!: Keikaku!\", \"K-ON! Movie\", \"Non Non Biyori Repeat\").\n\
           - Set 'franchise' to the canonical parent franchise folder name so related entries group together (e.g. \"K-ON!\" for \"K-ON!\", \"K-ON!!\", \"K-ON!: Ura-On!\", \"K-ON!!: Ura-On!!\", \"K-ON!: Live House!\", \"K-ON!!: Keikaku!\", \"K-ON! Movie\"; \"Non Non Biyori\" for \"Non Non Biyori Repeat\").\n\
           - Regular anime episodes: set 'is_extra': false, 'season': 1, 'episode': sequential 1..N, and 'clean_name': \"<Entry Title> - E01 [Language] [1080p].ext\". NEVER put S01E01, S02E01, or S00E01 in anime 'clean_name' (even when 'season': 1 or the input filename has S01E##), because Jellyfin parses S01 and creates a duplicate empty \"Season 1\" card alongside the entry folder.\n\
           - Post-finale BD OVAs: BD releases often number OVA episodes directly after the TV broadcast count (e.g. K-ON! TV has 13 eps so ep 14 is \"K-ON!: Live House!\"; K-ON!! TV has 26 eps so ep 27 is \"K-ON!!: Keikaku!\"). Split those into their own OVA entry ('is_extra': false, 'episode': 1, 'season': 1).\n\
           - Named & numbered special short series (e.g. \"Ura-On!\", \"Ura-On!!\", \"Original B Side Theater\", or 2-5 min SP01-SP09 / Extra / S00 shorts belonging to an AniList/MAL SPECIAL entry): set 'is_extra': false, 'title' = the special entry title (e.g. \"K-ON!!: Ura-On!!\"), 'franchise' = parent franchise, 'season': 1, 'episode': sequential 1..N, and 'clean_name': \"<Entry Title> - E01 [Language] [1080p].ext\" (or \"<Entry Title> (YEAR) [Language] [1080p].ext\" for anime movies). NEVER put AniList/MAL special/OVA entries into Extras or Season 00.\n\
           - Only true non-entry BD/DVD bonus clips (NCOP, NCED, Menu, PV, CM, Trailer, Teaser, Scan, Cast Interview, Making Of) get 'is_extra': true, 'season': 0, 'title' = parent franchise name, and 'clean_name': \"<Franchise> - Extra Name [Language] [1080p].ext\".\n\
        6. Regular TV shows ('media_type': \"show\"): Keep 'franchise': null, group all seasons under the canonical show 'title', use 'season': 0 and 'is_extra': true for specials/extras with descriptive 'clean_name' (e.g. \"Title - S00E01 - Extra Name [Language] [1080p].ext\"), and \"Title - S01E01 [Language] [1080p].ext\" for episodes.\n\
        7. Distinct series must stay separate: Spin-offs, companion shorts, and bundled sibling series are NOT seasons of the main show. Keep their own 'title' (e.g. \"Room Camp\" is separate from \"Laid-Back Camp\"; \"Heya Camp\" is separate from \"Yuru Camp\"). NEVER relabel a spin-off's episodes as the parent show's season.\n\
        \n\
        Parse and return JSON with keys:\n\
        - media_type: \"movie\", \"show\", or \"anime\"\n\
        - title: exact AniList/MAL entry title (for anime) or clean show/movie title\n\
        - franchise: parent franchise folder name for anime (e.g. \"K-ON!\") or null\n\
        - year: integer release year (e.g. 2013) or null\n\
        - season: integer season number or null (for show use 0 for specials; for anime use 1 for series/OVA/special entries, null for movies, 0 only for non-entry BD bonus extras)\n\
        - episode: integer episode number or null\n\
        - resolution: string e.g. \"1080p\", \"2160p\", \"720p\" or null\n\
        - language: string primary audio language capitalized (e.g. \"Malayalam\", \"Japanese\", \"English\", \"Tamil\", \"Hindi\", \"Multi\") or null\n\
        - is_extra: boolean (true ONLY for non-entry BD/DVD bonus extras like NCOP, NCED, Menu, PV, CM, Trailer, Cast Interview; false for regular episodes, OVAs, movies, and named anime special entries like Ura-On! / Ura-On!!)\n\
        - clean_name: formatted filename with original file extension (e.g. \"K-ON! - E01 [Japanese] [1080p].mkv\", \"K-ON!: Ura-On! - E01 - Original B Side Theater 01 [Japanese] [1080p].mkv\", \"Title (2013) [Malayalam] [1080p].mkv\", or \"Show - S01E02 [English] [1080p].mkv\")"
    )
}

#[must_use]
pub fn build_batch_prompt_with_probes(
    items: &[(&str, Option<&MediaProbe>)],
    series_context: Option<&str>,
) -> String {
    let rep_probe = items.iter().find_map(|(_, p)| *p);
    let probe_context = format_probe_context(rep_probe);
    let context_block = series_context.map_or_else(String::new, |name| {
        format!(
            "\nThis batch comes from the release folder \"{name}\". If a filename uses an \
            abbreviated or alternate title, it still belongs to the franchise/series \"{name}\" \
            unless the name clearly names a different show.\n"
        )
    });
    let mut files_list = String::new();
    for (i, (name, probe)) in items.iter().enumerate() {
        let probe_tag = format_item_probe_tag(*probe);
        let _ = writeln!(files_list, "{}. \"{name}\"{probe_tag}", i + 1);
    }

    format!(
        "You are an expert media organizer for Jellyfin and AniList/MAL-style anime libraries. Classify this BATCH of files from the SAME release/franchise:\n\
        {files_list}\n\
        {context_block}\
        {probe_context}\
        CRITICAL INSTRUCTIONS:\n\
        1. Keep 'media_type' and 'language' consistent across related files.\n\
           - For \"anime\": set 'franchise' consistently to the canonical parent franchise name (e.g. \"K-ON!\", \"Non Non Biyori\") across all entries, while setting each file's 'title' to its EXACT AniList/MAL entry title (e.g. \"K-ON!\", \"K-ON!!\", \"K-ON!: Ura-On!\", \"K-ON!!: Ura-On!!\", \"K-ON!: Live House!\", \"K-ON!!: Keikaku!\", \"K-ON! Movie\", \"Non Non Biyori Repeat\"). NEVER collapse anime sequels, OVAs, or named specials into Season 00 / Season 02!\n\
           - For \"show\": keep 'franchise': null and unify 'title' across all seasons.\n\
        1b. Distinct series must stay separate: Spin-offs, companion shorts, and bundled sibling series are NOT seasons of the main show. Keep their own 'title' (e.g. \"Room Camp\" separate from \"Laid-Back Camp\"; \"Heya Camp\" separate from \"Yuru Camp\") and their own episode numbering. NEVER relabel a spin-off's episodes as the parent show's season.\n\
        2. Check canonical TV episode counts & per-file durations: BD releases often number post-finale OVAs right after the TV count (e.g. K-ON! TV=13 eps -> ep 14 is \"K-ON!: Live House!\"; K-ON!! TV=26 eps -> ep 27 is \"K-ON!!: Keikaku!\"). Split those post-finale ~23m OVAs into their own OVA entry ('is_extra': false, 'episode': 1, 'season': 1).\n\
        3. Named & numbered anime OVAs, Specials, and Movies (including 2-5 min SP01-SP09 / Extra / S00 shorts that correspond to an AniList/MAL SPECIAL entry like \"K-ON!: Ura-On!\" or \"K-ON!!: Ura-On!!\"):\n\
           - Set 'is_extra': false, 'title': the exact AniList/MAL entry title (e.g. \"K-ON!!: Ura-On!!\", \"K-ON!!: Keikaku!\"), 'franchise': parent franchise (e.g. \"K-ON!\"), 'season': 1 (or null for movies), and sequential 'episode': 1..N.\n\
           - Use clean_name: \"<Entry Title> - E01 [Language] [Resolution].ext\" (or \"<Entry Title> - E01 - <Subtitle> [Language] [Resolution].ext\" for named special shorts, or \"<Entry Title> (YEAR) [Language] [Resolution].ext\" for movies).\n\
        4. True non-entry BD/DVD bonus extras ONLY (NCOP, NCED, Menus, PVs, CMs, Trailers, Teasers, Scans, Cast Interviews, Making Of):\n\
           - Set 'is_extra': true, 'season': 0, and assign distinct 'episode' numbers.\n\
           - For anime bonus extras, set 'title' and 'franchise' to the parent franchise and use unique clean_name: \"<Franchise> - <Extra Name> [Language] [Resolution].ext\".\n\
           - For TV show specials, use clean_name: \"Title - S00E01 - <Extra Name> [Language] [Resolution].ext\". NEVER give different bonus files identical clean_name!\n\
        5. Regular episodes: for anime use \"<Entry Title> - E01 [Language] [Resolution].ext\" — NEVER put S01E01, S02E01, or S00E01 in anime clean_name (even when 'season': 1 or input files contain S01E##, as Jellyfin creates an extra empty \"Season 1\" card alongside the entry folder); for TV shows use \"Title - S01E01 [Language] [Resolution].ext\".\n\
        6. Return a JSON ARRAY of objects, one for each input file in order (use the exact filename inside quotes as \"raw_name\", without the duration tag):\n\
        [\n\
          {{\n\
            \"raw_name\": \"exact input filename\",\n\
            \"media_type\": \"movie\" | \"show\" | \"anime\",\n\
            \"title\": \"Exact Entry Title\",\n\
            \"franchise\": \"Parent Franchise\" or null,\n\
            \"year\": integer or null,\n\
            \"season\": integer or null,\n\
            \"episode\": integer or null,\n\
            \"resolution\": \"1080p\" or null,\n\
            \"language\": \"Japanese\" or null,\n\
            \"is_extra\": boolean,\n\
            \"clean_name\": \"K-ON! - E01 [Japanese] [1080p].mkv\"\n\
          }}\n\
        ]"
    )
}

fn format_item_probe_tag(probe: Option<&MediaProbe>) -> String {
    let Some(p) = probe else {
        return String::new();
    };
    let mut parts = Vec::new();
    if let Some(mins) = p.duration_mins {
        parts.push(format!("~{mins}m"));
    }
    if let Some(lang) = &p.primary_language {
        parts.push(lang.clone());
    }
    if let Some(res) = &p.resolution {
        parts.push(res.clone());
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

#[must_use]
pub fn format_probe_context(probe: Option<&MediaProbe>) -> String {
    let Some(p) = probe else {
        return String::new();
    };

    let mut details = Vec::new();
    if let Some(mins) = p.duration_mins {
        details.push(format!("Exact media duration: ~{mins} minutes"));
    }
    if !p.audio_languages.is_empty() {
        details.push(format!(
            "Audio language tracks detected: {}",
            p.audio_languages.join(", ")
        ));
    }
    if let Some(res) = &p.resolution {
        details.push(format!("Detected stream resolution: {res}"));
    }

    if details.is_empty() {
        String::new()
    } else {
        format!(
            "\nPhysical media file stream probe:\n{}\n\n",
            details
                .iter()
                .map(|d| format!("- {d}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_batch_prompt(
        raw_names: &[&str],
        probe: Option<&MediaProbe>,
        series_context: Option<&str>,
    ) -> String {
        let items: Vec<(&str, Option<&MediaProbe>)> =
            raw_names.iter().map(|&n| (n, probe)).collect();
        build_batch_prompt_with_probes(&items, series_context)
    }

    #[test]
    fn test_batch_prompt_includes_series_context() {
        let names = ["[Moozzi2] Kurukuru Shuffle! [SP01] NCOP.mkv"];
        let prompt = build_batch_prompt(&names, None, Some("Onegai My Melody Kurukuru Shuffle!"));
        assert!(prompt.contains("Onegai My Melody Kurukuru Shuffle!"));
        assert!(prompt.contains("release folder"));
    }

    #[test]
    fn test_batch_prompt_without_context_has_no_context_block() {
        let names = ["Show - 01.mkv"];
        let prompt = build_batch_prompt(&names, None, None);
        assert!(!prompt.contains("release folder"));
        assert!(prompt.contains("Show - 01.mkv"));
    }

    #[test]
    fn test_single_prompt_forbids_merging_spin_offs() {
        let prompt = build_single_prompt("Room Camp - 01.mkv", None);
        assert!(prompt.contains("Distinct series must stay separate"));
    }

    #[test]
    fn test_prompts_enforce_anilist_entry_folders_over_season_zero() {
        let single = build_single_prompt("K-ON! - Ura-On! 01.mkv", None);
        assert!(single.contains("K-ON!: Ura-On!"));
        assert!(single.contains("NO Season 00 / Season 01 folders for anime"));
        assert!(single.contains("franchise:"));

        let batch = build_batch_prompt(&["K-ON! - Ura-On! 01.mkv"], None, Some("K-ON!"));
        assert!(batch.contains("K-ON!: Ura-On!"));
        assert!(batch.contains("NEVER collapse anime sequels, OVAs, or named specials"));
    }

    #[test]
    fn test_prompts_forbid_season_prefix_in_anime_clean_name() {
        let single = build_single_prompt("K-ON! - S01E01 [1080p].mkv", None);
        assert!(single.contains("NEVER put S01E01, S02E01, or S00E01 in anime 'clean_name'"));
        assert!(single.contains("<Entry Title> - E01"));

        let batch = build_batch_prompt(&["K-ON! - S01E01 [1080p].mkv"], None, Some("K-ON!"));
        assert!(batch.contains("NEVER put S01E01, S02E01, or S00E01 in anime clean_name"));
        assert!(batch.contains("<Entry Title> - E01"));
    }
}
