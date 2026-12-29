//! `Commands`, what a built-in that spawns runs, and the argv each built-in comes to.

use alpheus_bar::launch::run;
use alpheus_common::exec::argv::{Argv, words};
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::scope::has_program;
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_launcher::tools::catalog::builtin::Builtin;
use alpheus_launcher::tools::catalog::builtin::builtin_action::BuiltinAction;
use alpheus_launcher::tools::catalog::program::Program;
use alpheus_launcher::tools::diag;
use alpheus_launcher::tools::diag::scan::Scan;
use alpheus_launcher::tools::diag::subnet::Subnet;
use std::path::PathBuf;

/// What a built-in that spawns runs.
pub struct Commands<'a> {
    pub quick: &'a QuickConfig,
    /// `[tools] reload`.
    pub reload: &'a [String],
    /// `[actions] open_tab`: empty, a tab or a preset opens the managed window.
    pub open_tab: &'a [String],
    /// launcher.toml's `terminal_hold`: where the diagnostics run, so `sudo` can ask there.
    pub terminal_hold: &'a [String],
    /// `[tools.builtin] usb_reset`.
    pub usb_reset: &'a [String],
    /// Where the host discovery's subnet is read.
    pub subnet: &'a dyn Subnet,
    /// The built-in's fixed choice, when it has one (the scan).
    pub choice: Option<&'a str>,
    /// What was typed for it. Never logged.
    pub text: Option<&'a str>,
    /// The open's `$PATH`.
    pub path_dirs: &'a [PathBuf],
}

/// What the open finds of `argv`'s program (its first element): none, on `path_dirs`, or missing.
pub(super) fn program_state<'a>(argv: &'a [String], path_dirs: &[PathBuf]) -> Program<'a> {
    match argv.first() {
        None => Program::Unset,
        Some(program) if has_program(path_dirs, program) => Program::Ready,
        Some(program) => Program::Missing(program),
    }
}

/// Whether the program of `argv` is on `path_dirs`; false for an empty argv.
fn program_is_present(argv: &[String], path_dirs: &[PathBuf]) -> bool {
    program_state(argv, path_dirs) == Program::Ready
}

/// The argv that opens the control center tab `slug` when `[actions] open_tab` is set: that
/// command with `{tab}` substituted, run as given, when its program is on the open's `$PATH`; None
/// otherwise. An empty `open_tab` is the managed window (`Builtin::center_ask`). See
/// docs/decisions.md, "A tab opens in the managed window unless `[actions] open_tab` is set".
pub fn tab_argv(open_tab: &[String], slug: &str, path_dirs: &[PathBuf]) -> Option<Vec<String>> {
    if !program_is_present(open_tab, path_dirs) {
        return None;
    }
    let filled = Argv::new(open_tab.to_vec()).and_then(|a| a.substitute(&[("{tab}", slug)]));
    filled.ok().map(|a| a.as_slice().to_vec())
}

/// `rest` behind `terminal` (its first element's program must be on the `$PATH`); `name` is what
/// the box says when the setting is empty.
fn in_terminal(terminal: &[String], name: &str, rest: Vec<String>, path_dirs: &[PathBuf]) -> Result<Option<Vec<String>>, String> {
    let Some(program) = terminal.first() else { return Err(run::failure(name, ExecError::NotFound)) };
    if !has_program(path_dirs, program) {
        return Err(run::failure(program, ExecError::NotFound));
    }
    Ok(Some(terminal.iter().cloned().chain(rest).collect()))
}

/// The scan the choice names, with the box's answers: the argv in the held terminal. Err says, in
/// the box, what is missing: nothing is started.
fn scan_in_terminal(c: &Commands) -> Result<Option<Vec<String>>, String> {
    let Some(scan) = c.choice.and_then(Scan::from_label) else { return Err("the list changed: try again".to_string()) };
    let (target, ports) = match (scan, c.text) {
        (Scan::Ports, Some(text)) => match diag::argv::split_ports(text) {
            Some((_, ports)) if !diag::argv::valid_ports(ports) => return Err("ports: digits, commas, dashes".to_string()),
            Some((target, ports)) => (Some(target), Some(ports)),
            None => return Err("type the target, then the ports".to_string()),
        },
        (_, text) => (text, None),
    };
    let subnet = if scan == Scan::HostDiscovery { c.subnet.default_v4() } else { None };
    match diag::argv::scan_argv(scan, target, ports, subnet.as_deref()) {
        Some(argv) => in_terminal(c.terminal_hold, "terminal_hold", argv, c.path_dirs),
        None if scan == Scan::HostDiscovery => Err("no network".to_string()),
        None => Err("no target".to_string()),
    }
}

/// The command a built-in spawns (never a shell, always the configured argv or the `alpheus --tab`
/// fallback): None for one that replays a verb instead; Err (said in the box, which stays open)
/// when its program is not on the `$PATH`.
pub fn builtin_argv(b: &Builtin, c: &Commands) -> Result<Option<Vec<String>>, String> {
    let argv: Vec<String> = match b.action {
        BuiltinAction::Toggle(t) => words(t.config(c.quick).toggle.as_ref()).to_vec(),
        BuiltinAction::Lock => words(c.quick.lock.as_ref()).to_vec(),
        // Unset: the daemon starts itself again, in place (`run_builtin`).
        BuiltinAction::Reload if c.reload.is_empty() => return Ok(None),
        BuiltinAction::Reload => c.reload.to_vec(),
        // A tab with `open_tab` empty (and a preset, below, always: `open_tab` takes a tab and
        // nothing else) asks the managed window, by `run_builtin`; set: run as given.
        BuiltinAction::Tab if c.open_tab.is_empty() => return Ok(None),
        BuiltinAction::Tab => {
            let slug = b.tab_slug().unwrap_or_default();
            return match tab_argv(c.open_tab, slug, c.path_dirs) {
                Some(argv) => Ok(Some(argv)),
                None => Err(run::failure(c.open_tab.first().map(String::as_str).unwrap_or_default(), ExecError::NotFound)),
            };
        }
        BuiltinAction::Scan => return scan_in_terminal(c),
        BuiltinAction::WifiQr => {
            return alpheus_quick::details::qr_argv(alpheus_common::radios::quick_argv::qr_path(std::env::current_exe()).as_deref());
        }
        BuiltinAction::UsbEvents => return in_terminal(c.terminal_hold, "terminal_hold", diag::argv::usb_events_argv(), c.path_dirs),
        BuiltinAction::UsbReset => {
            if c.usb_reset.is_empty() {
                return Err("nothing to run".to_string());
            }
            return in_terminal(c.terminal_hold, "terminal_hold", c.usb_reset.to_vec(), c.path_dirs);
        }
        BuiltinAction::Quick(_)
        | BuiltinAction::Dnd
        | BuiltinAction::Notes
        | BuiltinAction::Timer
        | BuiltinAction::Shutdown
        | BuiltinAction::Clipboard
        | BuiltinAction::Emoji
        | BuiltinAction::Power
        | BuiltinAction::Kill
        | BuiltinAction::Capture(_)
        | BuiltinAction::Wallpaper
        | BuiltinAction::Binds
        | BuiltinAction::Popup(_)
        | BuiltinAction::Preset(_) => return Ok(None),
    };
    let Some(program) = argv.first() else { return Err("nothing to run".to_string()) };
    if !has_program(c.path_dirs, program) {
        return Err(run::failure(program, ExecError::NotFound));
    }
    Ok(Some(argv))
}
