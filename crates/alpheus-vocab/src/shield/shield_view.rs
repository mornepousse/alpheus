//! What the bar and the quick panel read of the Shield mode, and what they ask of it.
//!
//! See: docs/features/shield.md

use std::time::Instant;

/// A shield command is already running: the refusal of a switch or an `allow` meanwhile.
pub const ERR_BUSY: &str = "a shield command is already running";

/// What a key or a click on the Shield row or its detail asks of the wiring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldAsk {
    /// Switch to the other state (`App::shield_switch`).
    Toggle,
    /// Allow the blocked device with this USBGuard id (`App::shield_allow`).
    Allow(u32),
}

/// What the bar and the panel read: a `Copy` view kept up to date by `ShieldApp`. It is `Copy`
/// because the quick panel's `Live`, which derives `Copy`, holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldView {
    pub state: Option<bool>,
    /// A switch waits for its flag.
    pub switching: bool,
    /// The row reads `failed` until then.
    pub failed_until: Option<Instant>,
    /// `blocked` is set: the detail exists.
    pub can_list: bool,
    /// `allow` is set: a device can be allowed.
    pub can_allow: bool,
}

/// One blocked device: USBGuard's id for it, its `vid:pid` and its cleaned name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDevice {
    pub id: u32,
    pub vid_pid: String,
    pub name: String,
}

/// What the open quick panel is told.
#[derive(Debug)]
#[must_use]
pub enum QuickOut {
    /// A read's result for the open detail.
    Listed(Result<Vec<UsbDevice>, ()>),
    /// An `allow` ended (`failed`: it did not): the panel's tag goes, and the list is read again after a success.
    AllowDone { id: u32, failed: bool },
    /// The panel's `allow` was refused at once: the tag goes, nothing is read again.
    AllowRefused(u32),
}
