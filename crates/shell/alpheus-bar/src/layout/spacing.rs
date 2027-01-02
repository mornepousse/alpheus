//! The cells between the segments: separators, pads, gaps, and where the free space goes. The
//! separators are those of `flat`, the pads and gaps those of the block styles, the zones those
//! of `calm`.

use crate::layout::grid::text_width;
use crate::layout::segment::Segment;
use crate::state::modules::row::ModuleRow as _;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_config::bar::module_id::ModuleId;

/// A dim dot between modules (flat and underline): they read as groups, not boxes.
pub(super) const SEPARATOR: &str = "  ·  ";
/// Margin of one cell at each end.
pub(super) const MARGIN: u16 = 1;
/// Block styles: blank cells inside each end of a block.
pub(super) const PAD: u16 = 1;
/// Block styles: blank cells between two blocks (powerline draws its arrow there).
pub(super) const GAP: u16 = 1;
/// Block styles: blank cells between two modules of one block, in place of the separator.
pub(super) const INNER: u16 = 2;
/// Blank cells inside each end of the notch's clock tab.
pub(super) const NOTCH_PAD: u16 = 2;
/// Blank cells the notch keeps between its clock tab and the blocks on each side.
pub(super) const NOTCH_GAP: u16 = 2;
/// `calm`: blank cells between two modules of one zone.
const ZONE_INNER: u16 = 2;
/// `calm`: blank cells between two zones.
const ZONE_GAP: u16 = 3;

/// How a style spaces the modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spacing {
    /// `SEPARATOR` between modules: `flat`.
    Separators,
    /// Pads, gaps, blank cells: every style but `flat` and `calm`.
    Blocks,
    /// Blank cells by `Zone`, no pad and no block: `calm`.
    Zones,
}

pub(super) fn spacing(style: BarStyle) -> Spacing {
    match (style, style.parts().decoration) {
        (BarStyle::Calm, _) => Spacing::Zones,
        (_, Decoration::Separators) => Spacing::Separators,
        _ => Spacing::Blocks,
    }
}

/// The part of the `calm` bar a module belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Zone {
    Left,
    Clock,
    /// What comes and goes: the title gives way to it.
    Moving,
    /// The right edge: nothing in it appears or changes width, so no icon of it moves.
    Fixed,
}

pub(super) fn zone(m: ModuleId) -> Zone {
    use ModuleId as M;
    match m {
        M::Launcher | M::Workspaces | M::Window | M::Keyboard => Zone::Left,
        M::Clock => Zone::Clock,
        M::Tray | M::Media | M::Timer | M::Privacy | M::Custom | M::Failed | M::Peripherals | M::Bluetooth | M::Vpn | M::Shield => {
            Zone::Moving
        }
        // `osd` and `displays` draw nothing.
        M::Resources | M::Network | M::Volume | M::Battery | M::Notifications | M::Quick | M::Power | M::Osd | M::Displays => Zone::Fixed,
    }
}

/// Whether a narrow bar drops `m` only after every module it may drop otherwise: `calm` keeps its
/// fixed block whole.
pub(super) fn leaves_last(m: ModuleId, spacing: Spacing) -> bool {
    spacing == Spacing::Zones && zone(m) == Zone::Fixed
}

/// The segment the free space goes before when none is elastic: `gap_at` (the absent window
/// module's slot), or else the last one. None with an elastic segment (it takes the free space) or
/// fewer than two segments.
pub(super) fn space_before(segs: &[Segment], gap_at: Option<usize>) -> Option<usize> {
    if segs.len() < 2 || segs.iter().any(|s| s.elastic) {
        return None;
    }
    match gap_at {
        Some(i) if i < segs.len() => Some(i),
        _ => Some(segs.len() - 1),
    }
}

/// True when segment `i` starts a block: the first one, another kind than the one before it, or
/// right after the free space.
pub(super) fn opens_group(segs: &[Segment], i: usize, space: Option<usize>) -> bool {
    i == 0 || space == Some(i) || segs[i - 1].module.spec().group != segs[i].module.spec().group
}

/// Cells between segment `i - 1` and segment `i` (`i > 0`), the free space aside.
pub(super) fn joint(segs: &[Segment], i: usize, space: Option<usize>, spacing: Spacing) -> u16 {
    match spacing {
        Spacing::Separators => text_width(SEPARATOR),
        Spacing::Blocks if opens_group(segs, i, space) => PAD + GAP + PAD,
        Spacing::Blocks => INNER,
        Spacing::Zones if zone(segs[i - 1].module) == zone(segs[i].module) => ZONE_INNER,
        Spacing::Zones => ZONE_GAP,
    }
}

/// Every cell that is not a segment's: margins, joints and, for the block styles, the pads at
/// both ends.
pub(super) fn spacing_width(segs: &[Segment], space: Option<usize>, spacing: Spacing) -> u16 {
    let ends = if spacing == Spacing::Blocks && !segs.is_empty() { 2 * PAD } else { 0 };
    (1..segs.len()).map(|i| joint(segs, i, space, spacing)).fold(2 * MARGIN + ends, u16::saturating_add)
}
