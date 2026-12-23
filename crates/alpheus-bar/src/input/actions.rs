//! A click or a wheel turn turned into a command.
//!
//! Going to a workspace goes through the configured command (`[workspaces] command`, `alpheus-wm
//! workspace …` by default), never a write to the compositor; the wheel works out the neighbouring
//! workspace itself and sends an absolute reference, so a compositor that numbers workspaces its
//! own way still lands on the right one. The system modules open a tab of the control center
//! (`[actions] open_tab`), run the monitor (`[actions] resources`) or change the volume through
//! `wpctl`. What the daemon handles itself — the launcher's button, the bell's middle click, the
//! timer chip's — is not a command at all, and `toggles_launcher`, `toggles_dnd` and
//! `timer_middle` say so. A button bound in `[bindings.<module>]` is read first (`bound`): the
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

use crate::layout::grid::{Grid, Target};
use crate::paint::column_under;
use crate::state::modules::ModuleRow as _;
use crate::state::{Bar, Feed};
use alpheus_common::exec::Executor;
use alpheus_common::launcher_ipc::CenterAsk;
use alpheus_compositor::compositor::Workspace;
use alpheus_config::config::{Binding, ModuleId, Verb};
use alpheus_sources::tray::{Gesture, Orientation};
use alpheus_vocab::vocab::Control;
use alpheus_vocab::vocab::ModulePopup;

use alpheus_base::log::write as log;

/// wpctl target for the volume: the default output, like the TUI.
pub const SINK: &str = "@DEFAULT_AUDIO_SINK@";
/// One wheel notch.
pub const VOLUME_UP: &str = "5%+";
pub const VOLUME_DOWN: &str = "5%-";

/// Notch size of `Gesture::Scroll` (Qt's angle delta,
/// what Plasma sends).
pub const SCROLL_NOTCH: i32 = 120;

/// Continuous scroll (touchpad) that counts as one wheel notch.
pub const CONTINUOUS_STEP: f64 = 30.0;

/// One wheel notch in `value120` (wl_pointer v8+, sent by Hyprland and niri;
/// `discrete` is no longer sent by recent compositors).
const NOTCH_120: i32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
    WheelUp,
    WheelDown,
}

/// What a pointer does over an open popup, in popup cells (motion, a press, wheel steps, leaving).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupPointer {
    Motion,
    Press(Button),
    Scroll(i32),
    Leave,
}

/// Wayland button (evdev BTN_* codes) → bar button.
pub fn button(code: u32) -> Option<Button> {
    match code {
        0x110 => Some(Button::Left),
        0x111 => Some(Button::Right),
        0x112 => Some(Button::Middle),
        _ => None,
    }
}

/// Next (or previous) workspace from this bar's visible workspace, without wrapping.
fn neighbor<'a>(bar: &'a Bar, output: &str, next: bool) -> Option<&'a Workspace> {
    let Feed::Ready(e) = &bar.compositor else { return None };
    let l = e.workspaces_of(output);
    let i = l.iter().position(|w| w.visible)?;
    let j = if next { i + 1 } else { i.checked_sub(1)? };
    l.get(j).copied()
}

/// Replaces each placeholder of `values` (e.g. `{workspace}`, `{tab}`) in a
/// single pass over `template` (the bar.toml text, never the
/// already-substituted result): a value that would literally contain a
/// placeholder (unlikely, but possible) is never run back through the mill.
pub fn substitute(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    'next: while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let from_the_brace = &rest[i..];
        for (placeholder, value) in values {
            if let Some(after) = from_the_brace.strip_prefix(placeholder) {
                out.push_str(value);
                rest = after;
                continue 'next;
            }
        }
        // A brace that opens no placeholder: copied as-is.
        out.push('{');
        rest = &from_the_brace[1..];
    }
    out.push_str(rest);
    out
}

fn wpctl(args: &[&str]) -> Vec<String> {
    std::iter::once("wpctl").chain(args.iter().copied()).map(String::from).collect()
}

/// TUI tab opened by a left click on a module (alpheus `--tab`).
pub(super) fn tab(m: ModuleId) -> Option<&'static str> {
    m.spec().tab
}

/// What a click does: a command run as written, or the managed window asked for a tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Run(Vec<String>),
    Center(CenterAsk),
}

/// The TUI tab of `m`: `[actions] open_tab` as given when set, else the managed window.
fn open_tab(bar: &Bar, m: ModuleId) -> Option<Action> {
    let t = tab(m)?;
    let set = &bar.config.actions.open_tab;
    if set.is_empty() {
        return Some(Action::Center(CenterAsk { tab: Some(t.to_string()), then: None }));
    }
    Some(Action::Run(set.iter().map(|a| substitute(a, &[("{tab}", t)])).collect()))
}

/// The control center with no tab, the managed window as it opens: the `quick` button's right click.
/// `[actions] open_tab` as given when set, its `{tab}` the home tab.
fn open_center(bar: &Bar) -> Option<Action> {
    let set = &bar.config.actions.open_tab;
    if set.is_empty() {
        return Some(Action::Center(CenterAsk { tab: None, then: None }));
    }
    Some(Action::Run(set.iter().map(|a| substitute(a, &[("{tab}", "home")])).collect()))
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
    let run = |argv: Vec<String>| Some(Action::Run(argv));
    match (m, b) {
        // Opens the launcher inside the daemon (`toggles_launcher`): no command.
        (ModuleId::Launcher, _) => None,
        // One rule (docs/features/bar.md): the left click is the module's popup when it applies (no
        // command), else its tab; the right click is its tab, never a mute.
        (_, Button::Left) if popup_applies(bar, m) => None,
        (ModuleId::Quick, Button::Right) => open_center(bar),
        (ModuleId::Resources, Button::Right) => run(bar.config.actions.resources.clone()),
        (m, Button::Left | Button::Right) => open_tab(bar, m),
        // The sink's mute, with or without the quick panel.
        (ModuleId::Volume, Button::Middle) => run(wpctl(&["set-mute", SINK, "toggle"])),
        // `-l 1.0`: a wheel notch never takes the volume beyond 100 %, like the TUI.
        (ModuleId::Volume, Button::WheelUp) => run(wpctl(&["set-volume", "-l", "1.0", SINK, VOLUME_UP])),
        (ModuleId::Volume, Button::WheelDown) => run(wpctl(&["set-volume", "-l", "1.0", SINK, VOLUME_DOWN])),
        // The default source's mute, the quick panel's microphone command.
        (ModuleId::Privacy, Button::Middle) => run(wpctl(&["set-mute", alpheus_vocab::vocab::SOURCE, "toggle"])),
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
            Some(Action::Run(
                template.iter().map(|a| substitute(a, &[("{workspace}", &workspace), ("{output}", &workspace_output)])).collect(),
            ))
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
        Action::Run(argv) => Some(argv),
        Action::Center(_) => None,
    }
}

/// What a bound button does (`[bindings.<module>]`), read before any default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bound {
    /// `none`: the button's default silenced.
    Nothing,
    /// An argv run as written: the user's, `open_tab`'s or `mute`'s.
    Run(Vec<String>),
    /// The managed window on the module's tab: `open_tab` with `[actions] open_tab` empty.
    Center(CenterAsk),
    /// A module popup toggled under the zone pressed: `popup`, `quick`.
    Popup(ModulePopup),
    /// The launcher toggled, as its button does (`decide_click`).
    Launcher,
    /// Do not disturb flipped, as the bell's middle button does.
    Dnd,
}

/// The binding of `b` on `target` in the bar of `output`, or None when that button is not bound
/// (today's behaviour then). Only module zones take bindings, `Passive` ones included; a command's
/// `{tab}` (the module's control-center tab) and `{output}` (the bar's connector) are replaced in
/// one pass, each argument staying one argument.
pub fn bound(bar: &Bar, output: &str, target: &Target, b: Button) -> Option<Bound> {
    let (Target::Module(m) | Target::Passive(m)) = target else { return None };
    let buttons = bar.config.bindings.get(m)?;
    let binding = match b {
        Button::Left => &buttons.left,
        Button::Middle => &buttons.middle,
        Button::Right => &buttons.right,
        Button::WheelUp => &buttons.wheel_up,
        Button::WheelDown => &buttons.wheel_down,
    };
    Some(match binding.as_ref()? {
        Binding::Command(argv) => {
            let tab = tab(*m).unwrap_or("{tab}");
            Bound::Run(argv.iter().map(|a| substitute(a, &[("{tab}", tab), ("{output}", output)])).collect())
        }
        // `check_bindings` refused the verbs whose popup or tab is missing; were one to slip
        // through, the button does nothing rather than today's default.
        Binding::Verb(Verb::None) => Bound::Nothing,
        Binding::Verb(Verb::Mute) => Bound::Run(wpctl(&["set-mute", SINK, "toggle"])),
        Binding::Verb(Verb::OpenTab) => match open_tab(bar, *m) {
            Some(Action::Run(argv)) => Bound::Run(argv),
            Some(Action::Center(ask)) => Bound::Center(ask),
            None => Bound::Nothing,
        },
        Binding::Verb(Verb::Popup) => m.spec().popup.map_or(Bound::Nothing, Bound::Popup),
        Binding::Verb(Verb::Quick) => Bound::Popup(ModulePopup::Quick),
        Binding::Verb(Verb::Launcher) => Bound::Launcher,
        Binding::Verb(Verb::Dnd) => Bound::Dnd,
    })
}

/// Left click on the launcher button: the daemon toggles its launcher
/// itself, nothing is run.
pub fn toggles_launcher(target: &Target, b: Button) -> bool {
    b == Button::Left && *target == Target::Module(ModuleId::Launcher)
}

/// Right click on the launcher button: the daemon opens its Tools menu itself, nothing is run.
pub fn opens_tools(target: &Target, b: Button) -> bool {
    b == Button::Right && *target == Target::Module(ModuleId::Launcher)
}

/// The bell's middle button: do-not-disturb flips inside the daemon,
/// nothing is run. The left button is the panel's (`ModulePopup`).
pub fn toggles_dnd(target: &Target, b: Button) -> bool {
    b == Button::Middle && *target == Target::Module(ModuleId::Notifications)
}

/// The timer chip's middle button: handled inside the daemon, nothing is run.
/// The left button is the popup's, right and the wheel do nothing.
pub fn timer_middle(target: &Target, b: Button) -> bool {
    b == Button::Middle && *target == Target::Module(ModuleId::Timer)
}

/// The media module's middle button and wheel: a D-Bus call to the active player
/// (`Mpris::control`), never a command; the left button is its popup's (`ModulePopup`).
pub fn media_control(target: &Target, b: Button) -> Option<Control> {
    match (target, b) {
        (Target::Module(ModuleId::Media), Button::Middle) => Some(Control::PlayPause),
        (Target::Module(ModuleId::Media), Button::WheelUp) => Some(Control::Next),
        (Target::Module(ModuleId::Media), Button::WheelDown) => Some(Control::Previous),
        _ => None,
    }
}

/// Runs the command without waiting for it; a failure goes to the log, and its kind word back to
/// the caller (a bar click's bubble, `features::config_errors`). An empty command is nothing to run.
pub fn run(exec: &dyn Executor, argv: &[String]) -> Result<(), &'static str> {
    run_logged(exec, argv, &mut log)
}

/// `run`, its log line handed to `log`. The line is a fixed word with the error's kind, never the
/// command (its program or arguments may name the user) nor the error's own text.
pub(super) fn run_logged(exec: &dyn Executor, argv: &[String], log: &mut dyn FnMut(&str)) -> Result<(), &'static str> {
    let Some((prog, args)) = argv.split_first() else { return Ok(()) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.spawn(prog, &args).map_err(|e| {
        let word = alpheus_base::log::exec_word(&e);
        log(&format!("action: could not start ({word})"));
        word
    })
}

/// The module a click on `target` belongs to: a workspace's is the workspaces module's.
pub fn target_module(target: &Target) -> ModuleId {
    match target {
        Target::Workspace { .. } => ModuleId::Workspaces,
        Target::Module(m) | Target::Passive(m) => *m,
        Target::TrayItem(_) => ModuleId::Tray,
    }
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

/// A bar button on a tray icon → its gesture: Left/Right/Middle; WheelUp →
/// Scroll(+120, Vertical), WheelDown → Scroll(-120, Vertical) (positive for
/// wheel up).
pub fn tray_gesture(b: Button) -> Gesture {
    let vertical = |delta| Gesture::Scroll { delta, orientation: Orientation::Vertical };
    match b {
        Button::Left => Gesture::Left,
        Button::Right => Gesture::Right,
        Button::Middle => Gesture::Middle,
        Button::WheelUp => vertical(SCROLL_NOTCH),
        Button::WheelDown => vertical(-SCROLL_NOTCH),
    }
}

/// The horizontal wheel (a second `Wheel` fed with the horizontal axis, where
/// "down" is right): WheelDown (right) → -120, WheelUp (left) → +120,
/// Horizontal; a click is not a horizontal gesture.
///
/// Flipped from the naive mapping (right = positive) to match what Plasma
/// actually sends: qtbase negates Wayland's `value120` on both axes
/// (`qwaylandinputdevice.cpp`, `FrameData::angleDelta()` returns
/// `-delta120`), and Plasma passes `wheel.angleDelta.x` through unchanged for
/// its "horizontal" signal — so under Plasma, right is -120 and left is
/// +120. Vertical is unaffected (up stays +120, matching Qt's own vertical
/// convention). A libayatana-based tray item that assumes "right = positive"
/// will read our horizontal scrolls backwards under Plasma too — expected,
/// not a bug we can fix on our side.
pub fn tray_horizontal(b: Button) -> Option<Gesture> {
    let horizontal = |delta| Some(Gesture::Scroll { delta, orientation: Orientation::Horizontal });
    match b {
        Button::WheelDown => horizontal(-SCROLL_NOTCH),
        Button::WheelUp => horizontal(SCROLL_NOTCH),
        Button::Left | Button::Right | Button::Middle => None,
    }
}

#[derive(Debug, Default)]
pub struct Wheel {
    accumulated: f64,
    accumulated120: i32,
}

fn direction(positive: bool) -> Button {
    if positive { Button::WheelDown } else { Button::WheelUp }
}

impl Wheel {
    /// One wheel notch (value120 accumulated to ±120, or discrete from
    /// older compositors), or 30 px of continuous scroll, = one workspace.
    /// Wayland: positive = downward.
    pub fn add(&mut self, absolute: f64, discrete: i32, value120: i32) -> Option<Button> {
        if value120 != 0 {
            self.accumulated = 0.0;
            self.accumulated120 += value120;
            if self.accumulated120.abs() >= NOTCH_120 {
                let b = direction(self.accumulated120 > 0);
                self.accumulated120 = 0;
                return Some(b);
            }
            return None;
        }
        if discrete != 0 {
            self.accumulated = 0.0;
            return Some(direction(discrete > 0));
        }
        self.accumulated += absolute;
        if self.accumulated >= CONTINUOUS_STEP {
            self.accumulated = 0.0;
            Some(Button::WheelDown)
        } else if self.accumulated <= -CONTINUOUS_STEP {
            self.accumulated = 0.0;
            Some(Button::WheelUp)
        } else {
            None
        }
    }

    /// Clears the continuous remainder and the notch accumulator: nothing
    /// carries over to the next gesture. Called from wayland/mod.rs when
    /// Wayland says THIS wheel gesture is over — `wl_pointer::axis_source`
    /// at `AxisScroll::stop` (`axis_stop`, a touchpad lifted) and
    /// `wl_pointer::leave` (pointer left the surface) — otherwise a
    /// remainder close to the threshold would wrongly combine with the next
    /// gesture.
    pub fn stop(&mut self) {
        self.accumulated = 0.0;
        self.accumulated120 = 0;
    }
}
