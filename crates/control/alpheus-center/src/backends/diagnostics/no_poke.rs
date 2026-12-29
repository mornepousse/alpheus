//! `NoPoke`, the poke of a control center with no daemon wired.

use crate::backends::diagnostics::poke::DaemonPoke;
use crate::backends::diagnostics::poke_answer::PokeAnswer;

/// No daemon wired: always unreachable (the tests that must never touch a socket).
pub struct NoPoke;

impl DaemonPoke for NoPoke {
    fn failed_refresh(&self) -> PokeAnswer {
        PokeAnswer::Unreachable("not wired".into())
    }
}
