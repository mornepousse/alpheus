//! The actions sent to the worker and not yet answered, and the reads they hold back.

use super::App;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;

impl App {
    /// Sends an action to the thread and records the domains it touches.
    pub(super) fn send_op(&mut self, op: Op) {
        for d in op.domains() {
            *self.pending.entry(*d).or_default() += 1;
        }
        self.requests.push(Request::Do(op));
    }

    /// The action got its response (done or dropped by coalescing).
    pub(super) fn op_answered(&mut self, op: &Op) {
        for d in op.domains() {
            if let Some(n) = self.pending.get_mut(d) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    self.pending.remove(d);
                }
            }
        }
    }

    /// Whether an action on `d` is still waiting for its answer (see the `pending` field).
    pub(super) fn is_pending(&self, d: Domain) -> bool {
        self.pending.contains_key(&d)
    }
}
