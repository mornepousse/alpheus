//! A command started through the executor, without waiting for it.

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
    let Some((prog, args)) = argv.split_first() else { return Ok(()) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.spawn(prog, &args).map_err(|e| {
        let word = alpheus_base::log::exec_word(&e);
        log(&format!("action: could not start ({word})"));
        word
    })
}
