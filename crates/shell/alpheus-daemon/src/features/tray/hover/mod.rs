//! The tooltip's delay, pure: which icon or module the pointer rests on and since when.
//!
//! Hover ½ s on a tray icon gives the tooltip with ToolTip title, else Title, else Id; on a
//! module with a tooltip, its text from `tooltips/mod.rs`; the timer runs only while
//! hovering. The wiring arms one
//! `DeadlineTimer` on `Arm`, removes it on `Cancel`; with the pointer anywhere else, nothing is
//! armed.
//!
//! Never:
//! - keep the timer while the pointer is elsewhere: it is armed on `Arm` and removed on `Cancel`,
//!   so a bar nobody hovers costs nothing (`nothing_resident_while_the_launcher_is_closed`), nor
//!   arm it over a module with no tooltip or with `tooltips = false`
//!   (`a_module_with_no_tooltip_arms_nothing`, `tooltips_false_arms_no_timer_anywhere`);
//! - find its bar by an output's name (`hover_fire_finds_its_bar_by_surface_identity_never_by_name`),
//!   or leave a tooltip's owner behind after its popup closed
//!   (`popup_close_resets_tooltip_owner_for_a_closed_tooltip`);
//! - close a module's tooltip because the tray changed (`a_module_tooltip_is_never_gone_with_a_tray_item`).
//!
//! See: docs/features/tray.md ("Tooltips"), docs/features/bar.md.

use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::layout::target::Target;
use alpheus_bar::state::modules::row::ModuleRow as _;
use alpheus_base::text::clean;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_sources::session::tray::item_key::ItemKey;
use alpheus_vocab::popup::anchor::Anchor;
use std::time::{Duration, Instant};

pub(crate) const TOOLTIP_DELAY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HoverChange {
    Nothing,
    /// (Re)arm the timer at this instant.
    Arm(Instant),
    /// Remove the timer, and a tooltip shown.
    Cancel,
}

/// What a tooltip belongs to: a tray icon, a bar module, or a custom bar slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HoverKey {
    Tray(ItemKey),
    Module(ModuleId),
    Custom(String),
}

/// A `HoverKey` borrowed from the grid's zone: comparing it allocates nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoverRef<'a> {
    Tray(&'a ItemKey),
    Module(ModuleId),
    Custom(&'a str),
}

impl HoverKey {
    pub(crate) fn as_ref(&self) -> HoverRef<'_> {
        match self {
            HoverKey::Tray(k) => HoverRef::Tray(k),
            HoverKey::Module(m) => HoverRef::Module(*m),
            HoverKey::Custom(id) => HoverRef::Custom(id),
        }
    }
}

impl HoverRef<'_> {
    pub(crate) fn to_key(self) -> HoverKey {
        match self {
            HoverRef::Tray(k) => HoverKey::Tray(k.clone()),
            HoverRef::Module(m) => HoverKey::Module(m),
            HoverRef::Custom(id) => HoverKey::Custom(id.to_string()),
        }
    }
}

/// Which icon or module the pointer rests on, since when; pure.
#[derive(Debug, Default)]
pub(crate) struct Hover {
    over: Option<(HoverKey, Anchor)>,
    /// When the pointer came on `over`; None once its tooltip was asked for.
    since: Option<Instant>,
}

impl Hover {
    pub(crate) fn new() -> Hover {
        Hover::default()
    }

    /// The pointer moved over `found` (the hovered zone's key, borrowed, and its columns; None:
    /// off any zone with a tooltip) on `output`, at `now`: a new icon or module (re)arms — cloning
    /// the key and allocating `output` into an `Anchor` only then — the same one changes nothing
    /// (compared on the borrowed key, no allocation at all), none cancels.
    pub(crate) fn moved(&mut self, found: Option<(HoverRef<'_>, u16, u16)>, output: &str, now: Instant) -> HoverChange {
        match found {
            None => self.cancel(),
            Some((key, _, _)) if self.over.as_ref().is_some_and(|(k, _)| k.as_ref() == key) => HoverChange::Nothing,
            Some((key, start, end)) => {
                self.over = Some((key.to_key(), Anchor { output: output.to_string(), start, end }));
                self.since = Some(now);
                HoverChange::Arm(now + TOOLTIP_DELAY)
            }
        }
    }

    /// A press, a leave, the tray redrawn under the pointer: cancel.
    pub(crate) fn cancel(&mut self) -> HoverChange {
        self.since = None;
        if self.over.take().is_some() { HoverChange::Cancel } else { HoverChange::Nothing }
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.since.map(|s| s + TOOLTIP_DELAY)
    }

    /// The delay elapsed: the icon or module to show a tooltip for.
    pub(crate) fn fire(&mut self, now: Instant) -> Option<(HoverKey, Anchor)> {
        let due = self.deadline().is_some_and(|d| now >= d);
        if !due {
            return None;
        }
        // Asked once: resting longer on the same zone shows nothing more.
        self.since = None;
        self.over.clone()
    }

    /// The icon or module currently tracked (armed, or already shown as a tooltip) and its last
    /// known anchor; None at rest. Lets the wiring (`hover_target_moved`, wayland/app/mod.rs) tell an
    /// unrelated zone changing from the tracked one actually moving or disappearing under a
    /// redrawn grid: only the latter should ever cancel.
    pub(crate) fn target(&self) -> Option<(HoverRef<'_>, &Anchor)> {
        self.over.as_ref().map(|(k, a)| (k.as_ref(), a))
    }
}

/// The zone under `column` of the bar that can show a tooltip, borrowed from `grid` (no
/// allocation): a tray icon, or a module (its click zone or its passive one) whose spec has a
/// tooltip; its key and the zone's own columns. Always None when `tooltips = false` (no hover
/// timer at all). The `Anchor` (which owns the output name) is built only once `Hover::moved`
/// actually arms: a plain motion event over the SAME zone must allocate nothing.
pub(crate) fn over(tooltips: bool, grid: &Grid, column: u16) -> Option<(HoverRef<'_>, u16, u16)> {
    if !tooltips {
        return None;
    }
    let zone = grid.zone_at(column)?;
    let key = match &zone.target {
        Target::TrayItem(key) => HoverRef::Tray(key),
        Target::Module(m) | Target::Passive(m) if m.spec().tooltip.is_some() => HoverRef::Module(*m),
        Target::CustomSlot(id) => HoverRef::Custom(id),
        _ => return None,
    };
    Some((key, zone.start, zone.end))
}

/// Whether the zone of `key` left `anchor`'s columns in `grid`, or left the grid: a tray icon by
/// its item, a module by its click or passive zone, or a custom slot by its id.
pub(crate) fn zone_moved(grid: &Grid, key: HoverRef<'_>, anchor: &Anchor) -> bool {
    let tracked = |t: &Target| match (t, key) {
        (Target::TrayItem(k), HoverRef::Tray(key)) => k == key,
        (Target::Module(m) | Target::Passive(m), HoverRef::Module(key)) => *m == key,
        (Target::CustomSlot(id), HoverRef::Custom(key)) => id == key,
        _ => false,
    };
    match grid.zones().iter().find(|z| tracked(&z.target)) {
        Some(z) => (z.start, z.end) != (anchor.start, anchor.end),
        None => true, // dropped from the grid: gone
    }
}

/// Whether the shown tooltip's owner is gone: a tray icon that left the tray (`item_exists` false),
/// or no owner recorded at all (the tooltip closes rather than lingering). A module or custom slot
/// never leaves with a tray item: a tray change must not close its tooltip.
pub(crate) fn owner_gone(owner: Option<&HoverKey>, item_exists: impl Fn(&ItemKey) -> bool) -> bool {
    match owner {
        Some(HoverKey::Tray(key)) => !item_exists(key),
        Some(HoverKey::Module(_) | HoverKey::Custom(_)) => false,
        None => true,
    }
}

/// The most cells (pad cells included) a tooltip may take under a bar `bar_columns` wide: the bar's
/// own width less the columns the pixel frame adds around the cells (`extra_width` physical px, at
/// `advance` px a column, rounded up) — on a tall bar the frame's side room is larger than a
/// fixed two-cell reserve, and a very long text would then overrun the output.
pub(crate) fn tooltip_columns(bar_columns: u16, extra_width: u32, advance: f32) -> u16 {
    let frame = if advance > 0.0 { (extra_width as f32 / advance).ceil() as u32 } else { 2 };
    bar_columns.saturating_sub(frame.min(u32::from(u16::MAX)) as u16)
}

/// The text a tooltip keeps: made drawable (`text::clean`), and none at all when nothing is left
/// to read: a title of only invisible characters shows no empty box.
pub(crate) fn shown_text(text: Option<String>) -> Option<String> {
    text.map(|t| clean(&t)).filter(|t| !t.trim().is_empty())
}

/// The tooltip's one row: the text made drawable (`text::clean`: controls and bidirectional
/// formatting gone, at most `MAX_TEXT` characters — a window title or a device name comes whole
/// and uncapped from `tooltips/mod.rs`), truncated with "…" to `max_columns` − 2 (the room
/// `tooltip_columns` leaves less the pad cell `list::padded` adds on each side). The frame around
/// it is the painter's, as for every boxed surface.
pub(crate) fn tooltip_row(text: &str, max_columns: u16) -> Grid {
    let text = truncate(&clean(text), max_columns.saturating_sub(2));
    let columns = text_width(&text);
    let mut g = Grid::empty(columns);
    g.write(0, columns, &text, Style::NORMAL);
    g
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod update_tests;
