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
           - For \"anime\", set 'title' to the EXACT AniList/MAL entry title (e.g. \"K-ON!\", \"K-ON!!\", \"K-ON!: Ura-On!\", \"K-ON!: Live House!\", \"K-ON! Movie\", \"Non Non Biyori Repeat\").\n\
           - Set 'franchise' to the canonical parent franchise folder name so related entries group together (e.g. \"K-ON!\" for \"K-ON!\", \"K-ON!!\", \"K-ON!: Ura-On!\", \"K-ON!: Live House!\", \"K-ON! Movie\"; \"Non Non Biyori\" for \"Non Non Biyori Repeat\").\n\
           - Named anime OVAs, Specials, and Movies (such as \"Ura-On!\", \"Live House!\", \"Keikaku!\", \"Original B Side Theater\") are their own AniList/MAL entries: set 'is_extra': false, 'season': 1 (or null for movies), 'episode': sequential 1..N (matching the special's real order, e.g. Theater 02 -> episode 2), and 'clean_name': \"<Entry Title> - E01 [Language] [1080p].ext\" (or \"<Entry Title> - E01 - Original B Side Theater 01 [Language] [1080p].ext\" for named special shorts, or \"<Entry Title> (YEAR) [Language] [1080p].ext\" for anime movies). NEVER put named anime entries into Season 00 or use S00E01.\n\
           - Only non-entry BD/DVD bonus clips (NCOP, NCED, Menu, PV, CM, Trailer, Teaser, Scan, Cast Interview) get 'is_extra': true, 'season': 0, 'title' = parent franchise name, and 'clean_name': \"<Franchise> - Extra Name [Language] [1080p].ext\".\n\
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
        - is_extra: boolean (true ONLY for non-entry BD/DVD bonus extras like NCOP, NCED, Menu, PV, CM, Trailer, Cast Interview; false for regular episodes, OVAs, movies, and named anime special entries like Ura-On!)\n\
        - clean_name: formatted filename with original file extension (e.g. \"K-ON! - E01 [Japanese] [1080p].mkv\", \"K-ON!: Ura-On! - E01 - Original B Side Theater 01 [Japanese] [1080p].mkv\", \"Title (2013) [Malayalam] [1080p].mkv\", or \"Show - S01E02 [English] [1080p].mkv\")"
    )
}

#[must_use]
pub fn build_batch_prompt(
    raw_names: &[&str],
    probe: Option<&MediaProbe>,
    series_context: Option<&str>,
) -> String {
    let probe_context = format_probe_context(probe);
    let context_block = series_context.map_or_else(String::new, |name| {
        format!(
            "\nThis batch comes from the release folder \"{name}\". If a filename uses an \
            abbreviated or alternate title, it still belongs to the franchise/series \"{name}\" \
            unless the name clearly names a different show.\n"
        )
    });
    let mut files_list = String::new();
    for (i, name) in raw_names.iter().enumerate() {
        let _ = writeln!(files_list, "{}. \"{}\"", i + 1, name);
    }

    format!(
        "You are an expert media organizer for Jellyfin and AniList/MAL-style anime libraries. Classify this BATCH of files from the SAME release/franchise:\n\
        {files_list}\n\
        {context_block}\
        {probe_context}\
        CRITICAL INSTRUCTIONS:\n\
        1. Keep 'media_type' and 'language' consistent across related files.\n\
           - For \"anime\": set 'franchise' consistently to the canonical parent franchise name (e.g. \"K-ON!\", \"Non Non Biyori\") across all entries, while setting each file's 'title' to its EXACT AniList/MAL entry title (e.g. \"K-ON!\", \"K-ON!!\", \"K-ON!: Ura-On!\", \"K-ON!: Live House!\", \"K-ON! Movie\", \"Non Non Biyori Repeat\"). NEVER collapse anime sequels, OVAs, or named specials into Season 00 / Season 02!\n\
           - For \"show\": keep 'franchise': null and unify 'title' across all seasons.\n\
        1b. Distinct series must stay separate: Spin-offs, companion shorts, and bundled sibling series are NOT seasons of the main show. Keep their own 'title' (e.g. \"Room Camp\" separate from \"Laid-Back Camp\"; \"Heya Camp\" separate from \"Yuru Camp\") and their own episode numbering. NEVER relabel a spin-off's episodes as the parent show's season.\n\
        2. Deduce episode numbers sequentially within each entry (e.g. Original B Side Theater 01 -> episode 1, Theater 02 -> episode 2; Live House! -> episode 1).\n\
        3. Named anime OVAs, Specials, and Movies (e.g. \"Ura-On!\", \"Live House!\", \"Keikaku!\", \"Original B Side Theater\"):\n\
           - Set 'is_extra': false, 'title': the exact entry title (e.g. \"K-ON!: Ura-On!\", \"K-ON!: Live House!\"), 'franchise': parent franchise (e.g. \"K-ON!\"), 'season': 1 (or null for movies).\n\
           - Use clean_name: \"<Entry Title> - E01 [Language] [Resolution].ext\" (or \"<Entry Title> - E01 - <Subtitle> [Language] [Resolution].ext\" for named special shorts, or \"<Entry Title> (YEAR) [Language] [Resolution].ext\" for movies).\n\
        4. Non-entry BD/DVD bonus extras (NCOP, NCED, Menus, PVs, CMs, Trailers, Teasers, Scans, Cast Interviews):\n\
           - Set 'is_extra': true, 'season': 0, and assign distinct 'episode' numbers.\n\
           - For anime bonus extras, set 'title' and 'franchise' to the parent franchise and use unique clean_name: \"<Franchise> - <Extra Name> [Language] [Resolution].ext\".\n\
           - For TV show specials, use clean_name: \"Title - S00E01 - <Extra Name> [Language] [Resolution].ext\". NEVER give different bonus files identical clean_name!\n\
        5. Regular episodes: for anime use \"<Entry Title> - E01 [Language] [Resolution].ext\"; for TV shows use \"Title - S01E01 [Language] [Resolution].ext\".\n\
        6. Return a JSON ARRAY of objects, one for each input file in order:\n\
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
}
