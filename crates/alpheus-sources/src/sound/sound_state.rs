//! `SoundState`, the default output and input as the bar and the OSD read them.

use crate::sound::device_name::DeviceName;
use crate::sound::headset::Headset;
use crate::sound::sink::Sink;
use alpheus_common::backends::sound::volume::Volume;

/// The default output and input (PipeWire), as the bar and the OSD read them.
/// `sink: None`: no output at all (the volume module hidden).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoundState {
    pub sink: Option<Volume>,
    /// The default source (the microphone); None: none, or its volume not known yet.
    pub source: Option<Volume>,
    /// The default sink's and source's node: what tells a default switched from a level moved
    /// (`osd::Watch`). A default the metadata names before its node is in the dump is that node
    /// already, labelled with its node name, its volume unknown; one whose node went is None.
    pub sink_name: Option<DeviceName>,
    pub source_name: Option<DeviceName>,
    /// Every sink, by label then id, at most `pipewire::MAX_SINKS`: only while the quick panel is
    /// open (`Scope::Panel`); None otherwise, and never kept by the bar.
    pub sinks: Option<Vec<Sink>>,
    /// What the capture graph says is held: `Some` exactly when the `privacy`
    /// module is on, None otherwise.
    pub capture: Option<alpheus_vocab::privacy::capture::Capture>,
    /// The default sink's Bluetooth headset, when it offers both a Hi-Fi and a call profile:
    /// only while the quick panel is open (`Scope::Panel`); None otherwise, and never kept by the
    /// bar.
    pub headset: Option<Headset>,
    /// The node of a Bluetooth output (`bluez_output.…`) that the batch behind this state removed:
    /// what tells a headset that disconnected from a default switched by hand while it is still there
    /// (`features/auto/headset/mod.rs`). None almost always.
    pub departed: Option<String>,
}
