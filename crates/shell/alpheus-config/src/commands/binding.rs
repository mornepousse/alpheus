//! `Binding`, what one bound button does: a command or a verb.

use crate::commands::verb::Verb;
use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

/// What one button of a module does: a verb (a TOML string) or an argv run as written (a list),
/// `{tab}` and `{output}` replaced in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding {
    Verb(Verb),
    Command(Argv),
}

impl<'de> Deserialize<'de> for Binding {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Binding;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a verb (none, popup, quick, open_tab, launcher, dnd, mute) or an argument list")
            }

            // Both errors are fixed words: serde's own would echo the value, and a string here may
            // be a command written without its brackets, which the log must never carry.
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Binding, E> {
                Verb::deserialize(serde::de::value::StrDeserializer::<E>::new(v)).map(Binding::Verb).map_err(|_| {
                    E::custom("unknown verb (expected none, popup, quick, open_tab, launcher, dnd or mute; a command is a list)")
                })
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, seq: A) -> Result<Binding, A::Error> {
                use serde::de::Error;
                // `[]` has its own words here: silencing a button is the verb `none`.
                optional(serde::de::value::SeqAccessDeserializer::new(seq))?
                    .map(Binding::Command)
                    .ok_or_else(|| A::Error::custom("a command is empty (use none to silence a button)"))
            }
        }
        d.deserialize_any(V)
    }
}
