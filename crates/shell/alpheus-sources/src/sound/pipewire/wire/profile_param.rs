//! `ProfileParam`, one profile of a device, every field lenient.

use crate::sound::pipewire::wire::lenient::lenient_i64;
use crate::sound::pipewire::wire::lenient::lenient_text;
use crate::sound::pipewire::wire::lenient::lenient_u32;
use serde::Deserialize;

/// One profile of a device, every field lenient: a wrong type reads None, never fails the batch.
#[derive(Deserialize)]
pub struct ProfileParam {
    #[serde(default, deserialize_with = "lenient_u32")]
    pub index: Option<u32>,
    #[serde(default, deserialize_with = "lenient_text")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "lenient_i64")]
    pub priority: Option<i64>,
    #[serde(default, deserialize_with = "lenient_text")]
    pub available: Option<String>,
}
