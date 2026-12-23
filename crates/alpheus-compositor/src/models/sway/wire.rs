//! The shapes of Sway's events and of its inputs, as serde reads them.

use crate::state::nesting::too_deep;
use alpheus_base::text::clean;

/// The part of a window event the history reads; everything else is skipped.
#[derive(serde::Deserialize)]
pub(super) struct WindowEvent {
    pub(super) change: String,
    pub(super) container: Container,
}

#[derive(serde::Deserialize)]
pub(super) struct Container {
    pub(super) id: u64,
}

/// One input device of GET_INPUTS, or an `input` event's: the keyboard's active layout.
#[derive(serde::Deserialize)]
pub(super) struct Input {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) xkb_active_layout_name: Option<String>,
}

impl Input {
    /// A keyboard's layout name, cleaned; a pointer, or a keyboard with no name: None.
    pub(super) fn layout(&self) -> Option<String> {
        if self.kind != "keyboard" {
            return None;
        }
        Some(clean(self.xkb_active_layout_name.as_deref()?)).filter(|n| !n.is_empty())
    }
}

#[derive(serde::Deserialize)]
pub(super) struct InputEvent {
    pub(super) change: String,
    pub(super) input: Input,
}

/// A `mode` event: `change` is the mode's name.
#[derive(serde::Deserialize)]
pub(super) struct ModeEvent {
    pub(super) change: String,
}

/// `T` from `bytes`; nested past MAX_NESTING or unreadable: None (refused before serde_json
/// recurses).
pub(super) fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    if too_deep(bytes) {
        return None;
    }
    serde_json::from_slice(bytes).ok()
}
