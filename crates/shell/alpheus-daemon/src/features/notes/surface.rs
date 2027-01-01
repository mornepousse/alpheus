//! The pad's Wayland side, shaped like the launcher's: one centred layer surface and a scrim per output.
//!
//! Never: keep anything after close (`OpenNotes` is dropped whole), panic, or log the text.
//! See: docs/features/notes.md

use crate::features::notes::app::NotesApp;
use crate::shell::host::ask::OpenAsk;
use crate::shell::overlay::{CloseReason, owns_surface};
use crate::wayland::App;
use crate::wayland::buffers::{Pick, any_buffer_free, pick_buffer_or_wait};
use alpheus_bar::input::button::{self, Button};
use alpheus_bar::state::feed::Feed;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::log::write as log;
use alpheus_common::paths;
use alpheus_common::theme::roles::Roles;
use alpheus_config::launcher::launcher_config::read_config;
use alpheus_launcher_kit::scan::ScanEnv;
use alpheus_notes::disk::fingerprint::Fingerprint;
use alpheus_notes::disk::moved::Moved;
use alpheus_notes::disk::switch::{self, Opened};
use alpheus_notes::draw::sidebar::SidebarHit;
use alpheus_notes::draw::view::{self, NotesLayout};
use alpheus_notes::edit::notes::Notes;
use alpheus_notes::edit::notes_outcome::NotesOutcome;
use alpheus_notes::tabs::list::Tabs;
use alpheus_notes::tabs::name::{READ_ONLY_NAME, name_of};
use alpheus_notes::tabs::tab_move::TabMove;
use alpheus_paint::border::frame::Frame;
use alpheus_paint::border::frame_ink::FrameInk;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::{FALLBACK_OUTPUT_SIZE, output_cells};
use alpheus_paint::overlay::cells::{box_size, cell_under_fitted};
use alpheus_paint::overlay::redraw::{Redraw, plan_configure, plan_redraw, pool_size};
use alpheus_paint::overlay::scrim::{Scrim, adds_scrim};
use alpheus_surface::paint::grid_paint::GridPaint;
use alpheus_vocab::popup::overlay_kind::OverlayKind;
use smithay_client_toolkit::data_device_manager::data_device::DataDevice;
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::seat::pointer::{CursorIcon, PointerEvent, PointerEventKind};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::Shm;
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const NAMESPACE: &str = "alpheus-notes";
const SCRIM_NAMESPACE: &str = "alpheus-notes-scrim";
/// Rows the wheel scrolls per notch.
const WHEEL_ROWS: i32 = 3;
/// Maximum interval between consecutive clicks for double-click (word) and triple-click (line).
const MULTI_CLICK: Duration = Duration::from_millis(400);

/// Everything one open pad holds; dropped whole on close.
pub(super) struct OpenNotes {
    pub(super) model: Notes,
    pub(super) requested_at: Instant,
    /// The first unsaved edit: the save is due `SAVE_AFTER` later (`store::save_deadline`).
    pub(super) dirty_since: Option<Instant>,
    /// The file as last loaded or saved (`Fingerprint`), kept if a close cannot save.
    pub(super) seen: Fingerprint,
    /// The tabs, read at open: the list lives only while the pad does.
    pub(super) tabs: Tabs,
    /// The tab number the state file held at open: the close writes only a change.
    pub(super) tab_read: Option<u8>,
    /// launcher.toml's `copy`, read at open.
    pub(super) copy: Option<alpheus_common::exec::argv::Argv>,
    /// `$PATH`, read at open: the copy program is looked up there.
    pub(super) path_dirs: Vec<PathBuf>,
    /// The seat's data device, for the selection offer Ctrl+V reads (created before the first
    /// commit, so the compositor's selection reaches the box with its keyboard focus).
    pub(super) data_device: Option<DataDevice>,
    /// A paste being read: its pipe is a source of the loop until it ends (`notes/paste.rs`).
    pub(super) paste: Option<(LoopHandle<'static, App>, RegistrationToken)>,
    box_layer: LayerSurface,
    scrims: Vec<Scrim>,
    /// The pad's own pool: dropped with it (a SlotPool never shrinks).
    pool: SlotPool,
    buffers: Vec<(Buffer, u32, u32)>,
    /// Decided at open; changed only by a scale change or an imposed configure size.
    layout: NotesLayout,
    /// Logical size of the box (asked, or imposed by a configure).
    size: (u32, u32),
    /// The compositor's own last-imposed size, kept across scale changes.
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
    /// A draw found both buffers held: drawn again after the release (`NotesApp::after_dispatch`).
    waiting: bool,
    /// Left button held inside the text area to drag-select.
    dragging: bool,
    /// Last left click in text coordinates `(when, (row, col), count 1..=3)` for double/triple-click.
    last_click: Option<(Instant, (usize, u16), u8)>,
    /// True while the privacy module reports an active screen share (redacts sidebar previews).
    sharing: bool,
}

/// The box's logical size: the layout's cells without its ring of one blank cell, plus the pixel
/// frame's room around them (as the launcher's `layout_size`).
pub(super) fn notes_layout_size(layout: &NotesLayout, advance_phys: f32, row_height: u32, scale: i32, frame: &Frame) -> (u32, u32) {
    box_size(layout.columns.saturating_sub(2), layout.rows.saturating_sub(2), advance_phys, row_height, scale, frame)
}

/// The layout refitted inside a size the compositor imposed (logical px), as the launcher's
/// `layout_within`: the cells the pixel frame leaves, `view::layout`'s ring added back. The tests'
/// entry; the daemon calls `notes_layout_within_for` with the sidebar's state.
#[cfg(test)]
pub(super) fn notes_layout_within(size: (u32, u32), advance: f32, row_height: u32, scale: i32, frame: &Frame) -> NotesLayout {
    notes_layout_within_for(size, advance, row_height, scale, frame, false)
}

fn notes_layout_within_for(size: (u32, u32), advance: f32, row_height: u32, scale: i32, frame: &Frame, sidebar_open: bool) -> NotesLayout {
    let e = scale.max(1) as u32;
    let (extra_w, extra_h) = frame.extra();
    let columns = alpheus_paint::overlay::cells::columns((size.0 * e).saturating_sub(extra_w), advance);
    let rows = ((size.1 * e).saturating_sub(extra_h)).checked_div(row_height).map_or(0, |r| r.min(u32::from(u16::MAX)) as u16);
    view::layout_with_sidebar(columns.saturating_add(4), rows.saturating_add(2), sidebar_open)
}

/// The layout for a scale change: inside the compositor's imposed size if there is one, else fitted
/// to the whole output; with the logical size to show it at. The tests' entry; the daemon calls
/// `notes_resized_layout_for` with the sidebar's state.
#[cfg(test)]
fn notes_resized_layout(
    imposed: Option<(u32, u32)>,
    output_size: (u32, u32),
    advance: f32,
    row_height: u32,
    scale: i32,
    frame: &Frame,
) -> (NotesLayout, (u32, u32)) {
    notes_resized_layout_for(imposed, output_size, advance, row_height, scale, frame, false)
}

fn notes_resized_layout_for(
    imposed: Option<(u32, u32)>,
    output_size: (u32, u32),
    advance: f32,
    row_height: u32,
    scale: i32,
    frame: &Frame,
    sidebar_open: bool,
) -> (NotesLayout, (u32, u32)) {
    if let Some(size) = imposed {
        (notes_layout_within_for(size, advance, row_height, scale, frame, sidebar_open), size)
    } else {
        let (columns, rows) = output_cells(output_size.0, output_size.1, advance, row_height, scale);
        let layout = view::layout_with_sidebar(columns, rows, sidebar_open);
        (layout, notes_layout_size(&layout, advance, row_height, scale, frame))
    }
}

/// Bytes the pad's pool carries: two frames of its own box (`pool_size`) and a scrim share per
/// output.
pub(super) fn notes_pool_bytes(size: (u32, u32), scale: i32, outputs: usize) -> usize {
    let e = scale.max(1) as usize;
    pool_size(size.0 as usize * e * size.1 as usize * e * 4, outputs)
}

/// The layout's cell (column, row), ring included (`view::hit`'s coordinates), under a pointer at
/// `position` (logical px) on the box; None in the frame's margin.
pub(super) fn notes_hit_cell(
    position: (f64, f64),
    scale: i32,
    advance: f32,
    row_height: u32,
    frame: &Frame,
    layout: &NotesLayout,
    size: (u32, u32),
) -> Option<(u16, u16)> {
    let cells = (layout.columns.saturating_sub(2), layout.rows.saturating_sub(2));
    cell_under_fitted(position.0, position.1, scale, advance, row_height, frame, cells, size).map(|(column, row)| (column + 1, row + 1))
}

impl Drop for OpenNotes {
    fn drop(&mut self) {
        self.stop_paste();
        // SCTK's `DataDevice::drop` only releases the device: the offers it still holds would leak.
        // `release` exists from `wl_data_device` v2: on a compositor offering only v1 the device
        // object stays on the server, one per open, until the daemon disconnects (wlroots
        // compositors, Sway and Mango among them, offer v3).
        if let Some(device) = self.data_device.as_ref() {
            if let Some(offer) = device.data().selection_offer() {
                offer.destroy();
            }
            if let Some(offer) = device.data().drag_offer() {
                offer.destroy();
            }
        }
    }
}

impl OpenNotes {
    /// Applies a tab key: the old tab's pending paste and save clock go with it.
    pub(super) fn tab_move(&mut self, m: TabMove, dir: &Path) {
        if switch::tab_move(&mut self.model, &mut self.seen, &mut self.tabs, m, dir) == Moved::Entered {
            self.after_entered();
        }
        if !self.model.dirty {
            self.dirty_since = None;
        }
    }

    /// Follows a `[[Note Title]]` wiki link: switches to an existing note or seeds a new tab.
    pub(super) fn follow_link(&mut self, target: &str, dir: &Path) {
        if switch::follow_link(&mut self.model, &mut self.seen, &mut self.tabs, target, dir) == Moved::Entered {
            self.after_entered();
            self.stamp_dirty();
        }
        if !self.model.dirty {
            self.dirty_since = None;
        }
    }

    fn after_entered(&mut self) {
        self.stop_paste();
        self.dragging = false;
        self.last_click = None;
        self.fit_model();
    }

    /// Drops a paste still being read: its pipe leaves the loop and closes.
    pub(super) fn stop_paste(&mut self) {
        if let Some((handle, token)) = self.paste.take() {
            handle.remove(token);
        }
    }

    /// The first edit since the last save starts the save's clock; later ones never push it back.
    pub(super) fn stamp_dirty(&mut self) {
        if self.model.dirty && self.dirty_since.is_none() {
            self.dirty_since = Some(Instant::now());
        }
    }

    /// Hydrates search bodies and metadata when the sidebar opens; releases them when it closes.
    pub(super) fn sync_sidebar(&mut self, open: bool, dir: &Path) {
        if open {
            switch::hydrate_sidebar(dir, &mut self.tabs, self.model.pad.text());
        } else {
            self.tabs.clear_search_bodies();
        }
        self.last = None;
    }

    /// Keeps the current tab's live title and sidebar metadata in sync while typing.
    fn sync_current_meta(&mut self) {
        let read_only = self.model.read_only.is_some();
        let text = self.model.pad.text();
        let name = if read_only && text.is_empty() { READ_ONLY_NAME.to_string() } else { name_of(text) };
        let idx = self.tabs.current();
        self.tabs.refresh(idx, name, read_only);
        if !read_only || !text.is_empty() {
            self.tabs.refresh_meta(idx, text);
        }
    }

    /// The model's wrap and rows follow the layout drawn (the `set_area` contract).
    pub(super) fn fit_model(&mut self) {
        self.model.set_area(view::wrap_width(&self.layout), usize::from(self.layout.text_rows));
    }
}

impl App {
    /// Creates the box on the focused output (by name among the bar's outputs; unknown → the
    /// compositor's choice) and the scrims; reads the notes file; logs
    /// `"notes shown on <output> (<w>×<h> px) in <µs> µs"` at the first commit.
    pub(super) fn notes_open(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let (named, output_name, scale, output_size) = notes_target_output(self);
        let (layout, size) = notes_geometry(&mut self.fonts, self.bar.config.height, scale, output_size);
        let Some(pool) = notes_pool(&self.shm, size, scale, self.outputs.outputs().count()) else { return };
        // The pool is made: a refusal closes nothing. The host closes what this must not share the screen with.
        if !self.ask_open_now(OpenAsk::Overlay(OverlayKind::Notes)) {
            log("notes: not opened");
            return;
        }
        self.menu.last_icon = None;
        let c = self.hover.cancel();
        self.hover_apply(c);
        let copy = read_config(&paths::config_dir(), &self.settings.saved.launcher, &mut |m| log(m)).copy;
        let path_dirs = ScanEnv::from_env(|k| std::env::var_os(k)).path_dirs;
        // The text a failed close kept opens its own tab while that file is as the pad last saw it
        // (taken before the file is read); the kept text is released only at the end (`unsaved =
        // None` below), so a failed open keeps it (M-2).
        let Opened { model, seen, tabs, tab_read } = switch::open_tabs(&paths::state_dir(), self.notes.unsaved.as_ref());
        // Scrims BEFORE the box, on the box's own Overlay layer: created last, the box stacks above
        // them (the launcher's rule, features/launcher/surface/mod.rs).
        let scrims = self.notes_scrims(qh);
        let data_device = self.new_data_device(qh);
        let surface = self.compositor.create_surface(qh);
        let box_layer = self.layers.create_layer_surface(qh, surface, Layer::Overlay, Some(NAMESPACE), named.as_ref());
        box_layer.set_size(size.0, size.1);
        box_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        box_layer.commit();
        let mut open = OpenNotes {
            model,
            requested_at,
            dirty_since: None,
            seen,
            tabs,
            tab_read,
            copy,
            path_dirs,
            data_device,
            paste: None,
            box_layer,
            scrims,
            pool,
            buffers: Vec::new(),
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
            waiting: false,
            dragging: false,
            last_click: None,
            sharing: self.bar.privacy.shown().screen.active(),
        };
        open.fit_model();
        self.notes.unsaved = None;
        self.notes.open = Some(open);
    }

    /// The seat's data device, when the manager and the seat both exist.
    fn new_data_device(&self, qh: &QueueHandle<App>) -> Option<DataDevice> {
        match (&self.data_devices, &self.seat) {
            (Some(manager), Some(seat)) => Some(manager.get_data_device(qh, seat)),
            _ => None,
        }
    }

    /// A seat that appears while the pad is open (a keyboard plugged in, a virtual one: the seat
    /// is tracked from its first capability): the data device is made then, before the keyboard
    /// is bound, so the selection reaches the box with its focus.
    pub(crate) fn notes_attach_data_device(&mut self, qh: &QueueHandle<App>) {
        if self.notes.open.as_ref().is_none_or(|o| o.data_device.is_some()) {
            return;
        }
        let device = self.new_data_device(qh);
        if let Some(open) = self.notes.open.as_mut() {
            open.data_device = device;
        }
    }

    fn notes_scrims(&self, qh: &QueueHandle<App>) -> Vec<Scrim> {
        if self.viewporter.is_none() {
            log("notes: no wp_viewporter, a click outside will not close it");
            return Vec::new();
        }
        let outputs: Vec<_> = self.outputs.outputs().collect();
        outputs.into_iter().filter_map(|output| self.make_scrim(qh, output, SCRIM_NAMESPACE)).collect()
    }

    /// A new output while the pad is open: a scrim of its own.
    pub(crate) fn notes_output_added(&mut self, qh: &QueueHandle<App>, output: wl_output::WlOutput) {
        if !adds_scrim(self.notes_is_open(), self.viewporter.is_some()) {
            return;
        }
        let Some(scrim) = self.make_scrim(qh, output, SCRIM_NAMESPACE) else { return };
        if let Some(open) = self.notes.open.as_mut() {
            open.scrims.push(scrim);
        }
    }

    /// Re-renders after a model change. Never resizes.
    pub(super) fn notes_redraw(&mut self) {
        let sharing = self.bar.privacy.shown().screen.active();
        if let Some(open) = self.notes.open.as_mut() {
            open.sharing = sharing;
        }
        self.notes.draw(&mut self.fonts, &self.roles, self.bar.config.height);
    }

    /// Pointer events on the pad's surfaces; false: not ours.
    pub(crate) fn notes_pointer(&mut self, conn: &Connection, ev: &PointerEvent) -> bool {
        let height = self.bar.config.height;
        let Some(open) = self.notes.open.as_ref() else { return false };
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
            PointerEventKind::Leave { .. } => {
                self.wheel.stop();
                if let Some(open) = self.notes.open.as_mut() {
                    open.dragging = false;
                }
            }
            PointerEventKind::Release { button, .. } if button::button(*button) == Some(Button::Left) => {
                if let Some(open) = self.notes.open.as_mut() {
                    open.dragging = false;
                }
            }
            PointerEventKind::Press { .. } if !on_box => self.notes_close(CloseReason::ClickOutside),
            PointerEventKind::Press { button, .. } => {
                let advance = self.fonts.advance(scale);
                let frame = self.fonts.frame(scale);
                let shift = self.popup.keyboard().mods().shift;
                let ctrl = self.popup.keyboard().mods().ctrl;
                let now = Instant::now();
                let outcome = match (self.notes.open.as_mut(), button::button(*button)) {
                    (Some(open), Some(Button::Left)) => {
                        let cell = notes_hit_cell(ev.position, scale, advance, height * scale as u32, &frame, &open.layout, open.size);
                        match cell {
                            // The title row holds the tabs in compact mode (and sidebar search in notebook mode).
                            Some((column, view::TITLE_ROW)) => {
                                open.dragging = false;
                                open.last_click = None;
                                if let Some(index) = view::tab_hit(&open.model, &open.layout, &open.tabs, column) {
                                    u8::try_from(index + 1).ok().map_or(NotesOutcome::Nothing, |n| NotesOutcome::Tabs(TabMove::Jump(n)))
                                } else if matches!(
                                    view::sidebar_hit(&open.model, &open.layout, &open.tabs, column, view::TITLE_ROW),
                                    Some(SidebarHit::Search)
                                ) {
                                    open.model.palette = None;
                                    open.model.sidebar.focused = true;
                                    NotesOutcome::Redraw
                                } else {
                                    NotesOutcome::Nothing
                                }
                            }
                            Some((column, row)) if open.layout.sidebar_columns > 0 && column < open.layout.text_left.saturating_sub(1) => {
                                open.dragging = false;
                                open.last_click = None;
                                match view::sidebar_hit(&open.model, &open.layout, &open.tabs, column, row) {
                                    Some(SidebarHit::Search) => {
                                        open.model.palette = None;
                                        open.model.sidebar.focused = true;
                                        NotesOutcome::Redraw
                                    }
                                    Some(SidebarHit::Filter(filter)) => {
                                        open.model.palette = None;
                                        open.model.sidebar.filter = filter;
                                        open.model.sidebar.selected = 0;
                                        NotesOutcome::Redraw
                                    }
                                    Some(SidebarHit::Note(idx)) => {
                                        open.model.palette = None;
                                        open.model.sidebar.focused = false;
                                        NotesOutcome::Tabs(TabMove::Select(idx))
                                    }
                                    None => NotesOutcome::Nothing,
                                }
                            }
                            _ => {
                                let hit = cell.and_then(|(column, row)| view::hit(&open.layout, column, row));
                                text_click(open, hit, shift, ctrl, now)
                            }
                        }
                    }
                    _ => NotesOutcome::Nothing,
                };
                // A click can tick a box: that edit starts the save clock like a typed one.
                if let Some(open) = self.notes.open.as_mut() {
                    open.stamp_dirty();
                }
                self.notes.sync_timer(self.loop_handle.as_ref());
                self.notes_outcome(outcome);
            }
            PointerEventKind::Motion { .. } if on_box => {
                let dragging = self.notes.open.as_ref().is_some_and(|o| o.dragging);
                if dragging {
                    let advance = self.fonts.advance(scale);
                    let frame = self.fonts.frame(scale);
                    let outcome = match self.notes.open.as_mut() {
                        Some(open) => {
                            let cell = notes_hit_cell(ev.position, scale, advance, height * scale as u32, &frame, &open.layout, open.size);
                            match cell.and_then(|(column, row)| view::hit(&open.layout, column, row)) {
                                Some((row, column)) => open.model.drag_to(row, column),
                                None => NotesOutcome::Nothing,
                            }
                        }
                        None => NotesOutcome::Nothing,
                    };
                    self.notes_outcome(outcome);
                }
            }
            PointerEventKind::Axis { vertical, .. } if on_box => {
                if let Some(b) = self.wheel.add(vertical.absolute, vertical.discrete, vertical.value120) {
                    let rows = if b == Button::WheelUp { -WHEEL_ROWS } else { WHEEL_ROWS };
                    let outcome = self.notes.open.as_mut().map_or(NotesOutcome::Nothing, |o| o.model.scroll(rows));
                    self.notes_outcome(outcome);
                }
                if vertical.stop {
                    self.wheel.stop();
                }
            }
            _ => {}
        }
        true
    }

    /// The compositor closed a pad surface (the caller checked `NotesApp::owns_surface`).
    pub(crate) fn notes_layer_closed(&mut self, surface: &wl_surface::WlSurface) -> bool {
        let Some(open) = self.notes.open.as_mut() else { return false };
        if open.box_layer.wl_surface() == surface {
            self.notes_close(CloseReason::OutputGone);
            return true;
        }
        let before = open.scrims.len();
        open.scrims.retain(|s| s.layer.wl_surface() != surface);
        open.scrims.len() != before
    }

    /// An output went away: the box's → close; another one → its scrim only.
    pub(crate) fn notes_output_gone(&mut self, output: &wl_output::WlOutput) {
        let Some(open) = self.notes.open.as_mut() else { return };
        if open.output.as_ref() == Some(output) {
            self.notes_close(CloseReason::OutputGone);
        } else {
            open.scrims.retain(|s| s.output != *output);
        }
    }
}

/// A left press on the text at `hit` (a `view::hit` cell, None off the text): a second press on
/// the same spot within `MULTI_CLICK` selects the word, a third the line, then it starts over; a
/// single press (or Shift, which extends) places the cursor and may start a drag. The text takes
/// the focus back from the sidebar and the palette, and Ctrl on a `[[link]]` follows it.
fn text_click(open: &mut OpenNotes, hit: Option<(usize, u16)>, shift: bool, ctrl: bool, now: Instant) -> NotesOutcome {
    let Some((row, column)) = hit else {
        open.dragging = false;
        return NotesOutcome::Nothing;
    };
    open.model.sidebar.focused = false;
    open.model.palette = None;
    if ctrl && let Some(target) = open.model.wiki_link_at_cell(row, column) {
        open.dragging = false;
        open.last_click = None;
        return NotesOutcome::FollowLink(target);
    }
    let count = match open.last_click {
        Some((t, (r, c), n)) if !shift && now.saturating_duration_since(t) <= MULTI_CLICK && r == row && c.abs_diff(column) <= 1 => {
            if n >= 3 { 1 } else { n + 1 }
        }
        _ => 1,
    };
    open.last_click = Some((now, (row, column), count));
    match count {
        2 => {
            open.dragging = false;
            open.model.select_word_at(row, column)
        }
        3 => {
            open.dragging = false;
            open.model.select_line_at(row)
        }
        _ => {
            let (out, drag) = open.model.click_at(row, column, shift);
            open.dragging = drag;
            out
        }
    }
}

/// The box's shared-memory pool; None (logged, the memory given back) when there is none.
fn notes_pool(shm: &Shm, size: (u32, u32), scale: i32, outputs: usize) -> Option<SlotPool> {
    match SlotPool::new(notes_pool_bytes(size, scale, outputs).max(4096), shm) {
        Ok(p) => Some(p),
        Err(e) => {
            log(&format!("notes: no shared buffer ({word}), not opened", word = alpheus_base::log::error_word(&e)));
            alpheus_paint::memory::release_memory();
            None
        }
    }
}

/// The box's layout and size on an output of `output_size` at `scale`.
fn notes_geometry(fonts: &mut Fonts, height: u32, scale: i32, output_size: (u32, u32)) -> (NotesLayout, (u32, u32)) {
    let row_height = height * scale as u32;
    let advance = fonts.advance(scale);
    let (columns, rows) = output_cells(output_size.0, output_size.1, advance, row_height, scale);
    let layout = view::layout(columns, rows);
    let size = notes_layout_size(&layout, advance, row_height, scale, &fonts.frame(scale));
    (layout, size)
}

/// The output the box opens on (the focused one by name among the bar's outputs, else the
/// first), its name when it was found, its scale and its logical size.
fn notes_target_output(app: &App) -> (Option<wl_output::WlOutput>, Option<String>, i32, (u32, u32)) {
    let wanted = match &app.bar.compositor {
        Feed::Ready(c) => c.focused_output().map(str::to_owned),
        _ => None,
    };
    let named =
        wanted.as_deref().and_then(|n| app.outputs.outputs().find(|o| app.outputs.info(o).and_then(|i| i.name).as_deref() == Some(n)));
    let output_name = named.as_ref().and(wanted);
    let info = named.clone().or_else(|| app.outputs.outputs().next()).and_then(|o| app.outputs.info(&o));
    let scale = info.as_ref().map_or(1, |i| i.scale_factor).max(1);
    let output_size = info.as_ref().and_then(|i| i.logical_size).map_or(FALLBACK_OUTPUT_SIZE, |(w, h)| (w.max(1) as u32, h.max(1) as u32));
    (named, output_name, scale, output_size)
}

impl NotesApp {
    /// Whether `surface` is the open pad's box or one of its scrims: checked outside any guard.
    pub(crate) fn owns_surface(&self, surface: &wl_surface::WlSurface) -> bool {
        let Some(open) = self.open.as_ref() else { return false };
        let is_box = open.box_layer.wl_surface() == surface;
        let is_scrim = open.scrims.iter().any(|s| s.layer.wl_surface() == surface);
        owns_surface(true, is_box, is_scrim)
    }

    /// Once per pass of the loop: a draw that waited for a buffer is done once one is free.
    pub(crate) fn after_dispatch(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if self.open.as_ref().is_some_and(|o| o.waiting && any_buffer_free(&o.buffers)) {
            self.draw(fonts, roles, height);
        }
    }

    /// The box redrawn even if its rows did not change (a new theme).
    pub(crate) fn repaint(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if let Some(open) = self.open.as_mut() {
            open.fit_model();
            open.last = None;
        }
        self.draw(fonts, roles, height);
    }

    fn draw(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        let Some(open) = self.open.as_mut() else { return };
        if !open.configured {
            return;
        }
        let e = open.scale.max(1);
        let row_height = height * e as u32;
        if open.layout.sidebar_columns > 0 {
            open.sync_current_meta();
        }
        let rows = view::render_with_privacy(&open.model, &open.layout, &open.tabs, open.sharing);
        if open.last.as_ref() == Some(&rows) {
            open.waiting = false;
            return;
        }
        let (w, h) = (open.size.0 * e as u32, open.size.1 * e as u32);
        let OpenNotes { buffers, pool, box_layer, waiting, .. } = open;
        let used = match pick_buffer_or_wait(buffers, pool, w, h) {
            Pick::Buffer(i) => i,
            Pick::Wait => {
                *waiting = true;
                return;
            }
            Pick::Failed => return,
        };
        *waiting = false;
        let Some((buffer, _, _)) = buffers.get(used) else { return };
        let Some(px) = buffer.canvas(pool) else {
            log(&format!("notes buffer {w}×{h}: unexpectedly busy"));
            return;
        };
        fonts.paint_boxed(&rows, roles, px, w, h, row_height, e, FrameInk::Border);
        let surface = box_layer.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffer.attach_to(surface).is_err() {
            return;
        }
        box_layer.commit();
        open.last = Some(rows);
        if !open.shown_logged {
            open.shown_logged = true;
            let place = open.output_name.as_deref().unwrap_or("the compositor's choice of output");
            log(&format!("notes shown on {place} ({w}×{h} px) in {} µs", open.requested_at.elapsed().as_micros()));
        }
    }

    /// After a scale change or sidebar toggle: the layout recomputed, the box resized if needed.
    pub(super) fn resize(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        let Some(open) = self.open.as_mut() else { return };
        let e = open.scale.max(1);
        let frame = fonts.frame(e);
        let (layout, wanted) = notes_resized_layout_for(
            open.imposed_size,
            open.output_size,
            fonts.advance(e),
            height * e as u32,
            e,
            &frame,
            open.model.sidebar.open,
        );
        open.layout = layout;
        open.fit_model();
        match plan_redraw(open.size, wanted, open.configured) {
            Redraw::Wait => {}
            Redraw::Resize(w, h) => {
                open.size = (w, h);
                open.box_layer.set_size(w, h);
                open.box_layer.commit();
                open.last = None;
            }
            Redraw::Draw => self.draw(fonts, roles, height),
        }
    }

    /// A configure for a pad surface (the caller checked `owns_surface`).
    pub(crate) fn configured(
        &mut self,
        surface: &wl_surface::WlSurface,
        size: (u32, u32),
        fonts: &mut Fonts,
        roles: &Roles,
        height: u32,
    ) -> bool {
        let Some(open) = self.open.as_mut() else { return false };
        if open.box_layer.wl_surface() == surface {
            if let Some(imposed) = plan_configure(open.size, size) {
                // The compositor chose another size: obeyed, the layout refitted inside.
                let e = open.scale.max(1);
                let frame = fonts.frame(e);
                open.layout = notes_layout_within_for(imposed, fonts.advance(e), height * e as u32, e, &frame, open.model.sidebar.open);
                open.fit_model();
                open.size = imposed;
                open.imposed_size = Some(imposed);
            }
            open.configured = true;
            open.last = None;
            self.draw(fonts, roles, height);
            return true;
        }
        let OpenNotes { scrims, pool, .. } = open;
        let Some(s) = scrims.iter_mut().find(|s| s.layer.wl_surface() == surface) else { return false };
        if let Err(e) = s.show(pool, size) {
            log(&format!("scrim buffer: {word}", word = alpheus_base::log::error_word(&e)));
        }
        true
    }

    /// Scale change of the box (the caller looked the surface up).
    pub(crate) fn rescale(&mut self, surface: &wl_surface::WlSurface, factor: i32, fonts: &mut Fonts, roles: &Roles, height: u32) -> bool {
        let Some(open) = self.open.as_mut() else { return false };
        if open.box_layer.wl_surface() != surface {
            return false;
        }
        if open.scale != factor {
            open.scale = factor;
            open.last = None;
            self.resize(fonts, roles, height);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame as the workstation's font measures it at scale 1 (8.25 px cells, 22 px rows).
    fn frame1() -> Frame {
        Frame { side: 4, top: 7, bottom: 6, stroke: 1, radius: 6 }
    }

    #[test]
    fn notes_layout_within_fits_an_imposed_size() {
        let full = view::layout(232, 49);
        let size = notes_layout_size(&full, 8.25, 22, 1, &frame1());
        assert_eq!(notes_layout_within(size, 8.25, 22, 1, &frame1()), full, "its own size gives the same layout back");
        for imposed in [(400, 250), (300, 180), (495, 330)] {
            let b = notes_layout_within(imposed, 8.25, 22, 1, &frame1());
            let (w, h) = notes_layout_size(&b, 8.25, 22, 1, &frame1());
            assert!(w <= imposed.0 && h <= imposed.1, "never past {imposed:?}: {w} × {h}");
            assert!(b.text_rows >= view::MIN_TEXT_ROWS);
        }
        // Too small for the minimum: the minimum still (the compositor clips it).
        let tiny = notes_layout_within((300, 160), 8.25, 22, 1, &frame1());
        assert_eq!(tiny.text_rows, view::MIN_TEXT_ROWS, "at least {} text rows", view::MIN_TEXT_ROWS);
    }

    #[test]
    fn the_pool_carries_two_frames() {
        assert_eq!(notes_pool_bytes((100, 50), 1, 0), pool_size(100 * 50 * 4, 0));
        assert_eq!(notes_pool_bytes((100, 50), 2, 3), pool_size(200 * 100 * 4, 3), "physical pixels, a scrim share per output");
        assert_eq!(notes_pool_bytes((100, 50), 2, 3), 2 * 80_000 + 192);
    }

    #[test]
    fn a_scale_change_keeps_a_compositor_imposed_size_untouched() {
        // Without an imposed size: the whole output.
        let (free, free_size) = notes_resized_layout(None, (1920, 1080), 8.25, 22, 1, &frame1());
        assert_eq!(free, view::layout(232, 49));
        assert_eq!(free_size, notes_layout_size(&free, 8.25, 22, 1, &frame1()), "no constraint: sized from the output alone");
        // With one: the imposed logical size wins, whatever the output is.
        let (within, wanted) = notes_resized_layout(Some((400, 250)), (1920, 1080), 8.25, 22, 1, &frame1());
        assert_eq!(wanted, (400, 250), "the compositor's own size, unaffected by the output");
        assert_eq!(within, notes_layout_within((400, 250), 8.25, 22, 1, &frame1()), "the same refit a configure uses");
        assert_ne!(within, free);
    }

    #[test]
    fn a_press_maps_to_the_text_cells() {
        let full = view::layout(232, 49);
        let size = notes_layout_size(&full, 8.25, 22, 1, &frame1());
        let hit = |x: f64, y: f64| notes_hit_cell((x, y), 1, 8.25, 22, &frame1(), &full, size);
        // The first cell inside the frame is the layout's (1, 1): the ring is the frame.
        assert_eq!(hit(4.5, 7.5), Some((1, 1)));
        // Third text row (ring row 5), sixth text column (ring column 7).
        let on_text = hit(4.0 + 8.25 * 6.5, 7.0 + 22.0 * 4.5).and_then(|(c, r)| view::hit(&full, c, r));
        assert_eq!(on_text, Some((2, 5)));
        assert_eq!(hit(1.0, 1.0), None, "the frame's margin");
    }
}
