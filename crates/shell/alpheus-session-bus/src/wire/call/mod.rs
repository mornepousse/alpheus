//! `Call`, one typed call of the allowlist: nothing else is ever sent to the session bus.

pub mod call_error;
pub mod call_id;
pub mod method;
pub mod property;

use crate::wire::call::method::Method;
use crate::wire::call::property::Property;
use crate::wire::names::{MPRIS_PATH, PORTAL_NAME, PORTAL_PATH, PROPERTIES_INTERFACE, SYSTEMD_PATH, WATCHER_PATH};
use alpheus_sources::session::tray::orientation::Orientation;
use alpheus_sources_dbus::wire::names::BUS_DRIVER;
use alpheus_vocab::media::control::Control;

pub(in crate::wire) const DBUS: &str = BUS_DRIVER;
pub(in crate::wire) const DBUS_PATH: &str = "/org/freedesktop/DBus";
pub(in crate::wire) const PROPERTIES: &str = PROPERTIES_INTERFACE;

/// The dbusmenu properties `GetLayout` asks for (never icon-name/icon-data).
pub const MENU_PROPERTIES: [&str; 7] = ["type", "label", "enabled", "visible", "toggle-type", "toggle-state", "children-display"];

/// One call, with its typed arguments. `destination` is always a unique name (":1.N").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Get {
        destination: String,
        path: String,
        property: Property,
    },
    Activate {
        destination: String,
        path: String,
        x: i32,
        y: i32,
    },
    SecondaryActivate {
        destination: String,
        path: String,
        x: i32,
        y: i32,
    },
    ContextMenu {
        destination: String,
        path: String,
        x: i32,
        y: i32,
    },
    Scroll {
        destination: String,
        path: String,
        delta: i32,
        orientation: Orientation,
    },
    AboutToShow {
        destination: String,
        path: String,
        id: i32,
    },
    /// Depth 1 and the fixed MENU_PROPERTIES.
    GetLayout {
        destination: String,
        path: String,
        parent: i32,
    },
    /// `Event(id, "clicked", v(i32 0), timestamp)`.
    Event {
        destination: String,
        path: String,
        id: i32,
        timestamp: u32,
    },
    /// org.kde.StatusNotifierWatcher with DO_NOT_QUEUE.
    RequestName,
    /// `RequestName(NOTIFICATIONS_NAME, 0)`: queued behind any owner.
    RequestNotifications,
    GetNameOwner {
        name: String,
    },
    GetConnectionUnixProcessID {
        name: String,
    },
    ListNames,
    AddMatch {
        rule: String,
    },
    RemoveMatch {
        rule: String,
    },
    /// On another watcher (its unique name), registering our unique name as a host.
    RegisterStatusNotifierHost {
        destination: String,
        host: String,
    },
    /// `ReadOne(APPEARANCE_NAMESPACE, COLOR_SCHEME_KEY)` on the portal: nothing else of the portal can be read.
    ReadOne,
    /// `GetAll(MPRIS_PLAYER_INTERFACE)` on a player's MPRIS object.
    PlayerGetAll {
        dest: String,
    },
    /// `Get(MPRIS_INTERFACE, "Identity")`: the player's name.
    PlayerIdentity {
        dest: String,
    },
    /// `Get(MPRIS_PLAYER_INTERFACE, "Metadata")`: re-read after it came invalidated.
    PlayerMetadata {
        dest: String,
    },
    /// `Get(MPRIS_PLAYER_INTERFACE, "Position")`: the popup's resync.
    PlayerPosition {
        dest: String,
    },
    /// PlayPause, Next or Previous, through `Outbox::send` (no reply).
    PlayerControl {
        dest: String,
        member: Control,
    },
    /// `Seek(offset_us)` on the Player interface, through `Outbox::send` (no reply).
    PlayerSeek {
        dest: String,
        offset_us: i64,
    },
    /// `Subscribe()` on the user manager (its unique name), answered: a refusal is read.
    SubscribeUnits {
        dest: String,
    },
}

impl Call {
    // one row per call: the table of the allowlist.
    #[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
    pub fn method(&self) -> Method {
        match self {
            Call::Get { .. } => Method::Get,
            Call::Activate { .. } => Method::Activate,
            Call::SecondaryActivate { .. } => Method::SecondaryActivate,
            Call::ContextMenu { .. } => Method::ContextMenu,
            Call::Scroll { .. } => Method::Scroll,
            Call::AboutToShow { .. } => Method::AboutToShow,
            Call::GetLayout { .. } => Method::GetLayout,
            Call::Event { .. } => Method::Event,
            Call::RequestName | Call::RequestNotifications => Method::RequestName,
            Call::GetNameOwner { .. } => Method::GetNameOwner,
            Call::GetConnectionUnixProcessID { .. } => Method::GetConnectionUnixProcessID,
            Call::ListNames => Method::ListNames,
            Call::AddMatch { .. } => Method::AddMatch,
            Call::RemoveMatch { .. } => Method::RemoveMatch,
            Call::RegisterStatusNotifierHost { .. } => Method::RegisterStatusNotifierHost,
            Call::ReadOne => Method::ReadOne,
            Call::PlayerGetAll { .. } => Method::GetAll,
            Call::PlayerIdentity { .. } | Call::PlayerMetadata { .. } | Call::PlayerPosition { .. } => Method::Get,
            Call::PlayerControl { member: Control::PlayPause, .. } => Method::PlayPause,
            Call::PlayerControl { member: Control::Pause, .. } => Method::Pause,
            Call::PlayerControl { member: Control::Play, .. } => Method::Play,
            Call::PlayerControl { member: Control::Next, .. } => Method::Next,
            Call::PlayerControl { member: Control::Previous, .. } => Method::Previous,
            Call::PlayerSeek { .. } => Method::Seek,
            Call::SubscribeUnits { .. } => Method::Subscribe,
        }
    }

    /// Where the call goes: an application's unique name and object, or the bus driver.
    pub(in crate::wire) fn target(&self) -> (&str, &str) {
        match self {
            Call::Get { destination, path, .. }
            | Call::Activate { destination, path, .. }
            | Call::SecondaryActivate { destination, path, .. }
            | Call::ContextMenu { destination, path, .. }
            | Call::Scroll { destination, path, .. }
            | Call::AboutToShow { destination, path, .. }
            | Call::GetLayout { destination, path, .. }
            | Call::Event { destination, path, .. } => (destination, path),
            Call::RegisterStatusNotifierHost { destination, .. } => (destination, WATCHER_PATH),
            Call::ReadOne => (PORTAL_NAME, PORTAL_PATH),
            Call::PlayerGetAll { dest }
            | Call::PlayerIdentity { dest }
            | Call::PlayerMetadata { dest }
            | Call::PlayerPosition { dest }
            | Call::PlayerControl { dest, .. }
            | Call::PlayerSeek { dest, .. } => (dest, MPRIS_PATH),
            Call::SubscribeUnits { dest } => (dest, SYSTEMD_PATH),
            Call::RequestName
            | Call::RequestNotifications
            | Call::GetNameOwner { .. }
            | Call::GetConnectionUnixProcessID { .. }
            | Call::ListNames
            | Call::AddMatch { .. }
            | Call::RemoveMatch { .. } => (DBUS, DBUS_PATH),
        }
    }
}
