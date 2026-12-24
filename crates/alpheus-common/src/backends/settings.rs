//! The settings, asked of the alpheus daemon: what the Settings tab shows and changes. The daemon
//! owns the saved file and every check; this side only sends the verbs and reads the answers.
//!
//! Never:
//! - write the settings file or read it: the daemon is its only writer;
//! - log a value, a key's content or an app name.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use super::daemon::{self, UNEXPECTED};
use super::{BResult, BackendError};
use crate::launcher_ipc::{Reply, Request, SettingsVerb};
use crate::settings::keys::page::Page;
use crate::wire::settings::{SettingsBody, decode, decode_apps};
use std::path::PathBuf;

/// What a change would do, said before it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Applies,
    /// The daemon restarts itself to apply it; the phrase says why.
    Restarts(String),
}

pub trait SettingsControl: Send + Sync {
    fn list(&self) -> BResult<SettingsBody>;
    /// Would `value` (one line of TOML) pass for `key`, and would it restart the daemon?
    fn check(&self, key: &str, value: &str) -> BResult<Verdict>;
    fn set(&self, key: &str, value: &str) -> BResult<()>;
    fn reset(&self, key: &str) -> BResult<()>;
    fn reset_page(&self, page: Page) -> BResult<()>;
    /// Would resetting `key` (or the whole `page`) restart the daemon? Nothing changes.
    fn check_reset(&self, key: &str) -> BResult<Verdict>;
    fn check_reset_page(&self, page: Page) -> BResult<Verdict>;
    /// The page's saved lines in the user file's words.
    fn toml(&self, page: Page) -> BResult<String>;
    /// The apps of the notification history, newest first.
    fn apps(&self) -> BResult<Vec<String>>;
}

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

#[cfg(any(test, feature = "testing"))]
pub use testing::FakeSettings;

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// A daemon that answers from `body` and notes every ask, in order, as the line a test reads:
    /// `list`, `check <key> <value>`, `set <key> <value>`, `reset <key>`, `reset-page <slug>`,
    /// `toml <slug>`, `apps`. A change does not alter `body`: a test sets it for the next read.
    pub struct FakeSettings {
        pub body: Mutex<SettingsBody>,
        pub asked: Mutex<Vec<String>>,
        /// Fails the next ask, whichever it is, with this sentence.
        pub next_error: Mutex<Option<String>>,
        pub verdict: Mutex<Verdict>,
        pub toml: Mutex<String>,
        pub apps: Mutex<Vec<String>>,
    }

    impl FakeSettings {
        pub fn new(body: SettingsBody) -> Self {
            FakeSettings {
                body: Mutex::new(body),
                asked: Mutex::new(Vec::new()),
                next_error: Mutex::new(None),
                verdict: Mutex::new(Verdict::Applies),
                toml: Mutex::new(String::new()),
                apps: Mutex::new(Vec::new()),
            }
        }

        /// What was asked so far.
        pub fn asks(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }

        fn note(&self, line: String) -> BResult<()> {
            self.asked.lock().unwrap().push(line);
            match self.next_error.lock().unwrap().take() {
                Some(e) => Err(BackendError::Daemon(e)),
                None => Ok(()),
            }
        }
    }

    impl SettingsControl for FakeSettings {
        fn list(&self) -> BResult<SettingsBody> {
            self.note("list".into())?;
            Ok(self.body.lock().unwrap().clone())
        }

        fn check(&self, key: &str, value: &str) -> BResult<Verdict> {
            self.note(format!("check {key} {value}"))?;
            Ok(self.verdict.lock().unwrap().clone())
        }

        fn set(&self, key: &str, value: &str) -> BResult<()> {
            self.note(format!("set {key} {value}"))
        }

        fn reset(&self, key: &str) -> BResult<()> {
            self.note(format!("reset {key}"))
        }

        fn reset_page(&self, page: Page) -> BResult<()> {
            self.note(format!("reset-page {}", page.slug()))
        }

        fn check_reset(&self, key: &str) -> BResult<Verdict> {
            self.note(format!("check-reset {key}"))?;
            Ok(self.verdict.lock().unwrap().clone())
        }

        fn check_reset_page(&self, page: Page) -> BResult<Verdict> {
            self.note(format!("check-reset-page {}", page.slug()))?;
            Ok(self.verdict.lock().unwrap().clone())
        }

        fn toml(&self, page: Page) -> BResult<String> {
            self.note(format!("toml {}", page.slug()))?;
            Ok(self.toml.lock().unwrap().clone())
        }

        fn apps(&self) -> BResult<Vec<String>> {
            self.note("apps".into())?;
            Ok(self.apps.lock().unwrap().clone())
        }
    }
}
