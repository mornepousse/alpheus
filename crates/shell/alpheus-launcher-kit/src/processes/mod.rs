//! The kill list's pure half: the process snapshot, its rows and the checked signal.
//!
//! The snapshot is of the user's processes read from `/proc`, the rows are built
//! from it, and the signal that checks a pid's start time before it is sent through a `Signaller`.
//!
//! Never:
//! - offer PID 1, alpheus itself, the session leader, the compositor or the user manager: `rows`
//!   drops them (`pid_1_alpheus_and_the_session_leader_are_never_offered`);
//! - signal a pid whose start time is not the one that was listed: a pid reused between the
//!   listing and the key press would hit the wrong program (`a_reused_pid_is_never_signalled`);
//! - pass `kill(2)` a pid of 1 or below, which would reach init or a whole group
//!   (`a_pid_that_could_reach_a_group_or_init_is_refused`);
//! - read more than `MAX_PROCESSES` processes, or more than `CMDLINE_MAX` bytes of a command line;
//! - write a name, a pid or a command line into a log line: nothing here logs.
//!
//! See: docs/features/tools-menu.md ("Kill a process"), docs/decisions.md ("Only the user's own
//! processes are offered, and a reused pid is never signalled").

pub mod excluded;
pub mod proc_row;
pub mod proc_sample;
pub mod rows;
pub mod sig;
pub mod signal_error;
pub mod signaller;
pub mod snapshot;
#[cfg(test)]
mod tests;
