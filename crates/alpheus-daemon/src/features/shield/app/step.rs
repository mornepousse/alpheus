//! One thing the root carries out after a Shield transition (`Out::steps`).
//!
//! Never: carry a decision of the mode: a step says what to do, the leaf already decided.

use crate::features::shield::usb::UsbDevice;
use crate::features::shield::{Edge, Job, NoticeKind};
use crate::shell::socket::Pending;

/// What the open quick panel is told.
#[must_use]
pub(crate) enum QuickOut {
    /// A read's result for the open detail.
    Listed(Result<Vec<UsbDevice>, ()>),
    /// An `allow` ended (`failed`: it did not): the panel's tag goes, and the list is read again after a success.
    AllowDone { id: u32, failed: bool },
    /// The panel's `allow` was refused at once: the tag goes, nothing is read again.
    AllowRefused(u32),
}

/// One thing the root carries out.
pub(crate) enum Step {
    /// One worker for one job; its report comes back as `Mail::Shield`.
    Spawn(Job, u64, Vec<String>),
    Quick(QuickOut),
    /// A switch failed: automatic Shield is told.
    AutoRefused,
    Notice(NoticeKind),
    /// The flag's edge: the hooks hear it (true: on).
    Hooks(bool),
    /// `Bar.shield` follows the model.
    Publish,
    /// The timer follows the model.
    Timer,
    /// Automatic Shield hears what the flag did and runs what it orders.
    Auto(Option<Edge>),
    /// The picker of blocked devices opens for `pending`.
    Picker {
        lines: Vec<String>,
        ids: Vec<(u32, String)>,
        pending: Pending,
    },
}
