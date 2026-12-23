//! `Object`, one object of a pw-dump array.

use crate::sound::pipewire::wire::info::Info;
use crate::sound::pipewire::wire::lenient::invalid_id;
use crate::sound::pipewire::wire::lenient::lenient_id;
use crate::sound::pipewire::wire::meta_entry::MetaEntry;
use crate::sound::pipewire::wire::meta_props::MetaProps;
use serde::Deserialize;

/// One object of an array; every field this module doesn't name is skipped.
#[derive(Deserialize)]
pub struct Object {
    #[serde(default = "invalid_id", deserialize_with = "lenient_id")]
    pub id: u32,
    /// Absent on a removed object.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub info: Option<Info>,
    /// Metadata objects: their name (`default`, `settings`…).
    #[serde(default)]
    pub props: Option<MetaProps>,
    #[serde(default)]
    pub metadata: Option<Vec<MetaEntry>>,
}
