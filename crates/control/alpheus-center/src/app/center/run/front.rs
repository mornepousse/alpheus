//! `Front`, what the loop needs from the terminal.

use crate::app::center::App;
use std::io;
use std::time::Duration;

/// What differs between the versions of the control center in a turn: how the screen is drawn, how
/// an external tool takes the window, and how input is waited for. Everything else is `turn`.
pub trait Front {
    /// Draws the app's screen, keeping the regions it drew for the clicks `wait` hands over.
    fn draw(&mut self, app: &App) -> io::Result<()>;
    /// Opens the external tool the app asked for, if it did: true once it ran (the turn ends there).
    fn tools(&mut self, app: &mut App) -> io::Result<bool>;
    /// Waits up to `limit` for input and gives it to the app: true when some came.
    fn wait(&mut self, app: &mut App, limit: Duration) -> io::Result<bool>;
}
