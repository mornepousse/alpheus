//! `PrivacyProps`, `NodeProps` and what the privacy rules read.

use crate::sound::pipewire::wire::lenient::lenient_text;
use crate::sound::pipewire::wire::lenient::lenient_u32;
use serde::Deserialize;

/// `NodeProps` and what the privacy rules read.
#[derive(Deserialize, Default)]
pub struct PrivacyProps {
    #[serde(rename = "media.class", default, deserialize_with = "lenient_text")]
    pub media_class: Option<String>,
    #[serde(rename = "node.name", default, deserialize_with = "lenient_text")]
    pub node_name: Option<String>,
    #[serde(rename = "node.description", default, deserialize_with = "lenient_text")]
    pub description: Option<String>,
    #[serde(rename = "node.nick", default, deserialize_with = "lenient_text")]
    pub nick: Option<String>,
    // What the privacy rules read; parsed always, kept only with the module.
    #[serde(rename = "media.role", default, deserialize_with = "lenient_text")]
    pub media_role: Option<String>,
    #[serde(rename = "device.api", default, deserialize_with = "lenient_text")]
    pub device_api: Option<String>,
    #[serde(rename = "application.name", default, deserialize_with = "lenient_text")]
    pub application_name: Option<String>,
    #[serde(rename = "application.process.binary", default, deserialize_with = "lenient_text")]
    pub process_binary: Option<String>,
    #[serde(rename = "pipewire.access.portal.app_id", default, deserialize_with = "lenient_text")]
    pub portal_app_id: Option<String>,
    #[serde(rename = "stream.monitor", default, deserialize_with = "lenient_text")]
    pub stream_monitor: Option<String>,
    #[serde(rename = "stream.capture.sink", default, deserialize_with = "lenient_text")]
    pub capture_sink: Option<String>,
    #[serde(rename = "node.passive", default, deserialize_with = "lenient_text")]
    pub passive: Option<String>,
    #[serde(rename = "node.link-group", default, deserialize_with = "lenient_text")]
    pub link_group: Option<String>,
    #[serde(rename = "device.description", default, deserialize_with = "lenient_text")]
    pub device_description: Option<String>,
    #[serde(rename = "device.id", default, deserialize_with = "lenient_u32")]
    pub device_id: Option<u32>,
}
