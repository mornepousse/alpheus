//! Injectable command executor: the ONLY point through which alpheus
//! launches a system tool. Tests inject `fake::FakeExecutor`, never the real one.
//!
//! Never:
//! - launch a tool anywhere else: this is the one point, so a test can replace it and no code path
//!   can reach a real program by accident (CONTRIBUTING.md's list of session tools);
//! - block in the daemon: `run` waits, and the daemon's wrapper refuses it outright
//!   (`the_only_system_executor_is_wrapped_in_non_blocking`, in the daemon's guardrails);
//! - write more than one page to a program's standard input (`MAX_INPUT`), so a write never waits
//!   for the program to read (a payload that needs more goes through a file: `run_with_stdin_file`).
//! - signal a program it did not start, or one already reaped: a watched program (`spawn_watched`) is
//!   interrupted, terminated, paused or resumed through its own process group (by its pid if it left
//!   that group) only while it is still our unreaped child (`an_interrupt_is_never_sent_to_a_reaped_pid`,
//!   `pause_and_resume_are_never_sent_to_a_reaped_pid`).
//! - let a value put into a command split into two arguments or reach a shell: a placeholder is
//!   filled inside its own argument (`fill_replaces_whole_elements_only`,
//!   `substitute_replaces_inside_elements_in_a_single_pass`).
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client"), docs/features/shield.md and
//! docs/features/quick-settings.md (what runs through it), docs/decisions.md ("An external capture tool
//! runs as a watched child of the daemon").

pub mod argv;
pub mod captured;
pub mod error;
pub mod executor;
pub mod fake;
pub mod output;
pub mod path_dirs;
pub mod scope;
pub mod stream;
pub mod system;
pub mod watched;

pub use spawn::pre_exec::unblock_signals;

mod capture;
mod spawn;
mod watched_child;

#[cfg(test)]
mod tests;
