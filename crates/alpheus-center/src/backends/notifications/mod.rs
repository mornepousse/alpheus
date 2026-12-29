//! Do not disturb: read from the file the daemon keeps, changed by asking the daemon.
//!
//! The daemon writes `dnd` in the state directory whenever the state changes (`dnd_file`), so the
//! tile reads that file: absent is off, a file with any text is on, and `until <unix>` says when a
//! timed one ends. A change is the daemon's own `dnd on` or `dnd off` request, or `dnd on for|until`
//! for a duration, over the launcher's owner-only socket, as the bar's verbs do; with no daemon
//! the change reports it, and the tile still shows the file's state.
//!
//! Never:
//! - write the file: only the daemon does;
//! - run a command: the daemon is the interface;
//! - panic on a missing directory or an unreadable file: that reads as off.
//!
//! See: docs/features/control-center.md, docs/features/notifications.md.

pub mod client;
pub mod dnd_state;

use alpheus_common::backends::result::BResult;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
use dnd_state::DndState;

pub trait Notifications: Send + Sync {
    fn dnd_state(&self) -> BResult<DndState>;
    fn set_dnd(&self, on: bool) -> BResult<()>;
    /// On for a while or until a time: the daemon's `dnd on for <s>` / `dnd on until <t>`.
    fn set_dnd_end(&self, end: DndEnd) -> BResult<()>;
}
