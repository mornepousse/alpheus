//! `DeviceName`, a default device's node name and what a person reads.

/// A default device: its `node.name` (its identity) and what a person reads (`node.description`,
/// else `node.nick`, else the node name; at most `pipewire::LABEL_MAX` bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceName {
    pub node: String,
    pub label: String,
}
