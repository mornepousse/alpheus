//! `Search`, the list filter.

/// The text typed after `/`, and whether the search box still has the keys (`editing`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Search {
    pub text: String,
    pub editing: bool,
}
