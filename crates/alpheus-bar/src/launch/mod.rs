//! How a command is started: the runner (`run`), the session's entries, the question before a reboot and the shutdown delays.

pub mod confirm;
pub mod run;
pub mod session;
pub mod shutdown;

#[cfg(test)]
mod tests;
