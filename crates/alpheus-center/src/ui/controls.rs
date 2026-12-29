//! The rail layout's controls: hued headings, knob gauges, ON/off switches and glyph buttons.
//!
//! They are drawn only under `Chrome::Rail`; the classic layout keeps `row.rs`'s own bars and
//! brackets. All are methods of `Brush`. `heading` and `heading_to` draw a title and a rule and
//! return nothing; `switch` draws a `Loadable<bool>` (`…` while loading, `✗` and the message when
//! failed) and returns nothing; `gauge` draws a `Loadable<u8>` and returns the rectangle a click
//! needs (`Option<Rect>`); `button` draws a `Command` and returns the width it took.
//!
//! Never:
//! - write outside its clip: text goes through `draw::put`, and the one cell `button` recolours is
//!   written only after its own clip check;
//! - change the `App`, or know what the control does when used: `app/center/input/mouse.rs` does that from the
//!   regions the caller records.
//!
//! See: docs/features/control-center.md.

use super::draw::put;
use super::ink::{self, Ink};
use crate::look::shape::Shape;
use crate::look::theme::Theme;
use crate::state::intent::command::Command;
use crate::state::intent::external::External;
use crate::state::loadable::Loadable;
use alpheus_common::backends::power::action::PowerAction;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

/// Maximum width of a gauge, and of a heading's rule.
pub const GAUGE_W: u16 = 40;

/// The cells a gauge's tail (`" 100%"` plus `" 󰝟 muted"`) needs after the bar.
const TAIL_ROOM: u16 = 13;

/// What a control is drawn with: the cells it may write, the theme and the tab's hue.
pub struct Brush<'a> {
    buf: &'a mut Buffer,
    clip: Rect,
    th: &'a Theme,
    hue: Color,
}

impl<'a> Brush<'a> {
    pub fn new(buf: &'a mut Buffer, clip: Rect, th: &'a Theme, hue: Color) -> Self {
        Brush { buf, clip, th, hue }
    }

    /// A section heading: upper-case, bold, in the tab's hue, then a quiet rule.
    pub fn heading(&mut self, x: u16, y: u16, text: &str) {
        self.heading_to(x, y, text, None);
    }

    /// `heading`, its rule running up to column `rule_end` (exclusive) instead of its usual length.
    pub fn heading_to(&mut self, x: u16, y: u16, text: &str, rule_end: Option<u16>) {
        let w = self.put(x, y, &text.to_uppercase(), Style::default().fg(self.hue).add_modifier(Modifier::BOLD));
        let end = match rule_end {
            Some(end) => end,
            None => x.saturating_add(w + 1 + GAUGE_W),
        }
        .min(self.clip.right());
        for k in x.saturating_add(w + 1)..end {
            self.put(k, y, "─", Style::default().fg(self.th.raised));
        }
    }

    /// A thin line gauge with a knob, the value right of it. Returns the bar's rect (for clicks), or
    /// none when the room is too narrow for a bar (then only `"62 %"`).
    pub fn gauge(&mut self, x: u16, y: u16, v: &Loadable<u8>, muted: bool) -> Option<Rect> {
        let th = self.th;
        match v {
            Loadable::Loading => {
                self.put(x, y, "…", Style::default().fg(th.muted));
                None
            }
            Loadable::Failed(e) => {
                self.put(x, y, &format!("✗ {e}"), Style::default().fg(th.error));
                None
            }
            Loadable::Ready(p) => {
                let w = GAUGE_W.min(self.clip.right().saturating_sub(x).saturating_sub(TAIL_ROOM));
                if w < 3 {
                    self.put(x, y, &format!("{p} %"), Style::default().fg(th.fg));
                    return None;
                }
                // The knob and the filled part are glyphs: the hue (or `fg_dim`) where it reads on what is
                // under the gauge (a focused row's band), else `fg`.
                let under = match self.buf.cell((x, y)) {
                    Some(c) if c.bg != Color::Reset => c.bg,
                    _ => th.bg,
                };
                self.knob_line((x, y), w, *p, th.ink(if muted { th.muted } else { self.hue }, under, 3.0));
                let mut tail = format!(" {p:>3}%");
                if muted {
                    tail.push_str(" 󰝟 muted");
                }
                let tail_ink = if muted { th.ink(th.muted, under, 3.0) } else { th.fg };
                self.put(x + w, y, &tail, Style::default().fg(tail_ink).add_modifier(Modifier::BOLD));
                Some(Rect::new(x, y, w, 1))
            }
        }
    }

    /// The gauge's line of `w` cells: the filled part, then the knob, then the rest.
    fn knob_line(&mut self, (x, y): (u16, u16), w: u16, p: u8, ink: Color) {
        let filled = (u32::from(p.min(100)) * u32::from(w - 1) + 50) / 100;
        for k in 0..w {
            let k32 = u32::from(k);
            let (g, c) = if k32 < filled {
                ("━", ink)
            } else if k32 == filled {
                ("●", ink)
            } else {
                ("─", self.th.raised)
            };
            self.put(x + k, y, g, Style::default().fg(c));
        }
    }

    /// A pill switch: `ON` filled with the hue, `off` on `raised`; `…` while loading, `✗ e` on failure.
    pub fn switch(&mut self, x: u16, y: u16, v: &Loadable<bool>) {
        let th = self.th;
        let behind = match self.buf.cell((x, y)).map(|c| c.bg) {
            Some(Color::Reset) | None => th.bg,
            Some(c) => c,
        };
        match v {
            Loadable::Loading => {
                self.put(x, y, "…", Style::default().fg(th.muted));
            }
            Loadable::Failed(e) => {
                self.put(x, y, &format!("✗ {e}"), Style::default().fg(th.error));
            }
            Loadable::Ready(true) => {
                let ink = Ink { fg: th.on_accent, fill: self.hue, behind, bold: true };
                ink::chip(self.buf, self.clip, x, y, " ON   ● ", ink, th.shape);
            }
            Loadable::Ready(false) => {
                let fill = if th.shape == Shape::Line { th.muted } else { th.raised };
                let fg = th.ink(th.muted, fill, 3.0);
                ink::chip(self.buf, self.clip, x, y, " ○  off ", Ink { fg, fill, behind, bold: false }, th.shape);
            }
        }
    }

    fn put(&mut self, x: u16, y: u16, text: &str, style: Style) -> u16 {
        put(self.buf, self.clip, x, y, text, style)
    }
}

/// The glyph in front of a button's label, by what the command does (not by its text).
pub fn command_glyph(c: &Command) -> &'static str {
    match c {
        Command::Power(PowerAction::Lock) => "󰌾",
        Command::Power(PowerAction::Logout) => "󰍃",
        Command::Power(PowerAction::Reboot) => "󰜉",
        Command::Power(PowerAction::Poweroff) => "󰐥",
        Command::BatteryAsk(true) => "󰂄",
        Command::BatteryAsk(false) => "󰁹",
        Command::Open(External::Mixer) => "󰝚",
        Command::Open(External::Network) => "󰖩",
        Command::Open(External::Connections) => "󰒓",
        Command::Open(External::Bluetooth) => "󰂯",
        _ => "󰐕",
    }
}

impl Brush<'_> {
    /// A labelled button, every one of the same width; the focused one is filled with the hue.
    /// Returns the width drawn.
    pub fn button(&mut self, x: u16, y: u16, c: &Command, focused: bool) -> u16 {
        let th = self.th;
        let line = th.shape == Shape::Line;
        // Resting: the label in `fg` on `raised` (the data's 3.5:1), only the glyph in the hue, and only
        // where the hue reads there (3:1); focused: `on_accent` on the hue.
        let (fg, fill) = if focused { (th.on_accent, self.hue) } else { (th.fg, th.raised) };
        let fill = if line { self.hue } else { fill };
        let behind = if focused && !line { th.selection } else { th.bg };
        let glyph = command_glyph(c);
        let text = format!("  {glyph}  {:<20} 󰁔  ", c.label());
        let w = ink::chip(self.buf, self.clip, x, y, &text, Ink { fg, fill, behind, bold: focused }, th.shape);
        if !focused && !line {
            // The glyph is the third cell: after the two leading spaces, and after the round cap when there is one.
            let gx = x + 2 + u16::from(th.shape == Shape::Round);
            let gh = th.ink(self.hue, th.raised, 3.0);
            // The glyph's cell is recoloured only when it lies inside the clip and the buffer.
            if self.clip.contains((gx, y).into())
                && let Some(cell) = self.buf.cell_mut((gx, y))
            {
                cell.set_fg(gh);
            }
        }
        w
    }
}
