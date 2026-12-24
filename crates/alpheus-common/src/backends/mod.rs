//! One interface (trait) per domain; v1 implementation = existing tools
//! called through the injectable executor. A D-Bus backend will be able to
//! replace an implementation without touching `ui`.
//!
//! Never:
//! - talk to a service directly: each domain is a trait, and v1 calls the tool the desktop already
//!   has through the executor, so a D-Bus implementation can replace one without touching the UI;
//! - run a state-changing command in a test: the fake executor answers instead
//!   (AGENTS.md's list).
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client"), docs/features/control-center.md
//! (the tabs these serve), docs/install.md (the tools each one needs).

pub mod airplane;
pub mod battery;
pub mod bluetooth;
pub mod brightness;
pub mod daemon;
pub mod diagnostics;
pub mod displays;
pub mod energy;
pub mod env;
pub mod error;
pub mod kbd;
pub mod network;
pub mod night;
pub mod notifications;
pub mod portal;
pub mod power;
pub mod result;
pub mod set;
pub mod settings;
pub mod shield;
pub mod sound;

pub use airplane::{AirplaneMode, sys::SysAirplane};
pub use battery::{BatteryLimit, client::DaemonBattery};
pub use bluetooth::{BluetoothCtl, adapter::Bluetooth, device::BtDevice, status::BtStatus};
pub use brightness::{Brightness, ctl::BrightnessCtl};
pub use diagnostics::{
    Diagnostics, check_result::CheckResult, journal_read::JournalRead, no_poke::NoPoke, poke::DaemonPoke, poke_answer::PokeAnswer,
    socket_poke::SocketPoke, systemd::SystemdTools, unit_action::UnitAction,
};
pub use displays::{Displays, client::DaemonDisplays};
pub use energy::{Energy, power_profiles::PowerProfiles, profiles::Profiles};
pub use kbd::{KbdBacklight, sys::SysKbd};
pub use network::{
    Enter, Network, WifiEnterOwned, WifiNetwork, WifiSecurity, connection::Connection, nm_cli::NmCli, status::NetStatus,
    vpn_profile::VpnProfile,
};
pub use night::{NightLight, client::DaemonNightLight};
pub use notifications::{Notifications, client::DaemonDnd, dnd_state::DndState};
pub use portal::{Portal, client::DaemonPortal};
pub use power::{SessionPower, action::PowerAction, keep_awake::KeepAwake, perform::Power, session_commands::SessionCommands};
pub use settings::{SettingsControl, client::DaemonSettings, verdict::Verdict};
pub use shield::{Shield, client::DaemonShield};
pub use sound::{Sound, node::AudioNode, node_ref::NodeRef, status::AudioStatus, volume::Volume, wpctl::WpctlSound};

#[cfg(test)]
mod tests;
