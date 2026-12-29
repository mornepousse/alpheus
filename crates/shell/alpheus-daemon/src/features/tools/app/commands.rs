//! `Commands`, what a built-in that spawns runs, and the argv each built-in comes to.

use alpheus_bar::launch::run;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::scope::has_program;
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_ipc::radios::wifi_qr::wifi_qr_program;
use alpheus_launcher::tools::catalog::builtin::Builtin;
use alpheus_launcher::tools::catalog::builtin::builtin_action::BuiltinAction;
use alpheus_launcher::tools::catalog::program::Program;
use alpheus_launcher::tools::diag;
use alpheus_launcher::tools::diag::scan::Scan;
use alpheus_launcher::tools::diag::subnet::Subnet;
use std::path::{Path, PathBuf};

/// What a built-in that spawns runs.
pub struct Commands<'a> {
    pub quick: &'a QuickConfig,
    /// `[tools] reload`.
    pub reload: Option<&'a Argv>,
    /// `[actions] open_tab`: None, a tab or a preset opens the managed window.
    pub open_tab: Option<&'a Argv>,
    /// launcher.toml's `terminal_hold`: where the diagnostics run, so `sudo` can ask there.
    pub terminal_hold: &'a Argv,
    /// `[tools.builtin] usb_reset`.
    pub usb_reset: Option<&'a Argv>,
    /// Where the host discovery's subnet is read.
    pub subnet: &'a dyn Subnet,
    /// The built-in's fixed choice, when it has one (the scan).
    pub choice: Option<&'a str>,
    /// What was typed for it. Never logged.
    pub text: Option<&'a str>,
    /// The open's `$PATH`.
    pub path_dirs: &'a [PathBuf],
}

/// What the open finds of `command`'s program: no command, on `path_dirs`, or missing.
pub(super) fn program_state<'a>(command: Option<&'a Argv>, path_dirs: &[PathBuf]) -> Program<'a> {
    match command.map(Argv::program) {
        None => Program::Unset,
        Some(program) if has_program(path_dirs, program) => Program::Ready,
        Some(program) => Program::Missing(program),
    }
}

/// The argv that opens the control center tab `slug` when `[actions] open_tab` is set: that
/// command with `{tab}` substituted, run as given, when its program is on the open's `$PATH`; None
/// otherwise. No `open_tab` is the managed window (`Builtin::center_ask`). See
/// docs/decisions.md, "A tab opens in the managed window unless `[actions] open_tab` is set".
pub fn tab_argv(open_tab: &Argv, slug: &str, path_dirs: &[PathBuf]) -> Option<Argv> {
    if !has_program(path_dirs, open_tab.program()) {
        return None;
    }
    open_tab.substitute(&[("{tab}", slug)]).ok()
}

/// `rest` behind `terminal`, whose program must be on the `$PATH`.
fn in_terminal(terminal: &Argv, rest: &Argv, path_dirs: &[PathBuf]) -> Result<Option<Argv>, String> {
    if !has_program(path_dirs, terminal.program()) {
        return Err(run::failure(terminal.program(), ExecError::NotFound));
    }
    Ok(Some(rest.after(terminal)))
}

/// `words`, a line put together here, behind `terminal` (`in_terminal`). What was typed is in it:
/// checked here.
fn line_in_terminal(terminal: &Argv, words: Vec<String>, path_dirs: &[PathBuf]) -> Result<Option<Argv>, String> {
    let line = Argv::new(words).map_err(|e| run::failure(terminal.program(), e.into()))?;
    in_terminal(terminal, &line, path_dirs)
}

/// The scan the choice names, with the box's answers: the argv in the held terminal. Err says, in
/// the box, what is missing: nothing is started.
fn scan_in_terminal(c: &Commands) -> Result<Option<Argv>, String> {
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
        Some(argv) => line_in_terminal(c.terminal_hold, argv, c.path_dirs),
        None if scan == Scan::HostDiscovery => Err("no network".to_string()),
        None => Err("no target".to_string()),
    }
}

/// The command a built-in spawns (never a shell, always the configured argv or the `alpheus --tab`
/// fallback): None for one that replays a verb instead; Err (said in the box, which stays open)
/// when its program is not on the `$PATH`.
pub fn builtin_argv(b: &Builtin, c: &Commands) -> Result<Option<Argv>, String> {
    let command = match b.action {
        BuiltinAction::Toggle(t) => t.config(c.quick).toggle.as_ref(),
        BuiltinAction::Lock => c.quick.lock.as_ref(),
        // Unset: the daemon starts itself again, in place (`run_builtin`).
        BuiltinAction::Reload => match c.reload {
            Some(reload) => Some(reload),
            None => return Ok(None),
        },
        // A tab with `open_tab` empty (and a preset, below, always: `open_tab` takes a tab and
        // nothing else) asks the managed window, by `run_builtin`; set: run as given.
        BuiltinAction::Tab => {
            let Some(open_tab) = c.open_tab else { return Ok(None) };
            let slug = b.tab_slug().unwrap_or_default();
            return match tab_argv(open_tab, slug, c.path_dirs) {
                Some(argv) => Ok(Some(argv)),
                None => Err(run::failure(open_tab.program(), ExecError::NotFound)),
            };
        }
        BuiltinAction::Scan => return scan_in_terminal(c),
        BuiltinAction::WifiQr => {
            let exe = std::env::current_exe().unwrap_or_default();
            let line = alpheus_quick::details::qr_argv(wifi_qr_program(c.path_dirs, &exe, Path::is_file).as_deref())?;
            return line.map(Argv::new).transpose().map_err(|e| run::failure("alpheus-wifi-qr", e.into()));
        }
        BuiltinAction::UsbEvents => return line_in_terminal(c.terminal_hold, diag::argv::usb_events_argv(), c.path_dirs),
        BuiltinAction::UsbReset => {
            let Some(reset) = c.usb_reset else { return Err("nothing to run".to_string()) };
            return in_terminal(c.terminal_hold, reset, c.path_dirs);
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
    let Some(argv) = command else { return Err("nothing to run".to_string()) };
    if !has_program(c.path_dirs, argv.program()) {
        return Err(run::failure(argv.program(), ExecError::NotFound));
    }
    Ok(Some(argv.clone()))
}
