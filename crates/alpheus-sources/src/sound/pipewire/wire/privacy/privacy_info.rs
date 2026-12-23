//! `PrivacyInfo`, `Info`'s twin for a model built for privacy.

use crate::sound::pipewire::wire::lenient::lenient_text;
use crate::sound::pipewire::wire::lenient::lenient_u32;
use crate::sound::pipewire::wire::lenient::null_as_default;
use crate::sound::pipewire::wire::params::Params;
use crate::sound::pipewire::wire::privacy::privacy_props::PrivacyProps;
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct PrivacyInfo {
    #[serde(default, deserialize_with = "null_as_default")]
    pub props: PrivacyProps,
    #[serde(default, deserialize_with = "null_as_default")]
    pub params: Params,
    /// A node's (`running`) or a link's (`active`) state; any other value, or a type that is not
    /// text, reads as neither.
    #[serde(default, deserialize_with = "lenient_text")]
    pub state: Option<String>,
    /// A link's ends.
    #[serde(rename = "output-node-id", default, deserialize_with = "lenient_u32")]
    pub output_node: Option<u32>,
    #[serde(rename = "input-node-id", default, deserialize_with = "lenient_u32")]
    pub input_node: Option<u32>,
}
