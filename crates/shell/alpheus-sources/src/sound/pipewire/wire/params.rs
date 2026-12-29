//! `Params`, the params of an object: its props and its profiles.

use crate::sound::pipewire::wire::lenient::null_as_default;
use crate::sound::pipewire::wire::profile_param::ProfileParam;
use crate::sound::pipewire::wire::props_param::PropsParam;
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct Params {
    #[serde(rename = "Props", default, deserialize_with = "null_as_default")]
    pub props: Vec<PropsParam>,
    /// A device's profiles and its active one (the headset row).
    #[serde(rename = "EnumProfile", default, deserialize_with = "null_as_default")]
    pub enum_profile: Vec<ProfileParam>,
    #[serde(rename = "Profile", default, deserialize_with = "null_as_default")]
    pub profile: Vec<ProfileParam>,
}
