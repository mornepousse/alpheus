//! The run of a source's `list` through the executor, bounded, and what its end says.

use super::entries::Entries;
use super::limits::{LIMITS, LIST_DEADLINE, MAX_SOURCE_BYTES, MAX_SOURCE_LINES};
use super::lines::lines;
use super::source_entry::SourceEntry;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use alpheus_config::launcher::source_config::SourceConfig;

fn refusal(e: &ExecError) -> String {
    match e {
        ExecError::NotFound => "program not found".to_string(),
        ExecError::Timeout => format!("timed out after {} s", LIST_DEADLINE.as_secs()),
        ExecError::Io(_) => "could not start".to_string(),
    }
}

/// `argv`'s program run for its end only (the Tools menu's `state`): its exit status and the caps,
/// the output dropped at once. Never through a shell. `.capture(` lives here and in `nonblocking.rs`
/// only (the guardrail), so the Tools reader calls these.
pub fn capture_status(argv: &[String], exec: &dyn Executor) -> Result<CaptureEnd, ExecError> {
    let Some((program, args)) = argv.split_first() else { return Err(ExecError::NotFound) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.capture(program, &args, LIMITS).map(|c| c.end)
}

/// `argv`'s program run for its lines (the Tools menu's `choices_cmd`): cleaned as a source's are
/// (`lines`), the ones read before a kill or a cap kept, and how the read ended.
pub fn capture_lines(argv: &[String], exec: &dyn Executor) -> Result<(Vec<String>, CaptureEnd), ExecError> {
    let Some((program, args)) = argv.split_first() else { return Err(ExecError::NotFound) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let captured = exec.capture(program, &args, LIMITS)?;
    let kept = lines(&captured.stdout, !matches!(captured.end, CaptureEnd::Exited(_)));
    Ok((kept, captured.end))
}

/// One source's lines (`lines`), and one `log` line when it failed: could not start, exited
/// non-zero, was killed, timed out or passed a cap — with its name and how many lines were kept,
/// never a line.
pub fn read_source(source: &SourceConfig, exec: &dyn Executor, log: &mut dyn FnMut(&str)) -> Vec<String> {
    let Some((program, args)) = source.list.split_first() else { return Vec::new() };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let captured = match exec.capture(program, &args, LIMITS) {
        Ok(c) => c,
        Err(e) => {
            log(&format!("launcher source {:?}: {}", source.name, refusal(&e)));
            return Vec::new();
        }
    };
    let kept = lines(&captured.stdout, !matches!(captured.end, CaptureEnd::Exited(_)));
    let why = match captured.end {
        CaptureEnd::Exited(Some(0)) => None,
        CaptureEnd::Exited(Some(code)) => Some(format!("exited with code {code}")),
        CaptureEnd::Exited(None) => Some("killed by a signal".to_string()),
        CaptureEnd::TimedOut => Some(format!("timed out after {} s", LIST_DEADLINE.as_secs())),
        CaptureEnd::Capped => Some(format!("output cap reached ({MAX_SOURCE_LINES} lines or {} KiB)", MAX_SOURCE_BYTES / 1024)),
    };
    if let Some(why) = why {
        log(&format!("launcher source {:?}: {why}, {} lines kept", source.name, kept.len()));
    }
    kept
}

/// Every source, one after another in launcher.toml's order (at most 8 × 1 s).
pub fn read_all(sources: &[SourceConfig], exec: &dyn Executor, log: &mut dyn FnMut(&str)) -> Entries {
    let mut items = Vec::new();
    for (i, s) in sources.iter().enumerate() {
        items.extend(read_source(s, exec, log).iter().map(|line| SourceEntry::new(i, line)));
    }
    Entries { sources: sources.to_vec(), items }
}
