//! The names of the system bus: the services the readers follow, the bus driver and its interfaces.

pub const NM: &str = "org.freedesktop.NetworkManager";
pub const UPOWER: &str = "org.freedesktop.UPower";
pub const BLUEZ: &str = "org.bluez";
/// power-profiles-daemon: read, never set (the panel runs powerprofilesctl).
pub const POWER_PROFILES: &str = "net.hadess.PowerProfiles";
/// systemd's manager: its failed-units count, one property, never `GetAll`.
pub const SYSTEMD1: &str = "org.freedesktop.systemd1";
/// The bus driver, which answers `GetNameOwner`, `AddMatch` and the rest.
pub const BUS_DRIVER: &str = "org.freedesktop.DBus";
pub const BUS_DRIVER_PATH: &str = "/org/freedesktop/DBus";
pub const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
pub const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
/// Not called (reading only): only its `PrepareForSleep` signal is heard.
pub const LOGIN1_MANAGER: &str = "org.freedesktop.login1.Manager";
