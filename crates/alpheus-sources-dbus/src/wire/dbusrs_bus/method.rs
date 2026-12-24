//! `Method`, the calls the reading connection may send.

use crate::machine::units;
use crate::nm::network;
use crate::nm::wifi;
use crate::wire::names::BUS_DRIVER;
use crate::wire::names::OBJECT_MANAGER;
use crate::wire::names::PROPERTIES;
use crate::wire::names::UPOWER;

/// Every method the daemon may call: reads, and the subscription to signals (AddMatch, RemoveMatch
/// for the Wi-Fi detail's rules, systemd's `Subscribe`); `Hello` is libdbus's own, sent once when
/// connecting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    GetNameOwner,
    /// The one activation the daemon ever asks for, and of UPower alone (`message` refuses any
    /// other name): the battery is only wanted when it is there, and UPower is only
    /// D-Bus-activated on some systems.
    StartServiceByName,
    AddMatch,
    RemoveMatch,
    GetAll,
    GetManagedObjects,
    EnumerateDevices,
    GetDevices,
    ListConnections,
    GetSettings,
    /// `Properties.Get`, for systemd's Manager `NFailedUnits` alone (`message` refuses any other).
    Get,
    /// systemd's `Manager.Subscribe`, for its one object alone (`message` refuses any other).
    Subscribe,
}

impl Method {
    pub const ALL: [Method; 12] = [
        Method::GetNameOwner,
        Method::StartServiceByName,
        Method::AddMatch,
        Method::RemoveMatch,
        Method::GetAll,
        Method::GetManagedObjects,
        Method::EnumerateDevices,
        Method::GetDevices,
        Method::ListConnections,
        Method::GetSettings,
        Method::Get,
        Method::Subscribe,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Method::GetNameOwner => "GetNameOwner",
            Method::StartServiceByName => "StartServiceByName",
            Method::AddMatch => "AddMatch",
            Method::RemoveMatch => "RemoveMatch",
            Method::GetAll => "GetAll",
            Method::GetManagedObjects => "GetManagedObjects",
            Method::EnumerateDevices => "EnumerateDevices",
            Method::GetDevices => "GetDevices",
            Method::ListConnections => "ListConnections",
            Method::GetSettings => "GetSettings",
            Method::Get => "Get",
            Method::Subscribe => "Subscribe",
        }
    }

    pub(super) fn interface(self) -> &'static str {
        match self {
            Method::GetNameOwner | Method::StartServiceByName | Method::AddMatch | Method::RemoveMatch => BUS_DRIVER,
            Method::GetAll | Method::Get => PROPERTIES,
            Method::Subscribe => units::MANAGER,
            Method::GetManagedObjects => OBJECT_MANAGER,
            Method::EnumerateDevices => UPOWER,
            Method::GetDevices => network::INTERFACE,
            Method::ListConnections => wifi::SETTINGS,
            Method::GetSettings => wifi::CONNECTION,
        }
    }
}
