//! `Trusted`, the SSIDs `[auto] shield` trusts, shared with the D-Bus thread.

/// `[auto] shield`'s trusted SSIDs. Its `Debug` shows nothing of them: the list rides in the session's
/// state, which is formatted, and a name never reaches a log or a dump.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Trusted(std::sync::Arc<[String]>);

impl Trusted {
    pub fn new(names: &[String]) -> Trusted {
        Trusted(names.into())
    }

    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

impl std::fmt::Debug for Trusted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Trusted({} names)", self.0.len())
    }
}
