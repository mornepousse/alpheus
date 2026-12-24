//! `Repeat`, what runs for each repeated key, and the keyboard bound with it.

use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_seat};
use smithay_client_toolkit::reexports::client::{Dispatch, QueueHandle};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardData, KeyboardError, KeyboardHandler};
use smithay_client_toolkit::seat::{Capability, SeatError, SeatState};

/// What runs for each repeated key: SCTK's own `RepeatCallback`, which it does not export.
pub type Repeat<D> = Box<dyn FnMut(&mut D, &wl_keyboard::WlKeyboard, KeyEvent) + 'static>;

/// The keyboard of `seat`, with SCTK's key repeat on `handle`'s loop (`repeat` runs for each repeated
/// key). The one place the binding call is made: the bar's popups and the launcher, and the control
/// center's surface, share it.
pub fn keyboard_with_repeat<D>(
    seats: &mut SeatState,
    qh: &QueueHandle<D>,
    seat: &wl_seat::WlSeat,
    handle: LoopHandle<'static, D>,
    repeat: Repeat<D>,
) -> Result<wl_keyboard::WlKeyboard, KeyboardError>
where
    D: Dispatch<wl_keyboard::WlKeyboard, KeyboardData<D, ()>> + KeyboardHandler + 'static,
{
    let has_keyboard = seats.info(seat).map(|info| info.has_keyboard);
    bind_if_keyboard(has_keyboard, || seats.get_keyboard_with_repeat(qh, seat, None, handle, repeat))
}

/// SCTK builds the keyboard's data (and parses the Compose table of the locale, about 1.5 ms per
/// open) before it looks at the seat's capabilities: a seat known to have no keyboard is refused
/// here, `bind` never called. What a regression costs and how it is guarded:
/// `docs/measurements.md`, "the `overlay.rs` seat pre-check".
pub(super) fn bind_if_keyboard<T>(has_keyboard: Option<bool>, bind: impl FnOnce() -> Result<T, KeyboardError>) -> Result<T, KeyboardError> {
    if has_keyboard == Some(false) {
        return Err(SeatError::UnsupportedCapability(Capability::Keyboard).into());
    }
    bind()
}
