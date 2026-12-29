//! Opening an external tool inside the control center's own window.
//! A tool is wiremix, nmtui, bluetui, or a systemd action that asks for a password.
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

pub mod crossterm_screen;
pub mod hand_over;
pub mod launcher;
pub mod newt;
pub mod process_launcher;
pub mod screen;
