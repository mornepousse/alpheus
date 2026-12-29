//! How a command is started: the runner, the session's entries, the question, the delays.
//!
//! The runner is `run`; the question is the one before a reboot; the delays are the scheduled shutdown's.

pub mod confirm;
pub mod run;
pub mod session;
pub mod shutdown;

#[cfg(test)]
mod tests;
