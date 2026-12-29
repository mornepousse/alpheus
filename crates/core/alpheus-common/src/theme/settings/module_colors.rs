//! `ModuleColors`, `module_colors` in theme.toml: how much of each module takes its hue.

/// `module_colors` in theme.toml: how much of each module takes its hue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModuleColors {
    /// No hue: the modules keep the bar's own colours.
    None,
    /// The module's icon takes its hue.
    #[default]
    Icons,
    /// The icon and the text.
    Full,
    /// The block styles fill each block with its first module's hue, its text and icons in
    /// `bar_bg` or `fg`, whichever contrasts more; under `flat` and
    /// `underline`, as `Full`.
    Pills,
}

impl ModuleColors {
    /// Every value, in the Theme tab's order.
    pub const ALL: [ModuleColors; 4] = [ModuleColors::None, ModuleColors::Icons, ModuleColors::Full, ModuleColors::Pills];

    /// Its value in theme.toml.
    pub fn name(self) -> &'static str {
        match self {
            ModuleColors::None => "none",
            ModuleColors::Icons => "icons",
            ModuleColors::Full => "full",
            ModuleColors::Pills => "pills",
        }
    }

    /// The value theme.toml names `name` (exact, lower case), None otherwise.
    pub fn from_name(name: &str) -> Option<ModuleColors> {
        ModuleColors::ALL.into_iter().find(|m| m.name() == name)
    }
}
