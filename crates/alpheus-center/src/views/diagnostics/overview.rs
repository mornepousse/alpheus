//! The overview drawn: a `Pen` puts each line in the cells and leaves its clickable regions.

use crate::app::center::App;
use crate::look::shape::Shape;
use crate::ui::draw::{put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::ink::{self, Ink};
use crate::ui::rail::tab_hue;
use crate::ui::render::Chrome;
use crate::views::diagnostics::lines::lines;
use crate::views::diagnostics::{Kind, Ln, Seg, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

/// What the overview's lines are drawn with: where, for which state, and the hits they leave.
struct Pen<'a> {
    buf: &'a mut Buffer,
    body: Rect,
    app: &'a App,
    hits: &'a mut HitMap,
    /// The rail chrome (bands and chips) rather than the plain one (`▶` and brackets).
    rail: bool,
    hue: Color,
}

/// The theme's colour for a tone, as readable (at least 3:1) over `over`.
fn tone_color(app: &App, tone: Tone, over: Color) -> Color {
    let th = &app.theme;
    let c = match tone {
        Tone::Fg => return th.fg,
        Tone::Muted => th.muted,
        Tone::Ok => th.ok,
        Tone::Err => th.error,
        Tone::Warn => th.warn,
    };
    th.ink(c, over, 3.0)
}

/// Draws the overview's lines from the first that keeps the focused row in view, adding the
/// clickable region of each focusable one to `hits`.
pub(super) fn overview(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let rail = chrome == Chrome::Rail;
    let hue = tab_hue(&app.theme, app.tab);
    let ls = lines(app, body.width);
    let focus_row = ls
        .iter()
        .position(|l| l.item == Some(app.focus) || matches!(&l.kind, Kind::Chips(c) if c.iter().any(|(i, _)| *i == Some(app.focus))))
        .unwrap_or(0);
    let h = usize::from(body.height);
    let offset = if focus_row >= h { focus_row + 1 - h } else { 0 };
    let mut pen = Pen { buf, body, app, hits, rail, hue };
    for (n, l) in ls.iter().skip(offset).take(h).enumerate() {
        pen.line(l, body.y + n as u16);
    }
}

impl Pen<'_> {
    /// Draws the line `l` on row `y`.
    fn line(&mut self, l: &Ln, y: u16) {
        let focused = l.item == Some(self.app.focus) && l.item.is_some();
        match &l.kind {
            Kind::Heading(right) => self.heading(l, y, right.as_ref()),
            Kind::Plain => self.plain(l, y, focused),
            Kind::Chips(chips) => self.chips(chips, y),
            Kind::Button => self.button(l, y, focused),
        }
    }

    fn heading(&mut self, l: &Ln, y: u16, right: Option<&(String, Tone)>) {
        let (th, body) = (&self.app.theme, self.body);
        let title = match l.segs.first() {
            Some(seg) => seg.0.as_str(),
            None => "",
        };
        if self.rail {
            // The rule runs up to one space before the summary.
            let rule_end = right.map(|(t, _)| body.right().saturating_sub(t.chars().count() as u16 + 1));
            crate::ui::controls::Brush::new(self.buf, body, th, self.hue).heading_to(body.x, y, title, rule_end);
        } else {
            put(self.buf, body, body.x, y, title, Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
        }
        if let Some((text, tone)) = right {
            let w = text.chars().count() as u16;
            let x = body.right().saturating_sub(w);
            put(self.buf, body, x, y, text, Style::default().fg(tone_color(self.app, *tone, th.bg)));
        }
    }

    fn plain(&mut self, l: &Ln, y: u16, focused: bool) {
        let (app, body, rail, hue) = (self.app, self.body, self.rail, self.hue);
        let th = &app.theme;
        let line = th.shape == Shape::Line;
        let behind = if focused && rail && !line { th.selection } else { th.bg };
        if let Some(i) = l.item {
            self.hits.push(Rect::new(body.x, y, body.width, 1), Target::Item(i));
            if focused {
                if rail {
                    ink::band(self.buf, Rect::new(body.x, y, body.width, 1), th.selection, hue, th.bg, th.shape);
                } else {
                    put(self.buf, body, body.x, y, "▶", Style::default().fg(th.accent));
                }
            }
        }
        let mut x = body.x + 2;
        for Seg(text, tone) in &l.segs {
            let mut style = Style::default().fg(tone_color(app, *tone, behind));
            if focused {
                style = style.add_modifier(Modifier::BOLD);
                if rail && !line {
                    style = style.bg(th.selection);
                }
            }
            // Cut with a visible `…` rather than by the clip.
            let room = usize::from(body.right().saturating_sub(x));
            x = x.saturating_add(put(self.buf, body, x, y, &truncate(text, room), style));
        }
    }

    fn chips(&mut self, chips: &[(Option<usize>, String)], y: u16) {
        let (app, body, rail, hue) = (self.app, self.body, self.rail, self.hue);
        let th = &app.theme;
        let line = th.shape == Shape::Line;
        let mut x = body.x + 2;
        for (item, label) in chips {
            let on = *item == Some(app.focus) && item.is_some();
            let w = if rail {
                let (fg, fill) = if on { (th.on_accent, hue) } else { (th.ink(th.muted, th.raised, 3.0), th.raised) };
                let fill = if line && !on { th.muted } else { fill };
                ink::chip(self.buf, body, x, y, label, Ink { fg, fill, behind: th.bg, bold: on }, th.shape)
            } else {
                let style = if on { th.filled() } else { Style::default().fg(th.accent) };
                put(self.buf, body, x, y, &format!("[{}]", label.trim()), style)
            };
            if let Some(i) = item {
                self.hits.push(Rect::new(x, y, w, 1), Target::Item(*i));
            }
            x = x.saturating_add(w + 1);
        }
    }

    fn button(&mut self, l: &Ln, y: u16, focused: bool) {
        let (app, body, rail, hue) = (self.app, self.body, self.rail, self.hue);
        let th = &app.theme;
        let Some(i) = l.item else { return };
        let label = " 󰃤 Bug report… ";
        let w = if rail {
            let (fg, fill) = if focused { (th.on_accent, hue) } else { (th.fg, th.raised) };
            let fill = if th.shape == Shape::Line { hue } else { fill };
            ink::chip(self.buf, body, body.x + 2, y, label, Ink { fg, fill, behind: th.bg, bold: focused }, th.shape)
        } else {
            put(self.buf, body, body.x + 2, y, "[ Bug report… ]", if focused { th.filled() } else { Style::default().fg(th.accent) })
        };
        if !rail && focused {
            put(self.buf, body, body.x, y, "▶", Style::default().fg(th.accent));
        }
        self.hits.push(Rect::new(body.x, y, w + 2, 1), Target::Item(i));
    }
}
