//! `Info`, an object's `info`: its props and its params.

use crate::sound::pipewire::wire::lenient::null_as_default;
use crate::sound::pipewire::wire::node_props::NodeProps;
use crate::sound::pipewire::wire::params::Params;
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct Info {
    #[serde(default, deserialize_with = "null_as_default")]
    pub props: NodeProps,
    #[serde(default, deserialize_with = "null_as_default")]
    pub params: Params,
}
