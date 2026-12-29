//! `BtAdapter`, the first adapter as the panel reads it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtAdapter {
    pub path: String,
    pub powered: bool,
    /// `PowerState` is `off-blocked`: rfkill holds it off.
    pub blocked: bool,
}
