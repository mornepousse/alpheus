//! `BackendError`, the failure of a backend as its tab shows it.

use std::fmt;

/// Failure of a backend, displayed as-is in the relevant tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    Missing {
        tool: String,
    },
    Failed {
        tool: String,
        code: Option<i32>,
        stderr: String,
    },
    Unparsable {
        tool: String,
        detail: String,
    },
    Timeout {
        tool: String,
    },
    /// What the alpheus daemon answered, or why it could not be asked: a
    /// sentence shown as it is (displays).
    Daemon(String),
    /// An action the user's configuration leaves out (an empty session command): a sentence
    /// shown as it is.
    NotConfigured(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackendError::Missing { tool } => write!(f, "{tool} not found"),
            BackendError::Timeout { tool } => write!(f, "{tool} is not responding"),
            BackendError::Unparsable { tool, detail } => write!(f, "unreadable output from {tool}: {detail}"),
            BackendError::Daemon(text) | BackendError::NotConfigured(text) => f.write_str(text),
            BackendError::Failed { tool, code, stderr } => {
                let first = stderr.lines().next().unwrap_or("").trim();
                match code {
                    Some(c) => write!(f, "{tool} failed (code {c})")?,
                    None => write!(f, "{tool} failed")?,
                }
                if !first.is_empty() {
                    write!(f, ": {first}")?;
                }
                Ok(())
            }
        }
    }
}

pub(crate) fn unparsable(tool: &str, detail: impl Into<String>) -> BackendError {
    BackendError::Unparsable { tool: tool.to_string(), detail: detail.into() }
}
