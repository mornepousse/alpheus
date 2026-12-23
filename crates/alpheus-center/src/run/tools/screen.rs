//! `Screen`, the terminal the control center gives up and takes back.

use std::io;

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
