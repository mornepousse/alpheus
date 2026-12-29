//! Tests of `words`, and of what a shape no file holds is told.

use crate::exec::argv::{Argv, words};
use serde::Deserialize;
use serde::de::value::{Error, UnitDeserializer};

#[test]
fn a_command_gives_its_words_and_one_turned_off_gives_none() {
    let command = Argv::fixed(&["example-app", "--flag"]);
    assert_eq!(words(Some(&command)), ["example-app", "--flag"]);
    assert!(words(None).is_empty());
}

#[test]
fn a_shape_without_its_own_refusal_is_told_what_was_expected() {
    let refused = Argv::deserialize(UnitDeserializer::<Error>::new()).unwrap_err();
    assert_eq!(refused.to_string(), "invalid type: unit value, expected a list of strings");
}
