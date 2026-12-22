//! What the root does after a Shield transition, in order (`startup/route/shield.rs`).

use crate::features::shield::usb::UsbDevice;
use crate::features::shield::{Edge, Job, NoticeKind};
use crate::shell::socket::Pending;

/// What the root does after a transition, in order.
pub(crate) enum Out {
    /// `Bar.shield` follows the model.
    Publish,
    /// The timer follows the model.
    Timer,
    Notice(NoticeKind),
    /// The flag's edge: the hooks hear it (true: on).
    Hooks(bool),
    /// Automatic Shield hears what the flag did and runs what it orders.
    Auto(Option<Edge>),
    /// A switch failed: automatic Shield is told.
    AutoRefused,
    /// One worker for one job; its report comes back as `Mail::Shield`.
    Spawn(Job, u64, Vec<String>),
    /// A read's result for the open quick panel's detail.
    QuickListed(Result<Vec<UsbDevice>, ()>),
    /// An `allow` ended (`failed`: it did not): the panel's tag goes.
    QuickAllowDone {
        id: u32,
        failed: bool,
    },
    /// The panel's `allow` was refused at once: the tag goes, nothing is read again.
    QuickAllowRefused(u32),
    /// The picker of blocked devices opens for `pending`.
    Picker {
        lines: Vec<String>,
        ids: Vec<(u32, String)>,
        pending: Pending,
    },
}
