//! Sound: wpctl (PipeWire / WirePlumber).
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

pub mod node;
pub mod node_ref;
pub mod status;
pub mod volume;
pub mod wpctl;

use alpheus_common::backends::result::BResult;
use node_ref::NodeRef;
use status::AudioStatus;
use volume::Volume;

pub trait Sound: Send + Sync {
    /// Audio outputs and inputs.
    fn status(&self) -> BResult<AudioStatus>;
    /// Volume of the default output.
    fn volume(&self) -> BResult<Volume>;
    fn set_volume(&self, node: NodeRef, percent: u8) -> BResult<()>;
    fn set_default(&self, id: u32) -> BResult<()>;
    /// Flips a node's mute: `wpctl set-mute <node> toggle`.
    fn toggle_mute(&self, node: NodeRef) -> BResult<()>;
}
