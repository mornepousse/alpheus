//! `ProfileMatch`, which profile fits the plugged-in outputs.

use super::{Profile, assign};
use crate::displays::output::Output;

/// Result of looking for the profile that fits the plugged-in screens.
#[derive(Debug, PartialEq, Eq)]
pub enum ProfileMatch<'p> {
    Matches(&'p Profile),
    /// The first otherwise-matching profile has two screens that look the
    /// same and no hint to tell them apart: nothing is applied.
    Ambiguous,
    NoMatch,
}

/// The first profile (file order) whose screens map one to one onto `outs`.
pub fn match_profile<'p>(profiles: &'p [Profile], outs: &[Output]) -> ProfileMatch<'p> {
    for p in profiles {
        if p.screens.len() != outs.len() {
            continue;
        }
        let a = assign(p, outs);
        if a.complete() {
            return if a.has_tie() { ProfileMatch::Ambiguous } else { ProfileMatch::Matches(p) };
        }
    }
    ProfileMatch::NoMatch
}
