//! `MetaEntry`, one metadata entry, everything optional.

use crate::sound::pipewire::wire::lenient::lenient_key;
use crate::sound::pipewire::wire::lenient::lenient_u32;
use crate::sound::pipewire::wire::lenient::name_of;
use serde::Deserialize;

/// One metadata entry. Everything optional: `{"subject":0,"key":null,…}` is
/// how a cleared subject is dumped, and an entry this module doesn't expect
/// must be skipped, not end the stream.
#[derive(Deserialize)]
pub struct MetaEntry {
    #[serde(default, deserialize_with = "lenient_u32")]
    pub subject: Option<u32>,
    /// `None` is a null or missing key (every key cleared); a key that is no text reads as one no
    /// default is named by, never as a null.
    #[serde(default, deserialize_with = "lenient_key")]
    pub key: Option<String>,
    /// The `name` of a value that is an object; only that is ever read.
    #[serde(default, deserialize_with = "name_of")]
    pub value: Option<String>,
}
