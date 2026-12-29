//! `BootView`, the boot times shown in the Diagnostics tab.

use crate::app::center::tabs::report_views::boot_read::BootRead;
use std::cell::Cell;

/// The boot report: what the worker read, and where the view is scrolled to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BootView {
    /// None while the worker reads.
    pub read: Option<BootRead>,
    pub scroll: usize,
    pub page: Cell<usize>,
}

impl BootView {
    /// The lines the view takes: both lists (an error counts as one line each) and three more for
    /// the headings; none before the read has come.
    pub fn lines(&self) -> usize {
        let Some((blame, chain)) = &self.read else { return 0 };
        let blame_lines = match blame {
            Ok(units) => units.len(),
            Err(_) => 1,
        };
        let chain_lines = match chain {
            Ok(lines) => lines.len(),
            Err(_) => 1,
        };
        blame_lines + chain_lines + 3
    }
}
