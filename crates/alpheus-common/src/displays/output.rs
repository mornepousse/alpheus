//! `Output`, an output known to the compositor, and the short names shown for a list of them.

use super::active::Active;
use super::mode::Mode;

/// An output known to the compositor (the daemon's snapshot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Connector: "DVI-I-1" (can change from one plug-in to another).
    pub name: String,
    /// Stable identity: `make model serial` (empty parts left out), else the
    /// compositor's description. Profiles match screens on it.
    pub description: String,
    /// The head's own `description`, kept so profiles saved with it still
    /// match (empty when unknown).
    pub compositor_description: String,
    /// Real modes, in the compositor's order.
    pub modes: Vec<Mode>,
    pub displaylink: bool,
    /// `None`: disabled output.
    pub active: Option<Active>,
}

impl Output {
    /// Whether a profile's stored string names this output: its identity or
    /// the compositor's description.
    pub fn is(&self, key: &str) -> bool {
        !key.is_empty() && (key == self.description || key == self.compositor_description)
    }
}

/// Short name drawn from a description: its first word (the brand).
pub fn short_from_description(desc: &str) -> String {
    desc.split_whitespace().next().unwrap_or("?").to_string()
}

fn short_name(o: &Output) -> String {
    if o.name.starts_with("eDP") {
        "Laptop".to_string()
    } else if o.description.trim().is_empty() {
        o.name.clone()
    } else {
        short_from_description(&o.description)
    }
}

/// Displayed short names, in the outputs' order: "Laptop" for an internal
/// panel (eDP-*), otherwise the brand. Two outputs with the same brand are
/// told apart by their connector ("Bravo HDMI-A-1").
pub fn short_names(outs: &[Output]) -> Vec<String> {
    let base: Vec<String> = outs.iter().map(short_name).collect();
    base.iter()
        .zip(outs)
        .map(|(b, o)| if base.iter().filter(|x| *x == b).count() > 1 { format!("{b} {}", o.name) } else { b.clone() })
        .collect()
}

/// Number of enabled outputs.
pub fn active_count(outs: &[Output]) -> usize {
    outs.iter().filter(|o| o.active.is_some()).count()
}
