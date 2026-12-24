//! `Style`, how a cell is drawn: its tints and its weight.

use crate::grid::hue::Hue;
use crate::grid::tint::Tint;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Style {
    pub fg: Tint,
    pub bg: Tint,
    pub bold: bool,
}

impl Style {
    pub const NORMAL: Style = Style { fg: Tint::Fg, bg: Tint::Bg, bold: false };
    /// Secondary text, inactive items.
    pub const MUTED: Style = Style { fg: Tint::FgDim, bg: Tint::Bg, bold: false };
    /// The active item: the focused workspace, today, the launcher's mode and cursor.
    pub const ACTIVE: Style = Style { fg: Tint::OnAccent, bg: Tint::AccentContainer, bold: false };
    /// The selected row of a menu or of the launcher.
    pub const SELECTED: Style = Style { fg: Tint::Fg, bg: Tint::Selection, bold: false };
    pub const SURFACE: Style = Style { fg: Tint::Fg, bg: Tint::Pill, bold: false };
    pub const ERROR: Style = Style { fg: Tint::Error, bg: Tint::Bg, bold: false };
    /// Low battery, a degraded state.
    pub const WARN: Style = Style { fg: Tint::Warn, bg: Tint::Bg, bold: false };
    /// An urgent workspace.
    pub const URGENT: Style = Style { fg: Tint::Urgent, bg: Tint::Bg, bold: false };
    pub const BOLD_ACCENT: Style = Style { fg: Tint::Accent, bg: Tint::Bg, bold: true };
    /// Accent without bold: a live link.
    pub const ACCENT: Style = Style { fg: Tint::Accent, bg: Tint::Bg, bold: false };
    /// The second accent: checks and radios in menus.
    pub const ACCENT2: Style = Style { fg: Tint::Accent2, bg: Tint::Bg, bold: false };
    /// Bold text in the foreground colour: a notification's summary.
    pub const BOLD: Style = Style { fg: Tint::Fg, bg: Tint::Bg, bold: true };

    /// A module's icon or text in one of the theme's hues, on the surface's background.
    pub const fn hue(h: Hue) -> Style {
        Style { fg: Tint::Hue(h), bg: Tint::Bg, bold: false }
    }

    /// Letter code for snapshots.
    pub fn code(self) -> char {
        match self {
            Style::NORMAL => '.',
            Style::MUTED => 'm',
            Style::ACTIVE => 'A',
            Style::SELECTED => 'S',
            Style::SURFACE => 's',
            Style::ERROR => 'e',
            Style::WARN => 'w',
            Style::URGENT => 'u',
            Style::BOLD_ACCENT => 'G',
            Style::ACCENT => 'a',
            Style::ACCENT2 => 'b',
            Style::BOLD => 'N',
            Style { fg: Tint::Hue(h), bg: Tint::Bg, bold: false } => match h {
                Hue::Red => 'r',
                Hue::Orange => 'o',
                Hue::Yellow => 'y',
                Hue::Green => 'g',
                Hue::Cyan => 'c',
                Hue::Blue => 'B',
                Hue::Purple => 'p',
            },
            _ => '?',
        }
    }
}
