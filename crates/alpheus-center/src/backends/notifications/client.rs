//! `DaemonDnd`, do-not-disturb through the daemon: its file to read, its socket to ask.

use crate::backends::notifications::Notifications;
use crate::backends::notifications::dnd_state::DndState;
use alpheus_base::files::state_file::DND_FILE;
use alpheus_common::backends::daemon::NOT_RUNNING;
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::result::BResult;
use alpheus_common::launcher_ipc::client::exchange_waiting;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_ipc::dnd::file::{Saved, parse_saved};
use std::io::{ErrorKind, Read};
use std::path::PathBuf;

/// The file is a word and a number; more than this is not the daemon's.
const FILE_MAX: u64 = 256;

/// Do-not-disturb through the daemon: its file to read, its socket to ask.
pub struct DaemonDnd {
    state_dir: PathBuf,
    socket: PathBuf,
}

impl DaemonDnd {
    pub fn new(state_dir: PathBuf, socket: PathBuf) -> Self {
        DaemonDnd { state_dir, socket }
    }
}

impl DaemonDnd {
    fn ask(&self, request: Request) -> BResult<()> {
        match exchange_waiting(&self.socket, &request, request.reply_timeout()) {
            Ok(Reply::Done) => Ok(()),
            Ok(Reply::Error(e)) => Err(BackendError::Daemon(e)),
            Ok(_) => Err(BackendError::Daemon(alpheus_common::backends::daemon::UNEXPECTED.into())),
            Err(e) => Err(BackendError::Daemon(match e.kind() {
                ErrorKind::NotFound | ErrorKind::ConnectionRefused => NOT_RUNNING.to_string(),
                _ => e.to_string(),
            })),
        }
    }
}

impl Notifications for DaemonDnd {
    fn dnd_state(&self) -> BResult<DndState> {
        // A regular file means on, whatever it says (an end or a share only qualifies it; the
        // daemon removes it when the state ends). A symlink or a directory is not the daemon's file.
        let path = self.state_dir.join(DND_FILE);
        if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file()) {
            return Ok(DndState::default());
        }
        let mut text = String::new();
        // An unreadable file is on without an end: it exists, which is what the daemon means.
        let _ = std::fs::File::open(&path).and_then(|f| f.take(FILE_MAX).read_to_string(&mut text));
        let until = match parse_saved(&text) {
            Saved::Until(t) => i64::try_from(t).ok(),
            Saved::On | Saved::Sharing => None,
        };
        Ok(DndState { on: true, until })
    }

    fn set_dnd(&self, on: bool) -> BResult<()> {
        self.ask(Request::Dnd(if on { DndVerb::On } else { DndVerb::Off }))
    }

    fn set_dnd_end(&self, end: DndEnd) -> BResult<()> {
        self.ask(Request::DndOn(end))
    }
}
