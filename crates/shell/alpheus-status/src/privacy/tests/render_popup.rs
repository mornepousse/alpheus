//! Tests of the privacy popup's rows and of its width.

use crate::privacy::indicators::Privacy;
use crate::privacy::render_popup::POPUP_WIDTH;
use crate::privacy::render_popup::RenderPopup as _;
use crate::privacy::tests::support::mic_held_by;
use alpheus_bar::layout::grid::text_width;
use alpheus_compositor::models::hypr::model::CAST_HOLD;
use alpheus_vocab::privacy::capture::MIC;
use alpheus_vocab::privacy::capture::SCREEN;
use std::time::Instant;

/// One heading per active indicator in the module's order, its glyph in its
/// hue, then one row per app indented 4 cells, or `(unnamed)`; the box as wide as the longest
/// row and a blank cell on each side, at most `POPUP_WIDTH`.
#[test]
fn the_popup_lists_each_indicator_and_its_apps() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0);
    p.set_casting(true, CAST_HOLD, t0);
    let b = p.render();
    let want = [format!("{MIC} Microphone"), "    firefox".into(), format!("{SCREEN} Screen"), "    (unnamed)".into()];
    let texts: Vec<String> = b.rows.iter().map(|g| g.text().trim_end().to_string()).collect();
    assert_eq!(texts, want.iter().map(|r| format!(" {r}")).collect::<Vec<_>>());
    let longest = want.iter().map(|r| text_width(r)).max().unwrap_or(0);
    assert_eq!(b.cells(), (longest + 2, 4));
    let (mic, screen) = (b.rows[0].styles(), b.rows[2].styles());
    assert!(mic.starts_with(".o.") && screen.starts_with(".r."), "glyphs in their hues: {mic} {screen}");
    assert!(b.rows[1].styles().chars().all(|c| c == '.'), "names in the normal style");

    let long = "n".repeat(60);
    p.set_sound(Some(&mic_held_by(&[long.as_str()])), false, t0);
    assert_eq!(p.render().cells().0, POPUP_WIDTH, "capped");
    p.set_sound(Some(&mic_held_by(&["firefox"])), true, t0);
    assert!(p.render().rows[0].styles().starts_with(".m."), "a muted microphone dims, as in the bar");
}

/// The popup is as wide as its widest row, and a heading counts its glyph: with one short app name
/// the heading is the widest row.
#[test]
fn the_popups_width_counts_the_glyph_of_a_heading() {
    let mut p = Privacy::new(Vec::new());
    p.set_sound(Some(&mic_held_by(&["a"])), false, Instant::now());
    let heading = text_width(&format!("{MIC} Microphone"));
    assert_eq!(p.render().cells().0, heading + 2);
}
