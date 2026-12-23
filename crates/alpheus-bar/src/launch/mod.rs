//! How a command is started: the runner (`run`), the session's actions and the shutdown delays.

pub mod run;
pub mod session;
pub mod shutdown;

#[cfg(test)]
mod tests;
