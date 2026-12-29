//! `PropsParam`, a node's `Props` param: its volumes and its mute.

use crate::sound::pipewire::wire::lenient::lenient_bool;
use crate::sound::pipewire::wire::lenient::lenient_volumes;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct PropsParam {
    #[serde(rename = "channelVolumes", default, deserialize_with = "lenient_volumes")]
    pub channel_volumes: Option<Vec<f64>>,
    #[serde(default, deserialize_with = "lenient_bool")]
    pub mute: Option<bool>,
}
