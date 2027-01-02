//! The launcher's Wayland side, kept thin: one centred `Overlay` surface and a scrim per output.
//!
//! The surface has exclusive keyboard focus, each transparent scrim catches a click outside, and
//! the pool is its own. All of it lives in `OpenLauncher`, dropped whole on close.

use crate::features::launcher::host::script_owner::ScriptOwner;
use crate::shell::host::ask::OpenAsk;
use crate::shell::overlay::CloseReason;
use crate::shell::socket::pending::Pending;
use crate::wayland::App;
use crate::wayland::buffers::{Pick, any_buffer_free, pick_buffer_or_wait};
use alpheus_bar::input::button::{self, Button};
use alpheus_bar::launch::run::RunContext;
use alpheus_bar::state::feed::Feed;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::log::write as log;
use alpheus_common::exec::scope::{Spawner, spawner};
use alpheus_common::paths;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::scrub::wipe;
use alpheus_launcher::matching::mode::Mode;
use alpheus_launcher::run;
use alpheus_launcher::run::done::Done;
use alpheus_launcher::run::launch::Launch;
use alpheus_launcher::state::activation::Activation;
use alpheus_launcher::state::launcher::Launcher;
use alpheus_launcher::state::origin::Origin;
use alpheus_launcher::state::outcome::Outcome;
use alpheus_launcher::tools::ToolAction;
use alpheus_launcher::view;
use alpheus_launcher::view::box_layout::{BoxLayout, layout_size};
use alpheus_launcher::view::click::{Click, hit_cell};
use alpheus_launcher::view::render::box_frame;
use alpheus_launcher_kit::scan::scan_env::ScanEnv;
use alpheus_launcher_kit::usage::history;
use alpheus_paint::border::frame::Frame;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::{FALLBACK_OUTPUT_SIZE, output_cells};
use alpheus_paint::overlay::redraw::{Redraw, plan_configure, plan_redraw, pool_size};
use alpheus_paint::overlay::scrim::{Scrim, adds_scrim};
use alpheus_surface::keys;
use alpheus_surface::paint::grid_paint::GridPaint;
use alpheus_vocab::popup::overlay_kind::OverlayKind;
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::seat::keyboard::KeyEvent;
use smithay_client_toolkit::seat::pointer::{CursorIcon, PointerEvent, PointerEventKind};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Instant;

use closing::reply_on_close;
use layout::{layout_within, open_layout, open_panel_for_open, resized_layout};
use open::{OpenTarget, activate, launcher_pool_failed, launcher_refused, open_box, open_geometry, open_target, reset_script_path};
use opening::{history_path_for, open_path_dirs, pool_failure_order};
use out::Out;

pub(super) mod closing;
pub(super) mod draw;
mod events;
mod frame_batch;
pub(super) mod layout;
mod open;
pub(super) mod opening;
pub(super) mod out;
mod outcome;

const NAMESPACE: &str = "alpheus-launcher";
const SCRIM_NAMESPACE: &str = "alpheus-launcher-scrim";
/// Everything one open launcher holds; dropped whole on close.
pub struct OpenLauncher {
    pub model: Launcher,
    pub reply: Option<Pending>,
    /// Whose script menu this is (`Client` for every other kind of box).
    pub owner: ScriptOwner,
    pub generation: u64,
    pub requested_at: Instant,
    pub spawner: Spawner,
    pub history_path: Option<PathBuf>,
    box_layer: LayerSurface,
    scrims: Vec<Scrim>,
    /// The box's own pool: dropped with it (a SlotPool never shrinks).
    pool: SlotPool,
    buffers: Vec<(Buffer, u32, u32)>,
    /// Decided at open (`open_layout`); changed only by a scale change or an
    /// imposed configure size, never by the selection.
    layout: BoxLayout,
    /// Logical size of the box (asked, or imposed by a configure).
    size: (u32, u32),
    /// The compositor's own last-imposed size (`plan_configure`), if any:
    /// kept across scale changes (`resized_layout`), since it is a logical
    /// size the compositor dictates, unaffected by scale.
    imposed_size: Option<(u32, u32)>,
    /// Some: the focused output, found by name; None: the compositor's choice.
    output: Option<wl_output::WlOutput>,
    output_name: Option<String>,
    /// Logical size of the output the layout is computed for.
    output_size: (u32, u32),
    scale: i32,
    configured: bool,
    shown_logged: bool,
    /// Rows last committed and the thumbnail (file, request) drawn over them: an unchanged frame is not repainted.
    last: Option<(Boxed, Option<(String, u64)>)>,
    /// A draw found both buffers held by the compositor: drawn again after the release
    /// (`redraw_due`), so a burst of redraws coalesces instead of growing the pool.
    waiting: bool,
    /// The switches' states that wait for a frame callback to be drawn.
    switches: frame_batch::FrameBatch,
    /// The dmenu client's watch (host.rs), removed on drop.
    client_watch: Option<(LoopHandle<'static, App>, RegistrationToken)>,
}

impl OpenLauncher {
    /// Called by `host.rs`'s `watch_client` once the dmenu client's
    /// hang-up watch is registered on the loop; `client_watch`'s own `Drop`
    /// removes it when the launcher closes.
    pub(crate) fn set_client_watch(&mut self, handle: LoopHandle<'static, App>, token: RegistrationToken) {
        self.client_watch = Some((handle, token));
    }
}

impl Drop for OpenLauncher {
    fn drop(&mut self) {
        // The client watch; scrims, box and pool follow as fields (viewports
        // before their surfaces, see Scrim's Drop). The keyboard is the App's
        // (shared with the popups, kept bound by launcher_close).
        if let Some((handle, token)) = self.client_watch.take() {
            handle.remove(token);
        }
    }
}

impl App {
    /// Creates the box on the focused output (by name among the bar's outputs; unknown → compositor's
    /// choice) and the scrims; logs `"launcher shown on <output> (<w>×<h> px) in <µs> µs"` at the first
    /// commit (the box's physical size: the memory tests derive its frames from it).
    pub fn launcher_open(&mut self, qh: &QueueHandle<App>, mut model: Launcher, reply: Option<Pending>, requested_at: Instant) {
        let OpenTarget { named, output_name, scale, output_size } = open_target(self);
        let row_height = self.bar.config.height * scale as u32;
        let advance = self.fonts.advance(scale);
        let (columns, rows) = output_cells(output_size.0, output_size.1, advance, row_height, scale);
        reset_script_path(&mut model);
        model.say_ignored();
        let (layout, size) = open_geometry(&mut self.fonts, &mut model, (columns, rows), advance, row_height, scale);
        let bytes = (size.0 * scale as u32) as usize * (size.1 * scale as u32) as usize * 4;
        let pool = match SlotPool::new(pool_size(bytes, self.outputs.outputs().count()).max(4096), &self.shm) {
            Ok(p) => p,
            Err(e) => {
                launcher_pool_failed(&e, reply, model);
                return;
            }
        };
        // The pool is made: a refusal closes nothing. The host closes what this must not share the screen with.
        if !self.ask_open_now(OpenAsk::Overlay(OverlayKind::Launcher)) {
            return launcher_refused(reply);
        }
        // A failed Activate answered after the launcher opened must not open a menu over it.
        self.menu.last_icon = None;
        // A tooltip's hover tracking must not survive it (a later motion would look like "same icon").
        let c = self.hover.cancel();
        self.hover_apply(c);
        let (scrims, box_layer) = open_box(self, qh, size, named.as_ref());
        self.launcher_generation += 1;
        // A password prompt: nothing is stored from the clipboard while it is open.
        if let (true, Some(c)) = (model.password, self.clipboard.as_mut()) {
            c.password_opened();
        }
        self.launcher = Some(OpenLauncher {
            history_path: history_path_for(&model.config, &paths::state_dir()), // before `model` moves in
            model,
            reply,
            owner: ScriptOwner::Client,
            generation: self.launcher_generation,
            requested_at,
            spawner: spawner(&paths::runtime_dir()),
            box_layer,
            scrims,
            pool,
            buffers: Vec::new(),
            waiting: false,
            switches: frame_batch::FrameBatch::default(),
            layout,
            size,
            imposed_size: None,
            output: named,
            output_name,
            output_size,
            scale,
            configured: false,
            shown_logged: false,
            last: None,
            client_watch: None,
        });
        // Its keyboard is the host's request; a dead key left half typed goes now.
        self.popup.reset_compose();
    }

    fn launcher_scrims(&self, qh: &QueueHandle<App>) -> Vec<Scrim> {
        if self.viewporter.is_none() {
            log("launcher: no wp_viewporter, a click outside will not close it");
            return Vec::new();
        }
        let outputs: Vec<_> = self.outputs.outputs().collect();
        outputs.into_iter().filter_map(|output| self.make_scrim(qh, output, SCRIM_NAMESPACE)).collect()
    }

    /// One output's scrim under `namespace` (the launcher's, or the quick notepad's); None without
    /// `wp_viewporter` (already logged once at open by `launcher_scrims` — a hot-plugged output
    /// stays silent about it too, nothing new to say).
    pub(crate) fn make_scrim(&self, qh: &QueueHandle<App>, output: wl_output::WlOutput, namespace: &'static str) -> Option<Scrim> {
        Scrim::new(&self.compositor, &self.layers, self.viewporter.as_ref(), output, qh, namespace)
    }

    /// A new output while the launcher is open: it gets a scrim of its own,
    /// same as every output already had at open — a click outside the box
    /// must close it on a hot-plugged screen too, not only on the ones that
    /// existed when it was opened. Closed: nothing to do, no surface created
    /// for an output the launcher may never even be open to see.
    pub(crate) fn launcher_output_added(&mut self, qh: &QueueHandle<App>, output: wl_output::WlOutput) {
        if !adds_scrim(self.launcher_is_open(), self.viewporter.is_some()) {
            return;
        }
        let Some(scrim) = self.make_scrim(qh, output, SCRIM_NAMESPACE) else { return };
        if let Some(open) = self.launcher.as_mut() {
            open.scrims.push(scrim);
        }
    }

    /// Drops everything; a waiting dmenu client gets Reply::Cancelled (unless already answered).
    pub fn launcher_close(&mut self, reason: CloseReason) {
        let Some(mut open) = self.launcher.take() else { return };
        self.popup.host_mut().touch();
        // Nothing is stored from the clipboard for 5 s after a password prompt: stamped before
        // anything that could panic.
        if let (true, Some(c)) = (open.model.password, self.clipboard.as_mut()) {
            c.password_closed();
        }
        reply_on_close(open.reply.take(), reason);
        drop(open);
        // The Tools question's timer goes with the box (nothing is armed at rest), and the kill
        // list's second sample and timer with it.
        self.tools_timer_sync();
        self.processes_timer_sync();
        self.tools_reads_stop();
        if self.popup.keyboard().is_bound() {
            log("keyboard kept");
        } // not released: the next open reuses its Compose table
        log(&format!("launcher closed ({})", reason.text()));
        // The catalog, the matcher's matrices, the box's pool: give the
        // freed pages back (50 open/close cycles stay within 1 MB).
        alpheus_paint::memory::release_memory();
    }

    pub fn launcher_is_open(&self) -> bool {
        self.launcher.is_some()
    }

    /// Applies an Outcome: Activate → run::perform (Err → model.show_message + redraw;
    /// Ok(Done::Reply) → that reply (Chosen or Index; a password's text wiped once sent) + close;
    /// Ok(Done::Close) → close Activated).
    /// What the root maps (`map_launcher`) is the answer.
    pub(crate) fn launcher_outcome(&mut self, o: Outcome) -> Out {
        let out = self.launcher_outcome_inner(o);
        // A question asked, answered or cancelled by this outcome: the timers follow it.
        self.tools_timer_sync();
        self.processes_timer_sync();
        out
    }

    fn launcher_outcome_inner(&mut self, o: Outcome) -> Out {
        match o {
            Outcome::Nothing => {}
            Outcome::Redraw | Outcome::BackToAll | Outcome::Asked => self.launcher_redraw(),
            // The kill list's key: the signal goes if the pid is still the listed process, and the
            // box stays open to say what happened (features/processes/app/mod.rs).
            Outcome::Signal { pid, start, sig } => self.processes_signal(pid, start, sig),
            // The `/` jump into the Tools mode: the daemon's own states are read now (never at a
            // plain Mod+Space open), the reader starts the entries' (features/tools/app/mod.rs).
            Outcome::EnterTools(job) => {
                self.tools_adopt_builtin_states();
                if let Some(job) = job {
                    self.tools_offer(job);
                }
                self.launcher_redraw();
            }
            // The Keybindings level: its files are read now (features/tools/app/mod.rs).
            Outcome::OpenBinds => self.tools_open_binds(false),
            // A choices level: the reader starts or queues the job.
            Outcome::ReadChoices(job) => {
                self.tools_offer(job);
                self.launcher_redraw();
            }
            Outcome::Close => self.launcher_close(CloseReason::Escape),
            Outcome::Recall => outcome::recall(self),
            Outcome::ForgetQuery(q) => outcome::forget_query(self, &q),
            // The history's pin, delete or clear: applied to the real one, the box stays open.
            Outcome::Edit(edit) => {
                self.clipboard_guarded("edit", |app| app.clipboard.as_mut().map(|c| c.edit(&edit)));
                self.launcher_redraw();
            }
            // A history row's Enter: the entry becomes the clipboard again (the daemon's own
            // source), never run as a launch. A failure shows in the box, which stays open.
            Outcome::Activate(Activation::Clip { id }) => outcome::clip_to_selection(self, id),
            // A history row's Send to Notes (`Ctrl+K`): appends to the active tab.
            Outcome::Activate(Activation::ClipToNotes { id }) => outcome::clip_to_notes(self, id),
            // A history row's other actions (`Ctrl+K`): typed, flattened or opened.
            Outcome::Activate(Activation::ClipRun { id, act }) => outcome::clip_run(self, id, act),
            Outcome::Activate(a) => return activate(self, a),
        }
        Out::Nothing
    }

    /// Binds the keyboard (with repeat on the event loop) while open; a seat
    /// without a keyboard yet is retried when the capability appears.
    pub(crate) fn launcher_key(&mut self, event: KeyEvent) -> Out {
        let Some(open) = self.launcher.as_mut() else { return Out::Nothing };
        let Some(key) = keys::translate::translate(event.keysym, event.utf8.as_deref(), self.popup.keyboard().mods(), event.raw_code)
        else {
            return Out::Nothing;
        };
        // The Clear question's clock: read once, by this key only (the model resets it).
        open.model.set_now(Instant::now());
        let outcome = open.model.key_repeat(key, self.popup.keyboard().repeat());
        self.launcher_outcome(outcome)
    }

    /// Pointer events on the launcher's surfaces; nothing for a surface that is not ours (the bar's).
    pub(crate) fn launcher_pointer(&mut self, conn: &Connection, ev: &PointerEvent) -> Out {
        let height = self.bar.config.height;
        let Some(open) = self.launcher.as_ref() else { return Out::Nothing };
        let on_box = open.box_layer.wl_surface() == &ev.surface;
        if !on_box && !open.scrims.iter().any(|s| s.layer.wl_surface() == &ev.surface) {
            return Out::Nothing;
        }
        let mut out = Out::Nothing;
        match &ev.kind {
            PointerEventKind::Enter { .. } => {
                if let Some(p) = &self.pointer {
                    let _ = p.set_cursor(conn, CursorIcon::Default);
                }
            }
            PointerEventKind::Leave { .. } => self.wheel.stop(),
            PointerEventKind::Press { .. } if !on_box => self.launcher_close(CloseReason::ClickOutside),
            PointerEventKind::Press { button, .. } => {
                let outcome = match button::button(*button) {
                    Some(b) => self.launcher.as_mut().map_or(Outcome::Nothing, |o| o.press(ev.position, b, &mut self.fonts, height)),
                    None => Outcome::Nothing,
                };
                out = self.launcher_outcome(outcome);
            }
            PointerEventKind::Axis { vertical, .. } if on_box => {
                if let Some(b) = self.wheel.add(vertical.absolute, vertical.discrete, vertical.value120) {
                    let rows = if b == Button::WheelUp { -1 } else { 1 };
                    let outcome = self.launcher.as_mut().map_or(Outcome::Nothing, |o| o.model.scroll(rows));
                    out = self.launcher_outcome(outcome);
                }
                if vertical.stop {
                    self.wheel.stop();
                }
            }
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests;
