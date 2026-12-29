//! `ShieldAsk`, what the bar and the quick panel ask of the Shield mode, and its refusal while busy.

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
