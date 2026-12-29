//! Internal screen brightness: brightnessctl (backlight class).
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

pub mod ctl;

use alpheus_common::backends::result::BResult;

/// Floor: 0% turns off the backlight, which amounts to turning off the
/// screen, and alpheus never does that.
pub const MIN_PERCENT: u8 = 1;

pub trait Brightness: Send + Sync {
    fn get(&self) -> BResult<u8>;
    fn set(&self, percent: u8) -> BResult<()>;
}
