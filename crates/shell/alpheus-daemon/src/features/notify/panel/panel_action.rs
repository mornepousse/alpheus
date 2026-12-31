//! What a key or a press on the notification panel asks for.

use alpheus_status::media::MediaAction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelAction {
    Nothing,
    Redraw,
    Close,
    /// The card's: the media popup's actions, run by the wiring as the media popup's are.
    Media(MediaAction),
    /// (id, revision, action key): a live entry's action (`default` or a named action).
    Invoke(u32, u32, String),
    Remove(u32),
    ToggleDnd,
    Clear,
}
