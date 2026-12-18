//! Data structures for `[Multi]` audio cleanup across SSD and Google Drive.

use std::path::PathBuf;

use crate::modules::media::transfer::MediaCategory;

/// Storage backend where a media file lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Origin {
    Local,
    Drive,
}

impl Origin {
    #[must_use]
    pub fn badge(self) -> &'static str {
        match self {
            Self::Local => "SSD",
            Self::Drive => "DRV",
        }
    }
}

/// Whether a single-language original/sibling copy exists for a `[Multi]` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigStatus {
    /// A single-language sibling exists on the same storage backend.
    Safe,
    /// A single-language sibling exists only on the opposite backend.
    OtherSide,
    /// No single-language sibling exists on either SSD or Google Drive.
    Missing,
}

impl OrigStatus {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Safe => "OK",
            Self::OtherSide => "OTHER",
            Self::Missing => "NO ORIG",
        }
    }
}

/// Source tab filter in the interactive picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiScope {
    Both,
    Local,
    Drive,
}

impl MultiScope {
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Both => Self::Local,
            Self::Local => Self::Drive,
            Self::Drive => Self::Both,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "Both",
            Self::Local => "Local",
            Self::Drive => "Drive",
        }
    }

    #[must_use]
    pub fn includes(self, origin: Origin) -> bool {
        match self {
            Self::Both => true,
            Self::Local => origin == Origin::Local,
            Self::Drive => origin == Origin::Drive,
        }
    }
}

/// Original-availability filter in the interactive picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    SafeOnly,
    NoOriginal,
}

impl StatusFilter {
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::SafeOnly,
            Self::SafeOnly => Self::NoOriginal,
            Self::NoOriginal => Self::All,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::SafeOnly => "Safe Only",
            Self::NoOriginal => "No Orig",
        }
    }

    #[must_use]
    pub fn matches(self, status: OrigStatus) -> bool {
        match self {
            Self::All => true,
            Self::SafeOnly => status == OrigStatus::Safe,
            Self::NoOriginal => status == OrigStatus::Missing,
        }
    }
}

/// Single-language sibling file matching a `[Multi]` file's key.
#[derive(Debug, Clone)]
pub struct SiblingInfo {
    pub lang: String,
    pub size_bytes: u64,
    pub origin: Origin,
}

/// One discovered `[Multi]` file with sibling/decision metadata.
#[derive(Debug, Clone)]
pub struct MultiFile {
    pub id: String,
    pub file_name: String,
    pub category: MediaCategory,
    pub group_title: String,
    pub season: Option<String>,
    pub origin: Origin,
    pub local_path: Option<PathBuf>,
    pub remote_rel: Option<String>,
    pub size_bytes: u64,
    pub status: OrigStatus,
    pub siblings: Vec<SiblingInfo>,
    pub decided_lang: Option<String>,
    pub recommended_lang: Option<String>,
    pub selected: bool,
    pub probed_tracks: Option<Vec<String>>,
}

impl MultiFile {
    #[must_use]
    pub fn matching_sibling_summary(&self) -> String {
        if self.siblings.is_empty() {
            return "MISSING".to_string();
        }
        let same_side: Vec<&SiblingInfo> = self
            .siblings
            .iter()
            .filter(|s| s.origin == self.origin)
            .collect();
        let chosen = if same_side.is_empty() {
            self.siblings.first()
        } else {
            same_side.first().copied()
        };
        let Some(sib) = chosen else {
            return "MISSING".to_string();
        };
        let extra = self.siblings.len().saturating_sub(1);
        let size = crate::modules::media::disk::format_bytes(sib.size_bytes);
        let loc_tag = if sib.origin == self.origin {
            ""
        } else {
            match sib.origin {
                Origin::Local => " @SSD",
                Origin::Drive => " @DRV",
            }
        };
        if extra > 0 {
            format!("[{}] ({size}){loc_tag} +{extra}", sib.lang)
        } else {
            format!("[{}] ({size}){loc_tag}", sib.lang)
        }
    }

    #[must_use]
    pub fn hint_label(&self) -> Option<String> {
        if let Some(lang) = &self.decided_lang {
            return Some(format!("decided:{lang}"));
        }
        self.recommended_lang
            .as_ref()
            .map(|lang| format!("ai:{lang}"))
    }
}

/// Show, movie, or anime group containing one or more `[Multi]` files.
#[derive(Debug, Clone)]
pub struct MultiGroup {
    pub title: String,
    pub category: MediaCategory,
    pub file_indices: Vec<usize>,
}

/// Aggregated counters for a group within the active scope/filter.
#[derive(Debug, Default, Clone)]
pub struct GroupSummary {
    pub visible_count: usize,
    pub selected_count: usize,
    pub safe_count: usize,
    pub other_count: usize,
    pub missing_count: usize,
    pub total_bytes: u64,
    pub has_local: bool,
    pub has_drive: bool,
    pub primary_lang: Option<String>,
}

impl GroupSummary {
    #[must_use]
    pub fn origin_badge(&self) -> &'static str {
        match (self.has_local, self.has_drive) {
            (true, true) => "BOTH",
            (true, false) => "SSD",
            (false, true) => "DRV",
            (false, false) => "-",
        }
    }

    #[must_use]
    pub fn checkbox(&self) -> &'static str {
        if self.visible_count > 0 && self.selected_count == self.visible_count {
            "[x]"
        } else if self.selected_count > 0 {
            "[-]"
        } else {
            "[ ]"
        }
    }
}

/// Summarizes a group's visible files for rendering.
#[must_use]
pub fn summarize_group(
    group: &MultiGroup,
    files: &[MultiFile],
    scope: MultiScope,
    filter: StatusFilter,
) -> GroupSummary {
    let mut sum = GroupSummary::default();
    for &idx in &group.file_indices {
        let Some(file) = files.get(idx) else {
            continue;
        };
        if !scope.includes(file.origin) || !filter.matches(file.status) {
            continue;
        }
        sum.visible_count += 1;
        if file.selected {
            sum.selected_count += 1;
        }
        sum.total_bytes = sum.total_bytes.saturating_add(file.size_bytes);
        match file.origin {
            Origin::Local => sum.has_local = true,
            Origin::Drive => sum.has_drive = true,
        }
        match file.status {
            OrigStatus::Safe => sum.safe_count += 1,
            OrigStatus::OtherSide => sum.other_count += 1,
            OrigStatus::Missing => sum.missing_count += 1,
        }
        if sum.primary_lang.is_none() {
            sum.primary_lang = file.siblings.first().map(|s| s.lang.clone());
        }
    }
    sum
}
