//! The reading of a command from a file: a list of strings, refused in fixed words.

use super::Argv;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use std::fmt;

const NOT_A_LIST: &str = "a command is a list of strings, such as [program, argument]";
const NOT_A_STRING: &str = "every argument must be a string";

/// Takes a list of strings. Every other shape a file can hold is answered here: serde's own
/// message would quote the value.
struct Words;

impl<'de> Visitor<'de> for Words {
    type Value = Vec<String>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of strings")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut words = Vec::new();
        while let Some(word) = seq.next_element().map_err(|_| A::Error::custom(NOT_A_STRING))? {
            words.push(word);
        }
        Ok(words)
    }

    fn visit_str<E: Error>(self, _: &str) -> Result<Self::Value, E> {
        Err(E::custom(NOT_A_LIST))
    }

    fn visit_bool<E: Error>(self, _: bool) -> Result<Self::Value, E> {
        Err(E::custom(NOT_A_LIST))
    }

    fn visit_i64<E: Error>(self, _: i64) -> Result<Self::Value, E> {
        Err(E::custom(NOT_A_LIST))
    }

    fn visit_u64<E: Error>(self, _: u64) -> Result<Self::Value, E> {
        Err(E::custom(NOT_A_LIST))
    }

    fn visit_f64<E: Error>(self, _: f64) -> Result<Self::Value, E> {
        Err(E::custom(NOT_A_LIST))
    }

    fn visit_map<A: MapAccess<'de>>(self, _: A) -> Result<Self::Value, A::Error> {
        Err(A::Error::custom(NOT_A_LIST))
    }
}

/// The words of a command, not yet checked: one body for every deserializer of a command.
#[inline(never)]
pub(crate) fn read_words<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    deserializer.deserialize_any(Words)
}

/// A command that `[]` turns off, for `#[serde(deserialize_with)]`.
pub fn optional<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Argv>, D::Error> {
    let words = read_words(deserializer)?;
    if words.is_empty() {
        return Ok(None);
    }
    Argv::new(words).map(Some).map_err(D::Error::custom)
}

impl<'de> Deserialize<'de> for Argv {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(read_words(deserializer)?).map_err(D::Error::custom)
    }
}
