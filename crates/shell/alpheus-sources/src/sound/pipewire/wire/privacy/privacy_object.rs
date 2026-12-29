//! `PrivacyObject`, `Object`'s twin for a model built for privacy.

use crate::sound::pipewire::wire::lenient::invalid_id;
use crate::sound::pipewire::wire::lenient::lenient_id;
use crate::sound::pipewire::wire::meta_entry::MetaEntry;
use crate::sound::pipewire::wire::meta_props::MetaProps;
use crate::sound::pipewire::wire::privacy::privacy_info::PrivacyInfo;
use serde::Deserialize;

/// `Object`'s twin for a model built for privacy: the same fields plus what the
/// capture rules read. Only `follow_tapped` with the tap's privacy flag deserializes it; without
/// the module the lean `Object` is parsed and nothing more.
#[derive(Deserialize)]
pub struct PrivacyObject {
    #[serde(default = "invalid_id", deserialize_with = "lenient_id")]
    pub id: u32,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub info: Option<PrivacyInfo>,
    #[serde(default)]
    pub props: Option<MetaProps>,
    #[serde(default)]
    pub metadata: Option<Vec<MetaEntry>>,
}
