/// Pause duration in ticks at the start and end of a marquee cycle.
const PAUSE_TICKS: usize = 6;

/// Returns a fixed-width horizontal slice of `text` for marquee display.
///
/// Short strings are right-padded to `width`. Overflowing strings start
/// flush-left at character `0`, pause briefly, scroll left one character per
/// tick until the final character reaches the right edge, pause at the end,
/// and wrap back to index `0`.
#[must_use]
pub fn marquee_slice(text: &str, width: usize, tick: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= width {
        return format!("{text:<width$}");
    }
    let max_offset = chars.len() - width;
    let offset = marquee_offset(max_offset, tick);
    chars[offset..offset + width].iter().collect()
}

fn marquee_offset(max_offset: usize, tick: usize) -> usize {
    let cycle = PAUSE_TICKS + max_offset + PAUSE_TICKS;
    let phase = tick % cycle;
    if phase < PAUSE_TICKS {
        0
    } else if phase < PAUSE_TICKS + max_offset {
        phase - PAUSE_TICKS + 1
    } else {
        max_offset
    }
}

#[cfg(test)]
mod tests {
    use super::{marquee_slice, PAUSE_TICKS};

    #[test]
    fn short_text_pads_without_scrolling() {
        assert_eq!(marquee_slice("abc", 6, 0), "abc   ");
        assert_eq!(marquee_slice("abc", 6, 20), "abc   ");
    }

    #[test]
    fn exact_fit_returns_unchanged() {
        assert_eq!(marquee_slice("abcdef", 6, 0), "abcdef");
        assert_eq!(marquee_slice("abcdef", 6, 15), "abcdef");
    }

    #[test]
    fn zero_width_returns_empty() {
        assert_eq!(marquee_slice("abcdef", 0, 3), "");
    }

    #[test]
    fn long_text_starts_left_scrolls_left_pauses_and_wraps() {
        let text = "ABCDEFGH";
        let width = 5;
        let max_offset = 3;

        // Starts flush-left at index 0 throughout the initial pause.
        for tick in 0..PAUSE_TICKS {
            assert_eq!(marquee_slice(text, width, tick), "ABCDE");
        }

        // Shifts left one character per tick until the tail is flush-right.
        assert_eq!(marquee_slice(text, width, PAUSE_TICKS), "BCDEF");
        assert_eq!(marquee_slice(text, width, PAUSE_TICKS + 1), "CDEFG");
        assert_eq!(marquee_slice(text, width, PAUSE_TICKS + 2), "DEFGH");

        // Holds at the end during the trailing pause.
        let end_start = PAUSE_TICKS + max_offset;
        for tick in end_start..(end_start + PAUSE_TICKS) {
            assert_eq!(marquee_slice(text, width, tick), "DEFGH");
        }

        // Wraps cleanly back to index 0.
        let cycle = PAUSE_TICKS + max_offset + PAUSE_TICKS;
        assert_eq!(marquee_slice(text, width, cycle), "ABCDE");
    }
}
