//! What a click at a position reaches: the zone under it, its module and its action. Nothing is started here.

use super::{ClickAction, action};
use crate::input::button::Button;
use crate::layout::grid::Grid;
use crate::layout::target::Target;
use crate::paint::painter::column_under;
use crate::state::bar::Bar;
use alpheus_config::bar::module_id::ModuleId;

/// Click at `x_logical` (logical px, like the Wayland pointer) on the bar of
/// `output`, whose `grid` is the last one drawn.
pub fn click(bar: &Bar, output: &str, grid: &Grid, x_logical: f64, scale: i32, advance: f32, b: Button) -> Option<ClickAction> {
    clicked(bar, output, grid, x_logical, scale, advance, b).map(|(_, a)| a)
}

/// `click`, with the module the click landed on.
pub fn clicked(
    bar: &Bar,
    output: &str,
    grid: &Grid,
    x_logical: f64,
    scale: i32,
    advance: f32,
    b: Button,
) -> Option<(ModuleId, ClickAction)> {
    let target = grid.target_at(column_under(x_logical, scale, advance))?;
    Some((target_module(target), action(bar, output, target, b)?))
}

/// The module a click on `target` belongs to: a workspace's is the workspaces module's.
pub fn target_module(target: &Target) -> ModuleId {
    match target {
        Target::Workspace { .. } => ModuleId::Workspaces,
        Target::Module(m) | Target::Passive(m) => *m,
        Target::TrayItem(_) => ModuleId::Tray,
        Target::CustomSlot(_) => ModuleId::Custom,
    }
}
