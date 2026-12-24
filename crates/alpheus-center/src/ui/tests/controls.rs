//! Tests of the rail's controls (`controls.rs`): gauge, switch, button and glyphs, drawn into a
//! plain buffer.

use crate::backends::power::action::PowerAction;
use crate::look::shape::Shape;
use crate::look::theme::Theme;
use crate::state::intent::command::Command;
use crate::state::intent::external::External;
use crate::state::loadable::Loadable;
use crate::ui::controls::{button, command_glyph, gauge, switch};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

fn th() -> Theme {
    Theme::default()
}

fn cells(buf: &Buffer, x: u16, n: u16) -> String {
    (x..x + n).map(|k| buf[(k, 0)].symbol()).collect()
}

#[test]
fn gauge_with_a_knob() {
    let th = th();
    let area = Rect::new(0, 0, 80, 1);
    let mut buf = Buffer::empty(area);
    let r = gauge(&mut buf, area, 3, 0, &Loadable::Ready(62), false, &th, th.blue);
    assert_eq!(r, Some(Rect::new(3, 0, 40, 1)));
    let bar = cells(&buf, 3, 40);
    assert_eq!(bar, format!("{}●{}", "━".repeat(24), "─".repeat(15)));
    assert_eq!(buf[(3, 0)].fg, th.blue);
    assert_eq!(buf[(3 + 24, 0)].fg, th.blue, "the knob");
    assert_eq!(buf[(3 + 25, 0)].fg, th.raised);
    assert_eq!(cells(&buf, 43, 5), "  62%");
    // Muted: the ink is `muted` and the tail says so.
    let mut buf = Buffer::empty(area);
    gauge(&mut buf, area, 3, 0, &Loadable::Ready(62), true, &th, th.blue);
    assert_eq!(buf[(3, 0)].fg, th.muted);
    assert_eq!(buf[(3 + 24, 0)].fg, th.muted);
    let tail: String = (43..80).map(|k| buf[(k, 0)].symbol()).collect();
    assert_eq!(tail.trim_end(), "  62% 󰝟 muted");
    // Too narrow for a bar: the number alone.
    let narrow = Rect::new(0, 0, 18, 1);
    let mut buf = Buffer::empty(narrow);
    assert_eq!(gauge(&mut buf, narrow, 3, 0, &Loadable::Ready(62), false, &th, th.blue), None);
    assert_eq!(cells(&buf, 3, 4), "62 %");
}

#[test]
fn switch_on_off_and_line() {
    let mut th = th();
    let area = Rect::new(0, 0, 30, 1);
    let mut buf = Buffer::empty(area);
    switch(&mut buf, area, 2, 0, &Loadable::Ready(true), &th, th.cyan);
    assert_eq!(cells(&buf, 2, 8), " ON   ● ");
    assert_eq!((buf[(2, 0)].bg, buf[(2, 0)].fg), (th.cyan, th.on_accent));
    let mut buf = Buffer::empty(area);
    switch(&mut buf, area, 2, 0, &Loadable::Ready(false), &th, th.cyan);
    assert_eq!(cells(&buf, 2, 8), " ○  off ");
    assert_eq!(buf[(2, 0)].bg, th.raised);
    th.shape = Shape::Line;
    for on in [true, false] {
        let mut buf = Buffer::empty(area);
        switch(&mut buf, area, 2, 0, &Loadable::Ready(on), &th, th.cyan);
        let c = &buf[(3, 0)];
        assert_eq!(c.bg, th.bg, "no fill under the line style");
        assert!(c.modifier.contains(Modifier::UNDERLINED));
        assert_ne!(c.bg, Color::Reset);
    }
    let mut buf = Buffer::empty(area);
    switch(&mut buf, area, 2, 0, &Loadable::Loading, &th, th.cyan);
    assert_eq!(cells(&buf, 2, 1), "…");
    switch(&mut buf, area, 2, 0, &Loadable::Failed("boom".into()), &th, th.cyan);
    assert_eq!(cells(&buf, 2, 6), "✗ boom");
}

/// A resting button is `fg` on `raised` with only its glyph in the hue (where the hue reads on
/// `raised`); a focused one is `on_accent` on the hue throughout. The glyph is the third cell,
/// one further with round caps.
#[test]
fn a_resting_button_colours_only_its_glyph() {
    let mut th = th();
    let area = Rect::new(0, 0, 40, 1);
    let lock = Command::Power(PowerAction::Lock);
    let hue_on_raised = th.ink(th.blue, th.raised, 3.0);
    assert_ne!(hue_on_raised, th.fg, "the test needs a hue that differs from the text colour");
    for (shape, glyph_x) in [(Shape::Flat, 3), (Shape::Round, 4)] {
        th.shape = shape;
        let mut buf = Buffer::empty(area);
        button(&mut buf, area, 1, 0, &lock, false, &th, th.blue);
        assert_eq!(buf[(glyph_x, 0)].symbol(), "󰌾", "{shape:?}");
        assert_eq!(buf[(glyph_x, 0)].fg, hue_on_raised, "{shape:?}: the glyph");
        assert_eq!(buf[(glyph_x + 1, 0)].fg, th.fg, "{shape:?}: the cell after it");
        assert_eq!(buf[(glyph_x + 3, 0)].fg, th.fg, "{shape:?}: the label");
        let mut buf = Buffer::empty(area);
        button(&mut buf, area, 1, 0, &lock, true, &th, th.blue);
        assert_eq!(buf[(glyph_x, 0)].fg, th.on_accent, "{shape:?}: focused");
    }
    th.shape = Shape::Line;
    let mut buf = Buffer::empty(area);
    button(&mut buf, area, 1, 0, &lock, false, &th, th.blue);
    assert_eq!(buf[(3, 0)].fg, th.blue, "the line style keeps the hue as the whole ink");
}

/// The glyph's recolouring stays inside the clip too: a clip that ends before the glyph leaves
/// that cell as it was.
#[test]
fn a_resting_button_recolours_nothing_outside_its_clip() {
    let th = th();
    let area = Rect::new(0, 0, 40, 1);
    let mut buf = Buffer::empty(area);
    let clip = Rect::new(0, 0, 3, 1);
    button(&mut buf, clip, 1, 0, &Command::Power(PowerAction::Lock), false, &th, th.blue);
    assert_eq!(buf[(3, 0)].fg, Color::Reset);
}

#[test]
fn every_command_row_has_its_glyph() {
    use crate::state::intent::command::Command::*;
    for (c, g) in [
        (Power(PowerAction::Lock), "󰌾"),
        (Power(PowerAction::Logout), "󰍃"),
        (Power(PowerAction::Reboot), "󰜉"),
        (Power(PowerAction::Poweroff), "󰐥"),
        (Open(External::Mixer), "󰝚"),
        (Open(External::Network), "󰖩"),
        (Open(External::Connections), "󰒓"),
        (Open(External::Bluetooth), "󰂯"),
        (ToggleDnd, "󰐕"),
        (GoTab(crate::state::tab::Tab::Home), "󰐕"),
    ] {
        assert_eq!(command_glyph(&c), g, "{c:?}");
    }
}
