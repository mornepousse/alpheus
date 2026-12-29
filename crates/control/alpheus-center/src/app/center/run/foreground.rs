//! A command that takes the window for itself, with a prompt of its own. Such a command is the editor
//! of the pronunciation file, or `nmcli --ask device wifi connect` with its password prompt. Queued by a tab, started by the
//! terminal front beside the external tools and the system units (`run/terminal.rs`), never through
//! the executor: these ask the person something on the terminal they are given.
//!
//! Never: run anything here (the front does); read the environment (`run.rs`'s `process_env`
//! hands it over).
//!
//! See: docs/features/control-center.md.

use crate::app::center::App;
use crate::state::tab::Tab;
use std::ffi::OsStr;
use std::path::Path;
use std::time::Instant;

const NO_EDITOR: &str = "set $EDITOR to edit";

/// What the front runs in the window, and which tab reads again when it ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Foreground {
    pub argv: Vec<String>,
    /// A line shown before it runs (the exact command, and how to stop waiting); none for an editor.
    pub intro: Option<String>,
    pub tab: Tab,
}

impl App {
    /// A command to run in the window at the next turn.
    pub fn queue_foreground(&mut self, f: Foreground) {
        self.foreground = Some(f);
    }

    /// The command to run in the window (empties the slot).
    pub fn take_foreground(&mut self) -> Option<Foreground> {
        self.foreground.take()
    }

    /// The command ended: an error becomes the status message and a toast, and its tab is read
    /// again, whatever the outcome (the command may have changed anything).
    pub fn foreground_done(&mut self, f: &Foreground, r: Result<(), String>, now: Instant) {
        self.focused = true; // the focus events were not read while the tool ran
        if let Err(msg) = r {
            self.status.error = Some(msg.clone());
            self.toast(msg, true, now);
        }
        self.push_refresh(f.tab.read_domains(&self.session), now);
    }
}

/// The command that edits `path`: `$VISUAL`, else `$EDITOR`, split on ASCII whitespace
/// (`code --wait` works), the path last and whole. A variable that is absent or blank is skipped;
/// neither set, or one that is not UTF-8, is the refusal.
pub fn editor_argv(visual: Option<&OsStr>, editor: Option<&OsStr>, path: &Path) -> Result<Vec<String>, &'static str> {
    let mut chosen = None;
    for var in [visual, editor].into_iter().flatten() {
        let text = var.to_str().ok_or(NO_EDITOR)?;
        if !text.trim().is_empty() {
            chosen = Some(text);
            break;
        }
    }
    let mut argv: Vec<String> = chosen.ok_or(NO_EDITOR)?.split_ascii_whitespace().map(String::from).collect();
    argv.push(path.to_str().ok_or("the file's path is not text")?.to_string());
    Ok(argv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::center::testing::ready_app;
    use crate::run::worker::request::Request;
    use std::ffi::OsString;

    fn os(s: &str) -> OsString {
        OsString::from(s)
    }

    #[test]
    fn editor_from_visual_then_editor() {
        let path = Path::new("/l.txt");
        let argv = |v: Option<&str>, e: Option<&str>| {
            let (v, e) = (v.map(os), e.map(os));
            editor_argv(v.as_deref(), e.as_deref(), path)
        };
        assert_eq!(argv(Some("vi"), Some("nano")), Ok(vec!["vi".into(), "/l.txt".into()]));
        assert_eq!(argv(None, Some("nano")), Ok(vec!["nano".into(), "/l.txt".into()]));
        assert_eq!(argv(None, Some("code --wait")), Ok(vec!["code".into(), "--wait".into(), "/l.txt".into()]));
        assert_eq!(argv(Some("  "), Some("nano")), Ok(vec!["nano".into(), "/l.txt".into()]), "a blank VISUAL is skipped");
        for none in [argv(None, None), argv(Some(""), Some("  ")), argv(Some("  "), None)] {
            assert_eq!(none, Err("set $EDITOR to edit"));
        }
        let odd = <OsString as std::os::unix::ffi::OsStringExt>::from_vec(vec![0x66, 0xff]);
        assert_eq!(editor_argv(Some(&odd), Some(OsStr::new("nano")), path), Err("set $EDITOR to edit"), "not UTF-8");
        // The path stays one element, spaces and all.
        let spaced = editor_argv(None, Some(OsStr::new("vi")), Path::new("/a b/-x.txt")).unwrap();
        assert_eq!(spaced, ["vi", "/a b/-x.txt"]);
    }

    fn job() -> Foreground {
        Foreground { argv: vec!["nmcli".into(), "--ask".into()], intro: Some("Running nmcli".into()), tab: Tab::Network }
    }

    #[test]
    fn a_queued_foreground_is_taken_once() {
        let mut a = ready_app();
        assert_eq!(a.take_foreground(), None);
        a.queue_foreground(job());
        assert_eq!(a.take_foreground(), Some(job()));
        assert_eq!(a.take_foreground(), None);
    }

    #[test]
    fn a_failed_foreground_says_so_and_reads_again() {
        let mut a = ready_app();
        a.take_requests();
        let now = Instant::now();
        a.foreground_done(&job(), Err("nmcli: Error: bad password".into()), now);
        assert_eq!(a.status.error.as_deref(), Some("nmcli: Error: bad password"));
        assert!(a.toasts.last().is_some_and(|t| t.error));
        assert_eq!(a.take_requests(), vec![Request::Refresh(Tab::Network.read_domains(&a.session))]);
        // A success reads again too, with no error.
        a.status.error = None;
        a.foreground_done(&job(), Ok(()), now);
        assert_eq!(a.status.error, None);
        assert_eq!(a.take_requests(), vec![Request::Refresh(Tab::Network.read_domains(&a.session))]);
    }
}
