//! What a bar's style asks of its background pass, and the cell-background clip it implies.

use super::background::Background;
use super::decorations;
use super::painter::Clip;
use super::styles::blocks;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_common::theme::settings::style::shape::Shape as StyleShape;

/// What the bar's style asks of its background pass.
pub(super) struct Look {
    /// Islands: transparent around the blocks.
    outside: Option<blocks::Px>,
    /// Powerline arrows or round caps.
    arrows: bool,
    /// The split shapes (two bands, wings, tab, notch), drawn like floating, then cut into their
    /// bands by `split::edges`.
    split: bool,
    /// The floating look: the band drawn by `floating` and `surfaces`, its edges and shadow by
    /// `floating::edges` (and the split shapes with it).
    floating: bool,
    underline: bool,
    /// `scrim` / `veil`: no solid active-workspace block, only a subtle accent underline beneath it.
    clean: bool,
}

impl Look {
    /// Islands: the colour around the blocks, when the bar is transparent there.
    pub(super) fn outside(&self) -> Option<blocks::Px> {
        self.outside
    }

    /// Powerline arrows or round caps.
    pub(super) fn arrows(&self) -> bool {
        self.arrows
    }

    /// The split shapes (two bands, wings, tab, notch).
    pub(super) fn split(&self) -> bool {
        self.split
    }

    /// The floating look.
    pub(super) fn floating(&self) -> bool {
        self.floating
    }

    /// The underline decoration.
    pub(super) fn underline(&self) -> bool {
        self.underline
    }

    /// The clean decoration (`scrim`, `veil`).
    pub(super) fn clean(&self) -> bool {
        self.clean
    }

    pub(super) fn of(bg: &Background) -> Look {
        let parts = bg.style.parts();
        let split = matches!(parts.shape, StyleShape::TwoBands | StyleShape::Wings | StyleShape::Tab | StyleShape::Notch);
        Look {
            outside: (parts.shape == StyleShape::Islands).then_some(blocks::CLEAR),
            arrows: matches!(parts.decoration, Decoration::Arrows | Decoration::RoundCaps),
            split,
            floating: parts.shape == StyleShape::Band || split,
            underline: parts.decoration == Decoration::Underline,
            clean: parts.decoration == Decoration::Clean,
        }
    }

    /// The block styles keep a cell background inside its block; flat, underline and floating
    /// without pills draw no block and clip nothing.
    pub(super) fn clip<'a>(&self, bg: &'a Background<'a>) -> Clip<'a> {
        if self.outside.is_some() || self.arrows {
            Clip::Blocks(bg)
        } else if self.underline || self.clean {
            Clip::Underline
        } else if self.floating && decorations::draws_blocks(bg) {
            Clip::Blocks(bg)
        } else if self.floating && blocks::pills(bg) {
            Clip::Hued(bg.groups)
        } else {
            Clip::None
        }
    }
}
