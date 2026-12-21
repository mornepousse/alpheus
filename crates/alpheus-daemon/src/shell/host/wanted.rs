//! Who wants the keyboard, as the host last asked for it.

use super::*;

/// Who wants the keyboard, as the host last asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Wanted {
    #[default]
    No,
    /// The launcher alone: its close keeps the keyboard (docs/decisions.md, "The launcher keeps its
    /// keyboard after a close").
    LauncherOnly,
    Other,
}

impl Wanted {
    pub(crate) fn of(facts: &Facts) -> Wanted {
        let popup_grabs = facts.popup().is_some_and(|(_, grabs)| grabs);
        let launcher_alone = facts.overlay(OverlayKind::Launcher) && facts.overlays().count() == 1 && !popup_grabs;
        match (facts.wants_keyboard(), launcher_alone) {
            (false, _) => Wanted::No,
            (true, true) => Wanted::LauncherOnly,
            (true, false) => Wanted::Other,
        }
    }
}
