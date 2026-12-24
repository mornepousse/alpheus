//! `AudioStatus`, the outputs and the inputs of `wpctl status`.

use crate::backends::sound::node::AudioNode;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioStatus {
    pub sinks: Vec<AudioNode>,
    pub sources: Vec<AudioNode>,
}
