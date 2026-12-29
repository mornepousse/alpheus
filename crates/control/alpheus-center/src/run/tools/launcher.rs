//! `Launcher`, what runs a program in the foreground.

use alpheus_common::exec::argv::Argv;

/// Runs a program in the foreground.
pub trait Launcher {
    /// Runs `argv` in the foreground and waits for it to finish.
    fn run(&mut self, argv: &Argv) -> Result<(), String>;
}
