//! Where things go on a lock surface (spec § 2), in physical px, and which output is active. Pure.

use alpheus_common::config::font::FontConfig;

/// The clock's size over the bar's font size (84 px by default; hyprlock's is 90).
pub const CLOCK_SCALE: f32 = 6.0;
/// The date's, the field's and Caps Lock's.
pub const TEXT_SCALE: f32 = 1.5;
/// Row height over font size: the bar's own ratio (22 px rows for 14 px text).
pub const ROW_RATIO: f32 = 1.6;
/// Digits need less leading.
pub const CLOCK_ROW_RATIO: f32 = 1.25;
/// Logical px: clock → date, date → field, field → Caps Lock.
pub const GAPS: (u32, u32, u32) = (8, 32, 12);
/// The date is cut there (a long locale name).
pub const DATE_CELLS: u16 = 40;
pub const CAPS_TEXT: &str = "Caps Lock";

pub struct Sizes {
    pub clock: FontConfig,
    pub clock_row: u32,
    pub text: FontConfig,
    pub text_row: u32,
}

fn row(size: f32, ratio: f32) -> u32 {
    (size * ratio).ceil().max(1.0) as u32
}

/// bar.toml's `[font]` scaled for the lock (logical px).
pub fn sizes(font: &FontConfig) -> Sizes {
    let (clock, text) = (font.size * CLOCK_SCALE, font.size * TEXT_SCALE);
    Sizes {
        clock: FontConfig { size: clock, ..font.clone() },
        clock_row: row(clock, CLOCK_ROW_RATIO),
        text: FontConfig { size: text, ..font.clone() },
        text_row: row(text, ROW_RATIO),
    }
}

/// The column's rows, physical px from the surface's top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack {
    pub clock_y: u32,
    pub date_y: u32,
    pub field_y: u32,
    pub caps_y: u32,
    /// Below Caps Lock's row: the field band is [field_y, bottom).
    pub bottom: u32,
}

/// The column centred in `height`: the clock's and text's rows and the field box's height, all
/// physical; the gaps at `scale`. A surface too short starts it at the top.
pub fn stack(height: u32, clock_row: u32, text_row: u32, field_h: u32, scale: i32) -> Stack {
    let e = scale.max(1) as u32;
    let (g1, g2, g3) = (GAPS.0 * e, GAPS.1 * e, GAPS.2 * e);
    let total = clock_row + g1 + text_row + g2 + field_h + g3 + text_row;
    let clock_y = height.saturating_sub(total) / 2;
    let date_y = clock_y + clock_row + g1;
    let field_y = date_y + text_row + g2;
    let caps_y = field_y + field_h + g3;
    Stack { clock_y, date_y, field_y, caps_y, bottom: caps_y + text_row }
}

pub fn centred(outer: u32, inner: u32) -> u32 {
    outer.saturating_sub(inner) / 2
}

/// The output with the keyboard (spec § 2), else the first.
pub fn active(focused: Option<usize>, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(focused.filter(|&i| i < count).unwrap_or(0))
}

/// The index of the surface holding the keyboard among `surfaces`, if any (compared by identity,
/// so an earlier surface going shifts nothing). Pure: sway cannot move the lock's focus headlessly.
pub fn focused<'a, T: PartialEq + 'a>(focus: Option<&T>, mut surfaces: impl Iterator<Item = &'a T>) -> Option<usize> {
    let focus = focus?;
    surfaces.position(|s| s == focus)
}

/// The focus once surface `gone` is removed: cleared if it was the focused one, else kept.
pub fn focus_after_removal<T: PartialEq>(focus: Option<T>, gone: &T) -> Option<T> {
    focus.filter(|f| f != gone)
}

/// The surface to repaint when a surface goes: the new active one, if the removed one held
/// the field (`count` surfaces remain). Pure.
pub fn refresh_after_removal(was_active: bool, count: usize) -> Option<usize> {
    if was_active { active(None, count) } else { None }
}

/// The next minute boundary after `secs` since the epoch, plus the bar's 20 ms margin, as
/// a (seconds, nanoseconds) timespec for an absolute `CLOCK_REALTIME` timer.
pub fn minute_deadline(secs: i64) -> (i64, u32) {
    ((secs.div_euclid(60) + 1) * 60, MARGIN_NANOS)
}

const MARGIN_NANOS: u32 = 20_000_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_follow_the_bars_font() {
        let s = sizes(&FontConfig::default()); // 14 px
        assert_eq!((s.clock.size, s.clock_row), (84.0, 105));
        assert_eq!((s.text.size, s.text_row), (21.0, 34));
        assert_eq!(s.clock.family, FontConfig::default().family);
    }

    #[test]
    fn the_column_is_centred_and_ordered() {
        let st = stack(1000, 100, 30, 50, 1);
        let total = 100 + 8 + 30 + 32 + 50 + 12 + 30;
        assert_eq!(st.clock_y, (1000 - total) / 2);
        assert_eq!(st.date_y, st.clock_y + 100 + 8);
        assert_eq!(st.field_y, st.date_y + 30 + 32);
        assert_eq!(st.caps_y, st.field_y + 50 + 12);
        assert_eq!(st.bottom, st.caps_y + 30);
    }

    #[test]
    fn a_tiny_output_starts_at_the_top_and_scale_doubles_the_gaps() {
        assert_eq!(stack(10, 100, 30, 50, 1).clock_y, 0);
        let one = stack(1000, 100, 30, 50, 1);
        let two = stack(2000, 200, 60, 100, 2);
        assert_eq!(two.bottom - two.clock_y, 2 * (one.bottom - one.clock_y));
    }

    #[test]
    fn the_first_output_until_the_keyboard_says_otherwise() {
        assert_eq!(active(None, 0), None);
        assert_eq!(active(None, 3), Some(0));
        assert_eq!(active(Some(2), 3), Some(2));
        assert_eq!(active(Some(5), 3), Some(0), "a focus on a surface that went");
        assert_eq!(centred(100, 40), 30);
        assert_eq!(centred(40, 100), 0);
    }

    #[test]
    fn the_focus_is_found_by_identity() {
        let surfaces = ["a", "b", "c"];
        assert_eq!(focused(Some(&"c"), surfaces.iter()), Some(2));
        assert_eq!(focused(Some(&"a"), surfaces.iter()), Some(0));
        assert_eq!(focused(Some(&"z"), surfaces.iter()), None, "a surface that is not there");
        assert_eq!(focused(None, surfaces.iter()), None);
        // An earlier surface going shifts the index, not the identity.
        assert_eq!(focused(Some(&"c"), ["b", "c"].iter()), Some(1));
        assert_eq!(active(focused(Some(&"z"), surfaces.iter()), 3), Some(0), "unknown focus: the first output");
    }

    #[test]
    fn the_focus_is_cleared_with_its_surface_only() {
        assert_eq!(focus_after_removal(Some("b"), &"b"), None);
        assert_eq!(focus_after_removal(Some("b"), &"a"), Some("b"));
        assert_eq!(focus_after_removal(None, &"a"), None::<&str>);
    }

    #[test]
    fn the_field_moves_when_its_output_goes() {
        assert_eq!(refresh_after_removal(true, 2), Some(0), "the new first output gets the field at once");
        assert_eq!(refresh_after_removal(false, 2), None, "another output going changes nothing");
        assert_eq!(refresh_after_removal(true, 0), None, "no output left");
    }

    #[test]
    fn the_clock_wakes_at_the_next_minute() {
        // 1_780_000_020 is a boundary (a multiple of 60): the next one is a whole minute later.
        assert_eq!(minute_deadline(1_780_000_020), (1_780_000_080, 20_000_000));
        assert_eq!(minute_deadline(1_780_000_079), (1_780_000_080, 20_000_000));
        assert_eq!(minute_deadline(1_780_000_050), (1_780_000_080, 20_000_000));
        assert_eq!(minute_deadline(-1), (0, 20_000_000), "before the epoch too");
    }
}
