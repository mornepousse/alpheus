//! The clickable regions: what the drawing records and what the mouse looks up.
//!
//! While drawing, each component pushes a rectangle with a `Target` (a tab, an item, a slider's
//! bar, a dialog button...) into a `HitMap`; `app/center/input/mouse.rs` asks which one is under the pointer.
//! The last rectangle pushed wins where several overlap, which is why the overlays are drawn last.
//!
//! Never:
//! - hold anything beyond rectangles and targets: it knows no layout and no `App`;
//! - keep an empty rectangle: `push` drops it.
//!
//! See: docs/features/control-center.md.

use crate::app::center::tabs::displays::PanelField;
use crate::state::tab::Tab;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::theme::settings::mode_setting::ModeSetting;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use ratatui::layout::Rect;

/// What a click on a region means. The Appearance tab's targets are named `Appearance...`, its code name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Tab(Tab),
    /// Row of a focusable element (index into App::items()).
    Item(usize),
    /// A slider's bar (index into App::items()).
    Slider {
        item: usize,
    },
    /// Power profile option (index into Profiles::available).
    ProfileOption(usize),
    ConfirmYes,
    ConfirmNo,
    PaletteEntry(usize),
    /// A row of Home's do-not-disturb durations (index into `dnd_choices::CHOICES`).
    DndChoice(usize),
    /// Chip in the display-profile bar (count = number of profiles:
    /// "+ Save current").
    DisplayProfile(usize),
    /// A display's on/off switch (index into App::items()).
    OutputToggle(usize),
    /// Row of a field in the settings panel.
    PanelField(PanelField),
    /// ◀ (-1) or ▶ (+1) arrow of a panel field.
    PanelStep {
        field: PanelField,
        dir: i32,
    },
    PanelCancel,
    PanelApply,
    /// A row of the Appearance tab's theme list (index into `look::entry::entries()`).
    AppearanceTheme(usize),
    /// A chip of the Appearance tab's mode row.
    AppearanceMode(ModeSetting),
    /// A chip of the Appearance tab's module-colours row.
    AppearanceColors(ModuleColors),
    /// A chip of the Appearance tab's style row.
    AppearanceStyle(BarStyle),
    /// A page of the Settings tab, in its rail or its chips.
    SettingsPage(Page),
    /// The bug report's `[ Copy ]`.
    ReportCopy,
    /// Inside of an overlay: absorbs the click.
    Overlay,
}

/// The percent a click or drag at column `x` means on a slider's `bar`: 0 at its left cell, 100 at
/// its right one, and 0 or 100 beyond (a drag may leave the bar).
pub fn slider_pick(bar: Rect, x: u16) -> i32 {
    if bar.width <= 1 {
        return 0;
    }
    let span = i32::from(bar.width - 1);
    let off = i32::from(x.saturating_sub(bar.x)).min(span);
    (off * 100 + span / 2) / span
}
