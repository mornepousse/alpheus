//! `Hues`, the seven named hues, and their names in field order.

use super::rgb::Rgb;

/// Hue names in field order: the optional hue keys of a colour file and of
/// `[colors]` in theme.toml.
pub const HUE_NAMES: [&str; 7] = ["red", "orange", "yellow", "green", "cyan", "blue", "purple"];

/// The seven named hues: what the modules' icons and text take
/// when `module_colors` asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hues {
    pub red: Rgb,
    pub orange: Rgb,
    pub yellow: Rgb,
    pub green: Rgb,
    pub cyan: Rgb,
    pub blue: Rgb,
    pub purple: Rgb,
}

impl Hues {
    /// The field named `name` (one of `HUE_NAMES`), None otherwise.
    pub(crate) fn slot(&mut self, name: &str) -> Option<&mut Rgb> {
        Some(match name {
            "red" => &mut self.red,
            "orange" => &mut self.orange,
            "yellow" => &mut self.yellow,
            "green" => &mut self.green,
            "cyan" => &mut self.cyan,
            "blue" => &mut self.blue,
            "purple" => &mut self.purple,
            _ => return None,
        })
    }
}
