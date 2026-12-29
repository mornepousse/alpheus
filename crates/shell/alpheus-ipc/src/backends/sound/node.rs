//! `AudioNode`, an output (sink) or an input (source) as `wpctl status` lists it.

use crate::backends::sound::volume::Volume;

/// An output (sink) or an input (source).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNode {
    pub id: u32,
    pub name: String,
    pub volume: Volume,
    pub default: bool,
}
