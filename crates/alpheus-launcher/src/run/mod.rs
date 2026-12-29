//! Activation to argv to the executor: the only place the launcher builds a command line. Apps start
//! in their own systemd scope, `Exec` is expanded per the spec and never goes through a shell, and
//! windows are focused through the `focus` template, the only write path to the compositor.

pub mod argv;
pub mod done;
#[cfg(test)]
mod history_tests;
pub mod launch;
pub mod perform;
#[cfg(test)]
mod tests;
pub mod typing;
