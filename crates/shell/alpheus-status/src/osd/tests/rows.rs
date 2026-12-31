//! Tests of the pill's row for each kind of pill.

use crate::osd::pill::Pill;
use crate::osd::rows::rows;
use crate::osd::tests::support::row_styles;
use crate::osd::tests::support::row_texts;
use crate::osd::tests::support::volume;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::layout::icons::BRIGHTNESS;
use alpheus_bar::layout::icons::MIC_OFF;
use alpheus_bar::layout::icons::MIC_ON;
use alpheus_bar::layout::icons::PROFILE;
use alpheus_bar::layout::segments::glyphs::BELL;
use alpheus_bar::layout::segments::glyphs::BELL_OFF;
use alpheus_bar::layout::segments::glyphs::BLUETOOTH;
use alpheus_bar::layout::segments::glyphs::PLAY;
use alpheus_bar::layout::segments::glyphs::VOLUME_HIGH;
use alpheus_bar::layout::segments::glyphs::VOLUME_LOW;
use alpheus_bar::layout::segments::glyphs::VOLUME_MEDIUM;
use alpheus_bar::layout::segments::glyphs::VOLUME_OFF;
use alpheus_bar::widgets::level::volume_glyph;
use alpheus_sources::power::profile::Profile;

#[test]
fn a_volume_pill_is_a_glyph_a_bar_and_the_percentage() {
    let b = rows(&Pill::Volume(volume(64, false)), 32);
    assert_eq!(b.cells(), (34, 1), "32 cells and a blank one each side");
    assert_eq!(row_texts(&b), [format!(" {VOLUME_MEDIUM} {}{}  64% ", "━".repeat(16), "─".repeat(9))]);
    assert_eq!(row_styles(&b), [format!(".a.{}{}......", "a".repeat(16), "m".repeat(9))]);
    let b = rows(&Pill::Volume(volume(64, false)), 24);
    assert_eq!(b.cells(), (26, 1));
    assert_eq!(row_texts(&b), [format!(" {VOLUME_MEDIUM} {}{}  64% ", "━".repeat(10), "─".repeat(7))], "a 17-cell bar");
    assert_eq!(row_texts(&rows(&Pill::Volume(volume(0, false)), 32)), [format!(" {VOLUME_LOW} {}   0% ", "─".repeat(25))]);
    assert_eq!(row_texts(&rows(&Pill::Volume(volume(100, false)), 32)), [format!(" {VOLUME_HIGH} {} 100% ", "━".repeat(25))]);
}

#[test]
fn the_glyph_follows_the_level_as_the_bar_does() {
    assert_eq!(volume_glyph(volume(33, false)), VOLUME_LOW);
    assert_eq!(volume_glyph(volume(34, false)), VOLUME_MEDIUM);
    assert_eq!(volume_glyph(volume(66, false)), VOLUME_MEDIUM);
    assert_eq!(volume_glyph(volume(67, false)), VOLUME_HIGH);
    assert_eq!(volume_glyph(volume(80, true)), VOLUME_OFF);
}

#[test]
fn muted_dims_everything_and_keeps_the_level() {
    let b = rows(&Pill::Volume(volume(64, true)), 32);
    assert_eq!(row_texts(&b), [format!(" {VOLUME_OFF} {}{}  64% ", "━".repeat(16), "─".repeat(9))]);
    assert_eq!(row_styles(&b), [format!(".m.{}.mmmm.", "m".repeat(25))]);
}

#[test]
fn above_100_the_bar_fills_in_warn_and_shows_the_real_number() {
    let b = rows(&Pill::Volume(volume(130, false)), 32);
    assert_eq!(row_texts(&b), [format!(" {VOLUME_HIGH} {} 130% ", "━".repeat(25))]);
    assert_eq!(row_styles(&b), [format!(".a.{}......", "w".repeat(25))]);
    assert_eq!(row_texts(&rows(&Pill::Volume(volume(255, false)), 32)), [format!(" {VOLUME_HIGH} {} 255% ", "━".repeat(25))]);
}

#[test]
fn the_microphone_and_the_brightness_pills() {
    assert_eq!(row_texts(&rows(&Pill::Mic(volume(100, false)), 32)), [format!(" {MIC_ON} {} 100% ", "━".repeat(25))]);
    let muted = rows(&Pill::Mic(volume(100, true)), 32);
    assert_eq!(row_texts(&muted), [format!(" {MIC_OFF} {} 100% ", "━".repeat(25))]);
    assert_eq!(row_styles(&muted), [format!(".m.{}.mmmm.", "m".repeat(25))]);
    let b = rows(&Pill::Brightness(50), 32);
    assert_eq!(row_texts(&b), [format!(" {BRIGHTNESS} {}{}  50% ", "━".repeat(12), "─".repeat(13))]);
    assert_eq!(row_styles(&b), [format!(".a.{}{}......", "a".repeat(12), "m".repeat(13))]);
}

#[test]
fn a_sink_switch_shows_its_name_in_place_of_the_bar() {
    let b = rows(&Pill::Sink { label: "Desk speakers".into(), volume: volume(64, false) }, 32);
    assert_eq!(row_texts(&b), [format!(" {VOLUME_MEDIUM} Desk speakers{}  64% ", " ".repeat(12))]);
    assert_eq!(row_styles(&b), [format!(".a.{}......", ".".repeat(25))]);
    let long = rows(&Pill::Sink { label: "A rather long headset name from its vendor".into(), volume: volume(40, false) }, 32);
    let t = &row_texts(&long)[0];
    assert!(t.contains("…  40% "), "cut to the bar's 25 cells: {t}");
    assert_eq!(text_width(t), 34, "never wider than the pill");
}

#[test]
fn rows_of_a_text_pill() {
    let b = rows(&Pill::Bluetooth(true), 32);
    assert_eq!(b.cells(), (34, 1));
    assert_eq!(row_texts(&b), [format!(" {BLUETOOTH} Bluetooth{}on ", " ".repeat(19))]);
    assert_eq!(row_styles(&b), [format!(".a.{}.", ".".repeat(30))]);
    let off = rows(&Pill::Bluetooth(false), 32);
    assert_eq!(row_texts(&off), [format!(" {BLUETOOTH} Bluetooth{}off ", " ".repeat(18))]);
    assert_eq!(row_styles(&off), [format!(".m.{}.", ".".repeat(30))], "off dims the glyph");
    assert_eq!(row_texts(&rows(&Pill::Dnd(true), 32)), [format!(" {BELL_OFF} Do not disturb{}on ", " ".repeat(14))]);
    let dnd_off = rows(&Pill::Dnd(false), 32);
    assert_eq!(row_texts(&dnd_off), [format!(" {BELL} Do not disturb{}off ", " ".repeat(13))]);
    assert_eq!(row_styles(&dnd_off), [format!(".m.{}.", ".".repeat(30))]);
    let p = rows(&Pill::Profile(Profile::Performance), 32);
    assert_eq!(row_texts(&p), [format!(" {PROFILE} Power profile{}Performance ", " ".repeat(6))]);
    assert_eq!(row_styles(&p), [format!(".a.{}.", ".".repeat(30))]);
    // The narrowest pill: the label gives way to the word, one blank cell between them.
    let narrow = rows(&Pill::Profile(Profile::Performance), 24);
    let t = &row_texts(&narrow)[0];
    assert!(t.ends_with("… Performance "), "{t}");
    assert_eq!(text_width(t), 26, "never wider than the pill");
}

#[test]
fn rows_cut_a_long_title_to_the_pill() {
    let title = "A very long track title that never fits a thirty-two cell pill";
    let b = rows(&Pill::Track(title.into()), 32);
    assert_eq!(b.cells(), (34, 1));
    let t = &row_texts(&b)[0];
    assert!(t.starts_with(&format!(" {PLAY} A very long")), "{t}");
    assert!(t.ends_with("… "), "cut with an ellipsis: {t}");
    assert_eq!(text_width(t), 34, "never wider than the pill");
    assert_eq!(row_texts(&rows(&Pill::Track("Song".into()), 32)), [format!(" {PLAY} Song{} ", " ".repeat(26))]);
}

#[test]
fn rows_of_custom_level_and_text_pills() {
    let lvl = rows(&Pill::CustomLevel { icon: Some('B'), percent: 50 }, 32);
    assert_eq!(row_texts(&lvl), [format!(" B {}{}  50% ", "━".repeat(12), "─".repeat(13))]);

    let on = rows(&Pill::CustomText { icon: Some('W'), label: "WireGuard".into(), word: "on".into() }, 32);
    assert_eq!(row_texts(&on), [format!(" W WireGuard{}on ", " ".repeat(19))]);
    assert_eq!(row_styles(&on), [format!(".a.{}.", ".".repeat(30))]);

    let off = rows(&Pill::CustomText { icon: Some('W'), label: "WireGuard".into(), word: "off".into() }, 32);
    assert_eq!(row_styles(&off), [format!(".m.{}.", ".".repeat(30))], "off dims the glyph");

    let bare = rows(&Pill::CustomText { icon: None, label: "Monitor".into(), word: "HDR".into() }, 24);
    assert_eq!(row_texts(&bare), [format!(" Monitor{}HDR ", " ".repeat(14))]);
}
