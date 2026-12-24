//! `PreviewState`, the preview of an open box: whether it is on and the one file loaded.

use super::preview_content::PreviewContent;

/// The preview of an open box: whether it is on, and the one file loaded (keyed by its path).
/// Dropped when it is turned off and with the box.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreviewState {
    pub on: bool,
    pub loaded: Option<(String, PreviewContent)>,
    /// The generation of the latest request: a loader's result of another one is stale.
    pub generation: u64,
}
