//! `DaemonSettings`, the client of the daemon's `settings` verbs.

use crate::backends::settings::SettingsControl;
use crate::backends::settings::verdict::Verdict;
use alpheus_common::backends::daemon::{self, UNEXPECTED};
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::result::BResult;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::wire::settings::{SettingsBody, decode, decode_apps};
use std::path::PathBuf;

/// The client of the daemon's `settings` verbs.
pub struct DaemonSettings {
    socket: PathBuf,
}

impl DaemonSettings {
    pub fn new(socket: PathBuf) -> Self {
        DaemonSettings { socket }
    }

    fn ask(&self, verb: SettingsVerb) -> BResult<Reply> {
        daemon::ask(&self.socket, &Request::Settings(verb)).map_err(BackendError::Daemon)
    }

    fn done(&self, verb: SettingsVerb) -> BResult<()> {
        match self.ask(verb)? {
            Reply::Done => Ok(()),
            _ => Err(unexpected()),
        }
    }

    fn verdict(&self, verb: SettingsVerb) -> BResult<Verdict> {
        match self.ask(verb)? {
            Reply::Done => Ok(Verdict::Applies),
            Reply::Restart(why) => Ok(Verdict::Restarts(why)),
            _ => Err(unexpected()),
        }
    }

    fn body(&self, verb: SettingsVerb) -> BResult<String> {
        match self.ask(verb)? {
            Reply::Settings(body) => Ok(body),
            _ => Err(unexpected()),
        }
    }
}

fn unexpected() -> BackendError {
    BackendError::Daemon(UNEXPECTED.into())
}

impl SettingsControl for DaemonSettings {
    fn list(&self) -> BResult<SettingsBody> {
        decode(&self.body(SettingsVerb::List)?).map_err(|e| BackendError::Daemon(format!("unreadable settings from the daemon: {e}")))
    }

    fn check(&self, key: &str, value: &str) -> BResult<Verdict> {
        self.verdict(SettingsVerb::Check { key: key.into(), value: value.into() })
    }

    fn check_reset(&self, key: &str) -> BResult<Verdict> {
        self.verdict(SettingsVerb::CheckReset(key.into()))
    }

    fn check_reset_page(&self, page: Page) -> BResult<Verdict> {
        self.verdict(SettingsVerb::CheckResetPage(page))
    }

    fn set(&self, key: &str, value: &str) -> BResult<()> {
        self.done(SettingsVerb::Set { key: key.into(), value: value.into() })
    }

    fn reset(&self, key: &str) -> BResult<()> {
        self.done(SettingsVerb::Reset(key.into()))
    }

    fn reset_page(&self, page: Page) -> BResult<()> {
        self.done(SettingsVerb::ResetPage(page))
    }

    fn toml(&self, page: Page) -> BResult<String> {
        self.body(SettingsVerb::Toml(page))
    }

    fn apps(&self) -> BResult<Vec<String>> {
        decode_apps(&self.body(SettingsVerb::Apps)?).map_err(|e| BackendError::Daemon(format!("unreadable apps from the daemon: {e}")))
    }
}
