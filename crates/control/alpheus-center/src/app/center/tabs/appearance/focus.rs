//! `Focus`, the row of the Theme tab that has the focus.

/// Where the keyboard focus is: the theme list or one of the setting rows below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    List,
    Mode,
    Colors,
    Style,
    /// The opacity slider, under `ghost` only.
    Opacity,
    /// The `Show as TOML` line, when a theme key is saved.
    Toml,
}

impl Focus {
    /// The row below, stopping on the last one (a row that is not shown is skipped by the caller).
    pub fn next(self) -> Focus {
        match self {
            Focus::List => Focus::Mode,
            Focus::Mode => Focus::Colors,
            Focus::Colors => Focus::Style,
            Focus::Style => Focus::Opacity,
            Focus::Opacity | Focus::Toml => Focus::Toml,
        }
    }

    /// The row above, stopping on the list.
    pub fn prev(self) -> Focus {
        match self {
            Focus::List | Focus::Mode => Focus::List,
            Focus::Colors => Focus::Mode,
            Focus::Style => Focus::Colors,
            Focus::Opacity => Focus::Style,
            Focus::Toml => Focus::Opacity,
        }
    }
}
