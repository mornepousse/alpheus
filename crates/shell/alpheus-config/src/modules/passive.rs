//! `Passive`, how the tray draws an idle item.

use serde::Deserialize;

/// How a tray item whose `Status` is `Passive` (idle, nothing to report)
/// is drawn: dimmed (default), like an active one, or not at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Passive {
    #[default]
    Dim,
    Show,
    Hide,
}
