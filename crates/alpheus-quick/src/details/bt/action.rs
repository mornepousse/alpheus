//! `Action`, the one Bluetooth action running: its device, its step, its call and its deadline.
//!
//! Never: call BlueZ itself, put a device in a log line, or panic.
//! See: docs/features/quick-settings.md

use super::step::Step;
use alpheus_sources::bluetooth::act::act_call::ActCall;
use std::time::Instant;

/// The one action running: its device (None: the adapter's power), its step, the call waiting for
/// its answer, and until when. A deadline of None means either suspended (a code shows) or not
/// armed yet (`arm` gives it one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub device: Option<String>,
    pub step: Step,
    pub call: ActCall,
    pub deadline: Option<Instant>,
}
