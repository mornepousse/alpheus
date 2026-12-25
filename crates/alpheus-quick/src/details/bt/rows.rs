//! The Bluetooth detail's lines and their drawing.
//!
//! They are the devices' rows, their glyphs and tags, and the pairing code's line.
//!
//! Never: put a device in a log line, or panic. Same guardrails as `mod.rs`.

use super::code::Code;
use super::{Bt, FORGET_TAG, GENERIC, HEADSET, KEYBOARD, MOUSE, NEARBY, OFF_NOTE, PAIRED_TAG, PHONE, ROWS_MAX, SPEAKER};
use crate::layout::draw::{note_row, text_row};
use crate::layout::line::Line;
use crate::panel::question::Question;
use crate::panel::quick::{FAILED_TAG, RUNNING_TAG};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_sources::bluetooth::bt_entry::BtEntry;
use alpheus_sources::bluetooth::bt_kind::BtKind;
use std::time::Instant;

impl Bt {
    /// How many of `devices()` are paired: they come first.
    fn paired_listed(&self) -> usize {
        // Its only caller, `lines`, has already returned for an adapter that is not powered, so this
        // check is never the one that decides; it keeps the count in step with `devices`.
        if !self.powered() {
            return 0;
        }
        match &self.view {
            Some(v) => v.paired.len().min(ROWS_MAX),
            None => 0,
        }
    }

    /// Before each use: a selected device no longer listed gives the selection to the header (it
    /// never jumps onto another device).
    pub fn fit(&mut self) {
        if let Some(p) = &self.selected
            && !self.devices().iter().any(|d| &d.path == p)
        {
            self.selected = None;
        }
    }

    /// The detail's lines: its header, a separator, then (once a view is read) `Bluetooth is off`,
    /// or the paired devices, the `Nearby` heading and the nearby ones. A device whose pairing code
    /// is shown is followed by the code's line.
    pub fn lines(&self) -> Vec<Line> {
        let mut v = vec![Line::BtHeader, Line::Separator];
        if self.view.is_none() {
            return v;
        }
        if !self.powered() {
            v.push(Line::BtNote(OFF_NOTE));
            return v;
        }
        let devices = self.devices();
        let paired = self.paired_listed();
        let shown = match &self.code {
            Some(Code::Shown { device, .. }) => devices.iter().position(|d| &d.path == device),
            _ => None,
        };
        for i in 0..paired {
            push_device(&mut v, i, shown);
        }
        v.push(Line::BtNearby);
        for i in paired..devices.len() {
            push_device(&mut v, i, shown);
        }
        v
    }

    /// Whether `line` is selected: the header when no device is, a device by its object path.
    /// `devices` is `devices()`, computed once per pass.
    pub fn is_selected(&self, line: Line, devices: &[&BtEntry]) -> bool {
        match line {
            Line::BtHeader => self.selected.is_none(),
            Line::BtDevice(i) => devices.get(i).is_some_and(|d| self.selected.as_deref() == Some(d.path.as_str())),
            _ => false,
        }
    }

    /// One detail line into `g` (`WIDTH + 2` wide, a pad cell each side); `devices` is `devices()`,
    /// computed once per pass. `selected` is whether the line is the selected one (its band).
    pub fn draw(&self, g: &mut Grid, line: Line, devices: &[&BtEntry], confirm: Option<&(Question, Instant)>, selected: bool) {
        let end = g.width();
        match line {
            Line::BtHeader => {
                let value = match &self.view {
                    None => "",
                    Some(_) if self.powered() => "on",
                    Some(_) => "off",
                };
                text_row(g, None, "‹ Bluetooth", value, Style::MUTED, selected);
            }
            Line::BtCode => {
                if let Some(Code::Shown { text, .. }) = &self.code {
                    g.write(5, end.saturating_sub(1), &format!("Type {text} then ⏎"), Style::ACCENT);
                }
            }
            Line::BtNearby => {
                g.write(1, end.saturating_sub(1), NEARBY, Style::MUTED);
            }
            Line::BtNote(note) => note_row(g, note),
            Line::BtDevice(i) => {
                if let Some(d) = devices.get(i) {
                    let (tag, style) = self.tag(d, confirm);
                    device_row(g, d, &tag, style, selected);
                }
            }
            _ => {}
        }
    }

    /// A device's tag, the first that applies: its forget question, its code
    /// question, its action running, its failure, paired.
    fn tag(&self, d: &BtEntry, confirm: Option<&(Question, Instant)>) -> (String, Style) {
        // Whether the object path `p` is this device's.
        let is = |p: &str| p == d.path;
        if matches!(confirm, Some((Question::Forget(p), _)) if is(p)) {
            return (FORGET_TAG.into(), Style::WARN);
        }
        if let Some(Code::Question { device, passkey, .. }) = &self.code
            && is(device)
        {
            return (format!("Code {}? ⏎", Bt::format_code(*passkey)), Style::ACCENT);
        }
        if self.action.as_ref().and_then(|a| a.device.as_deref()).is_some_and(is) {
            return (RUNNING_TAG.into(), Style::MUTED);
        }
        if self.failed.as_ref().is_some_and(|(p, _)| is(p)) {
            return (FAILED_TAG.into(), Style::WARN);
        }
        if d.paired && !d.connected { (PAIRED_TAG.into(), Style::MUTED) } else { (String::new(), Style::MUTED) }
    }
}

/// The glyph a device of this kind shows in the detail.
fn kind_glyph(kind: BtKind) -> char {
    match kind {
        BtKind::Headset => HEADSET,
        BtKind::Keyboard => KEYBOARD,
        BtKind::Mouse => MOUSE,
        BtKind::Speaker => SPEAKER,
        BtKind::Phone => PHONE,
        BtKind::Other => GENERIC,
    }
}

/// Pushes the line of the device at index `i` of `devices()`, and under it the code's line when
/// that device is the one whose code is shown (`shown`).
fn push_device(v: &mut Vec<Line>, i: usize, shown: Option<usize>) {
    v.push(Line::BtDevice(i));
    if shown == Some(i) {
        v.push(Line::BtCode);
    }
}

/// One device's row, as "● 󰋋 Headset" or "  󰌌 Keyboard      paired": ● on a connected one
/// in the accent, the kind's glyph, the label cut to fit (`?` when empty), the tag right-aligned
/// one cell from the end. Selected: the band across the whole row.
fn device_row(g: &mut Grid, d: &BtEntry, tag: &str, tag_style: Style, selected: bool) {
    let end = g.width();
    let room = match text_width(tag) {
        0 => 1,
        w => w + 2,
    };
    let label = if d.label.trim().is_empty() { "?" } else { d.label.as_str() };
    let label = truncate(label, end.saturating_sub(5).saturating_sub(room));
    let text = format!("{} {label}", kind_glyph(d.kind));
    let mark = if d.connected { '●' } else { ' ' };
    text_row(g, Some(mark), &text, tag, tag_style, selected);
}
