//! `CrosstermScreen`, the real screen, driven through crossterm.

use super::screen::Screen;
use std::io;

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
