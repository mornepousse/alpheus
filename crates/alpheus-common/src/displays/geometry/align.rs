//! `Align`, how a screen lines up along its reference's side.

use super::relation::Relation;
use serde::{Deserialize, Serialize};

/// Alignment along the shared edge: start (top or left), center, end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

impl Align {
    pub const ALL: [Align; 3] = [Align::Start, Align::Center, Align::End];

    /// Label depending on the relation: "top" side by side, "left" below.
    pub fn label(self, rel: Relation) -> &'static str {
        match (self, rel.horizontal()) {
            (Align::Start, true) => "top",
            (Align::Start, false) => "left",
            (Align::Center, _) => "centered",
            (Align::End, true) => "bottom",
            (Align::End, false) => "right",
        }
    }
}
