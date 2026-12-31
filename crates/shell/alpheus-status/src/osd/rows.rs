//! The pill's one row, drawn for each kind of pill.

// The pill's glyphs are the bar's (`icons.rs`): the painter draws them.
use alpheus_bar::layout::icons::{BRIGHTNESS, MIC_OFF, MIC_ON};

// The level row is shared with the quick panel's sliders, so it lives with the bar.
use alpheus_bar::widgets::level::{PERCENT_CELLS, glyph_style, level, percent, volume_glyph};

use crate::osd::pill::Pill;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::layout::icons::PROFILE;
use alpheus_bar::layout::segments::glyphs::BELL;
use alpheus_bar::layout::segments::glyphs::BELL_OFF;
use alpheus_bar::layout::segments::glyphs::BLUETOOTH;
use alpheus_bar::layout::segments::glyphs::KEYBOARD;
use alpheus_bar::layout::segments::glyphs::PLAY;
use alpheus_bar::widgets::boxed;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::width::truncate_title;
use alpheus_ipc::backends::sound::volume::Volume;

/// A text pill's row in `g`: the glyph in `style`, a space, the label, and the `right` word
/// right-aligned at the end, where the percentage sits on a level pill. The label gives way (cut
/// with an ellipsis) so that one blank cell stays before the word; an empty word leaves the label
/// the whole row.
pub(crate) fn text_row(g: &mut Grid, glyph: char, style: Style, label: &str, right: &str) {
    let end = g.width();
    let w = text_width(right);
    // The blank cell before the word; none without a word (the label then takes the whole row).
    let gap = if right.is_empty() { 0 } else { w.saturating_add(1) };
    let x = g.write(0, end, &glyph.to_string(), style);
    let x = g.write(x, end, " ", Style::NORMAL);
    let room = end.saturating_sub(x).saturating_sub(gap);
    g.write(x, x.saturating_add(room), &truncate_title(label, room), Style::NORMAL);
    g.write(end.saturating_sub(w), end, right, Style::NORMAL);
}

/// "on" or "off", and the glyph's style: accent, or dim when off.
fn switch(on: bool) -> (&'static str, Style) {
    if on { ("on", Style::ACCENT) } else { ("off", Style::MUTED) }
}

/// The pill's one row: `width` cells of content, padded like the popups' (`boxed::padded`).
pub fn rows(pill: &Pill, width: u16) -> Boxed {
    let mut g = Grid::empty(width);
    // The cells left for the bar or for the sink's name: the glyph and its space, one blank cell
    // before the percentage (3 in all), then the percentage.
    let bar = width.saturating_sub(3 + PERCENT_CELLS);
    match pill {
        Pill::Volume(v) => level(&mut g, 0, width, volume_glyph(*v), *v, false),
        Pill::Mic(v) => level(&mut g, 0, width, if v.muted { MIC_OFF } else { MIC_ON }, *v, false),
        Pill::Brightness(p) => level(&mut g, 0, width, BRIGHTNESS, Volume { percent: *p, muted: false }, false),
        Pill::Sink { label, volume } => {
            let x = g.write(0, width, &volume_glyph(*volume).to_string(), glyph_style(*volume));
            let x = g.write(x, width, " ", Style::NORMAL);
            g.write(x, x.saturating_add(bar), &truncate_title(label, bar), Style::NORMAL);
            percent(&mut g, width, *volume, false);
        }
        Pill::Bluetooth(on) => {
            let (word, style) = switch(*on);
            text_row(&mut g, BLUETOOTH, style, "Bluetooth", word);
        }
        Pill::Dnd(on) => {
            let (word, style) = switch(*on);
            text_row(&mut g, if *on { BELL_OFF } else { BELL }, style, "Do not disturb", word);
        }
        Pill::Profile(p) => text_row(&mut g, PROFILE, Style::ACCENT, "Power profile", p.label()),
        Pill::Layout(name) => text_row(&mut g, KEYBOARD, Style::ACCENT, name, ""),
        Pill::Track(title) => text_row(&mut g, PLAY, Style::ACCENT, title, ""),
        Pill::CustomLevel { icon, percent } => {
            level(&mut g, 0, width, icon.unwrap_or(BRIGHTNESS), Volume { percent: *percent, muted: false }, false);
        }
        Pill::CustomText { icon, label, word } => {
            let style = if word.eq_ignore_ascii_case("off") { Style::MUTED } else { Style::ACCENT };
            if let Some(ch) = *icon {
                text_row(&mut g, ch, style, label, word);
            } else {
                let end = g.width();
                let w = text_width(word);
                let gap = if word.is_empty() { 0 } else { w.saturating_add(1) };
                let room = end.saturating_sub(gap);
                g.write(0, room, &truncate_title(label, room), Style::NORMAL);
                g.write(end.saturating_sub(w), end, word, Style::NORMAL);
            }
        }
    }
    boxed::padded(&[g])
}
