//! `Item`, one action the popup can offer, the actions each state offers and their faces.

use crate::focus::timer::Timer as Model;
use alpheus_bar::layout::icons::{PLUS, STOP, STOPWATCH, WORK};
use alpheus_bar::layout::segments::glyphs::{PAUSE, PLAY, SKIP_NEXT};
use alpheus_vocab::timer::timer_chip::TIMER;

/// One action the popup can offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Countdown,
    Pomodoro,
    Stopwatch,
    Pause,
    Resume,
    Add,
    Skip,
    Stop,
    /// Cancels the scheduled shutdown (the timer is not touched).
    CancelShutdown,
}

/// The actions the state offers, top to bottom.
///
/// An idle timer offers the three ways to start one. A timer that runs or is paused offers
/// Pause (when running) or Resume (when paused), then what only its kind has (Add 1 min for a
/// countdown, Skip for a Pomodoro), then Stop.
pub fn items(t: &Model) -> Vec<Item> {
    items_with(t, false)
}

/// The actions the state offers, and a last row that cancels the scheduled shutdown while one is
/// pending (`shutdown`).
pub fn items_with(t: &Model, shutdown: bool) -> Vec<Item> {
    let toggle = if t.running() { Item::Pause } else { Item::Resume };
    let mut rows = match t {
        Model::Idle { .. } => vec![Item::Countdown, Item::Pomodoro, Item::Stopwatch],
        Model::Countdown { .. } => vec![toggle, Item::Add, Item::Stop],
        Model::Pomodoro { .. } => vec![toggle, Item::Skip, Item::Stop],
        Model::Stopwatch { .. } => vec![toggle, Item::Stop],
    };
    if shutdown {
        rows.push(Item::CancelShutdown);
    }
    rows
}

/// An action's glyph and label.
pub(super) fn item_face(item: Item) -> (char, &'static str) {
    match item {
        Item::Countdown => (TIMER, "Timer"),
        Item::Pomodoro => (WORK, "Pomodoro"),
        Item::Stopwatch => (STOPWATCH, "Stopwatch"),
        Item::Pause => (PAUSE, "Pause"),
        Item::Resume => (PLAY, "Resume"),
        Item::Add => (PLUS, "Add 1 min"),
        Item::Skip => (SKIP_NEXT, "Skip"),
        Item::Stop => (STOP, "Stop"),
        Item::CancelShutdown => (STOP, "Cancel shutdown"),
    }
}
