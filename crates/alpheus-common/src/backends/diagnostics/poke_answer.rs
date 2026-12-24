//! `PokeAnswer`, what the daemon answered to a `failed-refresh`.

/// What the daemon answered to a `failed-refresh`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PokeAnswer {
    Done,
    Unreachable(String),
}
