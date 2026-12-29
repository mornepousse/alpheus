//! `Action`, a click or a wheel turn turned into a command.
//!
//! Going to a workspace goes through the configured command (`[workspaces] command`, `alpheus-wm
//! workspace …` by default), never a write to the compositor; the wheel works out the neighbouring
//! workspace itself and sends an absolute reference, so a compositor that numbers workspaces its
//! own way still lands on the right one. The system modules open a tab of the control center
//! (`[actions] open_tab`), run the monitor (`[actions] resources`) or change the volume through
//! `wpctl`. What the daemon handles itself — the launcher's button, the bell's middle click, the
//! timer chip's — is not a command at all, and `toggles_launcher`, `toggles_dnd` and
//! `timer_middle` say so (`direct`). A button bound in `[bindings.<module>]` is read first (`bound`): the
//! user's argv, or a verb; a button left out keeps all of the above.
//!
//! Never:
//! - build a default command that is not on the allowlist:
//!   `every_click_on_a_full_bar_stays_on_the_allowlist` clicks every zone of a bar where every
//!   module is shown, with every button, with the quick panel and without it, and
//!   `every_click_only_runs_the_workspace_command` pins the workspaces';
//! - run a binding other than as written: `every_user_binding_runs_as_written` (its program and
//!   arguments, `{tab}` and `{output}` replaced, never a shell);
//! - give a `Passive` zone a click of its own: `a_passive_zone_takes_no_click_of_its_own`;
//! - write to the compositor (`the_daemon_only_reads_from_the_compositor`), or raise the volume
//!   above 100 % (`wpctl`'s `-l 1.0`, as the control center does);
//! - run anything through a shell: every command is an argument list, run as written.
//!
//! See: docs/features/bar.md ("Using it": what each click does), docs/configuration.md
//! (`[actions]`, `[workspaces]`), docs/compositors.md (`alpheus-wm` and what it stands for).

use crate::input::button::Button;
use crate::layout::target::Target;
use crate::state::bar::Bar;
use crate::state::feed::Feed;
use crate::state::modules::row::ModuleRow as _;
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::{Argv, ArgvError};
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_compositor::state::workspace::Workspace;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_vocab::popup::module_popup::ModulePopup;

pub mod bound;
pub mod click;
pub mod direct;
pub mod run;

/// wpctl target for the volume: the default output, like the TUI.
pub const SINK: &str = "@DEFAULT_AUDIO_SINK@";
/// One wheel notch.
pub const VOLUME_UP: &str = "5%+";
pub const VOLUME_DOWN: &str = "5%-";

/// What a click does: a command run as written, or the managed window asked for a tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Run(Argv),
    Center(CenterAsk),
}

/// Next (or previous) workspace from this bar's visible workspace, without wrapping.
fn neighbor<'a>(bar: &'a Bar, output: &str, next: bool) -> Option<&'a Workspace> {
    let Feed::Ready(e) = &bar.compositor else { return None };
    let l = e.workspaces_of(output);
    let i = l.iter().position(|w| w.visible)?;
    let j = if next { i + 1 } else { i.checked_sub(1)? };
    l.get(j).copied()
}

fn wpctl(args: &[&'static str]) -> Argv {
    Argv::fixed(&[&["wpctl"], args].concat())
}

/// `command`, or None when it is none: an empty list is nothing to run, and any other refusal (a
/// value filled into it holds a NUL) is logged, in fixed words, as a start that failed.
pub fn checked(command: Result<Argv, ArgvError>) -> Option<Argv> {
    command
        .map_err(|e| {
            if e != ArgvError::Empty {
                log(&format!("action: could not start ({})", alpheus_base::log::exec_word(&e.into())));
            }
        })
        .ok()
}

/// The config's command `words` with the placeholders of `values` filled in: see `checked`.
fn filled(words: &[String], values: &[(&str, &str)]) -> Option<Argv> {
    checked(Argv::new(words.to_vec()).and_then(|a| a.substitute(values)))
}

/// TUI tab opened by a left click on a module (alpheus `--tab`).
pub(super) fn tab(m: ModuleId) -> Option<&'static str> {
    m.spec().tab
}

/// The TUI tab of `m`: `[actions] open_tab` as given when set, else the managed window.
fn open_tab(bar: &Bar, m: ModuleId) -> Option<Action> {
    let t = tab(m)?;
    let set = &bar.config.actions.open_tab;
    if set.is_empty() {
        return Some(Action::Center(CenterAsk { tab: Some(t.to_string()), then: None }));
    }
    filled(set, &[("{tab}", t)]).map(Action::Run)
}

/// The control center with no tab, the managed window as it opens: the `quick` button's right click.
/// `[actions] open_tab` as given when set, its `{tab}` the home tab.
fn open_center(bar: &Bar) -> Option<Action> {
    let set = &bar.config.actions.open_tab;
    if set.is_empty() {
        return Some(Action::Center(CenterAsk { tab: None, then: None }));
    }
    filled(set, &[("{tab}", "home")]).map(Action::Run)
}

/// The popup a press of `b` on `target` toggles: a left press on its module's zone. `quick`:
/// the quick module is in `modules` (without it, those three modules keep their own clicks).
pub fn module_popup_of(target: &Target, b: Button, quick: bool) -> Option<ModulePopup> {
    let (Target::Module(m), Button::Left) = (target, b) else { return None };
    let spec = m.spec();
    spec.popup.filter(|_| quick || !spec.popup_needs_quick)
}

/// Whether a left click on `m` opens its popup rather than its tab: it has one, and the quick panel
/// is there when the popup needs it (`module_popup_of`).
fn popup_applies(bar: &Bar, m: ModuleId) -> bool {
    let spec = m.spec();
    spec.popup.is_some() && (!spec.popup_needs_quick || bar.config.modules.contains(&ModuleId::Quick))
}

pub(super) fn module_action(bar: &Bar, m: ModuleId, b: Button) -> Option<Action> {
    let run = |argv: Argv| Some(Action::Run(argv));
    match (m, b) {
        // Opens the launcher inside the daemon (`toggles_launcher`): no command.
        (ModuleId::Launcher, _) => None,
        // One rule (docs/features/bar.md): the left click is the module's popup when it applies (no
        // command), else its tab; the right click is its tab, never a mute.
        (_, Button::Left) if popup_applies(bar, m) => None,
        (ModuleId::Quick, Button::Right) => open_center(bar),
        (ModuleId::Resources, Button::Right) => checked(Argv::new(bar.config.actions.resources.clone())).map(Action::Run),
        (m, Button::Left | Button::Right) => open_tab(bar, m),
        // The sink's mute, with or without the quick panel.
        (ModuleId::Volume, Button::Middle) => run(wpctl(&["set-mute", SINK, "toggle"])),
        // `-l 1.0`: a wheel notch never takes the volume beyond 100 %, like the TUI.
        (ModuleId::Volume, Button::WheelUp) => run(wpctl(&["set-volume", "-l", "1.0", SINK, VOLUME_UP])),
        (ModuleId::Volume, Button::WheelDown) => run(wpctl(&["set-volume", "-l", "1.0", SINK, VOLUME_DOWN])),
        // The default source's mute, the quick panel's microphone command.
        (ModuleId::Privacy, Button::Middle) => run(wpctl(&["set-mute", alpheus_vocab::quick::source::SOURCE, "toggle"])),
        _ => None,
    }
}

/// What a click on `target` in the bar of `output` does. Going to a
/// workspace goes through the bar.toml command (`[workspaces] command`); the
/// system modules open a TUI tab (the managed window, or `[actions] open_tab` when set), btop
/// (`[actions] resources`), or change the volume through wpctl. Never by writing to the
/// compositor directly.
pub fn action(bar: &Bar, output: &str, target: &Target, b: Button) -> Option<Action> {
    match target {
        Target::Workspace { reference, output: o } => {
            let (workspace, workspace_output) = match b {
                Button::Left => (reference.clone(), o.clone()),
                Button::WheelDown | Button::WheelUp => {
                    let v = neighbor(bar, output, b == Button::WheelDown)?;
                    (v.reference.clone(), v.output.clone())
                }
                Button::Right | Button::Middle => return None,
            };
            let template = &bar.config.workspaces.command;
            filled(template, &[("{workspace}", &workspace), ("{output}", &workspace_output)]).map(Action::Run)
        }
        Target::Module(m) => module_action(bar, *m, b),
        // A `Passive` zone has no click of its own (`bound` has its bindings'); the tray never
        // runs a command: its gestures are D-Bus calls.
        Target::Passive(_) | Target::TrayItem(_) => None,
    }
}

/// The command of `action`: None for a click that asks the managed window instead. Only the tests
/// and guardrails use it; the daemon goes through `action`.
pub fn command(bar: &Bar, output: &str, target: &Target, b: Button) -> Option<Vec<String>> {
    match action(bar, output, target, b)? {
        Action::Run(argv) => Some(argv.as_slice().to_vec()),
        Action::Center(_) => None,
    }
}
