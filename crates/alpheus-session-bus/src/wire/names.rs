//! The names the session bus is spoken with, and the bounds held against a misbehaving application.
//!
//! The names are services, objects, interfaces and match rules.

pub const ITEM_INTERFACE: &str = "org.kde.StatusNotifierItem";
pub const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
pub const WATCHER_PATH: &str = "/StatusNotifierWatcher";
pub const WATCHER_INTERFACE: &str = "org.kde.StatusNotifierWatcher";
pub const MENU_INTERFACE: &str = "com.canonical.dbusmenu";

/// The desktop portal (xdg-desktop-portal), its Settings interface and object.
pub const PORTAL_NAME: &str = "org.freedesktop.portal.Desktop";

pub const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
pub const SETTINGS_INTERFACE: &str = "org.freedesktop.portal.Settings";

/// The one setting read: 0 no preference, 1 dark, 2 light.
pub const APPEARANCE_NAMESPACE: &str = "org.freedesktop.appearance";

pub const COLOR_SCHEME_KEY: &str = "color-scheme";
pub const DEFAULT_ITEM_PATH: &str = "/StatusNotifierItem";

/// The properties interface: `Get`, `GetAll`, `PropertiesChanged`.
pub const PROPERTIES_INTERFACE: &str = alpheus_sources_dbus::wire::names::PROPERTIES;

/// MPRIS: every player's object, its root and player interfaces.
pub const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";

pub const MPRIS_INTERFACE: &str = "org.mpris.MediaPlayer2";
pub const MPRIS_PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";

/// Players arriving, leaving and restarting: the bus driver's NameOwnerChanged in the MPRIS namespace.
pub const MPRIS_OWNER_RULE: &str = "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='org.mpris.MediaPlayer2'";

/// Every player's Player properties, on its MPRIS object.
pub const MPRIS_PROPERTIES_RULE: &str = "type='signal',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='/org/mpris/MediaPlayer2',arg0='org.mpris.MediaPlayer2.Player'";

/// Seeked, added only while the media popup is open.
pub const MPRIS_SEEKED_RULE: &str =
    "type='signal',interface='org.mpris.MediaPlayer2.Player',member='Seeked',path='/org/mpris/MediaPlayer2'";

/// The user's systemd manager: its name, object and Manager interface on the session
/// bus; only `NFailedUnits` is read and only `Subscribe` is called.
pub const SYSTEMD_NAME: &str = "org.freedesktop.systemd1";

pub const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
pub const SYSTEMD_MANAGER: &str = "org.freedesktop.systemd1.Manager";

/// The user manager arriving, leaving and restarting (`daemon-reexec` included): the bus driver's NameOwnerChanged for its name.
pub const SYSTEMD_OWNER_RULE: &str = "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.systemd1'";

/// Its Manager properties, which carry the count (and only while a client has subscribed).
pub const SYSTEMD_PROPERTIES_RULE: &str = "type='signal',sender='org.freedesktop.systemd1',path='/org/freedesktop/systemd1',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.freedesktop.systemd1.Manager'";

/// The notification server: its well-known name, object and interface.
pub const NOTIFICATIONS_NAME: &str = "org.freedesktop.Notifications";

pub const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
pub const NOTIFICATIONS_INTERFACE: &str = "org.freedesktop.Notifications";

/// What `GetCapabilities` answers. Without `body` and `actions`, Chromium gives up on the server;
/// with `persistence`, it sends -1 rather than its own 25 s. Markup, hyperlinks, images, icons,
/// sound and inline reply are not advertised.
pub const CAPABILITIES: [&str; 4] = ["actions", "body", "persistence", "x-canonical-private-synchronous"];

/// `GetServerInformation`: name, vendor, (the crate's version), the notifications spec version.
pub const SERVER_NAME: &str = "alpheus";

pub const SERVER_VENDOR: &str = "alpheus";
pub const SPEC_VERSION: &str = "1.3";

/// Well-known name prefixes the startup inventory probes.
pub const ITEM_NAME_PREFIXES: [&str; 2] = ["org.kde.StatusNotifierItem-", "org.freedesktop.StatusNotifierItem-"];

/// Bounds against misbehaving applications.
pub const MAX_ITEMS: usize = 64;

/// Items one connection may register (an application with more is misbehaving).
pub const MAX_ITEMS_PER_OWNER: usize = 16;

pub const MAX_MENU_ENTRIES: usize = 500;
pub const MAX_MENU_DEPTH: usize = 8;
