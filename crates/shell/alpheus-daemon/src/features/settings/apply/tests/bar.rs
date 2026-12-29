use crate::features::settings::apply::bar::{Steps, fresh_fonts, steps, wants_seconds};
use alpheus_bar::layout::placement::Placement;
use alpheus_bar::layout::segments::bar_clock;
use alpheus_bar::state::{bar::Bar, msg::Msg};
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::bar::bar_config::FontConfig;
use alpheus_paint::fonts::Fonts;

const NOON: alpheus_base::sys::clock::LocalTime =
    alpheus_base::sys::clock::LocalTime { year: 2026, month: 11, day: 15, weekday: 0, hour: 13, minute: 17, second: 9 };

fn clock_text(config: BarConfig) -> String {
    let mut bar = Bar::new(config);
    bar.apply(Msg::Clock(NOON));
    bar_clock(&bar).pieces.iter().map(|p| p.text.as_str()).collect()
}

#[test]
fn clock_format_applies_at_the_next_tick() {
    let mut config = BarConfig::default();
    assert_eq!(clock_text(config.clone()), "Sun 15 Nov 13:17");
    // The configuration in effect is all `answer` changes: the next text reads it, nothing is kept.
    config.clock.format = "%H:%M:%S".into();
    assert_eq!(clock_text(config.clone()), "Sun 15 Nov 13:17:09");
    assert_eq!(steps("clock.format"), Steps { clock: true, ..Steps::default() });
    assert!(wants_seconds(&config));
    config.clock.format = "%H:%M".into();
    config.clock.date = "%a %S".into();
    assert!(wants_seconds(&config), "the date alone can show seconds");
    assert!(!wants_seconds(&BarConfig::default()));
}

#[test]
fn calendar_and_week_numbers_apply_at_the_next_open() {
    // Neither reaches anything resident: the click zone is laid out from the configuration, the
    // calendar reads `week_numbers` when it opens.
    for key in ["clock.calendar", "clock.week_numbers"] {
        assert_eq!(steps(key), Steps::default(), "{key}");
    }
    let mut config = BarConfig::default();
    config.clock.calendar = false;
    let mut bar = Bar::new(config);
    bar.apply(Msg::Clock(NOON));
    assert!(bar_clock(&bar).target.is_none(), "no click zone once calendar is off");
}

#[test]
fn each_bar_key_reaches_what_it_changes() {
    let all = |s: Steps| (s.fonts, s.placement, s.clock, s.reader);
    assert_eq!(all(steps("height")), (true, true, false, false));
    for key in ["font.family", "font.size", "font.fallback"] {
        assert_eq!(all(steps(key)), (true, false, false, false), "{key}");
    }
    for key in ["resources.show", "resources.disk_mounts"] {
        assert_eq!(all(steps(key)), (false, false, false, true), "{key}");
    }
    assert_eq!(all(steps("modules")), (false, false, false, false), "the layout is read at every draw");
}

#[test]
fn height_resizes_every_bar_and_its_exclusive_zone() {
    // Two outputs, one narrow: `apply_bar_placement` asks `Placement::for_output` for each, with
    // `config.height`; the size and the zone it gives follow the height under every style.
    for style in [BarStyle::Flat, BarStyle::Floating, BarStyle::Notch, BarStyle::Tab, BarStyle::Wings, BarStyle::Halo] {
        for width in [Some(1920), Some(300)] {
            let (small, tall) = (Placement::for_output(style, 22, width), Placement::for_output(style, 30, width));
            assert_eq!(tall.surface_height - small.surface_height, 8, "{style:?} {width:?}: the surface");
            assert_eq!(tall.exclusive_zone - small.exclusive_zone, 8, "{style:?} {width:?}: the exclusive zone");
        }
    }
}

#[test]
fn a_font_change_rebuilds_fonts_once_and_drops_the_caches() {
    // One key, one rebuild: the height goes into the same rebuild, it is not a second one.
    assert!(steps("height").fonts && steps("font.size").fonts && steps("font.fallback").fonts);
    let (mut old, _) = Fonts::load(&FontConfig::default(), 22).expect("fonts (nix develop)");
    old.glyph('A', false, 0.0, alpheus_common::theme::rgb::Rgb(255, 255, 255), &mut [0u8; 64 * 64 * 4], 64, (0, 22));
    assert!(old.cached_glyphs() > 0, "the premise: the old fonts cached a glyph");
    let config = BarConfig { height: 30, font: FontConfig { size: 15.0, ..FontConfig::default() }, ..BarConfig::default() };
    let fresh = fresh_fonts(&config).expect("fonts (nix develop)");
    assert_eq!((fresh.cached_glyphs(), fresh.shaped_glyphs(), fresh.size, fresh.height), (0, 0, 15.0, 30));
}
