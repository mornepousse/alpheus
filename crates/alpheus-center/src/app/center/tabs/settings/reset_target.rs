//! `ResetTarget`, what a reset of the Settings tab clears.

use alpheus_common::settings::keys::page::Page;

/// What a reset that restarts the daemon resets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetTarget {
    Key(&'static str),
    Page(Page),
}
