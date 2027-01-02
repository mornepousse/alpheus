//! The layout's entry, `Bar::grid`: from the state to one screen's grid.
//!
//! Also what a narrow bar drops and in which order, and the pass that writes the segments, their blocks and
//! the notch's tab.

use crate::layout::grid::Grid;
use crate::layout::grid::gauge::Gauge;
use crate::layout::grid::group::Group;
use crate::layout::grid::group_kind::GroupKind;
use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::grid::truncate::truncate;
use crate::layout::segment::{Segment, segment};
use crate::layout::spacing::{
    GAP, INNER, MARGIN, NOTCH_GAP, NOTCH_PAD, PAD, SEPARATOR, Spacing, joint, leaves_last, opens_group, space_before, spacing,
    spacing_width,
};
use crate::state::bar::Bar;
use crate::state::modules::row::ModuleRow as _;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::shape::Shape;
use alpheus_config::bar::module_id::ModuleId;

/// Order of disappearance when space runs short: resources, media, title, the keyboard layout
/// (it says what the user set, not what changed), then the system indicators (their own order is not recorded); the tray goes right after resources
/// and the peripheral batteries right after the tray, the VPN count right after Bluetooth, and
/// the launcher button after the system indicators (`Mod+Space` still opens the launcher), then the
/// timer chip (its popup is also reachable from a verb), then the failed-units count, then the
/// Shield glyph, then the privacy indicators, then the power button, the last of all.
/// Workspaces, the clock and the bell always stay.
pub(super) const REMOVAL: [ModuleId; 19] = [
    ModuleId::Resources,
    ModuleId::Custom,
    ModuleId::Tray,
    ModuleId::Peripherals,
    ModuleId::Media,
    ModuleId::Window,
    ModuleId::Keyboard,
    ModuleId::Bluetooth,
    ModuleId::Vpn,
    ModuleId::Network,
    ModuleId::Volume,
    ModuleId::Battery,
    ModuleId::Quick,
    ModuleId::Launcher,
    ModuleId::Timer,
    ModuleId::Failed,
    ModuleId::Shield,
    ModuleId::Privacy,
    ModuleId::Power,
];

/// Minimum width: the spacing, segments (title at MIN_TITLE).
fn needed(segs: &[Segment], space: Option<usize>, spacing: Spacing) -> u16 {
    segs.iter().map(Segment::min_width).fold(spacing_width(segs, space, spacing), u16::saturating_add)
}

impl Bar {
    pub fn grid(&self, output: &str, columns: u16) -> Grid {
        let mut segs: Vec<Segment> = self.config.modules.iter().filter_map(|m| segment(self, *m, output)).collect();
        let spacing = spacing(self.style);
        // `REMOVAL`'s order, twice: what `leaves_last` waits for the second pass.
        let last = |m: &ModuleId| leaves_last(*m, spacing);
        let order = REMOVAL.into_iter().filter(|m| !last(m)).chain(REMOVAL.into_iter().filter(last));
        for removed in order {
            if needed(&segs, space_before(&segs, self.window_gap(&segs)), spacing) <= columns {
                break;
            }
            segs.retain(|s| s.module != removed);
        }
        let gap_at = self.window_gap(&segs);
        // `notch` or `[clock] center = true`: the clock leaves the order for the centre, unless it
        // does not fit there.
        let notch = self.style.parts().shape == Shape::Notch;
        if (notch || self.config.clock.center)
            && let Some(i) = segs.iter().position(|s| s.module == ModuleId::Clock)
        {
            let clock = segs.remove(i);
            let centred = if notch {
                lay_out_notch(&segs, &clock, columns, self.window_gap(&segs))
            } else {
                lay_out_centred(&segs, &clock, columns, self.window_gap(&segs), self.style)
            };
            if let Some(g) = centred {
                return g;
            }
            segs.insert(i, clock);
        }
        lay_out_styled(&segs, columns, gap_at, self.style)
    }

    /// When the window module is configured but has no segment (no active window: `window()`
    /// returned `None`, so nothing in `segs` is elastic), the index in `segs` where its free space
    /// belongs: just before the segment that follows it in the configured module order, counting
    /// only modules that actually survived into `segs` (narrow screens may have dropped others
    /// along the way). `None` when the window module is absent from the configuration entirely (the
    /// free space then goes before the last segment) or when it does have a segment (its own
    /// elasticity handles the free space).
    fn window_gap(&self, segs: &[Segment]) -> Option<usize> {
        if segs.iter().any(|s| s.module == ModuleId::Window) {
            return None;
        }
        let window_pos = self.config.modules.iter().position(|m| *m == ModuleId::Window)?;
        let before = &self.config.modules[..window_pos];
        Some(segs.iter().filter(|s| before.contains(&s.module)).count())
    }
}

#[cfg(test)]
pub(crate) fn lay_out(segs: &[Segment], columns: u16, gap_at: Option<usize>) -> Grid {
    lay_out_styled(segs, columns, gap_at, BarStyle::Flat)
}

/// Records a block unless clipping left nothing (neither text nor gauge) in it: a lone pad would be a lone border.
fn record_block(g: &mut Grid, block: Group) {
    let end = usize::from(block.end.min(g.width()));
    let has_text = g.cells().get(usize::from(block.start)..end).is_some_and(|c| c.iter().any(|c| c.ch != ' '));
    let has_gauge = g.gauges().iter().any(|m| m.start < block.end && m.end > block.start);
    if has_text || has_gauge {
        g.group(block);
    }
}

pub(crate) fn lay_out_styled(segs: &[Segment], columns: u16, gap_at: Option<usize>, style: BarStyle) -> Grid {
    lay_out_capped(segs, columns, gap_at, style, u16::MAX)
}

/// `notch`: `segs` (the clock apart) laid out as under `float-islands`, and `clock` in a tab centred
/// on the surface, `NOTCH_PAD` blank cells inside each end, out of the order. None when it does not
/// fit: the tab would be wider than the bar, or a block on either side would come within
/// `NOTCH_GAP` cells of it. The title gives way first: it is cut short before the tab.
pub(crate) fn lay_out_notch(segs: &[Segment], clock: &Segment, columns: u16, gap_at: Option<usize>) -> Option<Grid> {
    lay_out_centred_with(segs, clock, columns, gap_at, BarStyle::Notch, NOTCH_PAD)
}

/// `[clock] center = true` on any non-notch style: lays out the other segments as usual, trims an
/// elastic title before the clock, and places `clock` dead centre if `NOTCH_GAP` cells stay free on
/// both sides.
pub(crate) fn lay_out_centred(segs: &[Segment], clock: &Segment, columns: u16, gap_at: Option<usize>, style: BarStyle) -> Option<Grid> {
    let pad = if spacing(style) == Spacing::Blocks { PAD } else { 0 };
    lay_out_centred_with(segs, clock, columns, gap_at, style, pad)
}

fn lay_out_centred_with(
    segs: &[Segment],
    clock: &Segment,
    columns: u16,
    gap_at: Option<usize>,
    style: BarStyle,
    clock_pad: u16,
) -> Option<Grid> {
    let tab = clock.width().checked_add(2 * clock_pad).filter(|t| *t <= columns)?;
    let (start, end) = ((columns - tab) / 2, (columns - tab) / 2 + tab);
    let side_pad = if spacing(style) == Spacing::Blocks { PAD } else { 0 };
    let cap = start.saturating_sub(NOTCH_GAP + side_pad);
    let mut g = lay_out_capped(segs, columns, gap_at, style, cap);
    let split = g.split();
    let collides = if g.groups().is_empty() {
        let lo = start.saturating_sub(NOTCH_GAP);
        let hi = end.saturating_add(NOTCH_GAP).min(columns);
        g.cells()[usize::from(lo)..usize::from(hi)].iter().any(|c| c.ch != ' ') || g.gauges().iter().any(|m| m.start < hi && m.end > lo)
    } else {
        g.groups()
            .iter()
            .any(|b| if b.start < split { b.end.saturating_add(NOTCH_GAP) > start } else { b.start < end.saturating_add(NOTCH_GAP) })
    };
    if collides {
        return None;
    }
    let mut x = start + clock_pad;
    let text_start = x;
    for p in &clock.pieces {
        let from = x;
        x = g.write(x, end, &p.text, p.style);
        if let Some(t) = &p.target {
            g.zone(from, x, t.clone());
        }
    }
    if let Some(t) = &clock.target {
        g.zone(text_start, x, t.clone());
    }
    if spacing(style) == Spacing::Blocks {
        let hue = if clock.withhold_hue { None } else { clock.module.spec().hue };
        g.group(Group { kind: clock.module.spec().group, start, end, hue });
    }
    g.set_centred();
    Some(g)
}

/// `lay_out_styled` with the elastic segment's text cut at column `cap` (its block still takes the
/// free space, so what follows stays where it was).
fn lay_out_capped(segs: &[Segment], columns: u16, gap_at: Option<usize>, style: BarStyle, cap: u16) -> Grid {
    let spacing = spacing(style);
    let mut g = Grid::empty(columns);
    let end = columns.saturating_sub(MARGIN);
    let space = space_before(segs, gap_at);
    let fixed = segs.iter().filter(|s| !s.elastic).map(Segment::width).fold(spacing_width(segs, space, spacing), u16::saturating_add);
    let free = columns.saturating_sub(fixed);
    let pad = if spacing == Spacing::Blocks { PAD } else { 0 };
    // `flat` and `calm` paint no block: their grids record none.
    let record = spacing == Spacing::Blocks;
    // The block being laid out: its kind, first cell and hue; and where the last segment's text ended.
    let mut open: Option<(GroupKind, u16, Option<Hue>)> = None;
    let mut text_end = MARGIN;
    let mut x = MARGIN;
    for (i, s) in segs.iter().enumerate() {
        let opens = opens_group(segs, i, space);
        if opens && i > 0 && spacing == Spacing::Blocks {
            x = x.saturating_add(PAD); // the closing pad of the block before
        }
        if space == Some(i) {
            x = x.saturating_add(free);
            g.set_split(x);
        }
        if i > 0 {
            x = match spacing {
                Spacing::Separators => g.write(x, end, SEPARATOR, Style::MUTED),
                Spacing::Blocks if opens => x.saturating_add(GAP),
                Spacing::Blocks => x.saturating_add(INNER),
                Spacing::Zones => x.saturating_add(joint(segs, i, space, spacing)),
            };
        }
        if opens {
            if let Some((kind, start, hue)) = open.take()
                && record
            {
                record_block(&mut g, Group { kind, start, end: text_end.saturating_add(pad), hue });
            }
            open = Some((s.module.spec().group, x, if s.withhold_hue { None } else { s.module.spec().hue }));
            x = x.saturating_add(pad);
        }
        let limit = if s.elastic { x.saturating_add(free).min(end) } else { end };
        let segment_start = x;
        for p in &s.pieces {
            let text = if s.elastic { truncate(&p.text, limit.min(cap).saturating_sub(x)) } else { p.text.clone() };
            let start = x;
            x = g.write(x, limit, &text, p.style);
            if let Some((percent, gstyle)) = p.gauge {
                g.gauge(Gauge { start, end: x, percent, style: gstyle });
            }
            if let Some(t) = &p.target {
                g.zone(start, x, t.clone());
            }
        }
        if let Some(t) = &s.target {
            g.zone(segment_start, x, t.clone());
        }
        text_end = x;
        if s.elastic {
            x = limit;
            // Past the closing pad, as in the non-elastic branch: the title's block ends before the split.
            g.set_split(x.saturating_add(pad));
        }
    }
    if let Some((kind, start, hue)) = open
        && record
    {
        record_block(&mut g, Group { kind, start, end: text_end.saturating_add(pad), hue });
    }
    g
}
