//! The Super+X command panel's model: its tabs, rows and actions.
//!
//! The rows are those of the open tab; the actions are the ones a
//! tool's detail card lists. Pure: no thread, no command, no log.
//!
//! See: docs/features/tools-menu.md ("The command panel").

pub mod action;
pub mod label;
pub mod line;
pub mod page;
pub mod panel_row;
pub mod recent;
pub mod slot;
pub mod tab;

use crate::tools::catalog::Catalog;
use crate::tools::catalog::item::Item;
use crate::tools::panel::label::Label;
use crate::tools::panel::panel_row::PanelRow;
use crate::tools::panel::tab::Tab;
#[cfg(test)]
mod tests;

/// The panel's tabs, the open one and its rows. Built at open and at each tab change, from the
/// catalog and the Recent entries read once at open: nothing else is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub tabs: Vec<Tab>,
    /// An index into `tabs`.
    pub active: usize,
    pub rows: Vec<PanelRow>,
}

impl Panel {
    /// The panel on tab `active` (past the last: the last), `recent` its Recent section.
    pub fn build(catalog: &Catalog, recent: &[usize], active: usize) -> Panel {
        let rows = catalog.root_rows();
        let mut tabs = vec![Tab::All];
        // `root_rows` lists only the categories that hold an entry, in category order.
        tabs.extend(rows.iter().filter_map(|r| if let Item::Category(k) = *r { Some(Tab::Category(k)) } else { None }));
        let active = active.min(tabs.len().saturating_sub(1));
        let mut out = Vec::new();
        match tabs.get(active).copied().unwrap_or(Tab::All) {
            Tab::All => {
                let mut section = |label: Label, tools: Vec<usize>| {
                    if !tools.is_empty() {
                        out.push(PanelRow::Section(label));
                        out.extend(tools.into_iter().map(PanelRow::Tool));
                    }
                };
                section(Label::Pinned, pinned(catalog));
                section(Label::Recent, recent.to_vec());
                for tab in &tabs {
                    if let Tab::Category(k) = *tab {
                        section(Label::Category(k), catalog.category_rows(k));
                    }
                }
            }
            Tab::Category(k) => out.extend(catalog.category_rows(k).into_iter().map(PanelRow::Tool)),
        }
        Panel { tabs, active, rows: out }
    }

    /// The selectable rows' entries, in row order: a tool shown twice is there twice.
    pub fn tools(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().filter_map(|r| if let PanelRow::Tool(e) = *r { Some(e) } else { None })
    }
}

/// The entries Pinned lists: the root's, in its order (`[tools] root`, then the user entries with
/// no category).
fn pinned(catalog: &Catalog) -> Vec<usize> {
    catalog.root_rows().into_iter().filter_map(|r| if let Item::Entry(e) = r { Some(e) } else { None }).collect()
}
