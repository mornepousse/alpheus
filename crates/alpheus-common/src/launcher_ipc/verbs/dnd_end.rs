//! `DndEnd`, when a timed do-not-disturb ends, and its shortest and longest.

/// The shortest and longest timed do-not-disturb, in seconds (1 minute, 24 hours).
pub const DND_MIN_SECS: u32 = 60;

pub const DND_MAX_SECS: u32 = 86_400;

/// When a timed do-not-disturb ends: after this many seconds, or at this Unix time (the client
/// resolves a local `HH:MM` itself, so the daemon needs no time zone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndEnd {
    For(u32),
    Until(u64),
}
