//! The resources popup's wiring: opens the popup, repaints it on each tick, runs `Monitor…`.
//!
//! Never: own a timer (the bar's resources timer is the only clock), wait for the command or log it, or
//!   panic.
//! See: docs/features/resources.md, docs/decisions.md ("The resources popup has no timer of its own")

use crate::clock::LocalTime;
use crate::config::ResourcesConfig;
use crate::features::resources::{ResourcesAction, ResourcesPopup};
use crate::keys::Key;
use crate::log::write as log;
use crate::shell::host::OpenAsk;
use crate::shell::popup::{Anchor as PopupAnchor, Input, PopupBody, PopupClose, PopupPointer};
use crate::startup::on_message;
use crate::state::Msg;
use crate::list::Boxed;
use crate::system::{Resources, Sample};
use crate::wayland::App;
use alpheus_common::exec::Executor;

/// Runs `argv` (`[actions] resources`, as written), never waiting for it, and returns the log line
/// to write: "resources: monitor", or `"resources: monitor could not start (<kind word>)"`. The line
/// never holds the command itself, whose program or arguments may name the user. None for an empty
/// command, since there is nothing to run.
pub(crate) fn spawn_monitor(exec: &dyn Executor, argv: &[String]) -> Option<String> {
    // `split_first` gives the program and the arguments; on an empty list the `?` ends the
    // function at once with None.
    let (program, args) = argv.split_first()?;
    // The executor takes the arguments as `&str`, so the `String`s are borrowed into a list.
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    Some(match exec.spawn(program, &args) {
        Ok(()) => "resources: monitor".to_string(),
        Err(e) => format!("resources: monitor could not start ({})", crate::log::exec_word(&e)),
    })
}

/// The resources popup is open (answered `Opened`): the log names the items shown by their
/// `[resources] show` names.
pub(crate) fn resources_opened(config: &ResourcesConfig) {
    let shown = config.show.iter().map(|i| i.name()).collect::<Vec<_>>().join(" ");
    log(&format!("resources popup shown ({shown})"));
}

/// The resources popup as a leaf: it holds the popup's selection, answers a key or a press with a
/// `ResourcesAction`, and renders from the figures it is handed. It never names `App`: the root
/// maps the action (`App::resources_action`) and paints the rows.
#[derive(Default)]
pub(crate) struct ResourcesApp {
    popup: Option<ResourcesPopup>,
}

impl ResourcesApp {
    /// The popup made for an open: `monitor` is whether `[actions] resources` has a command. Returns
    /// its first rows.
    pub(crate) fn open(&mut self, monitor: bool, r: &Resources, c: &ResourcesConfig) -> Boxed {
        let popup = ResourcesPopup::new(monitor);
        let rows = popup.render(r, c);
        self.popup = Some(popup);
        rows
    }

    /// ↓ ↑ Tab Shift+Tab Home End, Enter, Space, Escape.
    pub(crate) fn key(&mut self, k: Key) -> ResourcesAction {
        self.popup.as_mut().map_or(ResourcesAction::Nothing, |p| p.key(k))
    }

    /// Hovering `Monitor…` selects it, a left press runs it; a cell's row counts from the header.
    /// The cell's column never matters: only its row is passed on.
    pub(crate) fn pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer, c: &ResourcesConfig) -> ResourcesAction {
        let row = cell.map(|(_, r)| r);
        self.popup.as_mut().map_or(ResourcesAction::Nothing, |p| p.pointer(row, kind, c))
    }

    /// The open popup's rows with the current figures; None when none is open.
    pub(crate) fn rows(&self, r: &Resources, c: &ResourcesConfig) -> Option<Boxed> {
        self.popup.as_ref().map(|p| p.render(r, c))
    }

    /// The popup went or was refused: its selection is dropped.
    pub(crate) fn closed(&mut self) {
        self.popup = None;
    }
}

impl App {
    /// A left press on the module: toggles the popup under it (a second press closes it). The
    /// popup has the `Monitor…` row only when `[actions] resources` is not empty.
    #[cold]
    pub(crate) fn resources_toggle(&mut self, anchor: PopupAnchor) {
        if self.popup.resources_shown() {
            self.popup_close(PopupClose::OutsideClick);
            return;
        }
        let monitor = !self.bar.config.actions.resources.is_empty();
        let rows = self.resources.open(monitor, &self.bar.resources, &self.bar.config.resources);
        self.popup.host_mut().ask_open(OpenAsk::popup(anchor, PopupBody::Resources, Input::Grab, rows));
    }

    /// What the popup answered (the root's one `match`).
    pub(crate) fn resources_action(&mut self, action: ResourcesAction) {
        match action {
            ResourcesAction::Nothing => {}
            ResourcesAction::Redraw => self.resources_refresh(),
            ResourcesAction::Close => self.popup_close(PopupClose::Escape),
            ResourcesAction::Monitor => {
                if let Some(line) = spawn_monitor(self.exec.as_ref(), &self.bar.config.actions.resources) {
                    log(&line);
                }
                self.popup_close(PopupClose::Activated);
            }
        }
    }

    /// The open popup repainted with the bar's current figures (`Popups::draw` commits nothing when
    /// its rows did not change).
    fn resources_refresh(&mut self) {
        if let Some(rows) = self.resources.rows(&self.bar.resources, &self.bar.config.resources) {
            self.popup_paint(rows);
        }
    }

    /// The timer's reading `s`: applied to the bar, then the open popup repainted, so the
    /// popup never shows a figure older than the bar's.
    pub(crate) fn resources_tick(&mut self, s: Sample) {
        // The closure is handed to `on_message` for it to ask the local time when it needs it.
        on_message(self, Msg::Resources(s), || LocalTime::now().0);
        if self.popup.resources_shown() {
            self.resources_refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the resources popup's wiring that need no compositor: what `Monitor…` spawns and
    //! what it logs. The tick's order is checked by a guardrail, and the popup by the headless tests.

    use super::*;
    use alpheus_common::exec::ExecError;
    use alpheus_common::exec::fake::FakeExecutor;

    /// The command as given, spawned once; the log line says "monitor", never the command (a
    /// configured path may hold the user's name).
    #[test]
    fn spawn_monitor_logs_without_the_command() {
        let argv = vec!["fake-monitor".to_string(), "--x".into()];
        let fake = FakeExecutor::new();
        fake.ok("fake-monitor --x", "");
        let line = spawn_monitor(&fake, &argv);
        assert_eq!(line.as_deref(), Some("resources: monitor"));
        assert_eq!(fake.calls(), ["fake-monitor --x"]);
        let fake = FakeExecutor::new();
        fake.respond("fake-monitor --x", Err(ExecError::Io("busy".into())));
        let line = spawn_monitor(&fake, &argv).unwrap_or_default();
        assert_eq!(line, "resources: monitor could not start (io)");
        let fake = FakeExecutor::new();
        let line = spawn_monitor(&fake, &argv).unwrap_or_default();
        assert_eq!(line, "resources: monitor could not start (not found)");
        assert!(!line.contains("fake-monitor"), "never the command: {line}");
        assert_eq!(spawn_monitor(&fake, &[]), None, "empty: nothing to spawn");
    }

    /// What `check` replays: a key, or a press on a row.
    enum Ev {
        Key(Key),
        Press(u16),
        Hover(u16),
    }

    /// The last action answered after `evs`, on a popup opened with `monitor`.
    fn check(monitor: bool, evs: &[Ev]) -> ResourcesAction {
        let (r, c) = (Resources::default(), ResourcesConfig::default());
        let mut app = ResourcesApp::default();
        app.open(monitor, &r, &c);
        let mut last = ResourcesAction::Nothing;
        for ev in evs {
            last = match ev {
                Ev::Key(k) => app.key(*k),
                Ev::Press(row) => app.pointer(Some((0, *row)), PopupPointer::Press(crate::actions::Button::Left), &c),
                Ev::Hover(row) => app.pointer(Some((0, *row)), PopupPointer::Motion, &c),
            };
        }
        last
    }

    #[test]
    fn escape_closes_and_a_key_with_nothing_to_select_does_nothing() {
        assert_eq!(check(true, &[Ev::Key(Key::Escape)]), ResourcesAction::Close);
        assert_eq!(check(false, &[Ev::Key(Key::Enter)]), ResourcesAction::Nothing, "no monitor row: nothing to run");
    }

    #[test]
    fn enter_on_the_selected_monitor_row_runs_it() {
        assert_eq!(check(true, &[Ev::Key(Key::Down), Ev::Key(Key::Enter)]), ResourcesAction::Monitor);
    }

    #[test]
    fn a_press_off_the_monitor_row_does_nothing() {
        let c = ResourcesConfig::default();
        let on = crate::features::resources::monitor_row(&c);
        assert_eq!(check(true, &[Ev::Press(on)]), ResourcesAction::Monitor);
        assert_eq!(check(true, &[Ev::Press(on + 3)]), ResourcesAction::Nothing);
        assert_eq!(check(true, &[Ev::Hover(on)]), ResourcesAction::Redraw, "hovering selects it");
    }

    #[test]
    fn a_closed_popup_answers_and_draws_nothing() {
        let (r, c) = (Resources::default(), ResourcesConfig::default());
        let mut app = ResourcesApp::default();
        assert!(app.rows(&r, &c).is_none());
        assert_eq!(app.key(Key::Escape), ResourcesAction::Nothing);
        app.open(true, &r, &c);
        assert!(app.rows(&r, &c).is_some());
        app.closed();
        assert!(app.rows(&r, &c).is_none() && app.key(Key::Escape) == ResourcesAction::Nothing);
    }
}
