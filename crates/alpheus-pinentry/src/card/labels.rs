//! The card's words: its title, its prompt and its key hints, from gpg-agent's texts or the defaults.

use alpheus_card::card::text::plain;

use crate::protocol::card_ask::CardAsk;
use crate::protocol::texts::Texts;

/// The title when gpg-agent sends none (the polkit card's words).
pub const DEFAULT_TITLE: &str = "\u{f023} Authentication required";

const DEFAULT_PROMPT: &str = "PIN:";

/// The key hints: Enter for the OK button, Escape for Cancel (none on a one-button card).
pub fn keys(texts: &Texts, ask: CardAsk) -> String {
    let ok = plain(texts.ok.as_deref().unwrap_or("OK"));
    if ask == (CardAsk::Confirm { one_button: true }) {
        return format!("⏎ {ok}");
    }
    let cancel = plain(texts.cancel.as_deref().unwrap_or("Cancel"));
    format!("⏎ {ok}  Esc {cancel}")
}

/// A prompt as the field shows it: gpg-agent's (or `PIN:`), a space before what is typed.
pub fn prompt_of(text: &str) -> String {
    let text = if text.is_empty() { DEFAULT_PROMPT } else { text };
    if text.ends_with(char::is_whitespace) { text.to_string() } else { format!("{text} ") }
}

pub fn title_of(texts: &Texts) -> &str {
    if texts.title.is_empty() { DEFAULT_TITLE } else { &texts.title }
}
