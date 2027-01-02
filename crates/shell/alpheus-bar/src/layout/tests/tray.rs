//! The tray's segment: its icons, their states and zones, and its place on a narrow bar.

use super::super::segments::tray::*;
use super::segments::{SUN, draw, full_bar, snapshot};
use crate::layout::bar::lay_out;
use crate::layout::target::Target;
use crate::state::bar::Bar;
use crate::state::msg::Msg;
use alpheus_compositor::state::example::example;
use alpheus_config::{bar::module_id::ModuleId, modules::passive::Passive, modules::tray_config::TrayConfig};
use alpheus_sources::session::tray::glyphs::{DISCORD, STEAM, TELEGRAM};
use alpheus_sources::session::tray::icon::Icon;
use alpheus_sources::session::tray::item_key::ItemKey;
use alpheus_sources::session::tray::status::Status;
use alpheus_sources::session::tray::tray_icon::TrayIcon;

fn tray_icon(n: u32, icon: Icon, status: Status) -> TrayIcon {
    TrayIcon { key: ItemKey { owner: format!(":1.{n}"), path: "/StatusNotifierItem".into() }, icon, status }
}

fn glyph(c: char) -> Icon {
    Icon::Glyph(c.to_string())
}

#[test]
fn tray_glyphs_letters_and_attention() {
    let icons = [
        tray_icon(1, glyph(STEAM), Status::Active),
        tray_icon(2, Icon::Letter('K'), Status::Active),
        tray_icon(3, glyph(DISCORD), Status::NeedsAttention),
        tray_icon(4, Icon::Letter('N'), Status::NeedsAttention),
    ];
    let s = tray(&icons, &TrayConfig::default()).unwrap();
    assert_eq!(
        draw(&s),
        ("\u{f04d3} K \u{f066f} N".into(), "..G.e.e".into()),
        "glyph normal, letter bold accent, attention red whatever it is, one blank cell between"
    );
    insta::assert_snapshot!("tray_glyphs_letters_and_attention", snapshot(&lay_out(std::slice::from_ref(&s), s.width() + 2, None)));
}

#[test]
fn passive_dim_show_hide() {
    let icons = [
        tray_icon(1, glyph(STEAM), Status::Passive),
        tray_icon(2, Icon::Letter('K'), Status::Active),
        tray_icon(3, Icon::Letter('N'), Status::Passive),
    ];
    let with = |passive| tray(&icons, &TrayConfig { passive, ..TrayConfig::default() });
    let dim = draw(&with(Passive::Dim).unwrap());
    let show = draw(&with(Passive::Show).unwrap());
    let hide = draw(&with(Passive::Hide).unwrap());
    assert_eq!(dim, ("\u{f04d3} K N".into(), "m.G.m".into()), "dim: muted");
    assert_eq!(show, ("\u{f04d3} K N".into(), "..G.G".into()), "show: as active");
    assert_eq!(hide, ("K".into(), "G".into()), "hide: not drawn, no blank cell left behind");
    let only_passive = [tray_icon(1, glyph(STEAM), Status::Passive)];
    assert!(tray(&only_passive, &TrayConfig { passive: Passive::Hide, ..TrayConfig::default() }).is_none(), "nothing left");
    let lines = [("dim", dim), ("show", show), ("hide", hide)].map(|(m, (t, st))| format!("{m:4} {t}\n{m:4} {st}"));
    insta::assert_snapshot!("passive_dim_show_hide", lines.join("\n"));
}

#[test]
fn an_override_two_cells_wide() {
    let icons = [tray_icon(1, Icon::Glyph("日".into()), Status::Active), tray_icon(2, Icon::Letter('K'), Status::Active)];
    let s = tray(&icons, &TrayConfig::default()).unwrap();
    assert_eq!(s.width(), 4);
    let g = lay_out(std::slice::from_ref(&s), 6, None);
    let first = Target::TrayItem(icons[0].key.clone());
    assert_eq!((g.target_at(1), g.target_at(2)), (Some(&first), Some(&first)), "both cells of the wide glyph");
    assert_eq!(g.target_at(3), None, "the blank cell");
    assert_eq!(g.target_at(4), Some(&Target::TrayItem(icons[1].key.clone())));
    assert_eq!(g.target_at(5), None, "the right margin");
    insta::assert_snapshot!("an_override_two_cells_wide", snapshot(&g));
}

#[test]
fn a_fallback_letter_can_be_two_cells_wide() {
    // U+65E5 (日) is both alphanumeric and East Asian wide: a plausible
    // fallback letter for an unrecognised CJK application, drawn over
    // two cells, both bold accent like any other letter.
    let icons = [tray_icon(1, Icon::Letter('日'), Status::Active), tray_icon(2, Icon::Letter('K'), Status::Active)];
    let s = tray(&icons, &TrayConfig::default()).unwrap();
    assert_eq!(s.width(), 4, "日 (2 cells) + a blank + K (1 cell)");
    let g = lay_out(std::slice::from_ref(&s), s.width() + 2, None);
    let first = Target::TrayItem(icons[0].key.clone());
    assert_eq!((g.target_at(1), g.target_at(2)), (Some(&first), Some(&first)), "both cells of the wide letter target the item");
    assert_eq!(&g.styles()[1..3], "GG", "a letter is bold accent, whatever its width");
}

#[test]
fn empty_tray_draws_no_segment() {
    assert!(tray(&[], &TrayConfig::default()).is_none());
    let mut b = Bar::new(crate::test_config::classic_config());
    b.config.modules = vec![ModuleId::Workspaces, ModuleId::Tray, ModuleId::Clock];
    b.apply(Msg::Compositor(Some(example())));
    b.apply(Msg::Clock(SUN));
    let t = b.grid("HDMI-A-1", 60).text();
    assert_eq!(t.matches("  ·  ").count(), 1, "no \"· ·\" for an empty tray: {t}");
    b.config.tray.passive = Passive::Hide;
    b.apply(Msg::Tray(vec![tray_icon(1, glyph(STEAM), Status::Passive)]));
    let t = b.grid("HDMI-A-1", 60).text();
    assert_eq!(t.matches("  ·  ").count(), 1, "every icon hidden: no segment either: {t}");
    assert!(!t.contains(STEAM));
}

#[test]
fn tray_zones_target_each_item() {
    let mut b = Bar::new(crate::test_config::classic_config());
    b.config.modules = vec![ModuleId::Tray, ModuleId::Clock];
    b.apply(Msg::Clock(SUN));
    let icons = vec![
        tray_icon(1, glyph(STEAM), Status::Active),
        tray_icon(2, Icon::Letter('K'), Status::Passive),
        tray_icon(3, glyph(TELEGRAM), Status::NeedsAttention),
    ];
    b.apply(Msg::Tray(icons.clone()));
    let g = b.grid("HDMI-A-1", 40);
    assert!(g.text().starts_with(" \u{f04d3} K \u{f2c6}"), "{}", g.text());
    for (col, i) in [(1u16, 0usize), (3, 1), (5, 2)] {
        assert_eq!(g.target_at(col), Some(&Target::TrayItem(icons[i].key.clone())), "icon {i} at {col}");
    }
    for blank in [0u16, 2, 4, 6] {
        assert_eq!(g.target_at(blank), None, "no zone on the margin, the blank cells or the separator ({blank})");
    }
    // Counted among the tray's own targets only: other modules may have zones of their own.
    let tray_zones = g.zones().iter().filter(|z| matches!(z.target, Target::TrayItem(_))).count();
    assert_eq!(tray_zones, 3, "one zone per icon");
    assert!(!g.zones().iter().any(|z| z.target == Target::Module(ModuleId::Tray)), "none over the whole segment");
    insta::assert_snapshot!("tray_zones_target_each_item", snapshot(&g));
}

fn full_bar_with_a_tray() -> Bar {
    let mut b = full_bar();
    b.apply(Msg::Tray(vec![
        tray_icon(1, glyph(STEAM), Status::Active),
        tray_icon(2, glyph(DISCORD), Status::NeedsAttention),
        tray_icon(3, Icon::Letter('K'), Status::Passive),
    ]));
    b
}

#[test]
fn narrow_output_drops_the_tray_in_order() {
    // Widths measured on this bar (with the launcher button ahead of the workspaces, the 5-cell
    // separators and no gauge or graph): every module is present from 152 columns; the tray
    // stays down to 125; the title stays down to 115 — truncated below that, not removed. The
    // window title's "Web page" mark alone needs at least 11 title cells, so a narrowing title
    // can lose the mark well before the module itself is dropped (seen here too, briefly, just
    // under 152); the widths below are chosen clear of that truncation band.
    const WIDE: u16 = 160;
    const NO_RESOURCES: u16 = 135;
    const NO_TRAY: u16 = 127;
    const NO_TITLE: u16 = 105;
    let (window, tray, battery, resources) = (ModuleId::Window, ModuleId::Tray, ModuleId::Battery, ModuleId::Resources);
    let b = full_bar_with_a_tray();
    let marks = [(window, "Web page"), (tray, "\u{f04d3}"), (battery, "\u{f008b}"), (resources, "\u{f061a}")];
    let shown = |w: u16| {
        let t = b.grid("HDMI-A-1", w).text();
        marks.iter().filter(|(_, s)| t.contains(s)).map(|(m, _)| *m).collect::<Vec<_>>()
    };
    assert_eq!(shown(WIDE), [window, tray, battery, resources]);
    assert_eq!(shown(NO_RESOURCES), [window, tray, battery], "resources leave first");
    assert_eq!(shown(NO_TRAY), [window, battery], "then the tray, before the title");
    assert_eq!(shown(NO_TITLE), [battery], "then the title");
    for w in [WIDE, NO_RESOURCES, NO_TRAY, NO_TITLE] {
        let g = b.grid("HDMI-A-1", w);
        assert_eq!(g.width(), w);
        assert!(g.text().ends_with(" 14:05  ·  \u{23fb} "), "the clock and ⏻ whole at {w}: {}", g.text());
    }
}

#[test]
fn a_full_bar_with_a_tray_on_the_hdmi_screen() {
    let g = full_bar_with_a_tray().grid("HDMI-A-1", 160);
    assert!(g.text().contains("  ·  \u{f04d3} \u{f066f} K  ·  "), "between resources and the clock: {}", g.text());
    insta::assert_snapshot!("full_tray_160", snapshot(&g));
}
