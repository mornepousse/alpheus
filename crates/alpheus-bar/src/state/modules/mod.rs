//! Every per-module fact of the bar, one row of `MODULES` per `ModuleId`.
//!
//! The rows are in `ModuleId`'s declaration order, which is the default bar left to right (a test
//! pins each row's `id` to its index). A row says which block the module belongs to, its fixed hue,
//! the control center tab a click opens, the function that builds its segment, the popup a left
//! press toggles, whether that popup needs the quick panel, and the sources the module asks for
//! (`Needs`, read by `startup::wanted`). Adding a module: a `ModuleId` variant (`config.rs`), one
//! row here, its place in `layout::bar::REMOVAL` if a narrow bar may drop it, a segment in
//! `layout/segments/`, a row of `popup::POPUPS` if it has a popup, and a `Needs` flag if it brings a
//! source. The clicks stay `match`es in `input/actions/mod.rs`, because their arms hold logic, not data.
//!
//! Never:
//! - let a module cost anything while it is not in `modules`: `Needs` is what keeps its source
//!   unstarted, and `startup_pss_per_source` measures every one;
//! - let the table drift from the enum: the row's `id` must equal its index (this file's own
//!   test), so a new variant without a row cannot compile away unnoticed.
//!
//! See: docs/adding-a-module.md (the recipe, step by step), docs/features/bar.md (the table of
//! modules a reader sees), docs/ARCHITECTURE.md ("The core").

pub mod needs;
pub mod table;

use crate::layout::grid::{GroupKind, Hue};
use crate::layout::segment::Segment;
use crate::state::bar::Bar;
use crate::state::modules::table::MODULES;
use alpheus_config::config::{ModuleId, Needs};
use alpheus_vocab::vocab::ModulePopup;

/// One module's facts.
pub struct ModuleSpec {
    /// The module itself; equals the row's index. Read by the tests that pin the row to `ModuleId`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub id: ModuleId,
    /// Name in bar.toml; `ModuleId::name` is what the code reads, a test pins the two.
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: &'static str,
    /// The block the module belongs to. Media is a block of its own; the bell joins the status block.
    pub group: GroupKind,
    /// A module's fixed hue (the CPU's orange for resources), None for the
    /// modules without one.
    pub hue: Option<Hue>,
    /// TUI tab opened by a left click (alpheus `--tab`).
    pub tab: Option<&'static str>,
    /// The module's segment, or None if it has nothing to show; the field is None for the modules
    /// that never draw a cell in the bar.
    pub segment: Option<fn(&Bar, &str) -> Option<Segment>>,
    /// The popup a left press on the module toggles.
    pub popup: Option<ModulePopup>,
    /// The popup only opens with the quick module in `modules` (without it, the module keeps its
    /// own click).
    pub popup_needs_quick: bool,
    /// The sources the module asks for.
    pub needs: Needs,
    /// The one-line text shown after a rest of the pointer on the module (`input/tooltips.rs`); None for
    /// the modules with no tooltip, whose cells then arm no hover.
    pub tooltip: Option<fn(&Bar) -> Option<String>>,
}

/// `ModuleId::spec`: the id is the config tree's type, the table is here, so the lookup is this
/// trait's.
pub trait ModuleRow {
    /// The module's row of `MODULES`.
    fn spec(self) -> &'static ModuleSpec;
}

impl ModuleRow for ModuleId {
    fn spec(self) -> &'static ModuleSpec {
        &MODULES[self as usize]
    }
}

/// A row with the defaults: no hue, tab, segment, popup, need nor tooltip.
pub(super) const fn row(id: ModuleId, name: &'static str, group: GroupKind) -> ModuleSpec {
    ModuleSpec {
        id,
        name,
        group,
        hue: None,
        tab: None,
        segment: None,
        popup: None,
        popup_needs_quick: false,
        needs: Needs::NONE,
        tooltip: None,
    }
}
