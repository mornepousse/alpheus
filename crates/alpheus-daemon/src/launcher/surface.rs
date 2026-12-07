//! The launcher's Wayland side, kept thin. One centred `Overlay` layer
//! surface with exclusive keyboard focus (the box), one transparent 1×1
//! "scrim" per output scaled by wp_viewporter to catch a click outside, a
//! keyboard that is the App's (shared with the popups, popup.rs), buffers
//! from a pool of its own. Everything lives in `OpenLauncher`, dropped whole
//! on close: nothing of the launcher stays resident.

use crate::actions::{self, Button};
use crate::keys;
use crate::launcher::config::LauncherConfig;
use crate::launcher::history;
use crate::launcher::host::ScriptOwner;
use crate::launcher::matching::Mode;
use crate::launcher::model::{Activation, Launcher, Origin, Outcome};
use crate::launcher::run::{self, Done, RunContext, Spawner};
use crate::launcher::scan::ScanEnv;
use crate::launcher::socket::Pending;
use crate::launcher::tools::nav::ToolAction;
use crate::launcher::view::{self, BoxLayout, Click};
use crate::list::{Boxed, EIGHTHS};
use crate::log::write as log;
use crate::painter::{self, Fonts, Frame, GridPaint};
use crate::popup::{PopupClose, box_size};
use crate::state::Feed;
use crate::wayland::{App, Pick, any_buffer_free, pick_buffer_or_wait};
use alpheus_common::launcher_ipc::{Reply, wipe};
use alpheus_common::paths;
use alpheus_paint::overlay::cell_under;
pub use alpheus_paint::overlay::{FALLBACK_OUTPUT_SIZE, output_cells};
pub(crate) use alpheus_paint::overlay::{Redraw, Scrim, adds_scrim, plan_configure, plan_redraw, pool_size};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::seat::SeatError;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardError};
use smithay_client_toolkit::seat::pointer::{CursorIcon, PointerEvent, PointerEventKind};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Instant;

const NAMESPACE: &str = "alpheus-launcher";
const SCRIM_NAMESPACE: &str = "alpheus-launcher-scrim";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Escape,
    Toggle,
    Close,
    FocusLost,
    ClickOutside,
    Activated,
    OutputGone,
    Replaced,
    Error,
}

impl CloseReason {
    /// For the log: "launcher closed (<text>)".
    pub fn text(self) -> &'static str {
        match self {
            CloseReason::Escape => "escape",
            CloseReason::Toggle => "toggle",
            CloseReason::Close => "close",
            CloseReason::FocusLost => "focus lost",
            CloseReason::ClickOutside => "click outside",
            CloseReason::Activated => "activated",
            CloseReason::OutputGone => "output gone",
            CloseReason::Replaced => "replaced",
            CloseReason::Error => "error",
        }
    }
}

/// The pixel frame `model`'s box is sized, hit and painted with (`view::edge`).
pub(crate) fn box_frame(fonts: &mut Fonts, scale: i32, model: &Launcher) -> Frame {
    fonts.boxed_frame(scale, view::edge(model))
}

/// The box's logical size: the layout's cells without the ring of one blank cell its numbers count
/// (`view`), plus the pixel frame's room around them.
pub(crate) fn layout_size(layout: &BoxLayout, advance_phys: f32, row_height: u32, scale: i32, frame: &Frame) -> (u32, u32) {
    box_size(layout.columns.saturating_sub(2), layout.rows.saturating_sub(2), advance_phys, row_height, scale, frame)
}

/// The layout's cell (column, row), in `view::hit`'s coordinates (the layout's ring of one blank
/// cell included), under a pointer at `position` (logical px) on the box; None in the frame's
/// margin, where no cell is. The third value is the eighth of the cell's row (`0..8`) the pointer
/// is on, from the row's top in the frame as painted (`view::hit`'s `eighth`).
pub(crate) fn hit_cell(
    position: (f64, f64),
    scale: i32,
    advance_phys: f32,
    row_height: u32,
    frame: &Frame,
    layout: &BoxLayout,
    size: (u32, u32),
) -> Option<(u16, u16, u8)> {
    let cells = (layout.columns.saturating_sub(2), layout.rows.saturating_sub(2));
    let e = scale.max(1) as u32;
    // The frame as painted (the same refit `cell_under_fitted` makes), for the cell and the eighth.
    let fitted = frame.fitted(cells, advance_phys, row_height, (size.0 * e, size.1 * e));
    let (column, row) = cell_under(position.0, position.1, scale, advance_phys, row_height, &fitted, cells)?;
    let inside = position.1 * f64::from(e) - f64::from(fitted.top) - f64::from(row) * f64::from(row_height);
    let eighth = (inside * f64::from(EIGHTHS) / f64::from(row_height)).floor().clamp(0.0, f64::from(EIGHTHS - 1)) as u8;
    Some((column + 1, row + 1, eighth))
}

/// The box's layout, decided once per open (2026-10-05): the panel's size for every mode
/// (`view::launcher_layout`, `rows` caps the results listed, not the box), so the box never
/// changes size as the selection moves; a menu with one mode (dmenu, the switcher, the
/// calculator...) has no tab row and is a line shorter. Driven by the model's kind alone, never by
/// the selection. An opened Tools panel sizes the box to its own cells instead
/// (`view::tools_layout`), at every level of the open, so search and levels draw inside it.
pub(crate) fn open_layout(output_columns: u16, output_rows: u16, model: &Launcher) -> BoxLayout {
    match model.panel_size() {
        Some(wanted) => view::tools_layout(output_columns, output_rows, wanted),
        None => view::launcher_layout(output_columns, output_rows, model.has_modes() || model.mode == Mode::Tools),
    }
}

/// Opens the Super+X panel at open, in the room the box's cap leaves on this output
/// (`view::panel_room`): an `alpheus-launch --tools` open only. A Mod+Space box reaching the
/// Tools mode (the `/` prefix, a Tools hit) keeps today's root list and size; `[tools] panel =
/// false` is `Launcher::open_panel`'s own no-op. Before `open_layout`, which sizes the box to it.
pub(crate) fn open_panel_for_open(output_columns: u16, output_rows: u16, model: &mut Launcher) {
    if model.origin != Origin::Tools {
        return;
    }
    let (columns, rows) = view::panel_room(output_columns, output_rows);
    model.open_panel(columns, rows);
}

/// Whether a surface event belongs to the launcher: pure past the two
/// identity checks (`is_box`, `is_scrim`), which are plain `WlSurface`
/// equality and never panic — computed by the caller BEFORE any guard runs,
/// so a panic inside launcher code can never make a bar surface's own
/// configure/scale/closed event look like "handled here, skip the bar"
/// (deciding from the guarded call's own result, `.unwrap_or(true)`, would do exactly that).
pub(crate) fn owns_surface(open: bool, is_box: bool, is_scrim: bool) -> bool {
    open && (is_box || is_scrim)
}

/// The open layout refitted inside a size the compositor imposed (logical px): its cells are the
/// room the pixel `frame` leaves, `view::layout`'s 1-cell ring added back to the numbers it counts.
/// The room left over (less than a cell each way) is shared by the painter's frame, evenly.
pub(crate) fn layout_within(
    size: (u32, u32),
    model: &Launcher,
    advance_phys: f32,
    row_height: u32,
    scale: i32,
    frame: &Frame,
) -> BoxLayout {
    let e = scale.max(1) as u32;
    let (extra_w, extra_h) = frame.extra();
    let columns = painter::columns((size.0 * e).saturating_sub(extra_w), advance_phys);
    let rows = ((size.1 * e).saturating_sub(extra_h)).checked_div(row_height).map_or(0, |r| r.min(u32::from(u16::MAX)) as u16);
    match model.panel_size() {
        // The output's cap was applied when the box was asked: only the imposed cells bound it here.
        Some(wanted) => view::tools_box(columns.saturating_add(2), rows.saturating_add(2), wanted),
        None => view::launcher_box(columns.saturating_add(2), rows.saturating_add(2), model.has_modes() || model.mode == Mode::Tools),
    }
}

/// What a scale change recomputes the box's layout within: the
/// compositor's own last-imposed size (`plan_configure`), if there is one —
/// it is a logical size, unaffected by scale, so it must survive a scale
/// change untouched rather than be recomputed from the whole output again —
/// otherwise the open layout refitted to the whole output, same math
/// `launcher_resize` always used before this size was tracked. Returns the
/// recomputed layout and the logical size it should be shown at.
pub(crate) fn resized_layout(
    imposed: Option<(u32, u32)>,
    output_size: (u32, u32),
    model: &Launcher,
    advance_phys: f32,
    row_height: u32,
    scale: i32,
    frame: &Frame,
) -> (BoxLayout, (u32, u32)) {
    match imposed {
        Some(size) => (layout_within(size, model, advance_phys, row_height, scale, frame), size),
        None => {
            let (columns, rows) = output_cells(output_size.0, output_size.1, advance_phys, row_height, scale);
            let layout = open_layout(columns, rows, model);
            let size = layout_size(&layout, advance_phys, row_height, scale, frame);
            (layout, size)
        }
    }
}

/// The order `launcher_open` follows when its pool allocation fails: the
/// reply (if a client is waiting) goes out first; `model` — an argument,
/// otherwise alive until `launcher_open` itself returns — is dropped next,
/// since the failed attempt may still have allocated scratch (the ranker's
/// matrices, a catalog); `release` (`crate::memory::release_memory`,
/// malloc_trim) runs LAST, so it actually sees those pages freed instead of
/// running while `model` still holds them.
/// Pulled out so the order itself is tested, without a real pool, model or
/// `Pending`.
pub(crate) fn pool_failure_order(reply: impl FnOnce(), drop_model: impl FnOnce(), release: impl FnOnce()) {
    reply();
    drop_model();
    release();
}

/// Some(path) unless the history is disabled (`history = 0`).
pub(crate) fn history_path_for(config: &LauncherConfig, state_dir: &Path) -> Option<PathBuf> {
    (config.history > 0).then(|| history::history_path(state_dir))
}

/// A waiting dmenu client's answer when the launcher closes without a
/// choice: Cancelled (the script sees Esc, exit 1), or Error when the
/// launcher itself failed.
pub(crate) fn reply_on_close(reply: Option<Pending>, reason: CloseReason) {
    let Some(p) = reply else { return };
    let r = match reason {
        CloseReason::Error => Reply::Error("the launcher failed (see the daemon's log)".to_string()),
        _ => Reply::Cancelled,
    };
    p.reply(&r);
}

/// The scan's $PATH, read at open: `ScanEnv::from_env` only reads the
/// environment (no filesystem walk — the directory scan proper runs on its
/// own thread, asynchronously), so the app launcher's preview can show a
/// command's resolved path from the very first frame, before the scan has
/// even delivered its catalog. A script menu runs nothing (`sh -c`, the
/// focus template and the scan's own commands never apply to it): no $PATH
/// is read for it.
pub(crate) fn open_path_dirs(script: bool, var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    if script { Vec::new() } else { ScanEnv::from_env(var).path_dirs }
}

/// Whether a failed keyboard bind is worth a log line: `UnsupportedCapability`
/// just means the seat has no keyboard yet — `launcher_bind_keyboard` is
/// retried once the capability appears (`SeatHandler`'s capability-added
/// event, wayland.rs) — expected and routine, not worth a line every time it
/// happens. Anything else (a dead seat, a protocol error) is.
pub(crate) fn should_log_keyboard_error(e: &KeyboardError) -> bool {
    !matches!(e, KeyboardError::Seat(SeatError::UnsupportedCapability(_)))
}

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
    /// Rows last committed: an unchanged frame is not repainted.
    last: Option<Boxed>,
    /// A draw found both buffers held by the compositor: drawn again after the release
    /// (`launcher_after_dispatch`), so a burst of redraws coalesces instead of growing the pool.
    waiting: bool,
    /// The dmenu client's watch (host.rs), removed on drop.
    client_watch: Option<(LoopHandle<'static, App>, RegistrationToken)>,
}

impl OpenLauncher {
    /// Called by `host.rs`'s `launcher_watch_client` once the dmenu client's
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
    /// choice) and the scrims; logs "launcher shown on <output> (<w>×<h> px) in <µs> µs" at the first
    /// commit (the box's physical size: the memory tests derive its frames from it).
    pub fn launcher_open(&mut self, qh: &QueueHandle<App>, mut model: Launcher, reply: Option<Pending>, requested_at: Instant) {
        if self.launcher.is_some() {
            self.launcher_close(CloseReason::Replaced);
        }
        // Never open together with the quick notepad: it saves and goes.
        if self.notes_is_open() {
            self.notes_guarded("replaced", |app| app.notes_close(CloseReason::Replaced));
        }
        // Never open together with the capture selector or the colour picker: they cancel and go.
        self.select_close(crate::captures::select_app::SelectClose::Replaced);
        self.pick_close(crate::captures::pick_app::PickClose::Replaced);
        // One of the two at a time: an open popup (menu, calendar, tooltip) goes.
        self.popup_close(PopupClose::Launcher);
        // A failed Activate answered after the launcher opened must not open a menu over it.
        self.menu.last_icon = None;
        // A tooltip's hover tracking must not survive it:
        // left alone, `Hover.over` would still name whatever icon it was armed on, and a
        // later motion that never truly left it would wrongly look like "still on the same icon",
        // never re-arming.
        let c = self.hover.cancel();
        self.hover_apply(c);
        let wanted = match &self.bar.compositor {
            Feed::Ready(c) => c.focused_output().map(str::to_owned),
            _ => None,
        };
        let named = wanted
            .as_deref()
            .and_then(|n| self.outputs.outputs().find(|o| self.outputs.info(o).and_then(|i| i.name).as_deref() == Some(n)));
        let output_name = named.as_ref().and(wanted);
        // Sizing: the named output, else the first one (the compositor's
        // choice is usually the focused one; unknown here).
        let info = named.clone().or_else(|| self.outputs.outputs().next()).and_then(|o| self.outputs.info(&o));
        let scale = info.as_ref().map_or(1, |i| i.scale_factor).max(1);
        let output_size =
            info.as_ref().and_then(|i| i.logical_size).map_or(FALLBACK_OUTPUT_SIZE, |(w, h)| (w.max(1) as u32, h.max(1) as u32));
        let row_height = self.bar.config.height * scale as u32;
        let advance = self.fonts.advance(scale);
        let (columns, rows) = output_cells(output_size.0, output_size.1, advance, row_height, scale);
        // The single copy of the scan's $PATH lives on the model
        // (`Launcher::path_dirs`, read by both the preview and
        // `RunContext`). For the app launcher and the calculator (which
        // also sets `path_dirs`), `launcher_open_apps`
        // (host.rs) already set it, on `model`, from the one `ScanEnv` it
        // reads for the scan itself — read a second time here, it would
        // just be overwritten with the same value a few lines later. A script menu runs nothing through
        // $PATH: reset to empty, cheaply (no environment read).
        if model.is_script() {
            model.path_dirs = open_path_dirs(true, |k| std::env::var_os(k));
        }
        // Once per open: the box keeps this size whatever gets selected.
        open_panel_for_open(columns, rows, &mut model);
        let layout = open_layout(columns, rows, &model);
        view::fit(&mut model, &layout);
        let size = layout_size(&layout, advance, row_height, scale, &box_frame(&mut self.fonts, scale, &model));
        let bytes = (size.0 * scale as u32) as usize * (size.1 * scale as u32) as usize * 4;
        let outputs = self.outputs.outputs().count();
        let pool = match SlotPool::new(pool_size(bytes, outputs).max(4096), &self.shm) {
            Ok(p) => p,
            Err(e) => {
                log(&format!("launcher: no shared buffer ({word}), not opened", word = crate::log::error_word(&e)));
                let message = format!("the launcher could not open: {e}");
                pool_failure_order(
                    || {
                        if let Some(p) = reply {
                            p.reply(&Reply::Error(message));
                        }
                    },
                    || drop(model),
                    crate::memory::release_memory,
                );
                return;
            }
        };
        // Scrims created BEFORE the box (2026-10-05):
        // both now live on `scrim_layer()`, the SAME
        // layer as the box, instead of the scrims' former `Layer::Top` —
        // Hyprland draws the Top layer BENEATH a fullscreen window, so a
        // scrim there would never catch a click while the user is in a
        // fullscreen game, and "click outside" would silently stop working.
        // Within one layer, wlr-layer-shell stacks surfaces by creation
        // order: created last, the box ends up on top of its own scrims, so
        // a click actually reaches it instead of being swallowed by a scrim
        // stacked above it.
        let scrims = self.launcher_scrims(qh);
        let surface = self.compositor.create_surface(qh);
        let box_layer = self.layers.create_layer_surface(qh, surface, Layer::Overlay, Some(NAMESPACE), named.as_ref());
        box_layer.set_size(size.0, size.1);
        box_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        box_layer.commit();
        self.launcher_generation += 1;
        let history_path = history_path_for(&model.config, &paths::state_dir());
        // A password prompt: nothing is stored from the clipboard while it is open.
        if model.password {
            self.clipboard_password_opened();
        }
        self.launcher = Some(OpenLauncher {
            model,
            reply,
            owner: ScriptOwner::Client,
            generation: self.launcher_generation,
            requested_at,
            spawner: run::spawner(&paths::runtime_dir()),
            history_path,
            box_layer,
            scrims,
            pool,
            buffers: Vec::new(),
            waiting: false,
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
        self.launcher_keyboard_acquire(qh);
    }

    fn launcher_scrims(&mut self, qh: &QueueHandle<App>) -> Vec<Scrim> {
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
    pub(crate) fn make_scrim(&mut self, qh: &QueueHandle<App>, output: wl_output::WlOutput, namespace: &'static str) -> Option<Scrim> {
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
        // Nothing is stored from the clipboard for 5 s after a password prompt: stamped before
        // anything that could panic.
        if open.model.password {
            self.clipboard_password_closed();
        }
        reply_on_close(open.reply.take(), reason);
        drop(open);
        // The Tools question's timer goes with the box (nothing is armed at rest), and the kill
        // list's second sample and timer with it.
        self.tools_timer_sync();
        self.processes_timer_sync();
        self.tools_reads_stop();
        self.keyboard.device.iter().for_each(|_| log("keyboard kept")); // not released: the next open reuses its Compose table
        log(&format!("launcher closed ({})", reason.text()));
        // The catalog, the matcher's matrices, the box's pool: give the
        // freed pages back (50 open/close cycles stay within 1 MB).
        crate::memory::release_memory();
    }

    pub fn launcher_is_open(&self) -> bool {
        self.launcher.is_some()
    }

    /// Re-renders after a model change (key, click, catalog, windows). Never
    /// resizes: the box's size is decided at open (2026-10-05 — the
    /// preview never makes it jump); only `launcher_scale` and an imposed
    /// configure size change it.
    pub fn launcher_redraw(&mut self) {
        self.launcher_draw();
    }

    /// After a scale change: the open layout recomputed at the new scale
    /// (same rule, `open_layout`), the box resized if its logical size moved
    /// (set_size + commit, redraw on configure).
    fn launcher_resize(&mut self) {
        let height = self.bar.config.height;
        let App { launcher, fonts, .. } = self;
        let Some(open) = launcher.as_mut() else { return };
        let e = open.scale.max(1);
        let advance = fonts.advance(e);
        let row_height = height * e as u32;
        let frame = box_frame(fonts, e, &open.model);
        let (layout, wanted) = resized_layout(open.imposed_size, open.output_size, &open.model, advance, row_height, e, &frame);
        view::fit(&mut open.model, &layout);
        open.layout = layout;
        match plan_redraw(open.size, wanted, open.configured) {
            Redraw::Wait => {}
            Redraw::Resize(w, h) => {
                open.size = (w, h);
                open.box_layer.set_size(w, h);
                open.box_layer.commit();
                open.last = None;
            }
            Redraw::Draw => self.launcher_draw(),
        }
    }

    /// Once per pass of the loop (startup's `main_loop`): a draw that waited for a buffer is done
    /// once one is free. The release is a Wayland event, so the pass that read it runs this: no
    /// timer, nothing at rest (nothing waits unless a draw just found both buffers busy).
    pub(crate) fn launcher_after_dispatch(&mut self) {
        if self.launcher.as_ref().is_some_and(|o| o.waiting && any_buffer_free(&o.buffers)) {
            self.launcher_draw();
        }
    }

    /// The launcher box redrawn even if its rows did not change (a new theme); its scrims are transparent.
    pub(crate) fn launcher_repaint(&mut self) {
        if let Some(open) = self.launcher.as_mut() {
            open.last = None;
        }
        self.launcher_draw();
    }

    fn launcher_draw(&mut self) {
        let height = self.bar.config.height;
        let App { launcher, fonts, roles, .. } = self;
        let Some(open) = launcher.as_mut() else { return };
        if !open.configured {
            return;
        }
        let e = open.scale.max(1);
        let row_height = height * e as u32;
        let rows = view::render(&open.model, &open.layout);
        if open.last.as_ref() == Some(&rows) {
            // Back to the frame on screen while a draw waited: nothing left to draw.
            open.waiting = false;
            return;
        }
        let (w, h) = (open.size.0 * e as u32, open.size.1 * e as u32);
        let OpenLauncher { buffers, pool, box_layer, waiting, .. } = open;
        let used = match pick_buffer_or_wait(buffers, pool, w, h) {
            Pick::Buffer(i) => i,
            Pick::Wait => {
                *waiting = true;
                return;
            }
            Pick::Failed => return,
        };
        *waiting = false;
        let Some(px) = buffers[used].0.canvas(pool) else {
            log(&format!("launcher buffer {w}×{h}: unexpectedly busy"));
            return;
        };
        // A Tools question waiting for its second Enter turns the frame urgent; its row changes
        // with it, so the `last` check above never skips that frame.
        fonts.paint_boxed(&rows, roles, px, w, h, row_height, e, view::frame_ink(&open.model));
        let surface = box_layer.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        box_layer.commit();
        open.last = Some(rows);
        if !open.shown_logged {
            open.shown_logged = true;
            let place = open.output_name.as_deref().unwrap_or("the compositor's choice of output");
            log(&format!("launcher shown on {place} ({w}×{h} px) in {} µs", open.requested_at.elapsed().as_micros()));
        }
    }

    /// Applies an Outcome: Activate → run::perform (Err → model.show_message + redraw;
    /// Ok(Done::Reply) → that reply (Chosen or Index; a password's text wiped once sent) + close;
    /// Ok(Done::Close) → close Activated).
    pub fn launcher_outcome(&mut self, o: Outcome) {
        self.launcher_outcome_inner(o);
        // A question asked, answered or cancelled by this outcome: the timers follow it.
        self.tools_timer_sync();
        self.processes_timer_sync();
    }

    fn launcher_outcome_inner(&mut self, o: Outcome) {
        match o {
            Outcome::Nothing => {}
            Outcome::Redraw | Outcome::BackToAll | Outcome::Asked => self.launcher_redraw(),
            // The kill list's key: the signal goes if the pid is still the listed process, and the
            // box stays open to say what happened (launcher/processes_app.rs).
            Outcome::Signal { pid, start, sig } => self.processes_signal(pid, start, sig),
            // The `/` jump into the Tools mode: the daemon's own states are read now (never at a
            // plain Mod+Space open), the reader starts the entries' (launcher/tools/app.rs).
            Outcome::EnterTools(job) => {
                self.tools_adopt_builtin_states();
                if let Some(job) = job {
                    self.tools_offer(job);
                }
                self.launcher_redraw();
            }
            // The Keybindings level: its files are read now (launcher/tools/app.rs).
            Outcome::OpenBinds => self.tools_open_binds(false),
            // A choices level: the reader starts or queues the job.
            Outcome::ReadChoices(job) => {
                self.tools_offer(job);
                self.launcher_redraw();
            }
            Outcome::Close => self.launcher_close(CloseReason::Escape),
            // The history's pin, delete or clear: applied to the real one, the box stays open.
            Outcome::Edit(edit) => {
                self.clipboard_guarded("edit", |app| app.clipboard_edit(&edit));
                self.launcher_redraw();
            }
            // A history row's Enter: the entry becomes the clipboard again (the daemon's own
            // source), never run as a launch. A failure shows in the box, which stays open.
            Outcome::Activate(Activation::Clip { id }) => {
                let qh = self.qh.clone();
                let result = self
                    .clipboard_guarded("copy", |app| app.clipboard_copy(&qh, id))
                    .unwrap_or_else(|| Err(crate::clipboard::app::NOT_AVAILABLE.into()));
                match result {
                    Ok(()) => self.launcher_close(CloseReason::Activated),
                    Err(m) => {
                        if let Some(open) = self.launcher.as_mut() {
                            open.model.show_message(m);
                        }
                        self.launcher_redraw();
                    }
                }
            }
            Outcome::Activate(a) => {
                // A built-in that spawns has its program checked while the box is still open: a
                // missing one is said in the box, which stays.
                let prepared = match &a {
                    Activation::Tool(ToolAction::Builtin { index, choice, text }) => {
                        match self.tools_prepare(*index, choice.as_deref(), text.as_deref()) {
                            Ok(argv) => argv,
                            Err(m) => {
                                if let Some(open) = self.launcher.as_mut() {
                                    open.model.show_message(m);
                                }
                                self.launcher_redraw();
                                return;
                            }
                        }
                    }
                    _ => None,
                };
                let App { launcher, exec, .. } = self;
                let Some(open) = launcher.as_mut() else { return };
                // Cloned out: `perform` needs `&mut open.model`, which the
                // single source of truth (`Launcher::path_dirs`)
                // would otherwise keep borrowed immutably for `ctx`.
                let path_dirs = open.model.path_dirs.clone();
                let ctx = RunContext {
                    exec: exec.as_ref(),
                    spawner: open.spawner,
                    history_path: open.history_path.as_deref(),
                    // The scan's $PATH: a program missing from it is reported in the box.
                    path_dirs: &path_dirs,
                };
                match run::perform(&mut open.model, a, &ctx) {
                    Err(m) => {
                        // A launch failure shows in the box, which stays open.
                        open.model.show_message(m);
                        self.launcher_redraw();
                    }
                    Ok(Done::Reply(mut reply)) => {
                        let (pending, owner, password) = (open.reply.take(), std::mem::take(&mut open.owner), open.model.password);
                        match owner {
                            ScriptOwner::Client => {
                                if let Some(p) = pending {
                                    p.reply(&reply);
                                }
                                if let (Reply::Chosen(text), true) = (&mut reply, password) {
                                    wipe(text);
                                }
                            }
                            // The Shield picker: a chosen position runs `allow`, the client hears Done
                            // (or why not); typed text and every other answer run nothing.
                            ScriptOwner::Shield(ids) => {
                                let answer = self.shield_picked(&ids, reply);
                                if let Some(p) = pending {
                                    p.reply(&answer);
                                }
                            }
                        }
                        self.launcher_close(CloseReason::Activated);
                    }
                    Ok(Done::Close) => self.launcher_close(CloseReason::Activated),
                    // The built-in's verb is replayed once the box is gone, as the socket verb would
                    // (this runs inside `launcher_guarded`: a panic there is caught like the box's).
                    Ok(Done::Builtin(i)) => {
                        self.launcher_close(CloseReason::Activated);
                        let qh = self.qh.clone();
                        self.run_builtin(&qh, i, prepared);
                    }
                    Ok(Done::BuiltinChoice(i, choice)) => {
                        // The open's `[wallpaper]`, read at open, moved out: the box goes with the close.
                        let wallpaper = std::mem::take(&mut open.model.config.wallpaper);
                        self.launcher_close(CloseReason::Activated);
                        self.run_builtin_choice(i, &choice, &wallpaper);
                    }
                }
            }
        }
    }

    /// Binds the keyboard (with repeat on the event loop) while open; a seat
    /// without a keyboard yet is retried when the capability appears.
    pub(crate) fn launcher_key(&mut self, event: KeyEvent) {
        let Some(open) = self.launcher.as_mut() else { return };
        let Some(key) = keys::translate(event.keysym, event.utf8.as_deref(), self.keyboard.mods) else { return };
        // The Clear question's clock: read once, by this key only (the model resets it).
        open.model.set_now(Instant::now());
        let outcome = open.model.key_repeat(key, self.keyboard.repeat);
        self.launcher_outcome(outcome);
    }

    /// Pointer events on the launcher's surfaces; false: not ours (the bar's).
    pub(crate) fn launcher_pointer(&mut self, conn: &Connection, ev: &PointerEvent) -> bool {
        let height = self.bar.config.height;
        let Some(open) = self.launcher.as_ref() else { return false };
        let on_box = open.box_layer.wl_surface() == &ev.surface;
        if !on_box && !open.scrims.iter().any(|s| s.layer.wl_surface() == &ev.surface) {
            return false;
        }
        let scale = open.scale.max(1);
        match &ev.kind {
            PointerEventKind::Enter { .. } => {
                if let Some(p) = &self.pointer {
                    let _ = p.set_cursor(conn, CursorIcon::Default);
                }
            }
            PointerEventKind::Leave { .. } => self.wheel.stop(),
            PointerEventKind::Press { .. } if !on_box => self.launcher_close(CloseReason::ClickOutside),
            PointerEventKind::Press { button, .. } => {
                let advance = self.fonts.advance(scale);
                let outcome = match (self.launcher.as_mut(), actions::button(*button)) {
                    (Some(open), Some(b)) => {
                        open.model.set_now(Instant::now());
                        let frame = box_frame(&mut self.fonts, scale, &open.model);
                        let cell = hit_cell(ev.position, scale, advance, height * scale as u32, &frame, &open.layout, open.size);
                        match (cell.and_then(|(column, row, eighth)| view::hit(&open.model, &open.layout, column, row, eighth)), b) {
                            (Some(Click::Result(i)), Button::Left) => open.model.click(i, false),
                            (Some(Click::Result(i) | Click::Chip(i, _)), Button::Right) => open.model.click(i, true),
                            (Some(Click::Mode(m)), Button::Left) => open.model.click_mode(m),
                            (Some(Click::Tab(tab)), Button::Left) => open.model.click_tab(tab),
                            (Some(Click::Chip(i, k)), Button::Left) => open.model.click_chip(i, k),
                            _ => Outcome::Nothing,
                        }
                    }
                    _ => Outcome::Nothing,
                };
                self.launcher_outcome(outcome);
            }
            PointerEventKind::Axis { vertical, .. } if on_box => {
                if let Some(b) = self.wheel.add(vertical.absolute, vertical.discrete, vertical.value120) {
                    let rows = if b == Button::WheelUp { -1 } else { 1 };
                    let outcome = self.launcher.as_mut().map_or(Outcome::Nothing, |o| o.model.scroll(rows));
                    self.launcher_outcome(outcome);
                }
                if vertical.stop {
                    self.wheel.stop();
                }
            }
            _ => {}
        }
        true
    }

    /// Whether `surface` is the open launcher's box: checked outside any
    /// guard (`owns_surface`), so `scale_factor_changed` (wayland.rs) can
    /// decide which side handles the event before any launcher code,
    /// panicking or not, ever runs.
    pub(crate) fn launcher_owns_box(&self, surface: &wl_surface::WlSurface) -> bool {
        let is_box = self.launcher.as_ref().is_some_and(|o| o.box_layer.wl_surface() == surface);
        owns_surface(self.launcher.is_some(), is_box, false)
    }

    /// Whether `surface` is the open launcher's box OR one of its scrims
    /// (both receive `configure`/`closed`): same reasoning as
    /// `launcher_owns_box`.
    pub(crate) fn launcher_owns_surface(&self, surface: &wl_surface::WlSurface) -> bool {
        let Some(open) = self.launcher.as_ref() else { return false };
        let is_box = open.box_layer.wl_surface() == surface;
        let is_scrim = open.scrims.iter().any(|s| s.layer.wl_surface() == surface);
        owns_surface(true, is_box, is_scrim)
    }

    /// A configure for a launcher surface. The caller (`configure`,
    /// wayland.rs) checks `launcher_owns_surface` first and only calls
    /// this once it is already known to be ours; the bool return (false:
    /// not ours) is a cheap internal cross-check, not what routing relies on.
    pub(crate) fn launcher_configured(&mut self, surface: &wl_surface::WlSurface, size: (u32, u32)) -> bool {
        let height = self.bar.config.height;
        let App { launcher, fonts, .. } = self;
        let Some(open) = launcher.as_mut() else { return false };
        if open.box_layer.wl_surface() == surface {
            if let Some(imposed) = plan_configure(open.size, size) {
                // The compositor chose another size (e.g. the box was sized on
                // the first output and placed on a smaller one): obey it, the
                // layout refitted inside, never painted past it.
                let e = open.scale.max(1);
                let frame = box_frame(fonts, e, &open.model);
                let layout = layout_within(imposed, &open.model, fonts.advance(e), height * e as u32, e, &frame);
                view::fit(&mut open.model, &layout);
                open.layout = layout;
                open.size = imposed;
                open.imposed_size = Some(imposed);
            }
            open.configured = true;
            open.last = None;
            self.launcher_draw();
            return true;
        }
        let OpenLauncher { scrims, pool, .. } = open;
        let Some(s) = scrims.iter_mut().find(|s| s.layer.wl_surface() == surface) else { return false };
        if let Err(e) = s.show(pool, size) {
            log(&format!("scrim buffer: {word}", word = crate::log::error_word(&e)));
        }
        true
    }

    /// The compositor closed a launcher surface. Same note as
    /// `launcher_configured`: the caller (`closed`, wayland.rs) checks
    /// `launcher_owns_surface` first.
    pub(crate) fn launcher_layer_closed(&mut self, surface: &wl_surface::WlSurface) -> bool {
        let Some(open) = self.launcher.as_mut() else { return false };
        if open.box_layer.wl_surface() == surface {
            self.launcher_close(CloseReason::OutputGone);
            return true;
        }
        let before = open.scrims.len();
        open.scrims.retain(|s| s.layer.wl_surface() != surface);
        open.scrims.len() != before
    }

    /// An output went away: the box's → close; another one → its scrim only.
    pub(crate) fn launcher_output_gone(&mut self, output: &wl_output::WlOutput) {
        let Some(open) = self.launcher.as_mut() else { return };
        if open.output.as_ref() == Some(output) {
            self.launcher_close(CloseReason::OutputGone);
        } else {
            open.scrims.retain(|s| s.output != *output);
        }
    }

    /// Scale change of the box: repaint (and resize) at the new scale. Same
    /// note as `launcher_configured`: the caller (`scale_factor_changed`,
    /// wayland.rs) checks `launcher_owns_box` first.
    pub(crate) fn launcher_scale(&mut self, surface: &wl_surface::WlSurface, factor: i32) -> bool {
        let Some(open) = self.launcher.as_mut() else { return false };
        if open.box_layer.wl_surface() != surface {
            return false;
        }
        if open.scale != factor {
            open.scale = factor;
            open.last = None;
            self.launcher_resize();
        }
        true
    }
}

#[cfg(test)]
mod tests;
