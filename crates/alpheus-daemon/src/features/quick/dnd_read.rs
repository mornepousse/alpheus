//! What the panel reads of do-not-disturb, as plain values the wiring fills: the panel names no
//! other feature's state.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

/// What the panel reads of do-not-disturb: whether it is on, until when (epoch seconds) and whether
/// a capture holds it. The wiring fills it from the mode's own state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct DndRead {
    on: bool,
    until: Option<u64>,
    by_sharing: bool,
}

impl DndRead {
    pub(crate) fn new(on: bool, until: Option<u64>, by_sharing: bool) -> DndRead {
        DndRead { on, until, by_sharing }
    }

    pub(super) fn on(&self) -> bool {
        self.on
    }

    pub(super) fn until(&self) -> Option<u64> {
        self.until
    }

    pub(super) fn by_sharing(&self) -> bool {
        self.by_sharing
    }
}
