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
use crate::settings::keys::Page;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::daemon::{NOT_RUNNING, OLDER, serve};
    use crate::settings::keys;
    use crate::temp_path::TempPath;
    use crate::wire::settings::{Origin, Row, encode, encode_apps};

    fn body() -> SettingsBody {
        let key = keys::key("height").unwrap();
        SettingsBody {
            rows: vec![Row { key, origin: Origin::Saved, value: "26".into(), file_value: Some("24".into()), note: None }],
            shield: false,
            stt: true,
        }
    }

    #[test]
    fn no_socket_reads_not_running() {
        let dir = TempPath::dir("settings-absent");
        let s = DaemonSettings::new(dir.join("alpheus-launcher.sock"));
        let not_running = Err(BackendError::Daemon(NOT_RUNNING.into()));
        assert_eq!(s.list(), not_running);
        assert_eq!(s.check("height", "24"), Err(BackendError::Daemon(NOT_RUNNING.into())));
        assert_eq!(s.set("height", "24"), Err(BackendError::Daemon(NOT_RUNNING.into())));
        assert_eq!(s.apps(), Err(BackendError::Daemon(NOT_RUNNING.into())));
    }

    #[test]
    fn an_error_reply_is_the_daemons_words() {
        let dir = TempPath::dir("settings-error");
        let (socket, h) = serve(&dir, Reply::Error("height 99 out of range 12 to 64 px".into()));
        assert_eq!(DaemonSettings::new(socket).set("height", "99"), Err(BackendError::Daemon("height 99 out of range 12 to 64 px".into())));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"settings\"".into()));
        assert_eq!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon(OLDER.into())));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
        assert_eq!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon("not yet".into())));
        h.join().unwrap();
    }

    #[test]
    fn each_verb_sends_its_request_and_reads_its_reply() {
        let dir = TempPath::dir("settings-verbs");
        let ask = |reply: Reply| serve(&dir, reply);
        let (socket, h) = ask(Reply::Settings(encode(&body()).unwrap()));
        assert_eq!(DaemonSettings::new(socket).list(), Ok(body()));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::List));
        let (socket, h) = ask(Reply::Done);
        assert_eq!(DaemonSettings::new(socket).check("height", "24"), Ok(Verdict::Applies));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Check { key: "height".into(), value: "24".into() }));
        let (socket, h) = ask(Reply::Restart("start the Bluetooth reader".into()));
        assert_eq!(
            DaemonSettings::new(socket).check("modules", "[\"bluetooth\"]"),
            Ok(Verdict::Restarts("start the Bluetooth reader".into()))
        );
        h.join().unwrap();
        let (socket, h) = ask(Reply::Restart("why".into()));
        assert_eq!(DaemonSettings::new(socket).check_reset("height"), Ok(Verdict::Restarts("why".into())));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::CheckReset("height".into())));
        let (socket, h) = ask(Reply::Done);
        assert_eq!(DaemonSettings::new(socket).check_reset_page(Page::Bar), Ok(Verdict::Applies));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::CheckResetPage(Page::Bar)));
        let (socket, h) = ask(Reply::Done);
        assert_eq!(DaemonSettings::new(socket).set("height", "24"), Ok(()));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Set { key: "height".into(), value: "24".into() }));
        let (socket, h) = ask(Reply::Done);
        assert_eq!(DaemonSettings::new(socket).reset("height"), Ok(()));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Reset("height".into())));
        let (socket, h) = ask(Reply::Done);
        assert_eq!(DaemonSettings::new(socket).reset_page(Page::Bar), Ok(()));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::ResetPage(Page::Bar)));
        let (socket, h) = ask(Reply::Settings("height = 26\n".into()));
        assert_eq!(DaemonSettings::new(socket).toml(Page::Bar), Ok("height = 26\n".into()));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Toml(Page::Bar)));
        let apps: Vec<String> = ["Fictional Chat", "Example Mail"].map(Into::into).into();
        let (socket, h) = ask(Reply::Settings(encode_apps(&apps).unwrap()));
        assert_eq!(DaemonSettings::new(socket).apps(), Ok(apps));
        assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Apps));
    }

    #[test]
    fn a_wrong_or_unreadable_reply_is_unexpected() {
        let dir = TempPath::dir("settings-bad");
        let (socket, h) = serve(&dir, Reply::Done);
        assert!(matches!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon(m)) if m == UNEXPECTED));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Settings("nope\n".into()));
        assert!(matches!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon(m)) if m.starts_with("unreadable settings")));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Settings("a\na\n".into()));
        assert!(matches!(DaemonSettings::new(socket).apps(), Err(BackendError::Daemon(m)) if m.starts_with("unreadable apps")));
        h.join().unwrap();
    }

    #[test]
    fn the_fake_records_each_ask_in_order() {
        let f = FakeSettings::new(body());
        assert_eq!(f.list(), Ok(body()));
        assert_eq!(f.check("height", "24"), Ok(Verdict::Applies));
        *f.verdict.lock().unwrap() = Verdict::Restarts("why".into());
        assert_eq!(f.check("modules", "[]"), Ok(Verdict::Restarts("why".into())));
        f.set("height", "24").unwrap();
        f.reset("height").unwrap();
        f.reset_page(Page::Launcher).unwrap();
        *f.toml.lock().unwrap() = "height = 24\n".into();
        assert_eq!(f.toml(Page::Bar).as_deref(), Ok("height = 24\n"));
        *f.apps.lock().unwrap() = vec!["Example Mail".into()];
        assert_eq!(f.apps(), Ok(vec!["Example Mail".into()]));
        assert_eq!(
            f.asks(),
            ["list", "check height 24", "check modules []", "set height 24", "reset height", "reset-page launcher", "toml bar", "apps"]
        );
        *f.next_error.lock().unwrap() = Some("boom".into());
        assert_eq!(f.set("height", "30"), Err(BackendError::Daemon("boom".into())));
        assert_eq!(f.asks().last().map(String::as_str), Some("set height 30"), "a failed ask is still recorded");
        assert_eq!(f.set("height", "31"), Ok(()), "the error was for one ask");
    }
}
