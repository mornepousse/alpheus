//! `Priority`, the journal's severity filter.

/// "This level and more severe" (`-p <level>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Any,
    Err,
    Warning,
    Notice,
    Info,
}

impl Priority {
    /// The cycle of the `p` key: any, err, warning, notice, info, any.
    pub fn next(self) -> Priority {
        match self {
            Priority::Any => Priority::Err,
            Priority::Err => Priority::Warning,
            Priority::Warning => Priority::Notice,
            Priority::Notice => Priority::Info,
            Priority::Info => Priority::Any,
        }
    }

    pub(super) fn word(self) -> Option<&'static str> {
        match self {
            Priority::Any => None,
            Priority::Err => Some("err"),
            Priority::Warning => Some("warning"),
            Priority::Notice => Some("notice"),
            Priority::Info => Some("info"),
        }
    }
}
