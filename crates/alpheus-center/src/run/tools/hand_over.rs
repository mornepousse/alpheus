//! The hand-over itself: the screen given up, the tool run, the screen taken back.

use super::launcher::Launcher;
use super::screen::Screen;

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
