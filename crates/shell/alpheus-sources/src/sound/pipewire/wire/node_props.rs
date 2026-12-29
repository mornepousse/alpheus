//! `NodeProps`, the props of a node the sound model reads.

use crate::sound::pipewire::wire::lenient::lenient_text;
use crate::sound::pipewire::wire::lenient::lenient_u32;
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct NodeProps {
    #[serde(rename = "media.class", default, deserialize_with = "lenient_text")]
    pub media_class: Option<String>,
    #[serde(rename = "node.name", default, deserialize_with = "lenient_text")]
    pub node_name: Option<String>,
    #[serde(rename = "node.description", default, deserialize_with = "lenient_text")]
    pub description: Option<String>,
    #[serde(rename = "node.nick", default, deserialize_with = "lenient_text")]
    pub nick: Option<String>,
    /// A device's (`bluez5` is the one kept) and a node's device: the headset row's.
    #[serde(rename = "device.api", default, deserialize_with = "lenient_text")]
    pub device_api: Option<String>,
    #[serde(rename = "device.description", default, deserialize_with = "lenient_text")]
    pub device_description: Option<String>,
    #[serde(rename = "device.id", default, deserialize_with = "lenient_u32")]
    pub device_id: Option<u32>,
}
