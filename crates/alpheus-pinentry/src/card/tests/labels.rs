//! Tests of the card's words: the labels, the key hints, the prompt.

use alpheus_card::card::text::plain;

use crate::card::labels::keys;
use crate::card::labels::{DEFAULT_TITLE, prompt_of, title_of};
use crate::protocol::card_ask::CardAsk;
use crate::protocol::texts::Texts;

#[test]
fn labels_drop_mnemonics() {
    assert_eq!(plain("_OK"), "OK");
    assert_eq!(plain("Save__as _now"), "Save_as now");
    assert_eq!(plain("plain"), "plain");
}

#[test]
fn keys_name_the_buttons() {
    let mut texts = Texts::default();
    assert_eq!(keys(&texts, CardAsk::Pin), "⏎ OK  Esc Cancel");
    assert_eq!(keys(&texts, CardAsk::Confirm { one_button: true }), "⏎ OK");
    texts.ok = Some("_Unlock".into());
    texts.cancel = Some("_Not now".into());
    assert_eq!(keys(&texts, CardAsk::Confirm { one_button: false }), "⏎ Unlock  Esc Not now");
}

#[test]
fn prompts_get_a_space_and_a_default() {
    assert_eq!(prompt_of(""), "PIN: ");
    assert_eq!(prompt_of("Passphrase:"), "Passphrase: ");
    assert_eq!(prompt_of("PIN "), "PIN ");
    let mut texts = Texts::default();
    assert_eq!(title_of(&texts), DEFAULT_TITLE);
    texts.title = "Card".into();
    assert_eq!(title_of(&texts), "Card");
}
