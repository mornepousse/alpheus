//! `Bus`, what the bar asks of the system bus: reads, and waiting for a signal.

use crate::wire::objects::Objects;
use crate::wire::props::Props;
use crate::wire::signal::Signal;

use alpheus_sources::network::saved::Saved;
use std::io;
use std::time::Instant;

/// What the bar asks of the system bus: reads, and waiting for a signal.
/// `io::ErrorKind::NotFound`: the service or the object isn't there.
pub trait Bus {
    /// `GetNameOwner`: the unique name (":1.42") of the process that owns
    /// `service`, None if nobody does — asking never starts it. Asked before
    /// any other call, and every call then goes to that unique name: a call
    /// to the well-known name of a stopped service would START it (D-Bus
    /// activation); a call to a unique name never does — if that process is
    /// gone, the call fails with NotFound.
    fn owner(&mut self, service: &str) -> io::Result<Option<String>>;
    /// `StartServiceByName("org.freedesktop.UPower", 0)` on the bus driver: the one activation
    /// (module doc), with no name to give. The bus driver answers once UPower has its name, or the
    /// activation fails; blocks at most `TIMEOUT`.
    fn start_upower(&mut self) -> io::Result<()>;
    /// `org.freedesktop.DBus.Properties.GetAll`, to `destination` (a unique name).
    fn get_all(&mut self, destination: &str, path: &str, interface: &str) -> io::Result<Props>;
    /// `org.freedesktop.DBus.ObjectManager.GetManagedObjects` at `/`.
    fn managed_objects(&mut self, destination: &str) -> io::Result<Objects>;
    /// `org.freedesktop.UPower.EnumerateDevices`.
    fn enumerate_devices(&mut self, destination: &str) -> io::Result<Vec<String>>;
    /// `org.freedesktop.DBus.Properties.Get` of one `u` property, to `destination` (a unique name).
    /// The daemon reads no other property this way: `dbusrs_bus::message` refuses any pair but
    /// systemd's Manager `NFailedUnits`.
    fn get_u32(&mut self, destination: &str, path: &str, interface: &str, property: &str) -> io::Result<u32>;
    /// `org.freedesktop.systemd1.Manager.Subscribe`, to `destination` (a unique name): systemd
    /// sends its Manager signals, `PropertiesChanged` among them, only while someone has called it.
    fn subscribe_units(&mut self, destination: &str) -> io::Result<()>;
    /// The clock the piggyback reads (tests give their own).
    fn now(&self) -> Instant {
        Instant::now()
    }
    /// `org.freedesktop.NetworkManager.GetDevices`: the devices' paths.
    fn get_devices(&mut self, destination: &str) -> io::Result<Vec<String>>;
    /// `org.freedesktop.NetworkManager.Settings.ListConnections`: the saved connections' paths.
    fn list_connections(&mut self, destination: &str) -> io::Result<Vec<String>>;
    /// `org.freedesktop.NetworkManager.Settings.Connection.GetSettings` on `path`, reduced to a Wi-Fi
    /// profile's uuid and SSID (`wifi::saved_wifi`); None for any other kind. Never its secrets.
    fn get_settings(&mut self, destination: &str, path: &str) -> io::Result<Option<Saved>>;
    /// AddMatch (`add`) or RemoveMatch of one rule.
    fn match_rule(&mut self, rule: &str, add: bool) -> io::Result<()>;
    /// AddMatch (`add`) or RemoveMatch of each rule, in order: the Wi-Fi detail's (`WIFI_RULES`).
    /// All or nothing when adding: one refused takes back those already added and itself (a reply
    /// lost to a timeout may come after the bus took it), their own refusals
    /// ignored (MatchRuleNotFound: never taken), so none is left on the bus that nobody would
    /// remove. Removing tries every rule and returns the first refusal; a rule the bus no longer
    /// holds (MatchRuleNotFound) is what removing asks, not one.
    fn match_rules(&mut self, rules: &[&str], add: bool) -> io::Result<()> {
        let mut first = None;
        for (i, r) in rules.iter().enumerate() {
            if let Err(e) = self.match_rule(r, add) {
                if add {
                    for done in &rules[..=i] {
                        let _ = self.match_rule(done, false);
                    }
                    return Err(e);
                }
                if e.kind() != io::ErrorKind::NotFound {
                    first.get_or_insert(e);
                }
            }
        }
        first.map_or(Ok(()), Err)
    }
    /// Blocks until the next signal the bar subscribed to; Err: connection lost.
    fn next_signal(&mut self) -> io::Result<Signal>;
}
