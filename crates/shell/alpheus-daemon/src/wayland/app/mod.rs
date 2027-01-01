//! `App`: the one object the loop dispatches on, with the state of the bar, of the seat and of every feature. Its
//! private fields are read only below this folder: where it is built, the loop's hooks, the bound globals and the
//! bars' surfaces.

use crate::features::launcher::OpenLauncher;
use crate::startup::mail::Mail;
use alpheus_bar::input::actions::bound::Bound;
use alpheus_bar::input::actions::{self, ClickAction};
use alpheus_bar::input::button::Button;
use alpheus_bar::input::wheel::Wheel;
use alpheus_bar::layout::target::Target;
use alpheus_bar::paint;
use alpheus_bar::paint::rect::Rect;
use alpheus_bar::state::bar::Bar;
use alpheus_common::exec::executor::Executor;
use alpheus_common::theme::roles::Roles;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_paint::fonts::Fonts;
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;
use alpheus_vocab::popup::module_popup::ModulePopup;
use smithay_client_toolkit::reexports::calloop::{LoopHandle, channel};
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_seat};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use smithay_client_toolkit::seat::SeatState;
use smithay_client_toolkit::seat::pointer::ThemedPointer;
use smithay_client_toolkit::shell::wlr_layer::LayerShell;
use smithay_client_toolkit::shm::{Shm, slot::SlotPool};
use smithay_client_toolkit::{
    compositor::CompositorState, data_device_manager::DataDeviceManagerState, output::OutputState, registry::RegistryState,
};
use std::sync::Arc;
use std::time::Instant;

use crate::wayland::app::surface::Surface;
use crate::wayland::app::surface::restore::pending_restores;
use crate::wayland::input::clicks::{ClickDecision, decide_click};
use crate::wayland::input::hover_app;

pub struct App {
    registry: RegistryState,
    pub(crate) outputs: OutputState,
    pub(crate) seats: SeatState,
    pub(crate) shm: Shm,
    pub(crate) compositor: CompositorState,
    pub(crate) layers: LayerShell,
    pool: SlotPool,
    pub(crate) surfaces: Vec<Surface>,
    /// True while hidden by `alpheus-launch --bar hide|toggle`: no bar surfaces live, no exclusive
    /// zone is held, and new outputs wait until `--bar show|toggle`.
    pub(crate) bar_hidden: bool,
    pub(crate) pointer: Option<ThemedPointer>,
    pub(crate) wheel: Wheel,
    pub bar: Bar,
    /// The 16 colour roles every surface paints with (see docs/features/themes.md).
    pub(crate) roles: Roles,
    /// theme.toml's settings, the portal's word, the config watch and the mode file (appearance.rs).
    pub(crate) theme: crate::appearance::portal::ThemeState,
    pub(crate) fonts: Fonts,
    pub(crate) exec: Arc<dyn Executor>,
    pub stop: bool,
    /// Raised by a message that changed the display (channel, clock):
    /// redrawn exactly once after `loop.dispatch()` returns, not on every
    /// message — see `startup::on_message`.
    pub(crate) dirty: bool,
    /// Outputs restored since their last surface was closed (`closed`),
    /// with no successful `configure` since (see `should_restore_once`): at
    /// most one restore per output as long as the previous one hasn't
    /// succeeded.
    awaiting_configure: Vec<wl_output::WlOutput>,
    /// Outputs `closed` marked for restoration, not yet placed: decided for
    /// real only after the whole dispatch batch has been processed (see
    /// `pending_restores`), so a paired `output_destroyed` of the SAME
    /// batch is taken into account instead of racing it.
    pending_restore: Vec<wl_output::WlOutput>,
    /// First seat announced: the launcher binds its keyboard on it while open.
    pub(crate) seat: Option<wl_seat::WlSeat>,
    /// The data-device manager, bound once at start: the quick notepad's paste reads the selection
    /// through it (`features/notes/paste.rs`). None when the compositor has none.
    pub(crate) data_devices: Option<DataDeviceManagerState>,
    /// wp_viewporter, if the compositor has it: scales the launcher's 1×1
    /// scrims to their output (no full-output buffer).
    pub(crate) viewporter: Option<WpViewporter>,
    /// wlr-screencopy, if the compositor has it (captures/screencopy/); None hides the captures.
    pub(crate) screencopy: Option<crate::features::captures::screencopy::manager::Screencopy>,
    /// The screens through the output management protocol (features/displays/app.rs); None without `displays` in
    /// `modules` or without the manager.
    pub(crate) displays: Option<crate::features::displays::app::OutputsApp>,
    /// The clipboard history; None with `[clipboard] enabled` off (nothing bound) or
    /// without a data-control protocol.
    pub(crate) clipboard: Option<crate::features::clipboard::app::ClipboardApp>,
    /// The event loop's handle (startup/run/mod.rs sets it): keyboard repeat, socket
    /// connections, the dmenu client watch, the tray's deadline timer.
    pub loop_handle: Option<LoopHandle<'static, App>>,
    /// For the tray's frame requests, made outside any Wayland callback, and the bubbles' surface.
    pub(crate) qh: QueueHandle<App>,
    /// The tray while its session bus lives, the timer of its pending calls and its queued callbacks
    /// (features/tray/app.rs); no connection without the module, without a session bus, or once
    /// the bus closed (never reconnected).
    pub(crate) tray: crate::features::tray::TrayApp,
    /// The one session-bus connection, its timer and its bookkeeping (startup/bus.rs).
    pub(crate) bus: crate::startup::bus::BusApp,
    /// Do-not-disturb: its model, loaded at startup and changed only by `dnd_apply`, and the timer
    /// of its end (features/dnd/app/mod.rs).
    pub(crate) dnd: crate::features::dnd::DndApp,
    /// The horizontal wheel, for tray icons only.
    pub(crate) hwheel: Wheel,
    /// The last button press (serial, time, surface-local position): Activate's
    /// coordinates, the popup grab.
    pub(crate) last_press: Option<(u32, u32, (f64, f64))>,
    /// The launcher while open; None at rest (nothing of it resident).
    pub(crate) launcher: Option<OpenLauncher>,
    /// Bumped at each open: a scan result from an older open is ignored.
    pub(crate) launcher_generation: u64,
    /// The quick notepad: its pad while open (None at rest) and its save timer.
    pub(crate) notes: crate::features::notes::NotesApp,
    /// The capture area selector while open; None at rest (nothing of it resident).
    pub(crate) select: crate::features::captures::select_app::select_surface::SelectSurface,
    /// The colour picker while open, with its frozen frame; None at rest (nothing of it resident).
    pub(crate) pick: crate::features::captures::pick_app::pick_surface::PickSurface,
    /// The capture flow: idle at rest, one capture at a time (nothing else of it resident).
    pub(crate) capture: crate::features::captures::app::CaptureApp,
    /// The wallpaper: a backdrop per output, the decode thread's state; empty at rest.
    pub(crate) wallpaper: crate::features::wallpaper::app::Wallpaper,
    /// The managed control-center window; `None` inside while closed.
    pub(crate) center: crate::features::center::Center,
    /// The loop's mailbox (startup/run/mod.rs sets it): a scan posts its catalog there.
    pub(crate) mail: Option<channel::Sender<Mail>>,
    /// The popup host: the open popup, the shared keyboard, xdg_wm_base and the press race's memory
    /// (shell/popup/popups/mod.rs).
    pub(crate) popup: crate::shell::popup::popups::Popups,
    /// The tray icon or module the pointer rests on (tooltips), its timer (armed only while it rests
    /// on one) and the bar surface it was seen on (wayland/input/hover_app.rs).
    pub(crate) hover: hover_app::HoverApp,
    /// The media popup's redraw tick: armed only while that popup is open and its player
    /// plays, up to the track's end; never at rest (features/media/media_app.rs).
    pub(crate) media: crate::features::media::MediaApp,
    /// The notification bubbles' surface, expiry timer and close memory (notify/bubbles_surface.rs).
    pub(crate) bubbles: crate::features::notify::bubbles_surface::BubbleSurface,
    /// The battery's alerts and the charge limit's tap (features/battery/app.rs).
    pub(crate) battery: crate::features::battery::BatteryApp,
    /// The automatic behaviours of `[auto]` (features/auto/app/mod.rs).
    pub(crate) auto: crate::features::auto::AutoApp,
    /// The settings the control center saved, and where each value came from (features/settings/).
    pub(crate) settings: crate::features::settings::SettingsApp,
    /// The captive-portal bubble and its click (features/portal/app.rs).
    pub(crate) portal: crate::features::portal::PortalApp,
    /// Configuration errors said in a bubble, once (features/config_errors.rs).
    pub(crate) config_errors: crate::features::config_errors::ConfigErrorsApp,
    /// The failed-units notice (failed/mod.rs): only with `[failed] notify` and the failed and
    /// notifications modules.
    pub(crate) failed_notice: Option<crate::features::failed::Notice>,
    /// The event hooks (hooks/app.rs): None when `[hooks]` sets none.
    pub(crate) hooks: Option<crate::features::hooks::app::HooksApp>,
    /// Shield mode (shield/app/mod.rs): None unless `[shield]` is configured.
    pub(crate) shield: Option<crate::features::shield::app::ShieldApp>,
    /// The OSD's trigger memory, surface and hide timer (osd/surface.rs).
    pub(crate) osd: crate::features::osd::OsdApp,
    /// Push-driven custom bar slots and their optional TTL deadline timer (features/custom/mod.rs).
    pub(crate) custom: crate::features::custom::CustomApp,
    /// The quick panel's timer, taps, acting Bluetooth connection and followed Wi-Fi attempt
    /// (`quick/app/mod.rs`).
    pub(crate) quick: crate::features::quick::app::QuickApp,
    /// The failed-units count's word to the D-Bus thread; None without the `Units` domain.
    pub(crate) units_tap: Option<Arc<alpheus_sources_dbus::session::taps::units_tap::UnitsTap>>,
    /// The power menu's timer, armed only while it is open and the reboot or power-off question
    /// (3 s) is pending, and when `alpheus-launch --power` opened it (features/power/power_app.rs).
    pub(crate) power: crate::features::power::PowerApp,
    /// The calendar popup's month, held from its open to its close (features/calendar/app.rs).
    pub(crate) calendar: crate::features::calendar::CalendarApp,
    /// The resources popup's rows, held while it is open (features/resources/app.rs).
    pub(crate) resources: crate::features::resources::ResourcesApp,
    /// The Tools menu's question timer and reader schedule (features/tools/app/mod.rs); nothing armed or
    /// running while the menu is closed.
    pub(crate) tools: crate::features::tools::ToolsApp,
    /// The kill list's timer, first sample and signal seam (features/processes/app/mod.rs); nothing armed or
    /// held while the list is closed.
    pub(crate) processes: crate::features::processes::ProcessesApp,
    /// The focus timer's model, lengths and deadline (timer/app/mod.rs); the deadline is armed only
    /// while a timer runs.
    pub(crate) timer: crate::features::timer::app::TimerApp,
    /// The privacy indicators' off-delay: the bar's, armed only while an indicator is pending off,
    /// popup open or not (features/privacy/privacy_app.rs).
    pub(crate) privacy: crate::features::privacy::PrivacyApp,
    /// The camera devices' watch and scan state (privacy/camera_app.rs).
    pub(crate) camera: crate::features::privacy::camera_app::Camera,
    /// The tray menus' and tooltip's state (tray/menu_app.rs).
    pub(crate) menu: crate::features::tray::menu_app::TrayMenu,
    /// Raised by a `Msg::Compositor` message, consumed once per
    /// `dispatch()` pass (`startup::WindowsFeed`): an open launcher's windows
    /// are fed at most once per pass, never once per message — a burst
    /// (e.g. niri) can carry several in the same pass, and `set_windows` is
    /// not cheap.
    windows_dirty: bool,
    /// When the scan `spawn_scan` currently allows (at most one at a time)
    /// was started; `None` once it has delivered. Lets a refusal while
    /// reopening (`host::launcher_open_apps`) tell a quick reopen (wait
    /// quietly, adopt that scan's result) from one that has run
    /// suspiciously long (show the message after all).
    pub(crate) scan_started: Option<Instant>,
    /// `draw`'s room for a bar's opaque rects, swapped with the surface's when they differ: no
    /// allocation once both have held a bar's rects.
    opaque_scratch: Vec<Rect>,
}

impl App {
    pub fn redraw_all(&mut self) {
        for i in 0..self.surfaces.len() {
            self.draw(i);
        }
        self.hover_module_moved();
    }

    /// Every bar redrawn even if its grid did not change (a new theme): `draw` skips an unchanged grid.
    pub(crate) fn bars_repaint(&mut self) {
        for s in &mut self.surfaces {
            s.last = None;
        }
        self.redraw_all();
    }

    /// Called once per `loop.dispatch()` pass, right after `after_dispatch`
    /// (`startup::run`): places the bar back on every output `closed` marked
    /// for restoration this batch and that is still known now — see
    /// `pending_restores`'s doc for why this can't be decided synchronously
    /// inside `closed` itself.
    pub fn restore_pending(&mut self, qh: &QueueHandle<Self>) {
        let marked = std::mem::take(&mut self.pending_restore);
        if self.bar_hidden {
            return;
        }
        for output in pending_restores(&marked, self.outputs.outputs()) {
            self.awaiting_configure.push(output.clone());
            self.place(qh, output);
        }
    }

    /// The zone under `x` on bar `i`: its cells (a popup's anchor) and its target.
    fn zone_anchor(&mut self, i: usize, x: f64) -> Option<(PopupAnchor, Target)> {
        let e = self.surfaces[i].scale;
        let column = paint::painter::column_under(x, e, self.fonts.advance(e));
        let s = &self.surfaces[i];
        let zone = s.last.as_ref()?.zone_at(column)?;
        Some((PopupAnchor { output: s.name.clone(), start: zone.start, end: zone.end }, zone.target.clone()))
    }

    /// The module popup a press of `b` at `x` on bar `i` toggles, its module's cells (its anchor),
    /// and the zone's target (the quick panel's section). A bound button toggles its binding's
    /// popup or none (`actions::bound::bound`), so the press race (`closed_by_done`) and a second press
    /// closing its own popup follow the binding too.
    pub(in crate::wayland) fn module_popup_at(&mut self, i: usize, x: f64, b: Button) -> Option<(ModulePopup, PopupAnchor, Target)> {
        let quick = self.bar.config.modules.contains(&ModuleId::Quick);
        let (anchor, target) = self.zone_anchor(i, x)?;
        let popup = match actions::bound::bound(&self.bar, &anchor.output, &target, b) {
            Some(Bound::Popup(p)) => p,
            Some(_) => return None,
            None => actions::module_popup_of(&target, b, quick)?,
        };
        Some((popup, anchor, target))
    }

    /// A bound button (`[bindings.<module>]`) on the zone under `x`: done here, and true; false
    /// when the button is not bound, so today's click goes on.
    fn bound_click(&mut self, qh: &QueueHandle<Self>, i: usize, x: f64, b: Button, launcher_was_open: bool) -> bool {
        let Some((anchor, target)) = self.zone_anchor(i, x) else { return false };
        let Some(action) = actions::bound::bound(&self.bar, &anchor.output, &target, b) else { return false };
        match action {
            Bound::Nothing => {}
            Bound::Run(argv) => {
                let out = self.config_errors.clicked(
                    self.exec.as_ref(),
                    actions::click::target_module(&target),
                    b,
                    &argv,
                    self.notifications().is_some_and(|n| n.held()),
                );
                self.map_config_errors(out);
            }
            Bound::Center(ask) => self.run_action(Some(ClickAction::Center(ask))),
            Bound::Popup(p) => self.module_toggle(p, anchor, &target),
            Bound::Launcher => {
                if decide_click(true, launcher_was_open) == ClickDecision::ToggleLauncher {
                    self.launcher_toggle(qh);
                }
            }
            Bound::Dnd => {
                let out = self.dnd.set(!self.dnd.on());
                self.map_dnd(out);
            }
        }
        true
    }

    /// `launcher_was_open`: whether the launcher was open right before this
    /// press (`pointer_frame` already closed it, as a click outside, before
    /// calling here): the same press must not reopen it (`toggles_launcher`).
    pub(in crate::wayland) fn click(&mut self, qh: &QueueHandle<Self>, i: usize, x: f64, b: Button, launcher_was_open: bool) {
        if self.bound_click(qh, i, x, b, launcher_was_open) {
            return;
        }
        if let Some((popup, anchor, target)) = self.module_popup_at(i, x, b) {
            self.module_toggle(popup, anchor, &target);
            return;
        }
        let e = self.surfaces[i].scale;
        let advance = self.fonts.advance(e);
        let (toggles, tools, media, dnd, timer) = {
            let Some(grid) = &self.surfaces[i].last else { return };
            let target = grid.target_at(paint::painter::column_under(x, e, advance));
            (
                target.is_some_and(|t| actions::direct::toggles_launcher(t, b)),
                target.is_some_and(|t| actions::direct::opens_tools(t, b)),
                target.and_then(|t| actions::direct::media_control(t, b)),
                target.is_some_and(|t| actions::direct::toggles_dnd(t, b)),
                target.is_some_and(|t| actions::direct::timer_middle(t, b)),
            )
        };
        // The launcher button's right click: the Tools menu, unless this press closed it.
        if tools {
            if decide_click(true, launcher_was_open) == ClickDecision::ToggleLauncher {
                let qh = qh.clone();
                self.launcher_guarded("tools", move |app| app.launcher_open_tools(&qh, Instant::now()));
            }
            return;
        }
        // The bell's middle button: do-not-disturb flips inside the daemon,
        // through the one path that persists it.
        if dnd {
            let out = self.dnd.set(!self.dnd.on());
            self.map_dnd(out);
            return;
        }
        // The timer chip's middle button: pause or resume, or dismiss `done` (see docs/decisions.md, "`done` is cleared by looking, and is never saved").
        if timer {
            self.timer_middle_click();
            return;
        }
        // The media module's middle button and wheel: D-Bus, never a command.
        if let Some(c) = media {
            self.mpris_do(move |m, out| m.control(out, c));
            return;
        }
        match decide_click(toggles, launcher_was_open) {
            ClickDecision::ToggleLauncher => self.launcher_toggle(qh),
            ClickDecision::Nothing => {}
            ClickDecision::RunBarAction => self.bar_action_click(i, x, b),
        }
    }

    /// A bar click that runs the module's own action: its command says a failure once (the
    /// configuration errors), any other action goes through `run_action`.
    fn bar_action_click(&mut self, i: usize, x: f64, b: Button) {
        let s = &self.surfaces[i];
        let (e, advance) = (s.scale, self.fonts.advance(s.scale));
        let Some(grid) = &s.last else { return };
        match actions::click::clicked(&self.bar, &s.name, grid, x, e, advance, b) {
            Some((m, ClickAction::Run(argv))) => {
                let serving = self.notifications().is_some_and(|n| n.held());
                let out = self.config_errors.clicked(self.exec.as_ref(), m, b, &argv, serving);
                self.map_config_errors(out);
            }
            other => self.run_action(other.map(|(_, a)| a)),
        }
    }
}

mod build;
mod globals;
mod loop_hooks;
pub(crate) mod surface;
