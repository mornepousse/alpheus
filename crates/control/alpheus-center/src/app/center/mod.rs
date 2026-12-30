//! The control center's state and logic: the `App` that every input changes.
//!
//! A key, a mouse event, a worker answer or a clock tick each arrives as a method call on `App`
//! and changes its state. What has to reach the outside is mostly left in boxes that the real loop
//! (`run/`) empties: requests for the worker (`take_requests`), an external tool to open
//! (`take_external`), a system unit's action (`take_system_unit`) and a command that takes the
//! window (`take_foreground`). Two files the `App` writes itself, on the loop thread: theme.toml
//! (`appearance_apply`, then `Theme::load` again) and displays.toml (saving a display profile). So
//! behaviour is tested by calling methods, with no terminal and no worker thread.
//!
//! This file holds the `App`, its constructors and the sliders' setters. Beside it: the focus
//! (`navigation.rs`), what the slider rows show (`sliders.rs`), toggles, commands and Enter
//! (`commands.rs`), the actions awaiting an answer (`pending.rs`), what is read again and when
//! (`refresh.rs`), each tab's own state (`tabs/`), keys and mouse (`input/`), the loop and the
//! worker's answers (`run/`). The plain data (`Data`, `Item`, `Overlay`) is in `state/`.
//!
//! Never:
//! - touch the terminal or draw: `ui/` draws from this state;
//! - start a thread or run a tool: a change is queued with `send_op` and the worker runs it
//!   (`run/worker/`);
//! - read the monotonic clock (`Instant::now`): every method that needs the time takes `now` from
//!   its caller, so a test can pick any time it likes. The one exception is the journal's wall-clock
//!   stamp (`wall_secs` in `tabs/journal/`, `SystemTime::now`).
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center reads only the visible tab, and a failed domain waits").

mod commands;
mod input;
mod navigation;
mod pending;
mod refresh;
pub mod run;
mod sliders;
pub mod tabs;

use crate::backends::brightness;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::config::Config;
use crate::input::keymap::Keymap;
use crate::look::theme::Theme;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::data::Data;
use crate::state::intent::external::External;
use crate::state::item::slider_id::SliderId;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::search::Search;
use crate::state::status::Status;
use crate::state::tab::Tab;
use crate::state::toast::Toast;
use alpheus_ipc::backends::power::session_commands::SessionCommands;
use alpheus_ipc::backends::sound::node_ref::NodeRef;
use ratatui::layout::Rect;
use run::foreground;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tabs::appearance::AppearanceTab;
use tabs::diagnostics::DiagnosticsTab;
use tabs::displays::DisplaysTab;
use tabs::settings::SettingsTab;

/// Slider step (-/+ keys, scroll wheel).
pub const STEP: i32 = 5;
/// Lifetime of an ephemeral message.
pub const TOAST_TTL: Duration = Duration::from_secs(3);
/// A failed domain is re-read at most once per this period (docs/decisions.md "The control center reads only the
/// visible tab, and a failed domain waits"). Without it a failed domain would be re-read once per tab period
/// (1 to 5 s, `TabSpec::refresh`) instead of every 15 s.
pub const FAILED_RETRY: Duration = Duration::from_secs(15);

/// How many times longer every period is while the terminal is out of focus (`App::on_tick`).
const UNFOCUSED_FACTOR: u32 = 5;

/// Everything the control center remembers. The real loop (`run/`) owns one.
pub struct App {
    /// The tab shown.
    pub tab: Tab,
    pub data: Data,
    /// Index of the focused item in `items()`.
    pub focus: usize,
    pub overlay: Overlay,
    pub search: Search,
    pub status: Status,
    pub toasts: Vec<Toast>,
    pub keymap: Keymap,
    pub config: Config,
    /// bar.toml's `[quick]` session commands: which Power actions are offered (`items`, the
    /// palette). The commands themselves run in the worker's backend.
    pub session: SessionCommands,
    pub theme: Theme,
    /// Set by the Quit action; the loop in `run/` leaves when it sees it.
    pub should_quit: bool,
    pub displays: DisplaysTab,
    /// `alpheus-wifi-qr`, when `run` found it (the Network tab's Share row).
    pub wifi_share: Option<std::path::PathBuf>,
    pub appearance: AppearanceTab,
    pub diag: DiagnosticsTab,
    pub settings: SettingsTab,
    /// Slider currently being dragged with the mouse, and its bar.
    pub(crate) dragging: Option<(SliderId, Rect)>,
    /// Whether the terminal has the focus. Without it every domain period is multiplied by
    /// `UNFOCUSED_FACTOR`: reads slow down, they do not stop (a terminal that never reports focus
    /// leaves it true, so it costs nothing there).
    focused: bool,
    /// Requests for the worker, emptied by `take_requests`.
    requests: Vec<Request>,
    /// An external tool to open, emptied by `take_external`.
    external: Option<External>,
    /// A system unit's action waiting to run in the TUI's own window (see `take_system_unit`).
    system_unit: Option<(UnitAction, String)>,
    /// A command to run in the window (see `take_foreground`).
    foreground: Option<foreground::Foreground>,
    /// Actions sent and still unanswered, by domain touched. As long as a
    /// domain has one, its reads are ignored: if launched before the
    /// action, they would bring back the old state over the optimistic
    /// display (a flicker). The thread answers each `Request::Do` with
    /// exactly one `Done` or `Superseded` (a setting coalesced into a
    /// burst), so the count always returns to zero.
    pending: HashMap<Domain, u32>,
    /// Last read request, by domain (slow re-read of failures).
    last_read: HashMap<Domain, Instant>,
    /// Requests handed to the worker and not yet answered: counted up by `take_requests`, down by
    /// the worker's `Update::Answered` after each batch. While some are, the loop waits in short
    /// slices so an answer is drawn as it comes.
    unanswered: usize,
}

impl App {
    pub fn new(config: Config, theme: Theme, keymap: Keymap, now: Instant) -> App {
        App::with_tab(config, theme, keymap, Tab::Home, now)
    }

    /// Opens directly on `tab`: only its domains are read (the refresh rule: only the shown tab is
    /// read).
    pub fn with_tab(config: Config, theme: Theme, keymap: Keymap, tab: Tab, now: Instant) -> App {
        App::with_session(config, theme, keymap, SessionCommands::default(), tab, now)
    }

    /// `with_tab` with bar.toml's `[quick]` already read: the first read follows it.
    pub fn with_session(config: Config, theme: Theme, keymap: Keymap, session: SessionCommands, tab: Tab, now: Instant) -> App {
        let mut app = App {
            tab,
            data: Data::default(),
            focus: 0,
            overlay: Overlay::None,
            search: Search::default(),
            status: Status::default(),
            toasts: Vec::new(),
            keymap,
            config,
            session,
            theme,
            should_quit: false,
            displays: DisplaysTab::default(),
            wifi_share: None,
            appearance: AppearanceTab::default(),
            diag: DiagnosticsTab::default(),
            settings: SettingsTab::default(),
            dragging: None,
            focused: true,
            requests: Vec::new(),
            external: None,
            system_unit: None,
            foreground: None,
            pending: HashMap::new(),
            last_read: HashMap::new(),
            unanswered: 0,
        };
        app.refresh_tab(now);
        if tab == Tab::Diagnostics {
            app.diagnostics_reads();
        }
        app
    }

    /// Requests to forward to the worker (empties the box); they count as unanswered from here.
    pub fn take_requests(&mut self) -> Vec<Request> {
        self.unanswered += self.requests.len();
        std::mem::take(&mut self.requests)
    }

    /// Whether the worker still owes answers to requests taken from the box.
    pub fn awaits_answers(&self) -> bool {
        self.unanswered > 0
    }

    /// External tool to open (empties the box).
    pub fn take_external(&mut self) -> Option<External> {
        self.external.take()
    }

    /// Adds a startup warning (config, theme, keys), kept for the whole run and shown with the
    /// last action's error.
    pub fn warn(&mut self, msg: String) {
        self.status.warning = Some(match self.status.warning.take() {
            Some(prev) => format!("{prev} ; {msg}"), // several faulty files
            None => msg,
        });
    }

    /// The command that opens `e`, from `[commands]` in config.toml (or its default).
    pub fn external_argv(&self, e: External) -> &alpheus_common::exec::argv::Argv {
        e.argv(&self.config.commands)
    }

    /// The external tool has returned: an error becomes a message, and the tab is read again
    /// because the tool may have changed anything.
    pub fn external_done(&mut self, e: External, r: Result<(), String>, now: Instant) {
        self.focused = true; // the focus events were not read while the tool ran
        if let Err(msg) = r {
            let msg = format!("{}: {msg}", e.label());
            self.status.error = Some(msg.clone());
            self.toast(msg, true, now);
        }
        self.refresh_tab(now);
    }

    /// Sets a slider to `value` percent: shown at once, queued for the worker.
    pub fn set_slider(&mut self, id: SliderId, value: i32) {
        let op = match id {
            // The keyboard light has levels of its own, not percents.
            SliderId::Kbd => return self.kbd_set(value),
            SliderId::Volume => self.percent_to_send(id, value, 0).map(|v| self.show_volume(v)),
            SliderId::Brightness => self.percent_to_send(id, value, brightness::MIN_PERCENT).map(|v| self.show_brightness(v)),
            SliderId::Node(n) => self.percent_to_send(id, value, 0).map(|v| self.show_node_volume(n, v)),
        };
        if let Some(op) = op {
            self.send_op(op);
        }
    }

    /// The percent to send for slider `id` asked for `value`, between `min` and 100. None when the
    /// state is unknown (nothing is sent blindly), when it already is that, or when the current value
    /// is above 100 % (wpctl allows it) and `value` asks for more: clamped to 100, the request would
    /// lower the sound. A decrease from there goes down normally, to 100 at most.
    fn percent_to_send(&self, id: SliderId, value: i32, min: u8) -> Option<u8> {
        let cur = self.slider_value(id)?;
        let v = value.clamp(i32::from(min), 100) as u8;
        let above_and_rising = cur > 100 && value > i32::from(cur);
        (v != cur && !above_and_rising).then_some(v)
    }

    /// Shows the default output at `v` percent and returns the action that sets it.
    fn show_volume(&mut self, v: u8) -> Op {
        if let Loadable::Ready(vol) = &mut self.data.volume {
            vol.percent = v;
        }
        Op::SetVolume(NodeRef::DefaultSink, v)
    }

    /// The same for the screen's brightness, never below `brightness::MIN_PERCENT` (0 % would turn
    /// the screen off, which alpheus never does).
    fn show_brightness(&mut self, v: u8) -> Op {
        self.data.brightness = Loadable::Ready(v);
        Op::SetBrightness(v)
    }

    /// The same for the output or input `n`.
    fn show_node_volume(&mut self, n: u32, v: u8) -> Op {
        if let Loadable::Ready(a) = &mut self.data.audio {
            for node in a.sinks.iter_mut().chain(a.sources.iter_mut()).filter(|node| node.id == n) {
                node.volume.percent = v;
            }
        }
        Op::SetVolume(NodeRef::Id(n), v)
    }

    /// Moves a slider by `delta` percent.
    pub fn nudge_slider(&mut self, id: SliderId, delta: i32) {
        if id == SliderId::Kbd {
            return self.kbd_nudge(delta);
        }
        if let Some(cur) = self.slider_value(id) {
            self.set_slider(id, i32::from(cur) + delta);
        }
    }
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
