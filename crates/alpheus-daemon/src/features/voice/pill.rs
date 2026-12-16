//! The pill's rows: what its surface says, as a line and a row of buttons. Pure; the surface
//! draws them. A state, a count, a speed or a fixed note, never a word of what is read.
//!
//! Never: draw a word of the reading (the pill is built from a `ReadView`, which has none).

use super::Note;
use super::reader::ReadView;
use alpheus_common::launcher_ipc::{DictateVerb, ReadVerb, Request};

/// What the pill shows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PillView {
    Reading(ReadView),
    Recording,
    Transcribing,
    Note(Note),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    PauseResume,
    Slower,
    Faster,
    Next,
    Stop,
}

impl Button {
    /// The one cell it draws.
    pub fn glyph(self) -> char {
        match self {
            Button::PauseResume => '⏯',
            Button::Slower => '«',
            Button::Faster => '»',
            Button::Next => '⏭',
            Button::Stop => '■',
        }
    }
}

/// The pill's line and its buttons, in order.
pub fn rows(view: &PillView) -> (String, Vec<Button>) {
    match view {
        PillView::Reading(r) => {
            let mut line = format!("{} {}/{}", if r.paused { '⏸' } else { '♪' }, r.at, r.of);
            if r.waiting {
                line.push_str(" …");
            }
            let mut buttons = vec![Button::PauseResume];
            if let Some(speed) = r.speed {
                line.push_str(&format!(" ×{}", speed.text()));
                buttons.extend([Button::Slower, Button::Faster]);
            }
            buttons.extend([Button::Next, Button::Stop]);
            (line, buttons)
        }
        PillView::Recording => ("● recording".into(), vec![Button::Stop]),
        PillView::Transcribing => ("transcribing…".into(), vec![Button::Stop]),
        PillView::Note(note) => (note.text().into(), Vec::new()),
    }
}

/// The request a click on `button` makes: the same as `alpheus-launch --read …` or `--dictate`.
/// None for a button the view does not draw.
pub fn verb_of(view: &PillView, button: Button) -> Option<Request> {
    match (view, button) {
        (PillView::Reading(_), Button::PauseResume) => Some(Request::Read(ReadVerb::Pause)),
        (PillView::Reading(_), Button::Slower) => Some(Request::Read(ReadVerb::Slower)),
        (PillView::Reading(_), Button::Faster) => Some(Request::Read(ReadVerb::Faster)),
        (PillView::Reading(_), Button::Next) => Some(Request::Read(ReadVerb::Next)),
        (PillView::Reading(_), Button::Stop) => Some(Request::Read(ReadVerb::Stop)),
        (PillView::Recording, Button::Stop) => Some(Request::Dictate(DictateVerb::Toggle)),
        (PillView::Transcribing, Button::Stop) => Some(Request::Dictate(DictateVerb::Cancel)),
        _ => None,
    }
}

/// The button under `cell_x`, the first button's cell being `first_button_cell`: one cell per
/// glyph, one between.
pub fn hit(buttons: &[Button], cell_x: usize, first_button_cell: usize) -> Option<Button> {
    let at = cell_x.checked_sub(first_button_cell)?;
    if at % 2 != 0 {
        return None;
    }
    buttons.get(at / 2).copied()
}

/// The pill's margin from the edge: clear of the on-screen display's slot.
pub fn margin(osd_margin: u32, osd_height: u32) -> u32 {
    osd_margin + osd_height + 8
}

#[cfg(test)]
mod tests;
