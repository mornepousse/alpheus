//! The seat callbacks: the pointer and keyboard follow the bar's own seat, and only that one.
//!
//! Never: touch the launcher's model from here; the keyboard goes through `keyboard_acquire` and
//! `Popups::lose_keyboard`.
//! See: docs/ARCHITECTURE.md ("The core").

use smithay_client_toolkit::reexports::client::protocol::wl_seat;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::seat::pointer::ThemeSpec;
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};

use crate::wayland::app::App;
use alpheus_base::log::write as log;

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.is_none() {
            self.seat = Some(seat);
        }
        self.clipboard_seat(qh);
    }

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if self.seat.is_none() {
            self.seat = Some(seat.clone());
        }
        self.clipboard_seat(qh);
        if c == Capability::Pointer && self.pointer.is_none() {
            let surface = self.compositor.create_surface(qh);
            match self.seats.get_pointer_with_theme::<_, ()>(qh, &seat, self.shm.wl_shm(), surface, ThemeSpec::default()) {
                Ok(p) => self.pointer = Some(p),
                Err(e) => log(&format!("pointer unavailable: {word}", word = alpheus_base::log::error_word(&e))),
            }
        }
        // A keyboard appearing while the launcher or a grabbing popup is open
        // (virtual keyboard, a keyboard plugged in): bind it now. At rest:
        // nothing is bound (keyboard_acquire checks). On a multi-seat
        // session, only the seat the bar already tracks (`self.seat`) is
        // ours — a keyboard on another seat is not.
        if c == Capability::Keyboard && tracks_seat(&self.seat, &seat) {
            self.notes_attach_data_device(qh);
            self.keyboard_acquire(qh);
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Pointer {
            self.pointer = None;
        }
        // Same multi-seat check as `new_capability`: another seat losing its
        // keyboard must not forget about ours.
        if c == Capability::Keyboard && tracks_seat(&self.seat, &seat) {
            self.popup.lose_keyboard();
        }
    }

    fn remove_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if tracks_seat(&self.seat, &seat) {
            self.seat = None;
            self.clipboard_seat(qh);
            self.clipboard_seat_removed(&seat);
            // The seat itself is gone, not just one of its capabilities: any
            // keyboard bound through it (the launcher's, a grabbing popup's,
            // while open) goes with it — `remove_capability` alone never
            // fires for this case.
            self.popup.lose_keyboard();
        }
    }
}

/// Whether `seat` is the one the bar tracks (`App::seat`): the same check
/// repeated in `new_capability`, `remove_capability` and `remove_seat` — on
/// a multi-seat session, only a change on OUR seat is ours to react to, a
/// capability lost or gained on another seat is not. Generic over `PartialEq`, like `should_restore`
/// below: a `wl_seat::WlSeat` cannot be instantiated outside a real
/// connection, so this stays testable without Wayland.
pub(crate) fn tracks_seat<T: PartialEq>(tracked: &Option<T>, seat: &T) -> bool {
    tracked.as_ref() == Some(seat)
}
