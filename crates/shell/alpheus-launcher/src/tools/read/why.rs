//! `Why`, why a tool's state or choices could not be read.

use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::error::ExecError;
use alpheus_launcher_kit::sources::limits::{LIST_DEADLINE, MAX_SOURCE_BYTES, MAX_SOURCE_LINES};
use std::fmt;

/// Why a read gave less than a clean answer: fixed words for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    NotFound,
    /// A `choices_cmd` exited with this code (a `state`'s exit is its answer).
    ExitCode(i32),
    Signal,
    TimedOut,
    Capped,
    CouldNotStart,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Why::NotFound => f.write_str("program not found"),
            Why::ExitCode(c) => write!(f, "exited with code {c}"),
            Why::Signal => f.write_str("killed by a signal"),
            Why::TimedOut => write!(f, "timed out after {} s", LIST_DEADLINE.as_secs()),
            Why::Capped => {
                write!(f, "output cap reached ({} lines or {} KiB)", MAX_SOURCE_LINES, MAX_SOURCE_BYTES / 1024)
            }
            Why::CouldNotStart => f.write_str("could not start"),
        }
    }
}

fn why_of_error(e: &ExecError) -> Why {
    match e {
        ExecError::NotFound => Why::NotFound,
        ExecError::Timeout => Why::TimedOut,
        // The executor's message may quote a path: only that it could not start is kept.
        ExecError::Io(_) => Why::CouldNotStart,
    }
}

/// A `state` run's answer: exit 0 is on, any other exit off; a kill, a timeout or a cap leaves it
/// unknown (no switch), and so does a program that cannot run.
pub fn state_of(r: Result<CaptureEnd, ExecError>) -> (Option<bool>, Option<Why>) {
    match r {
        Ok(CaptureEnd::Exited(Some(0))) => (Some(true), None),
        Ok(CaptureEnd::Exited(Some(_))) => (Some(false), None),
        Ok(CaptureEnd::Exited(None)) => (None, Some(Why::Signal)),
        Ok(CaptureEnd::TimedOut) => (None, Some(Why::TimedOut)),
        Ok(CaptureEnd::Capped) => (None, Some(Why::Capped)),
        Err(e) => (None, Some(why_of_error(&e))),
    }
}

/// A `choices_cmd` run's answer: the lines kept (whatever the end), whether the read failed with
/// none to show, and why it was not clean.
pub fn choices_of(r: Result<(Vec<String>, CaptureEnd), ExecError>) -> (Vec<String>, bool, Option<Why>) {
    let (lines, why) = match r {
        Ok((lines, CaptureEnd::Exited(Some(0)))) => (lines, None),
        Ok((lines, CaptureEnd::Exited(Some(c)))) => (lines, Some(Why::ExitCode(c))),
        Ok((lines, CaptureEnd::Exited(None))) => (lines, Some(Why::Signal)),
        Ok((lines, CaptureEnd::TimedOut)) => (lines, Some(Why::TimedOut)),
        Ok((lines, CaptureEnd::Capped)) => (lines, Some(Why::Capped)),
        Err(e) => (Vec::new(), Some(why_of_error(&e))),
    };
    let failed = lines.is_empty() && why.is_some();
    (lines, failed, why)
}
