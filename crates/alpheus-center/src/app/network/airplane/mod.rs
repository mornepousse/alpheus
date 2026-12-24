//! Airplane mode in the Network tab: the first row, the same switch as the quick panel's.
//!
//! The row is shown while `[quick] airplane` is on and rfkill lists a radio (`data.airplane` is
//! `Ready(Some(_))`). Space flips all three radio types with the panel's `rfkill` line
//! (`quick_argv::airplane_argv`); when every radio is held off by a kill switch there is nothing
//! to flip and the row reads `hard blocked`.
//!
//! Never: run `rfkill` (the worker does); build a line of its own.
//!
//! See: docs/features/control-center.md.

use crate::app::App;
use crate::run::worker::op::Op;
use crate::state::loadable::Loadable;
use alpheus_common::radios::rfkill::airplane::Airplane;

impl App {
    /// Whether the airplane row is listed.
    pub(super) fn airplane_shown(&self) -> bool {
        matches!(self.data.airplane, Loadable::Ready(Some(_)))
    }

    /// Whether every radio is held off by a kill switch (the row reads `hard blocked`).
    pub fn airplane_hard_blocked(&self) -> bool {
        matches!(self.data.airplane, Loadable::Ready(Some(Airplane::HardBlocked)))
    }

    /// Flips the switch (`on`: the state shown now): shown at once, queued for the worker. A hard
    /// block has nothing to flip.
    pub(crate) fn toggle_airplane(&mut self, on: bool) {
        if self.airplane_hard_blocked() {
            return;
        }
        self.data.airplane = Loadable::Ready(Some(if on { Airplane::Off } else { Airplane::On }));
        self.send_op(Op::SetAirplane(!on));
    }
}

#[cfg(test)]
mod tests;
