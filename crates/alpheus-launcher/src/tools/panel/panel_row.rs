//! `PanelRow`, one row of the panel's list.

use crate::tools::panel::label::Label;

/// A row of the open tab: a section label, or a tool (an index into `Catalog::entries`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelRow {
    Section(Label),
    Tool(usize),
}
