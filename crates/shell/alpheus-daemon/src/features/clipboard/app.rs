//! The clipboard history on `App` (docs/features/clipboard.md).
//!
//! It holds the control, the history, the read deadline and the episode flags. Logs fixed words
//! only: never a text, a length, a type or a count.

use crate::features::clipboard::control::{self, Offer};
use crate::features::clipboard::destroy::DestroyOnDrop;
use crate::features::clipboard::device::{ClipMove, DataDevice, clipboard_move, read_deadline};
use crate::features::clipboard::history_edit::{apply_edit, copy_entry, verb_reply};
use crate::features::clipboard::reading::{Reading, is_current, read_once};
use crate::wayland::App;
use crate::wayland::binder::Binder;
use alpheus_base::log::write as log;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_launcher::state::ClipEdit;
use alpheus_launcher_kit::clipboard::history::History;
use alpheus_launcher_kit::clipboard::offer::password_quiet::PasswordQuiet;
use alpheus_launcher_kit::clipboard::offer::step::Step;
use alpheus_launcher_kit::clipboard::offer::verdict::{Verdict, verdict};
use smithay_client_toolkit::reexports::calloop::PostAction;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::backend::ObjectId;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::registry::ProvidesRegistryState;
use std::io::{ErrorKind, Read};
use std::os::fd::OwnedFd;
use std::time::Instant;

pub(crate) struct ClipboardApp {
    pub(crate) device: DataDevice,
    pub(crate) history: History,
    timed_out_logged: bool,
    failed_logged: bool,
    /// Nothing is stored while an alpheus `--password` prompt is open, or for 5 s after it.
    pub(crate) quiet: PasswordQuiet,
}

pub(crate) const NOT_AVAILABLE: &str = "the clipboard is not available";

/// A read stored a text: the error episodes end. A refused read (oversize, blank, not UTF-8)
/// proves nothing about the pipe, so it leaves them standing.
pub(crate) fn episodes_end(stored: bool, timed_out_logged: &mut bool, failed_logged: &mut bool) {
    if stored {
        *timed_out_logged = false;
        *failed_logged = false;
    }
}

/// Why a verb cannot be served: the history is off (`[clipboard] enabled`), or on without a
/// data-control protocol. Nothing else tells the two apart: no extra field.
pub(crate) fn availability(enabled: bool, bound: bool) -> Result<(), &'static str> {
    match (enabled, bound) {
        (false, _) => Err("the clipboard history is off ([clipboard] enabled in bar.toml)"),
        (true, false) => Err("the compositor offers no clipboard protocol (data-control)"),
        (true, true) => Ok(()),
    }
}

impl ClipboardApp {
    /// The device bound, the history empty; None without a data-control protocol. Called only while
    /// `[clipboard] enabled` is on: off, nothing is bound and nothing allocated.
    pub(crate) fn bind(globals: &impl Binder, qh: &QueueHandle<App>) -> Option<ClipboardApp> {
        Some(ClipboardApp {
            device: DataDevice::bind(globals, qh)?,
            history: History::default(),
            timed_out_logged: false,
            failed_logged: false,
            quiet: PasswordQuiet::default(),
        })
    }

    /// An alpheus `--password` prompt opened: nothing is stored until 5 s after it closes.
    pub(crate) fn password_opened(&mut self) {
        self.quiet.opened();
    }

    pub(crate) fn password_closed(&mut self) {
        self.quiet.closed(Instant::now());
    }

    /// After a panic the model is never read again: close the quiet state if any prompt was open.
    pub(crate) fn password_closed_if_open(&mut self) {
        self.quiet.closed_if_open(Instant::now());
    }

    /// The history's rows for a launcher open: a snapshot (previews only).
    pub(crate) fn rows(&self) -> Vec<alpheus_launcher_kit::clipboard::history::clip_row::ClipRow> {
        self.history.rows()
    }

    /// The text of history entry `id`, when still present (never logged).
    pub(crate) fn text_of(&self, id: u64) -> Option<String> {
        self.history.text_of(id).map(str::to_owned)
    }

    /// Enter on a history entry: it goes to the front and becomes the clipboard again, from the
    /// daemon's own source (its marker keeps the copy from being read back).
    pub(crate) fn copy(&mut self, qh: &QueueHandle<App>, id: u64) -> Result<(), String> {
        copy_entry(&mut self.history, id, |text| self.device.control.own_selection(text, qh))
    }

    /// The launcher's pin, delete or clear, applied to the history (ids only, nothing logged but a
    /// fixed word for a clear).
    pub(crate) fn edit(&mut self, edit: &ClipEdit) {
        if apply_edit(&mut self.history, edit) {
            log("clipboard: history cleared (row)");
            // The cleared entries' pages go back to the system (glibc keeps freed ones otherwise).
            alpheus_paint::memory::release_memory();
        }
    }

    /// A paste of the own source: its text goes out on `fd` (closed on return, or at once when the
    /// source is not the current own one).
    pub(crate) fn source_send(&self, id: &ObjectId, mime: &str, fd: OwnedFd) {
        if let Some(own) = self.device.control.own.as_ref().filter(|o| o.is(id)) {
            own.send(mime, fd);
        }
    }

    /// The compositor replaced our selection: the own source is destroyed and its text wiped.
    pub(crate) fn source_cancelled(&mut self, id: &ObjectId) {
        if self.device.control.own.as_ref().is_some_and(|o| o.is(id)) {
            self.device.control.own = None;
        }
    }
}

/// The start line: the protocol bound, or why there is no history. `enabled`: `[clipboard] enabled`.
pub(crate) fn start_line(clipboard: Option<&ClipboardApp>, enabled: bool) {
    match clipboard {
        Some(c) if c.device.is_ext() => log("clipboard: ext-data-control-v1"),
        Some(_) => log("clipboard: wlr-data-control-unstable-v1"),
        None if enabled => log("clipboard: the compositor offers no data-control protocol; no history"),
        None => {}
    }
}

/// `alpheus-launch --clipboard-clear`, answered before the launcher's guard: off or unbound is
/// an error, else the unpinned entries go.
pub(crate) fn clear_verb(enabled: bool, clipboard: Option<&mut ClipboardApp>, request: &Request) -> Reply {
    let (reply, cleared) = verb_reply(enabled, clipboard.map(|c| &mut c.history), request);
    if cleared {
        log("clipboard: history cleared (verb)");
        alpheus_paint::memory::release_memory();
    }
    reply
}

/// The deadline fired: the history's read ran out.
fn clipboard_deadline(app: &mut App, _: Instant) {
    if let Some(c) = app.clipboard.as_mut() {
        c.device.fired();
    }
    app.clipboard_guarded("deadline", |app| {
        app.clipboard_stop_read();
        if let Some(c) = app.clipboard.as_mut()
            && !c.timed_out_logged
        {
            c.timed_out_logged = true;
            log("clipboard: a read timed out");
        }
        app.clipboard_timer_sync();
    });
}

impl App {
    /// Runs a clipboard entry point; a panic is logged as a fixed word (never its message, which
    /// can embed a copy), any pending read dropped, the bar goes on.
    pub(crate) fn clipboard_guarded<R>(&mut self, what: &str, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        if let Ok(r) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self))) {
            Some(r)
        } else {
            log(&format!("clipboard error in {what}"));
            self.clipboard_stop_read();
            self.clipboard_timer_sync();
            None
        }
    }

    /// A new selection (or none): a newer one drops the previous read, then its offer is read or destroyed.
    pub(crate) fn clipboard_selection(&mut self, offer: Option<Offer>) {
        let mut offer = offer;
        self.clipboard_guarded("selection", |app| app.clipboard_selection_inner(&mut offer));
        // A panic left the offer unconsumed: it is destroyed all the same.
        if let Some(offer) = offer {
            offer.destroy();
        }
    }

    /// Takes the offer out of `slot` once it is consumed (read, or destroyed).
    fn clipboard_selection_inner(&mut self, slot: &mut Option<Offer>) {
        // No selection only clears the current one: a read in flight is kept (an app that copies
        // then quits sends it right after), and the deadline bounds it. Only a newer one drops it.
        let Some(offer) = slot.take() else { return };
        // From here a panic still destroys the offer (the guard), unless it was handed on.
        let mut guard = DestroyOnDrop::new(offer);
        self.clipboard_stop_read();
        let Some(c) = self.clipboard.as_ref() else { return };
        let quiet = c.quiet.active(Instant::now());
        let types = guard.0.as_ref().map(Offer::mime_types).unwrap_or_default();
        if let Verdict::Read(mime) = verdict(types.iter().map(String::as_str), quiet)
            && let Some(offer) = guard.consume()
        {
            control::start_read(self, offer, mime);
        }
        // A skipped offer is destroyed as the guard goes.
        self.clipboard_timer_sync();
    }

    /// One wake-up of the pipe: more data, or the end of the read.
    pub(crate) fn clipboard_read_wake(&mut self, generation: u64, file: &mut impl Read) -> PostAction {
        let current = self.clipboard.as_ref().and_then(|c| c.device.control.reading.get()).map(|r| r.generation);
        // A source that is no longer the pending read never touches its bytes.
        let Some(reading) =
            self.clipboard.as_mut().and_then(|c| c.device.control.reading.get_mut()).filter(|_| is_current(current, generation))
        else {
            return PostAction::Remove;
        };
        match read_once(file, &mut reading.buffer) {
            Step::Continue => PostAction::Continue,
            Step::Stop => {
                self.clipboard_finish_read(Ok(()));
                PostAction::Remove
            }
            Step::Failed(kind) => {
                self.clipboard_finish_read(Err(kind));
                PostAction::Remove
            }
        }
    }

    /// The read ended by itself (the loop removes its source on return).
    fn clipboard_finish_read(&mut self, outcome: Result<(), ErrorKind>) {
        let Some(reading) = self.clipboard.as_mut().and_then(|c| c.device.control.reading.take()) else { return };
        let Reading { buffer, .. } = reading;
        let text = match outcome {
            Ok(()) => buffer.finish(),
            Err(_) => None,
        };
        self.clipboard_read_done(outcome.map(|()| text));
    }

    /// A read's result: the text goes into the history; an error is logged once per episode.
    pub(crate) fn clipboard_read_done(&mut self, outcome: Result<Option<String>, ErrorKind>) {
        if let Some(c) = self.clipboard.as_mut() {
            match outcome {
                Ok(text) => {
                    episodes_end(text.is_some(), &mut c.timed_out_logged, &mut c.failed_logged);
                    if let Some(text) = text {
                        c.history.push(text);
                    }
                }
                Err(kind) => {
                    if !c.failed_logged {
                        c.failed_logged = true;
                        log(&format!("clipboard: a read failed ({kind:?})"));
                    }
                }
            }
        }
        self.clipboard_timer_sync();
    }

    /// Drops the pending read: its source leaves the loop and its bytes are zeroed.
    pub(crate) fn clipboard_stop_read(&mut self) {
        let Some(reading) = self.clipboard.as_mut().and_then(|c| c.device.control.reading.take()) else { return };
        if let Some(handle) = self.loop_handle.as_ref() {
            handle.remove(reading.token);
        }
    }

    /// The deadline exists only while a read is pending.
    pub(crate) fn clipboard_timer_sync(&mut self) {
        let Some(c) = self.clipboard.as_mut() else { return };
        let deadline = read_deadline(c.device.control.reading.get().map(|r| r.started));
        c.device.sync_timer(self.loop_handle.as_ref(), deadline, clipboard_deadline);
    }

    /// Why the verbs and the launcher's `"` rows cannot be served (the history off, or no protocol).
    pub(crate) fn clipboard_availability(&self) -> Result<(), &'static str> {
        availability(self.bar.config.clipboard.enabled, self.clipboard.is_some())
    }

    /// The tracked seat appeared, or went: the device follows it.
    pub(crate) fn clipboard_seat(&mut self, qh: &QueueHandle<App>) {
        let seat = self.seat.clone();
        let Some(c) = self.clipboard.as_mut() else { return };
        if c.device.follow(seat.as_ref(), qh) {
            self.clipboard_stop_read();
            self.clipboard_timer_sync();
        }
    }

    /// At start: a seat that exists already gets the device even if it has no capability yet (a
    /// compositor with no input device announces none), as data-control needs no focus nor
    /// capability. `new_seat` and `new_capability` do the same for a seat that appears later.
    pub(crate) fn clipboard_attach_at_start(&mut self) {
        self.clipboard_attach_any(None);
    }

    /// Attaches to the tracked seat, else to any seat but `gone`, recording it as `new_seat`
    /// does (`remove_seat` compares against `self.seat`). Nothing happens with the history off.
    fn clipboard_attach_any(&mut self, gone: Option<&WlSeat>) {
        if self.clipboard.is_none() {
            return;
        }
        let Some(seat) = self.seat.clone().or_else(|| self.seats.seats().find(|s| Some(s) != gone)) else { return };
        if self.seat.is_none() {
            self.seat = Some(seat.clone());
        }
        let qh = self.qh.clone();
        let Some(c) = self.clipboard.as_mut() else { return };
        c.device.attach(&seat, &qh);
    }

    /// The tracked seat `gone` was removed: the device follows another seat if one is left.
    pub(crate) fn clipboard_seat_removed(&mut self, gone: &WlSeat) {
        self.clipboard_attach_any(Some(gone));
    }

    /// The compositor finished the device: one line, then one new device (not a loop if it keeps
    /// finishing: the next one waits for a seat event).
    pub(crate) fn clipboard_device_finished(&mut self) {
        self.clipboard_stop_read();
        let mut again = false;
        if let Some(c) = self.clipboard.as_mut() {
            again = c.device.finished();
            log("clipboard: the data device finished");
        }
        if again {
            self.clipboard_attach_any(None);
        }
        self.clipboard_timer_sync();
    }

    /// The daemon stops: the read goes and the history is wiped before the app is dropped.
    pub(crate) fn clipboard_shutdown(&mut self) {
        self.clipboard_stop_read();
        self.clipboard_timer_sync();
        if let Some(c) = self.clipboard.as_mut() {
            // Everything, pins included.
            c.history = History::default();
            c.device.shutdown();
        }
    }
}

/// `[clipboard] enabled` changed (the control center): the data-control manager is bound with an
/// empty history, or everything freed (`clipboard_move`).
pub(crate) fn clipboard_changed(app: &mut App) {
    match clipboard_move(app.clipboard.is_some(), app.bar.config.clipboard.enabled) {
        ClipMove::Keep => {}
        ClipMove::Bind => {
            let qh = app.qh.clone();
            app.clipboard = ClipboardApp::bind(&*app.registry(), &qh);
            start_line(app.clipboard.as_ref(), app.bar.config.clipboard.enabled);
            app.clipboard_attach_at_start();
        }
        ClipMove::Drop => {
            app.clipboard_shutdown();
            if let Some(c) = app.clipboard.take() {
                c.device.control.destroy_manager();
            }
            app.clipboard_timer_sync();
        }
    }
}
