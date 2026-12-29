//! `DiagItem`, a row of the Diagnostics tab.

use crate::diagnostics::query::scope::Scope;
use alpheus_common::diagnostics::query::preset::Preset;

/// One focusable row of the overview, in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagItem {
    /// A failing Session health row (index into `App::health_rows`): focusable to read its fix.
    HealthRow(usize),
    Failed(Scope, String),
    Loop(Scope, String),
    /// Index into the crashes.
    Crash(usize),
    Boot,
    Preset(Preset),
    Report,
}
