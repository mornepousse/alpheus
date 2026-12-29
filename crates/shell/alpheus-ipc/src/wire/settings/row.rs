//! `Row`, one settable key as the daemon holds it.

use crate::wire::settings::origin::Origin;
use alpheus_common::settings::keys::Key;

/// One settable key as the daemon holds it. Values are one-line TOML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: &'static Key,
    pub origin: Origin,
    /// The value in effect (for a stale row, the saved one).
    pub value: String,
    /// What the user's file says, when it differs from `value` (the masked file value).
    pub file_value: Option<String>,
    pub note: Option<String>,
}
