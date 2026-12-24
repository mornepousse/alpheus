//! `Heard`, what a sound message means for the OSD.

use crate::osd::pill::Pill;

/// What a sound message means for the OSD: nothing to show, the baseline, or a pill to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// The first state after pw-dump (re)started: kept, never shown.
    Baseline,
    Quiet,
    Show(Pill),
}
