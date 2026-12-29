//! `Picker`, one pick in progress.
//!
//! Never: change its answer once it has given `Picked` or `Cancelled`; log, or panic.
//! See: docs/features/captures.md

use crate::pick::pick_input::PickInput;
use crate::pick::pick_state::PickState;

/// One pick in progress: where the pointer is, and how it ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picker {
    pointer: Option<(f64, f64)>,
    end: PickState,
}

impl Default for Picker {
    fn default() -> Picker {
        Picker { pointer: None, end: PickState::Picking }
    }
}

impl Picker {
    /// Where the pointer is, once it has come over the surface.
    pub fn pointer(&self) -> Option<(f64, f64)> {
        self.pointer
    }

    /// Applies one input and gives the state after it. A pick before the pointer ever came over the
    /// surface has nothing to pick and is ignored.
    pub fn apply(&mut self, input: PickInput) -> PickState {
        if self.end != PickState::Picking {
            return self.end;
        }
        match input {
            PickInput::Motion(x, y) => self.pointer = Some((x, y)),
            PickInput::Pick => {
                if let Some(at) = self.pointer {
                    self.end = PickState::Picked(at);
                }
            }
            PickInput::Cancel => self.end = PickState::Cancelled,
        }
        self.end
    }
}
