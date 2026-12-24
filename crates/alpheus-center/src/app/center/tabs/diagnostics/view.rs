//! `View`, what the Diagnostics tab shows in place of its list.

use crate::app::center::tabs::journal::JournalView;
use crate::app::center::tabs::report_views::ReportView;
use crate::app::center::tabs::report_views::boot_view::BootView;

/// What the tab is showing: the overview, or a view opened from one of its rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Overview,
    Journal(Box<JournalView>),
    Boot(BootView),
    Report(ReportView),
}
