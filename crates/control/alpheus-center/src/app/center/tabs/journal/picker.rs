//! `Picker`, the list a journal filter is picked from.

use crate::diagnostics::query::scope::Scope;
use crate::fuzzy;

/// The unit picker: the loaded services of both managers, filtered as one types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picker {
    /// None until the list has been read.
    pub units: Option<Vec<(Scope, String)>>,
    pub error: Option<String>,
    pub query: String,
    pub selected: usize,
}

impl Picker {
    pub(super) fn new() -> Picker {
        Picker { units: None, error: None, query: String::new(), selected: 0 }
    }

    /// The units matching the query, best first.
    pub fn matches(&self) -> Vec<&(Scope, String)> {
        let Some(units) = &self.units else { return Vec::new() };
        let labels: Vec<&str> = units.iter().map(|(_, u)| u.as_str()).collect();
        fuzzy::rank(&self.query, &labels).into_iter().map(|i| &units[i]).collect()
    }
}
