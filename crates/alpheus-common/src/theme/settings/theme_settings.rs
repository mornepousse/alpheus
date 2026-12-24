//! `ThemeSettings`, what theme.toml says once read: the source, the mode, the overrides, the style.

use super::mode_setting::ModeSetting;
use super::module_colors::ModuleColors;
use super::source::ThemeSource;
use super::style::BarStyle;
use super::{OPACITY_DEFAULT, Overrides};
use crate::theme::presets::DEFAULT_PRESET;

/// Not `Eq`: `opacity` is a float (always within `OPACITY_MIN..=OPACITY_MAX`, never NaN, once parsed).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSettings {
    pub source: ThemeSource,
    pub mode: ModeSetting,
    pub overrides: Overrides,
    pub module_colors: ModuleColors,
    pub style: BarStyle,
    pub opacity: f32,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        ThemeSettings {
            source: ThemeSource::Preset(DEFAULT_PRESET.name),
            mode: ModeSetting::Auto,
            overrides: Overrides::default(),
            module_colors: ModuleColors::default(),
            style: BarStyle::default(),
            opacity: OPACITY_DEFAULT,
        }
    }
}
