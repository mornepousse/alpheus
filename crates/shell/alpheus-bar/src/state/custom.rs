//! `CustomSlot`, what one push-driven custom slot draws in the bar.

use alpheus_ipc::launcher_ipc::verbs::custom::CustomHue;

/// The latest value pushed to a declared `[[custom]]` slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomSlot {
    pub id: String,
    pub icon: Option<char>,
    pub text: String,
    pub hue: Option<CustomHue>,
    pub tooltip: String,
}
