//! The data-control device under its own owner (docs/decisions.md, "The data-control device has one
//! owner"): the manager's bound device, the read deadline's
//! timer, the protocol bound and the `finished` flag. Nothing here knows the history. Never logs.

use crate::features::clipboard::control::{self, Control};
use crate::wayland::App;
use crate::wayland::binder::Binder;
use alpheus_launcher_kit::clipboard::offer::READ_DEADLINE;
use alpheus_surface::deadline::DeadlineTimer;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use std::time::Instant;

pub(crate) struct DataDevice {
    pub(crate) control: Control,
    /// The read deadline, armed only while a read is pending.
    timer: DeadlineTimer,
    /// Which protocol was bound: the start line's.
    protocol: &'static str,
    /// The device was re-made once after a `finished` with no seat event since (see `refinish`).
    refinished: bool,
}

/// What a change of `[clipboard] enabled` does to the device and the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClipMove {
    Keep,
    /// It was off: the data-control manager is bound, the history starts empty.
    Bind,
    /// It is off now: the device, the manager and the history go.
    Drop,
}

/// A `finished` device is made again once, then only after a seat event: a compositor that
/// finishes each new device cannot loop us. True when this `finished` may re-attach.
pub(crate) fn refinish(refinished: &mut bool) -> bool {
    !std::mem::replace(refinished, true)
}

/// The read's deadline, if a read started at `started`.
pub(crate) fn read_deadline(started: Option<Instant>) -> Option<Instant> {
    started.map(|t| t + READ_DEADLINE)
}

/// From whether the device is `bound` to what `[clipboard] enabled` asks.
pub(crate) fn clipboard_move(bound: bool, enabled: bool) -> ClipMove {
    match (bound, enabled) {
        (false, true) => ClipMove::Bind,
        (true, false) => ClipMove::Drop,
        _ => ClipMove::Keep,
    }
}

impl DataDevice {
    /// The manager bound, or None (no data-control protocol).
    pub(crate) fn bind(globals: &impl Binder, qh: &QueueHandle<App>) -> Option<DataDevice> {
        let (control, protocol) = control::bind(globals, qh)?;
        Some(DataDevice { control, timer: DeadlineTimer::new(), protocol, refinished: false })
    }

    /// Whether the protocol bound is `ext-data-control-v1` (else the wlr one).
    pub(crate) fn is_ext(&self) -> bool {
        self.protocol == control::EXT_NAME
    }

    /// The tracked seat appeared (the device follows it) or went (the device is destroyed: true).
    pub(crate) fn follow(&mut self, seat: Option<&WlSeat>, qh: &QueueHandle<App>) -> bool {
        self.refinished = false;
        match seat {
            Some(seat) => {
                self.control.attach(seat, qh);
                false
            }
            None => {
                self.control.detach();
                true
            }
        }
    }

    /// The device of `seat`, made once.
    pub(crate) fn attach(&mut self, seat: &WlSeat, qh: &QueueHandle<App>) {
        self.control.attach(seat, qh);
    }

    /// The compositor finished the device: it is destroyed. True when a new one may be made.
    pub(crate) fn finished(&mut self) -> bool {
        self.control.detach();
        refinish(&mut self.refinished)
    }

    /// The device goes (the daemon stops).
    pub(crate) fn shutdown(&mut self) {
        self.control.detach();
    }

    /// Arms the read deadline at `deadline`, or disarms it.
    pub(crate) fn sync_timer(&mut self, handle: Option<&LoopHandle<'static, App>>, deadline: Option<Instant>, fire: fn(&mut App, Instant)) {
        self.timer.sync_opt(handle, deadline, fire);
    }

    /// The deadline's callback ran: the timer's source is gone.
    pub(crate) fn fired(&mut self) {
        self.timer.fired();
    }
}
