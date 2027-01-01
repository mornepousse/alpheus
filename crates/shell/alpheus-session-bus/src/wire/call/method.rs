//! `Method`, the name of a call the allowlist holds.

use crate::wire::call::{DBUS, PROPERTIES};
use crate::wire::names::{ITEM_INTERFACE, MENU_INTERFACE, MPRIS_PLAYER_INTERFACE, SETTINGS_INTERFACE, SYSTEMD_MANAGER, WATCHER_INTERFACE};

/// The call allowlist: nothing else can be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Activate,
    SecondaryActivate,
    ContextMenu,
    Scroll,
    AboutToShow,
    GetLayout,
    Event,
    RequestName,
    GetNameOwner,
    GetConnectionUnixProcessID,
    ListNames,
    AddMatch,
    RemoveMatch,
    RegisterStatusNotifierHost,
    /// The portal's color-scheme.
    ReadOne,
    /// A player's Player properties, at once.
    GetAll,
    /// The media controls, sent without a reply.
    PlayPause,
    Pause,
    Play,
    Next,
    Previous,
    /// Relative seek in microseconds (`Seek(i64)`), sent without a reply when `CanSeek` is true.
    Seek,
    /// The user manager's `Subscribe` (the one systemd call: it makes the Manager send its changes).
    Subscribe,
}

impl Method {
    pub const ALL: [Method; 24] = [
        Method::Get,
        Method::Activate,
        Method::SecondaryActivate,
        Method::ContextMenu,
        Method::Scroll,
        Method::AboutToShow,
        Method::GetLayout,
        Method::Event,
        Method::RequestName,
        Method::GetNameOwner,
        Method::GetConnectionUnixProcessID,
        Method::ListNames,
        Method::AddMatch,
        Method::RemoveMatch,
        Method::RegisterStatusNotifierHost,
        Method::ReadOne,
        Method::GetAll,
        Method::PlayPause,
        Method::Pause,
        Method::Play,
        Method::Next,
        Method::Previous,
        Method::Seek,
        Method::Subscribe,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Method::Get => "Get",
            Method::Activate => "Activate",
            Method::SecondaryActivate => "SecondaryActivate",
            Method::ContextMenu => "ContextMenu",
            Method::Scroll => "Scroll",
            Method::AboutToShow => "AboutToShow",
            Method::GetLayout => "GetLayout",
            Method::Event => "Event",
            Method::RequestName => "RequestName",
            Method::GetNameOwner => "GetNameOwner",
            Method::GetConnectionUnixProcessID => "GetConnectionUnixProcessID",
            Method::ListNames => "ListNames",
            Method::AddMatch => "AddMatch",
            Method::RemoveMatch => "RemoveMatch",
            Method::RegisterStatusNotifierHost => "RegisterStatusNotifierHost",
            Method::ReadOne => "ReadOne",
            Method::GetAll => "GetAll",
            Method::PlayPause => "PlayPause",
            Method::Pause => "Pause",
            Method::Play => "Play",
            Method::Next => "Next",
            Method::Previous => "Previous",
            Method::Seek => "Seek",
            Method::Subscribe => "Subscribe",
        }
    }

    pub fn interface(self) -> &'static str {
        match self {
            Method::Get | Method::GetAll => PROPERTIES,
            Method::Activate | Method::SecondaryActivate | Method::ContextMenu | Method::Scroll => ITEM_INTERFACE,
            Method::AboutToShow | Method::GetLayout | Method::Event => MENU_INTERFACE,
            Method::RequestName
            | Method::GetNameOwner
            | Method::GetConnectionUnixProcessID
            | Method::ListNames
            | Method::AddMatch
            | Method::RemoveMatch => DBUS,
            Method::RegisterStatusNotifierHost => WATCHER_INTERFACE,
            Method::ReadOne => SETTINGS_INTERFACE,
            Method::PlayPause | Method::Pause | Method::Play | Method::Next | Method::Previous | Method::Seek => MPRIS_PLAYER_INTERFACE,
            Method::Subscribe => SYSTEMD_MANAGER,
        }
    }
}
