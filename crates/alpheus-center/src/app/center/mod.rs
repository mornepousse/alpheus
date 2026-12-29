//! The control center's state and logic: the `App` that every input changes.
//!
//! A key, a mouse event, a worker answer or a clock tick each arrives as a method call on `App`
//! and changes its state. What has to reach the outside is mostly left in boxes that the real loop
//! (`run.rs`) empties: requests for the worker (`take_requests`), an external tool to open
//! (`take_external`) and a system unit's action (`take_system_unit`, in `diagnostics.rs`). Two
//! things the `App` does itself, on the loop thread: it writes theme.toml (`appearance_apply`, then
//! reloads the theme with `Theme::load`) and displays.toml (`displays.rs`, `profiles::save`). So
//! behaviour is tested by calling methods, with no terminal and no worker thread (the fake
//! backends are for `run/worker/`'s tests).
//!
//! This file holds the `App`, its constructors and the sliders' setters; what every tab shares is in
//! its own file: the focus (`navigation.rs`; the data types, `Data`, `Item`, `Overlay`, are in
//! `state/`), what the slider rows show (`sliders.rs`), the toggles and commands (`commands.rs`), the actions awaiting an answer
//! (`pending.rs`) and the rule that decides what is read again and when (`refresh.rs`, `on_tick`).
//! A tab's own state is in the file or folder of its name under `tabs/`
//! (`tabs/sound.rs`, `tabs/displays/`, ...); keys are in `input/keys.rs`, the mouse in `input/mouse.rs`,
//! the loop and the worker's answers in `run/`.
//!
//! Never:
//! - touch the terminal or draw: `ui/` draws from this state;
//! - start a thread or run a tool: a change is queued with `send_op` and the worker runs it
//!   (`run/worker/mod.rs`);
//! - read the monotonic clock (`Instant::now`): every method that needs the time takes `now` from
//!   its caller, so a test can pick any time it likes. The one exception is the journal's wall-clock
//!   stamp (`journal.rs`'s `wall_secs`, `SystemTime::now`).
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

#[cfg(test)]
use crate::backends::bluetooth::status::BtStatus;
use crate::backends::brightness;
use crate::backends::diagnostics::unit_action::UnitAction;
#[cfg(test)]
use crate::backends::energy::profiles::Profiles;
#[cfg(test)]
use crate::backends::network::status::NetStatus;
#[cfg(test)]
use crate::backends::notifications::dnd_state::DndState;
use crate::backends::power::session_commands::SessionCommands;
use crate::backends::sound::node_ref::NodeRef;
#[cfg(test)]
use crate::backends::sound::status::AudioStatus;
#[cfg(test)]
use crate::backends::sound::volume::Volume;
use crate::config::center::Config;
#[cfg(test)]
use crate::displays::output::Output;
use crate::input::keymap::Keymap;
use crate::look::theme::Theme;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
#[cfg(test)]
use crate::run::worker::update::Update;
use crate::state::data::Data;
use crate::state::intent::external::External;
use crate::state::item::slider_id::SliderId;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::search::Search;
use crate::state::status::Status;
use crate::state::tab::Tab;
use crate::state::toast::Toast;
use ratatui::layout::Rect;
use run::foreground;
use std::collections::HashMap;
use std::time::{Duration, Instant};
pub use tabs::appearance::AppearanceTab;
pub use tabs::diagnostics::DiagnosticsTab;
pub use tabs::diagnostics::diag_item::DiagItem;
pub use tabs::displays::keep::Keep;
pub use tabs::displays::trial::Trial;
pub use tabs::displays::{DisplaysTab, KEEP_DELAY, Panel, PanelField, PlaceChoice, SaveDialog};
#[cfg(test)]
use tabs::home;
pub use tabs::settings::SettingsTab;
pub use tabs::settings::setting_item::SettingItem;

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

/// Everything the control center remembers. The real loop (`run.rs`) owns one.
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
    /// Set by the Quit action; `run.rs` leaves its loop when it sees it.
    pub should_quit: bool,
    pub displays: DisplaysTab,
    /// `alpheus-wifi-qr` beside the running program, when it is there (the Network tab's Share row).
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
        };
        app.refresh_tab(now);
        if tab == Tab::Diagnostics {
            app.diagnostics_reads();
        }
        app
    }

    /// Requests to forward to the worker (empties the box).
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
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

    /// Sets a slider to `value` percent: shown at once, queued for the worker. Nothing is sent when
    /// the state is unknown or already equal, nor when the current value is above 100 % and `value`
    /// asks for more (it would be clamped to 100 and lower the sound). Brightness never goes below `brightness::MIN_PERCENT`
    /// (0 % would turn the screen off, which alpheus never does).
    pub fn set_slider(&mut self, id: SliderId, value: i32) {
        if id == SliderId::Kbd {
            return self.kbd_set(value);
        }
        let min = if id == SliderId::Brightness { i32::from(brightness::MIN_PERCENT) } else { 0 };
        let v = value.clamp(min, 100) as u8;
        match self.slider_value(id) {
            None => return, // unknown state: nothing sent blindly
            Some(cur) if cur == v => return,
            // Volume pushed above 100 % (wpctl allows it): a requested
            // increase would be clamped to 100 and would lower the sound.
            // Nothing is sent; a decrease, though, goes down normally (to
            // 100 at most).
            Some(cur) if cur > 100 && value > i32::from(cur) => return,
            Some(_) => {}
        }
        let op = match id {
            SliderId::Volume => {
                if let Loadable::Ready(vol) = &mut self.data.volume {
                    vol.percent = v;
                }
                Op::SetVolume(NodeRef::DefaultSink, v)
            }
            SliderId::Brightness => {
                self.data.brightness = Loadable::Ready(v);
                Op::SetBrightness(v)
            }
            SliderId::Kbd => return,
            SliderId::Node(n) => {
                if let Loadable::Ready(a) = &mut self.data.audio {
                    for node in a.sinks.iter_mut().chain(a.sources.iter_mut()) {
                        if node.id == n {
                            node.volume.percent = v;
                        }
                    }
                }
                Op::SetVolume(NodeRef::Id(n), v)
            }
        };
        self.send_op(op);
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
