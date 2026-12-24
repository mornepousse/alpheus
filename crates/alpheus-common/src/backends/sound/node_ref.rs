//! `NodeRef`, the target of a volume change.

/// Target of a volume change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeRef {
    DefaultSink,
    /// The default input (the quick panel's Microphone row).
    DefaultSource,
    Id(u32),
}

impl NodeRef {
    /// What `wpctl` is told: the default's own name, or the node's id.
    pub(super) fn target(self) -> String {
        match self {
            NodeRef::DefaultSink => "@DEFAULT_AUDIO_SINK@".to_string(),
            NodeRef::DefaultSource => "@DEFAULT_AUDIO_SOURCE@".to_string(),
            NodeRef::Id(id) => id.to_string(),
        }
    }
}
