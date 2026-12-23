//! What the bar and the quick panel read of the Shield mode, and what they ask of it.
//!
//! See: docs/features/shield.md

use std::time::Instant;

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
