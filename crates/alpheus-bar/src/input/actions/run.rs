//! A click on the bar turned into its action, and a command started through the executor.

use super::{Action, action, target_module};
use crate::input::button::Button;
use crate::layout::grid::Grid;
use crate::paint::column_under;
use crate::state::bar::Bar;
use alpheus_common::exec::Executor;
use alpheus_config::config::ModuleId;

use alpheus_base::log::write as log;

/// Runs the command without waiting for it; a failure goes to the log, and its kind word back to
/// the caller (a bar click's bubble, `features::config_errors`). An empty command is nothing to run.
pub fn run(exec: &dyn Executor, argv: &[String]) -> Result<(), &'static str> {
    run_logged(exec, argv, &mut log)
}

/// `run`, its log line handed to `log`. The line is a fixed word with the error's kind, never the
/// command (its program or arguments may name the user) nor the error's own text.
pub(in crate::input) fn run_logged(exec: &dyn Executor, argv: &[String], log: &mut dyn FnMut(&str)) -> Result<(), &'static str> {
    let Some((prog, args)) = argv.split_first() else { return Ok(()) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.spawn(prog, &args).map_err(|e| {
        let word = alpheus_base::log::exec_word(&e);
        log(&format!("action: could not start ({word})"));
        word
    })
}

/// Click at `x_logical` (logical px, like the Wayland pointer) on the bar of
/// `output`, whose `grid` is the last one drawn.
pub fn click(bar: &Bar, output: &str, grid: &Grid, x_logical: f64, scale: i32, advance: f32, b: Button) -> Option<Action> {
    clicked(bar, output, grid, x_logical, scale, advance, b).map(|(_, a)| a)
}

/// `click`, with the module the click landed on.
pub fn clicked(bar: &Bar, output: &str, grid: &Grid, x_logical: f64, scale: i32, advance: f32, b: Button) -> Option<(ModuleId, Action)> {
    let target = grid.target_at(column_under(x_logical, scale, advance))?;
    Some((target_module(target), action(bar, output, target, b)?))
}
