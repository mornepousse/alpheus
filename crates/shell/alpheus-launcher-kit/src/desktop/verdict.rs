//! `Verdict`, what a valid desktop file is: shown, or a mask over the lower folders.

use super::desktop_entry::DesktopEntry;

#[expect(clippy::large_enum_variant, reason = "one short-lived value per file read")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Show(DesktopEntry),
    /// A valid file that must not be shown; it still claims its id (masks lower dirs).
    /// Reasons: "NoDisplay", "Hidden", "OnlyShowIn", "NotShowIn", "TryExec", "not an application".
    Mask(&'static str),
}
