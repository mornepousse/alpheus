//! `BarStyle`, `style` in theme.toml: the bar's look, named, and the parts each name is made of.

pub mod decoration;
pub mod family;
pub mod parts;
pub mod shape;
pub mod surface;

use decoration::Decoration;
use family::Family;
use parts::StyleParts;
use shape::Shape;
use surface::Surface;

/// `style` in theme.toml: the bar's look, a shape, a surface and a decoration (`parts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarStyle {
    /// The default: no separator and no block, the modules spaced by zone, a thin line under the
    /// active workspace.
    #[default]
    Calm,
    /// Dot separators and a solid active-workspace block.
    Flat,
    Underline,
    Powerline,
    PowerlineRound,
    Scrim,
    Veil,
    Floating,
    Ghost,
    Gradient,
    Stripe,
    Halo,
    Fade,
    Raised,
    Capsules,
    Rails,
    Wells,
    Chips,
    Dots,
    Brackets,
    Dividers,
    Islands,
    FloatIslands,
    Wings,
    Tab,
    Notch,
}

impl BarStyle {
    /// Every style, in the Theme tab's order.
    pub const ALL: [BarStyle; 26] = [
        BarStyle::Calm,
        BarStyle::Flat,
        BarStyle::Underline,
        BarStyle::Powerline,
        BarStyle::PowerlineRound,
        BarStyle::Scrim,
        BarStyle::Veil,
        BarStyle::Floating,
        BarStyle::Ghost,
        BarStyle::Gradient,
        BarStyle::Stripe,
        BarStyle::Halo,
        BarStyle::Fade,
        BarStyle::Raised,
        BarStyle::Capsules,
        BarStyle::Rails,
        BarStyle::Wells,
        BarStyle::Chips,
        BarStyle::Dots,
        BarStyle::Brackets,
        BarStyle::Dividers,
        BarStyle::Islands,
        BarStyle::FloatIslands,
        BarStyle::Wings,
        BarStyle::Tab,
        BarStyle::Notch,
    ];

    /// Its value in theme.toml.
    pub fn name(self) -> &'static str {
        match self {
            BarStyle::Calm => "calm",
            BarStyle::Flat => "flat",
            BarStyle::Underline => "underline",
            BarStyle::Powerline => "powerline",
            BarStyle::PowerlineRound => "powerline-round",
            BarStyle::Scrim => "scrim",
            BarStyle::Veil => "veil",
            BarStyle::Floating => "floating",
            BarStyle::Ghost => "ghost",
            BarStyle::Gradient => "gradient",
            BarStyle::Stripe => "stripe",
            BarStyle::Halo => "halo",
            BarStyle::Fade => "fade",
            BarStyle::Raised => "raised",
            BarStyle::Capsules => "capsules",
            BarStyle::Rails => "rails",
            BarStyle::Wells => "wells",
            BarStyle::Chips => "chips",
            BarStyle::Dots => "dots",
            BarStyle::Brackets => "brackets",
            BarStyle::Dividers => "dividers",
            BarStyle::Islands => "islands",
            BarStyle::FloatIslands => "float-islands",
            BarStyle::Wings => "wings",
            BarStyle::Tab => "tab",
            BarStyle::Notch => "notch",
        }
    }

    /// The style theme.toml names `name` (exact, lower case), None otherwise.
    pub fn from_name(name: &str) -> Option<BarStyle> {
        BarStyle::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The Theme tab's line for this style.
    pub fn family(self) -> Family {
        match self.parts().shape {
            Shape::Full => Family::Plain,
            Shape::Band => Family::Band,
            Shape::Islands | Shape::TwoBands | Shape::Wings | Shape::Tab | Shape::Notch => Family::Split,
        }
    }

    /// The shape, surface and decoration this style is made of.
    pub fn parts(self) -> StyleParts {
        use Decoration as D;
        use Shape as H;
        use Surface as S;
        let (shape, surface, decoration) = match self {
            BarStyle::Calm => (H::Full, S::Solid, D::Clean),
            BarStyle::Flat => (H::Full, S::Solid, D::Separators),
            BarStyle::Underline => (H::Full, S::Solid, D::Underline),
            BarStyle::Powerline => (H::Full, S::Solid, D::Arrows),
            BarStyle::PowerlineRound => (H::Full, S::Solid, D::RoundCaps),
            BarStyle::Scrim => (H::Full, S::Scrim, D::Clean),
            BarStyle::Veil => (H::Full, S::Veil, D::Clean),
            BarStyle::Floating => (H::Band, S::Solid, D::None),
            BarStyle::Ghost => (H::Band, S::Ghost, D::None),
            BarStyle::Gradient => (H::Band, S::Gradient, D::None),
            BarStyle::Stripe => (H::Band, S::Stripe, D::None),
            BarStyle::Halo => (H::Band, S::Halo, D::None),
            BarStyle::Fade => (H::Band, S::Fade, D::None),
            BarStyle::Raised => (H::Band, S::Raised, D::None),
            BarStyle::Capsules => (H::Band, S::Solid, D::Capsules),
            BarStyle::Rails => (H::Band, S::Solid, D::Rails),
            BarStyle::Wells => (H::Band, S::Solid, D::Wells),
            BarStyle::Chips => (H::Band, S::Solid, D::Chips),
            BarStyle::Dots => (H::Band, S::Solid, D::Dots),
            BarStyle::Brackets => (H::Band, S::Solid, D::Brackets),
            BarStyle::Dividers => (H::Band, S::Solid, D::Dividers),
            BarStyle::Islands => (H::Islands, S::Solid, D::Blocks),
            BarStyle::FloatIslands => (H::TwoBands, S::Solid, D::None),
            BarStyle::Wings => (H::Wings, S::Solid, D::None),
            BarStyle::Tab => (H::Tab, S::Solid, D::None),
            BarStyle::Notch => (H::Notch, S::Solid, D::None),
        };
        StyleParts { shape, surface, decoration }
    }

    /// Whether this style reads `theme.toml`'s `opacity` key and paints a translucent surface.
    pub fn uses_opacity(self) -> bool {
        self.parts().surface.uses_opacity()
    }
}
