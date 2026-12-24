//! `MetaProps`, the props of a metadata object.

use crate::sound::pipewire::wire::lenient::lenient_text;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct MetaProps {
    #[serde(rename = "metadata.name", default, deserialize_with = "lenient_text")]
    pub name: Option<String>,
}
