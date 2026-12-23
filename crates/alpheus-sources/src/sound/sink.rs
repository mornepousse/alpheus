//! `Sink`, an audio output the quick panel lists.

/// An audio output the quick panel lists: its PipeWire node id (what
/// `wpctl set-default` takes), what a person reads (`pipewire::LABEL_MAX` bytes at most), and
/// whether it is the default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sink {
    pub id: u32,
    pub label: String,
    pub default: bool,
}
