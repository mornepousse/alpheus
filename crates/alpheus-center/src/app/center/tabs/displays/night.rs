//! The Displays tab's night light row, cycled with ←/→ and sent as `night-light auto|on|off`.
//! It reads `auto`, `on until 07:12` or `off until 07:12`.
//!
//! The light itself is the daemon's (its gamma controls, its schedule, its clock tick); this row
//! only asks and reads again. A choice the daemon refuses is said in the row, never as a toast.
//!
//! Never:
//! - run a tool or touch the compositor: `Op::NightSet` leaves through `send_op`;
//! - show the row without the daemon's answer: it is hidden while the light is `off` (no
//!   `[auto] night_light`, or no gamma control) and while the read has not come.
//!
//! See: docs/features/auto.md, docs/features/control-center.md.

use crate::app::center::App;
use crate::run::worker::op::Op;
use crate::state::loadable::Loadable;
use alpheus_common::backends::result::BResult;
use alpheus_common::launcher_ipc::verbs::night_set::NightSet;
use alpheus_common::wire::night::NightBody;
use alpheus_common::wire::night::state::NightState;
use std::time::Instant;

/// Is the row shown: the daemon has a light to drive.
pub(super) fn present(app: &App) -> bool {
    matches!(app.data.night_auto, Loadable::Ready(NightBody::On { .. }))
}

/// What the row says of `body`: the state, between arrows while it can be changed. None for `Off`.
pub fn night_text(body: &NightBody) -> Option<String> {
    let NightBody::On { state, in_use } = body else { return None };
    if *in_use {
        return Some("in use".into());
    }
    let at = |m: u16| format!("{:02}:{:02}", m / 60, m % 60);
    Some(match state {
        NightState::Auto => "‹ auto ›".into(),
        NightState::OnUntil(m) => format!("‹ on until {} ›", at(*m)),
        NightState::OffUntil(m) => format!("‹ off until {} ›", at(*m)),
    })
}

/// ←/→ (or Enter, forward): the next state of `auto → on → off`, asked of the daemon. Nothing when
/// the light is in use (another client holds the outputs).
pub(in crate::app) fn night_adjust(app: &mut App, dir: i32) {
    let Loadable::Ready(NightBody::On { state, in_use: false }) = app.data.night_auto else { return };
    let now = match state {
        NightState::Auto => 0,
        NightState::OnUntil(_) => 1,
        NightState::OffUntil(_) => 2,
    };
    app.displays.night_note = None;
    app.send_op(Op::NightSet(NightSet::ALL[(now + dir).rem_euclid(3) as usize]));
}

/// The daemon answered a choice: read again; a refusal is kept for the row.
pub(in crate::app) fn night_done(app: &mut App, r: BResult<()>, now: Instant) {
    app.displays.night_note = r.err().map(|e| e.to_string());
    app.refresh_tab(now);
}
