//! The card's words: its title and its key hints, from the caller's properties or the defaults.

use alpheus_card::card::text::plain;

use crate::prompt::props::Props;

/// The title when the caller sends no `message`.
pub const DEFAULT_TITLE: &str = "Unlock";
/// gcr's own labels when the caller sends none.
const DEFAULT_CONTINUE: &str = "Continue";
const DEFAULT_CANCEL: &str = "Cancel";

pub fn title_of(props: &Props) -> &str {
    props.message.as_deref().unwrap_or(DEFAULT_TITLE)
}

/// The key hints: Enter for the caller's continue label, Escape for its cancel label.
pub fn keys_of(props: &Props) -> String {
    let ok = plain(props.continue_label.as_deref().unwrap_or(DEFAULT_CONTINUE));
    let cancel = plain(props.cancel_label.as_deref().unwrap_or(DEFAULT_CANCEL));
    format!("⏎ {ok}  Esc {cancel}")
}
