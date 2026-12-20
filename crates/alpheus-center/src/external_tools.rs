//! Opening an external tool (wiremix, nmtui, bluetui, or a systemd action that asks for a password)
//! inside the control center's own window.
//!
//! The control center gives up the terminal (`Screen::suspend`), the tool runs in the foreground
//! (`Launcher::run`), then the control center takes its screen back (`Screen::resume`). `open` is
//! that sequence; `open_noticed` adds a line printed first and a wait for Enter after the tool, so
//! the error is read before the screen is redrawn. `ProcessLauncher` and `CrosstermScreen` are the
//! real ones; the sequence is tested with a fake screen and a fake launcher.
//!
//! `ProcessLauncher` also adds the newt palette to the tool's environment unless the user set one.
//!
//! Never:
//! - open a real terminal or run a session tool in a test: the order of the sequence is tested with
//!   the fakes; the real `ProcessLauncher` only runs harmless programs (`sh -c true`, `exit 4`, a
//!   missing name, a `kill -INT $PPID`), see the tests named `the_real_launcher_…` and the Ctrl+C test;
//! - leave the control center killed by the tool's Ctrl+C: `ProcessLauncher` swaps the SIGINT and
//!   SIGQUIT handlers for an empty one for the length of the run.
//!
//! See: docs/features/control-center.md.

use std::ffi::OsString;
use std::io;
use std::process::Command;
use std::sync::Mutex;

pub trait Screen {
    /// Leaves the alternate screen, raw mode and mouse capture.
    fn suspend(&mut self) -> io::Result<()>;
    /// Restores them.
    fn resume(&mut self) -> io::Result<()>;
    /// Writes one line on the plain terminal (between `suspend` and `resume`).
    fn say(&mut self, line: &str) -> io::Result<()>;
    /// Blocks until the user presses Enter (between `suspend` and `resume`).
    fn wait_enter(&mut self) -> io::Result<()>;
}

/// Runs a program in the foreground.
pub trait Launcher {
    /// Runs `argv` in the foreground and waits for it to finish.
    fn run(&mut self, argv: &[String]) -> Result<(), String>;
}

/// Opens `argv` in the window: suspends the screen, runs it, resumes the screen. An empty command, a
/// screen that cannot be given up, a screen that is not restored, or the tool failing, each is an
/// error message for the user. A screen that is not restored is reported even if the tool ran.
pub fn open(screen: &mut dyn Screen, launcher: &mut dyn Launcher, argv: &[String]) -> Result<(), String> {
    if argv.is_empty() {
        return Err("empty command in config.toml".into());
    }
    screen.suspend().map_err(|e| format!("could not give up the terminal: {e}"))?;
    let ran = launcher.run(argv);
    match screen.resume() {
        Err(e) => Err(format!("alpheus's screen was not restored: {e}")),
        Ok(()) => ran,
    }
}

/// `open`, for a command that prints something to read: `intro` is printed before it runs (what is
/// being run, and how to stop waiting), and, success or failure, the result is printed and waits for
/// Enter before the alternate screen comes back, so the output and the error are read rather than
/// wiped (the control center now runs in a window of its own: no other place shows them).
pub fn open_noticed(screen: &mut dyn Screen, launcher: &mut dyn Launcher, argv: &[String], intro: &str) -> Result<(), String> {
    if argv.is_empty() {
        return Err("empty command".into());
    }
    screen.suspend().map_err(|e| format!("could not give up the terminal: {e}"))?;
    let _ = screen.say(intro);
    let ran = launcher.run(argv);
    let _ = screen.say(&match &ran {
        Err(e) => format!("{e}. Press Enter to go back to alpheus."),
        Ok(()) => "Done. Press Enter to go back to alpheus.".to_string(),
    });
    let _ = screen.wait_enter();
    match screen.resume() {
        Err(e) => Err(format!("alpheus's screen was not restored: {e}")),
        Ok(()) => ran,
    }
}

/// A signal handler that does nothing: see `SIGNALS` and `ProcessLauncher::run`.
extern "C" fn ignore_signal(_: libc::c_int) {}

/// The SIGINT/SIGQUIT handlers are GLOBAL process state (not data owned by
/// `ProcessLauncher`): two parallel calls to `run` (only in tests; alpheus
/// never launches more than one at a time) would fight over the same
/// handler. Without this lock, one call could restore the original handler
/// while the other's child is still sending its SIGINT to the group,
/// killing the whole binary instead of just the intended tool. The lock is
/// held for the whole call (install → wait for the child → restore), which
/// also serializes the tests that run it.
static SIGNALS: Mutex<()> = Mutex::new(());

/// The colors newt tools (`nmtui`, `nmtui-edit`) open with: the terminal's own palette, `default`
/// keeping its background, dark text on blue for everything active or selected. One string with no
/// whitespace: newt splits the variable on `;:` and blanks and silently drops a malformed entry.
/// See: docs/features/control-center.md.
pub const NEWT_PALETTE: &str = "root=white,default;window=white,default;border=blue,default;shadow=default,default;title=brightblue,default;button=white,gray;actbutton=black,blue;compactbutton=white,default;checkbox=white,default;actcheckbox=black,blue;entry=white,black;disentry=gray,default;label=white,default;listbox=white,default;actlistbox=black,blue;sellistbox=black,blue;actsellistbox=black,blue;textbox=white,default;acttextbox=black,blue;helpline=gray,default;roottext=gray,default;emptyscale=,black;fullscale=,blue";

/// The palette to hand to a tool, or `None` when the user chose their own. `newtInit` ignores
/// `NEWT_COLORS_FILE` whenever `NEWT_COLORS` is defined, even empty, so an empty value counts as set.
/// `var` is the environment lookup (a closure, so tests do not read the real one).
pub fn newt_colors(var: impl Fn(&str) -> Option<OsString>) -> Option<&'static str> {
    (var("NEWT_COLORS").is_none() && var("NEWT_COLORS_FILE").is_none()).then_some(NEWT_PALETTE)
}

/// The real launcher: runs the program with `std::process::Command` and waits for it.
pub struct ProcessLauncher {
    newt_colors: Option<&'static str>,
}

impl ProcessLauncher {
    /// `newt_colors`: the palette to hand to the tool (`newt_colors`), `None` to leave its
    /// environment untouched.
    pub fn new(newt_colors: Option<&'static str>) -> Self {
        Self { newt_colors }
    }

    /// The palette this launcher hands to the tool.
    pub fn newt_colors(&self) -> Option<&'static str> {
        self.newt_colors
    }
}

impl Launcher for ProcessLauncher {
    fn run(&mut self, argv: &[String]) -> Result<(), String> {
        let Some((prog, args)) = argv.split_first() else {
            return Err("empty command".into());
        };
        // A poisoned mutex (a previous call panicked while holding the
        // lock) must not block later launches: the protected data is `()`,
        // a poisoning can't corrupt anything in it.
        let _guard = SIGNALS.lock().unwrap_or_else(|e| e.into_inner());
        // Outside raw mode, Ctrl+C in the tool sends SIGINT to the whole
        // foreground group, alpheus included. An EMPTY handler protects
        // alpheus; the tool itself gets the default behavior back at its
        // own exec (a handler is not inherited, unlike SIG_IGN).
        let handler = ignore_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: signal(2) with an empty handler (async-signal-safe).
        let (old_int, old_quit) = unsafe { (libc::signal(libc::SIGINT, handler), libc::signal(libc::SIGQUIT, handler)) };
        let mut cmd = Command::new(prog);
        cmd.args(args);
        // Only newt programs (nmtui, nmtui-edit) read it; the others ignore it.
        if let Some(palette) = self.newt_colors {
            cmd.env("NEWT_COLORS", palette);
        }
        let status = cmd.status();
        // SAFETY: restores the previous handlers.
        unsafe {
            libc::signal(libc::SIGINT, old_int);
            libc::signal(libc::SIGQUIT, old_quit);
        }
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("{prog} exited with an error ({s})")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(format!("{prog} not found")),
            Err(e) => Err(format!("{prog}: {e}")),
        }
    }
}

/// The real screen, driven through crossterm.
pub struct CrosstermScreen;

impl Screen for CrosstermScreen {
    fn suspend(&mut self) -> io::Result<()> {
        use ratatui::crossterm::{cursor, event, execute, terminal};
        execute!(io::stdout(), event::DisableFocusChange, event::DisableMouseCapture, terminal::LeaveAlternateScreen, cursor::Show)?;
        terminal::disable_raw_mode()
    }

    fn resume(&mut self) -> io::Result<()> {
        use ratatui::crossterm::{cursor, event, execute, terminal};
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), terminal::EnterAlternateScreen, event::EnableMouseCapture, event::EnableFocusChange, cursor::Hide)
    }

    fn say(&mut self, line: &str) -> io::Result<()> {
        use std::io::Write;
        let mut out = io::stdout();
        writeln!(out, "{line}")?;
        out.flush()
    }

    fn wait_enter(&mut self) -> io::Result<()> {
        io::stdin().read_line(&mut String::new()).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the hand-over (`external_tools.rs`): the order of suspend, run and resume with a fake
    //! screen and launcher, and the real launcher on harmless programs.

    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    type Log = Rc<RefCell<Vec<String>>>;

    struct FakeScreen {
        log: Log,
        fail_suspend: bool,
    }
    impl Screen for FakeScreen {
        fn suspend(&mut self) -> io::Result<()> {
            self.log.borrow_mut().push("leave screen".into());
            if self.fail_suspend { Err(io::Error::other("tty")) } else { Ok(()) }
        }
        fn resume(&mut self) -> io::Result<()> {
            self.log.borrow_mut().push("restore screen".into());
            Ok(())
        }
        fn say(&mut self, line: &str) -> io::Result<()> {
            self.log.borrow_mut().push(format!("say {line}"));
            Ok(())
        }
        fn wait_enter(&mut self) -> io::Result<()> {
            self.log.borrow_mut().push("wait enter".into());
            Ok(())
        }
    }

    struct FakeLauncher {
        log: Log,
        result: Result<(), String>,
    }
    impl Launcher for FakeLauncher {
        fn run(&mut self, argv: &[String]) -> Result<(), String> {
            self.log.borrow_mut().push(format!("run {}", argv.join(" ")));
            self.result.clone()
        }
    }

    fn fakes(fail_suspend: bool, result: Result<(), String>) -> (Log, FakeScreen, FakeLauncher) {
        let log: Log = Rc::default();
        (log.clone(), FakeScreen { log: log.clone(), fail_suspend }, FakeLauncher { log, result })
    }

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn leave_run_restore_sequence() {
        let (log, mut s, mut l) = fakes(false, Ok(()));
        assert_eq!(open(&mut s, &mut l, &argv("wiremix")), Ok(()));
        assert_eq!(*log.borrow(), vec!["leave screen", "run wiremix", "restore screen"], "an interactive tool comes back at once");
    }

    #[test]
    fn the_screen_comes_back_even_if_the_tool_fails() {
        let (log, mut s, mut l) = fakes(false, Err("wiremix not found".into()));
        assert_eq!(open(&mut s, &mut l, &argv("wiremix")), Err("wiremix not found".into()));
        assert_eq!(log.borrow().last().unwrap(), "restore screen");
    }

    #[test]
    fn nothing_runs_if_the_terminal_does_not_free_up() {
        let (log, mut s, mut l) = fakes(true, Ok(()));
        assert!(open(&mut s, &mut l, &argv("nmtui")).unwrap_err().contains("could not give up the terminal"));
        assert_eq!(*log.borrow(), vec!["leave screen"]);
    }

    #[test]
    fn an_empty_command_is_refused() {
        let (log, mut s, mut l) = fakes(false, Ok(()));
        assert!(open(&mut s, &mut l, &[]).is_err());
        assert!(log.borrow().is_empty());
    }

    #[test]
    fn a_noticed_run_says_what_it_runs_before_running_it() {
        let (log, mut s, mut l) = fakes(false, Ok(()));
        let r = open_noticed(
            &mut s,
            &mut l,
            &argv("systemctl restart -- mnt-data.mount"),
            "Running systemctl restart -- mnt-data.mount (Ctrl+C stops waiting)",
        );
        assert_eq!(r, Ok(()));
        assert_eq!(
            *log.borrow(),
            vec![
                "leave screen",
                "say Running systemctl restart -- mnt-data.mount (Ctrl+C stops waiting)",
                "run systemctl restart -- mnt-data.mount",
                "say Done. Press Enter to go back to alpheus.",
                "wait enter",
                "restore screen"
            ]
        );
    }

    #[test]
    fn a_failed_noticed_run_waits_for_enter_before_the_screen_comes_back() {
        let (log, mut s, mut l) = fakes(false, Err("systemctl exited with an error (exit status: 1)".into()));
        let r = open_noticed(&mut s, &mut l, &argv("systemctl restart -- a.service"), "Running");
        assert_eq!(r, Err("systemctl exited with an error (exit status: 1)".into()));
        let log = log.borrow();
        let n = log.len();
        assert_eq!(log[n - 1], "restore screen");
        assert_eq!(log[n - 2], "wait enter");
        assert!(log[n - 3].starts_with("say ") && log[n - 3].contains("exited with an error") && log[n - 3].contains("Enter"), "{log:?}");
    }

    #[test]
    fn a_unit_action_waits_for_enter_after_success() {
        let (log, mut s, mut l) = fakes(false, Ok(()));
        let r = open_noticed(&mut s, &mut l, &argv("systemctl restart -- a.service"), "Running");
        assert_eq!(r, Ok(()));
        assert_eq!(
            *log.borrow(),
            vec![
                "leave screen",
                "say Running",
                "run systemctl restart -- a.service",
                "say Done. Press Enter to go back to alpheus.",
                "wait enter",
                "restore screen"
            ]
        );
    }

    // Real launcher: only `sh` (no session tool).
    #[test]
    fn the_real_launcher_is_the_one_configured() {
        let mut l = ProcessLauncher::new(None);
        assert_eq!(l.run(&argv("sh -c true")), Ok(()));
        assert!(l.run(&["sh".into(), "-c".into(), "exit 4".into()]).unwrap_err().contains("4"));
        assert_eq!(l.run(&argv("alpheus-nonexistent-program")), Err("alpheus-nonexistent-program not found".into()));
    }

    #[test]
    fn alpheus_survives_the_tool_s_ctrl_c() {
        // Ctrl+C in the tool sends SIGINT to the whole foreground group,
        // alpheus included. Simulated here: the tool kills its parent with
        // SIGINT. Without protection, the whole test binary would die.
        let mut l = ProcessLauncher::new(None);
        let r = l.run(&["sh".into(), "-c".into(), "kill -INT $PPID; sleep 0.2".into()]);
        assert_eq!(r, Ok(()));
    }

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
    }

    #[test]
    fn the_palette_is_added_when_the_user_set_none() {
        assert_eq!(newt_colors(env(&[])), Some(NEWT_PALETTE));
        assert_eq!(newt_colors(env(&[("TERM", "foot")])), Some(NEWT_PALETTE));
    }

    #[test]
    fn a_user_newt_colors_wins_even_empty() {
        assert_eq!(newt_colors(env(&[("NEWT_COLORS", "root=red,black")])), None);
        assert_eq!(newt_colors(env(&[("NEWT_COLORS", "")])), None);
    }

    #[test]
    fn a_user_newt_colors_file_wins() {
        assert_eq!(newt_colors(env(&[("NEWT_COLORS_FILE", "/x")])), None);
    }

    #[test]
    fn every_palette_entry_is_well_formed_and_known_to_newt() {
        const NAMES: [&str; 23] = [
            "root",
            "border",
            "window",
            "shadow",
            "title",
            "button",
            "actbutton",
            "checkbox",
            "actcheckbox",
            "entry",
            "label",
            "listbox",
            "actlistbox",
            "textbox",
            "acttextbox",
            "helpline",
            "roottext",
            "emptyscale",
            "fullscale",
            "disentry",
            "compactbutton",
            "actsellistbox",
            "sellistbox",
        ];
        assert!(!NEWT_PALETTE.chars().any(|c| c.is_whitespace() || c == ':'));
        let entries: Vec<&str> = NEWT_PALETTE.split(';').collect();
        assert_eq!(entries.len(), NAMES.len());
        for e in entries {
            let (name, colors) = e.split_once('=').expect(e);
            assert!(NAMES.contains(&name), "{name}");
            let (fg, bg) = colors.split_once(',').expect(e);
            assert!(!bg.contains(','), "{e}");
            assert!(!(fg.is_empty() && bg.is_empty()), "{e}");
        }
    }

    #[test]
    fn the_real_launcher_hands_the_palette_to_the_tool() {
        let mut l = ProcessLauncher::new(Some(NEWT_PALETTE));
        let script = r#"[ "$NEWT_COLORS" = "$1" ]"#;
        assert_eq!(l.run(&["sh".into(), "-c".into(), script.into(), "sh".into(), NEWT_PALETTE.into()]), Ok(()));
    }

    #[test]
    fn a_launcher_without_palette_sets_nothing() {
        // The child must not see the palette: the launcher adds nothing (a palette the developer
        // exports identically would be the one false alarm).
        let mut l = ProcessLauncher::new(None);
        let script = r#"[ "${NEWT_COLORS-unset}" != "$1" ]"#;
        assert_eq!(l.run(&["sh".into(), "-c".into(), script.into(), "sh".into(), NEWT_PALETTE.into()]), Ok(()));
    }
}
