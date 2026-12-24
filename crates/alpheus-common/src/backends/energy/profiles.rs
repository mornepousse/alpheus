//! `Profiles`, the power profiles `powerprofilesctl` lists and the active one.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profiles {
    pub active: String,
    /// In powerprofilesctl's order (performance, balanced, power-saver).
    pub available: Vec<String>,
}
