//! `ConnectError`, why the bus could not be served.

/// Why `connect` failed: the program logs one fixed word for each and exits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectError {
    /// No bus to connect to, or it failed to answer.
    NoBus,
    /// A name is held by an owner that refuses replacement: another prompter runs.
    NameTaken,
}
