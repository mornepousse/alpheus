//! `Look`, which of the two drawings a sheet takes.

/// How a sheet is laid out. `Classic` is the launcher's modes: whole rows from the field down to
/// the footer. `Panel` is the Super+X panel's: half a row, not a whole one, between the search
/// field and the tabs, and a small gap between its tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Classic,
    Panel,
}
