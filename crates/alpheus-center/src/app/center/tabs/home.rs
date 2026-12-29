//! The Home tab's items: two sliders, three or four switches and the energy profile.
//!
//! This tab has no state and no code of its own beyond its list of items. What the items do is
//! shared code in `mod.rs`: `App::adjust` moves the two sliders, `App::toggle` changes the three
//! or four switches, and `Command::SetProfile` changes the energy profile. Their data
//! (`App::data`) is read by the worker, and the tab's row in `state/tab_spec.rs` says which domains and how
//! often.
//!
//! Never:
//! - run a tool: the worker runs `wpctl`, `brightnessctl`, `nmcli` and the others;
//! - draw anything: `views/home/` draws the dashboard and `ui/row.rs` the rows, from these items,
//!   and both find an item by its position in this list (`views/home/mod.rs` names the positions).
//!
//! See: docs/features/control-center.md.

use super::journal::wall_secs;
use crate::app::center::App;
use crate::backends::notifications::dnd_state::DndState;
use crate::run::worker::op::Op;
use crate::state::intent::action::Action;
use crate::state::item::Item;
use crate::state::item::slider_id::SliderId;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use alpheus_common::dnd::choices::{CHOICES, dnd_request, marked};
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_common::local_time::wall_clock::local_hm;
use alpheus_common::radios::kbd_backlight::Kbd;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::time::Instant;

/// The focusable items of the Home tab, in the order they are drawn: volume, brightness, the
/// keyboard backlight (only with an LED to show), Wi-Fi, Bluetooth, do not disturb, keep awake (only
/// when bar.toml's `[quick] keep_awake` has a `toggle`), night light (the same for `night_light`),
/// the energy profile.
pub(in crate::app) fn items(app: &App) -> Vec<Item> {
    let mut v = vec![Item::Slider(SliderId::Volume), Item::Slider(SliderId::Brightness)];
    if matches!(app.data.kbd, Loadable::Ready(Some(_))) {
        v.push(Item::Slider(SliderId::Kbd));
    }
    v.extend([Item::Toggle(ToggleId::Wifi), Item::Toggle(ToggleId::Bluetooth), Item::Toggle(ToggleId::Dnd)]);
    if app.session.keep_awake.is_some() {
        v.push(Item::Toggle(ToggleId::KeepAwake));
    }
    if app.session.night_light.is_some() {
        v.push(Item::Toggle(ToggleId::NightLight));
    }
    v.push(Item::Profile);
    v
}

/// The local hour and minute a timed do-not-disturb ends at.
pub(crate) fn dnd_end_hm(state: &DndState) -> Option<(u8, u8)> {
    let (h, m) = local_hm(state.until?)?;
    Some((u8::try_from(h).ok()?, u8::try_from(m).ok()?))
}

impl App {
    /// A toggle whose state was read and cannot be told: drawn as `·`, and pressed it still runs the toggle.
    pub fn toggle_unknown(&self, id: ToggleId) -> bool {
        match id {
            ToggleId::KeepAwake => matches!(self.data.keep_awake, Loadable::Ready(None)),
            ToggleId::NightLight => matches!(self.data.night_quick, Loadable::Ready(None)),
            _ => false,
        }
    }

    /// Presses Keep awake's or Night light's `[quick]` toggle (`on` is the state read): shown at once.
    pub(in crate::app) fn flip_quick(&mut self, id: ToggleId, on: bool) -> Op {
        if id == ToggleId::NightLight {
            self.data.night_quick = Loadable::Ready(Some(!on));
            return Op::ToggleNightLight { now_on: !on };
        }
        self.data.keep_awake = Loadable::Ready(Some(!on));
        Op::ToggleKeepAwake { now_on: !on }
    }

    /// A click on the focused item: a switch flips (Do not disturb's durations are Enter's and →'s),
    /// the rest does what Enter does.
    pub(in crate::app) fn click_activate(&mut self, now: Instant) {
        match self.focused() {
            Some(Item::Toggle(id)) => self.toggle(id, now),
            _ => self.activate(now),
        }
    }

    /// Opens the six durations, the cursor on the one the state marks (the first when none is).
    pub(in crate::app) fn dnd_open(&mut self) {
        let state = self.data.dnd.ready().copied();
        let at = marked(state.map(|s| s.on), state.as_ref().and_then(dnd_end_hm), self.session.dnd_until);
        self.overlay = Overlay::DndDurations(at.unwrap_or(0));
    }

    /// The durations list: ↑/↓ move, Enter chooses, Esc, ← or the quit key close.
    pub(in crate::app) fn key_dnd(&mut self, e: KeyEvent, now: Instant) {
        let action = if e.code == KeyCode::Esc { Some(Action::Back) } else { self.keymap.lookup(&e) };
        let Overlay::DndDurations(at) = &mut self.overlay else { return };
        match action {
            Some(Action::Up) => *at = at.saturating_sub(1),
            Some(Action::Down) => *at = (*at + 1).min(CHOICES.len() - 1),
            Some(Action::Activate) => {
                let at = *at;
                self.dnd_pick(at, now);
            }
            Some(Action::Back | Action::Quit | Action::Left) => self.overlay = Overlay::None,
            _ => {}
        }
    }

    /// Sends choice `i` as the panel does (`dnd_choices::dnd_request`), showing it at once.
    pub(in crate::app) fn dnd_pick(&mut self, i: usize, now: Instant) {
        self.overlay = Overlay::None;
        let Some(choice) = CHOICES.get(i) else { return };
        let wall = i64::try_from(wall_secs()).unwrap_or(0);
        let (op, state) = match dnd_request(*choice, self.session.dnd_until, wall) {
            Some(Request::Dnd(DndVerb::Off)) => (Op::SetDnd(false), DndState::default()),
            Some(Request::Dnd(_)) => (Op::SetDnd(true), DndState { on: true, until: None }),
            Some(Request::DndOn(end)) => {
                let until = match end {
                    DndEnd::For(s) => wall + i64::from(s),
                    DndEnd::Until(t) => i64::try_from(t).unwrap_or(0),
                };
                (Op::SetDndUntil(end), DndState { on: true, until: Some(until) })
            }
            _ => {
                self.toast("Do not disturb: that time cannot be placed".into(), true, now);
                return;
            }
        };
        self.data.dnd = Loadable::Ready(state);
        self.send_op(op);
    }
}

impl App {
    /// A press or drag on the gauge: the LED's level nearest to `percent` (0 allowed), shown at once.
    pub(in crate::app) fn kbd_set(&mut self, percent: i32) {
        let Some(Some(k)) = self.data.kbd.ready().cloned() else { return };
        self.kbd_send(k, |k| k.nearest(percent.clamp(0, 100) as u8));
    }

    /// `-`/`+` or the arrows: one step over the LED's own levels (one level on a small maximum, else
    /// the slider's percent step), the sign of `delta` choosing the way.
    pub(in crate::app) fn kbd_nudge(&mut self, delta: i32) {
        let Some(Some(k)) = self.data.kbd.ready().cloned() else { return };
        self.kbd_send(k, |k| k.stepped(delta > 0, crate::app::center::STEP as u8));
    }

    /// Sends the level `pick` chooses unless it is the one held.
    fn kbd_send(&mut self, k: Kbd, pick: impl Fn(&Kbd) -> u8) {
        let level = pick(&k);
        if level == k.level {
            return;
        }
        self.data.kbd = Loadable::Ready(Some(Kbd { level, ..k.clone() }));
        self.send_op(Op::SetKbd(k.device, level));
    }
}

/// A configured Keep awake: the test apps show its tile, so every Home snapshot keeps it.
#[cfg(test)]
pub(crate) fn test_keep_awake() -> crate::backends::power::keep_awake::KeepAwake {
    crate::backends::power::keep_awake::KeepAwake {
        toggle: alpheus_common::exec::argv::Argv::fixed(&["keep-awake-test"]),
        state: String::new(),
    }
}
