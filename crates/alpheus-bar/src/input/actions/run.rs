//! A command started through the executor, without waiting for it.

use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;

use alpheus_base::log::write as log;

/// Runs the command without waiting for it; a failure goes to the log, and its kind word back to
/// the caller (a bar click's bubble, `features::config_errors`). An empty command is nothing to run.
pub fn run(exec: &dyn Executor, argv: &[String]) -> Result<(), &'static str> {
    run_logged(exec, argv, &mut log)
}

/// `run`, its log line handed to `log`. The line is a fixed word with the error's kind, never the
/// command (its program or arguments may name the user) nor the error's own text.
pub(in crate::input) fn run_logged(exec: &dyn Executor, argv: &[String], log: &mut dyn FnMut(&str)) -> Result<(), &'static str> {
    if argv.is_empty() {
        return Ok(());
    }
    Argv::new(argv.to_vec()).map_err(ExecError::from).and_then(|argv| exec.spawn_argv(&argv)).map_err(|e| {
        let word = alpheus_base::log::exec_word(&e);
        log(&format!("action: could not start ({word})"));
        word
    })
}
