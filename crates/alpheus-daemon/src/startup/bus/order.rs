//! The order of the session bus's fan-out: one constant, one test (`bus_order_is_the_documented_order`).
//!
//! Never: reorder it without writing why. A new client adds a step and a row here, never a call in
//! the middle of `bus_output`.
//!
//! See: docs/ARCHITECTURE.md ("One session bus owner"), docs/decisions.md ("One session bus, one
//! fan-out").

use alpheus_session_bus::session_bus::conn::BusOutput;

/// The order of the fan-out of a session-bus event, one `bus_output` for every client. Each
/// position says why it is there, or says it is kept as found.
///
/// - `Closed` first: it drops the connection, so every later step sees the final state (the tray
///   empty, no media, no server). The two old fan-outs disagreed (the tray's after the portal's
///   mode, the link's first); first is the one `docs/decisions.md` records ("One session bus, one
///   fan-out").
/// - `Portal`, `Media`, `Notifications`, `UserUnits`: order kept as found, reason not recorded.
/// - `Bubbles` after `Notifications`: the notification view says what to show (one sync per pass).
/// - `TrayIcons`, `MenuGone`: after the views, as found, reason not recorded.
/// - `MenuClosed` before `MenuOpen`: a menu closed and a menu opened can arrive in one batch (one
///   message ends the menu of an item, another opens the menu of a different item), and handling
///   the open first would let the close, meant for the old request, end the new one that the open
///   just put in its place.
/// - `MenuChanged`: after the open, as found, reason not recorded.
/// - `MediaPopup`, `Panel`, `Sync`: the refreshes read what the steps above stored; `Sync` last
///   arms the timer for the calls those steps may have made. Order kept as found, reason not
///   recorded.
pub(crate) const BUS_ORDER: [BusStep; 14] = [
    BusStep::Closed,
    BusStep::Portal,
    BusStep::Media,
    BusStep::Notifications,
    BusStep::UserUnits,
    BusStep::Bubbles,
    BusStep::TrayIcons,
    BusStep::MenuGone,
    BusStep::MenuClosed,
    BusStep::MenuOpen,
    BusStep::MenuChanged,
    BusStep::MediaPopup,
    BusStep::Panel,
    BusStep::Sync,
];

/// One step of the fan-out. The order is `BUS_ORDER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BusStep {
    /// The bus closed: drop the connection, log which clients lost it.
    Closed,
    Portal,
    Media,
    Notifications,
    UserUnits,
    Bubbles,
    /// The tray's icons rebuilt (also when the bus closed, to empty them).
    TrayIcons,
    /// The menu's session went with the bus.
    MenuGone,
    MenuClosed,
    MenuOpen,
    MenuChanged,
    MediaPopup,
    Panel,
    /// The timer, the idle callbacks and the tray's frame request.
    Sync,
}

impl BusStep {
    /// Whether `out` asks for this step. `menu_open` is whether a menu request is pending (the
    /// wiring's fact, not the bus's).
    pub(super) fn wanted(self, out: &BusOutput, menu_open: bool) -> bool {
        match self {
            BusStep::Closed => out.bus_closed,
            BusStep::Portal => out.appearance.is_some(),
            BusStep::Media => out.media.is_some(),
            BusStep::Notifications => out.notifications.is_some(),
            BusStep::UserUnits => out.user_units.is_some(),
            BusStep::Bubbles => out.bubbles,
            BusStep::TrayIcons => out.redraw || out.bus_closed,
            BusStep::MenuGone => out.bus_closed && menu_open,
            BusStep::MenuClosed => out.close_menu && menu_open,
            BusStep::MenuOpen => out.open_menu.is_some(),
            BusStep::MenuChanged => out.menu_changed,
            BusStep::MediaPopup | BusStep::Panel | BusStep::Sync => true,
        }
    }
}
