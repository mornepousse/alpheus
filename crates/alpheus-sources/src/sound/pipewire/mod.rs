//! PipeWire as `pw-dump -m` describes it, kept as each sink's and source's volume and label.
//!
//! It is a stream of JSON arrays, the first
//! one the whole graph (≈ 600 KB on the workstation), then only the objects
//! that changed (re-dumped whole) or were removed (`{"id": N, "info":
//! null}`, with no "type"). Read array by array: nothing is kept but each
//! sink's and source's volume and label, and the default sink's and source's
//! names.

use crate::sound::device_name::DeviceName;
use crate::sound::headset::Headset;
use crate::sound::headset_mode::HeadsetMode;
use crate::sound::sink::Sink;
use crate::sound::sound_state::SoundState;
use alpheus_base::log::write as log;
use alpheus_base::text::clean;
use alpheus_common::backends::sound::volume::Volume;
use std::collections::HashMap;
use std::io::{self, Read};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub mod bt;
pub mod capture;
pub mod follow;
mod frame;
mod graph;
pub mod graph_link;
pub mod graph_node;
pub mod scope;
pub mod sound;
pub mod tap;
pub mod wire;

use bt::BtDevice;
use capture::{capture, kept};
use graph_link::GraphLink;
use graph_node::GraphNode;
use scope::Scope;
use sound::drawable;
use sound::{Kind, Named, Node};
use tap::SoundTap;
use tap::{Forget, Tapped};
use wire::info::Info;
use wire::meta_entry::MetaEntry;
use wire::node_props::NodeProps;
use wire::object::Object;
use wire::privacy::privacy_info::PrivacyInfo;
use wire::privacy::privacy_object::PrivacyObject;
use wire::privacy::privacy_props::PrivacyProps;
use wire::profile_param::ProfileParam;
use wire::props_param::PropsParam;

#[derive(Debug, Default)]
pub struct Model {
    /// Sinks and sources: id → kind, node.name, label, volume once known.
    nodes: HashMap<u32, Node>,
    /// Id of the `default` metadata object, and the default sink's and source's node.name.
    default_meta: Option<u32>,
    default_sink: Option<Named>,
    default_source: Option<Named>,
    /// The bluez5 devices (device id → profiles), bounded (`MAX_BT_DEVICES`, `MAX_PROFILES`).
    bt: HashMap<u32, BtDevice>,
    /// With the `privacy` module: the capture graph, bounded, and whether its bound was
    /// told (nodes, links) in this model's life. Empty and untouched otherwise.
    privacy: bool,
    graph: HashMap<u32, GraphNode>,
    links: HashMap<u32, GraphLink>,
    bound_told: [bool; 2],
    /// The Bluetooth output removed by the batch being applied (`apply` forgets the last one's).
    departed: Option<String>,
}

impl Model {
    /// A model that keeps the capture graph too when `privacy` is on.
    pub fn new(privacy: bool) -> Model {
        Model { privacy, ..Model::default() }
    }
}

#[cfg(test)]
mod tests;
