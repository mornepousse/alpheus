# alpheus-sources-dbus: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                The system bus readers: NetworkManager, UPower, BlueZ, power profiles and systemd's units
  battery/              The battery: UPower's readings, the batteries it can limit and the charge limit's keeper
    limitable.rs        `Limitable`, UPower's owner and the batteries whose charge it can limit
    upower.rs           UPower's reader: the laptop's display device and the peripherals with their own battery
    charge/             The charge limit's rules, pure: when alpheus asks UPower to turn a battery's limit on or off
      charging.rs       `Charging`, the keeper and its acting connection as one session drives them
      act/              The charge limit's acting connection: the one place that sends `EnableChargeThreshold` to UPower
        charge_act.rs   `ChargeAct`, the one call the charge limit sends, as the keeper sees it
  bluetooth/            BlueZ on the system bus: the adapter and devices reader (`bluez`) and the Bluetooth source (`bt`)
    bluez.rs            BlueZ: the adapter (powered or not) and the connected devices with their battery, in one GetManagedObjects
    bt.rs               BlueZ's Bluetooth for the quick panel, read only while the panel is open
    bt_change.rs        `BtChange`, what a signal changes in the open Bluetooth panel
    bt_tap.rs           `BtTap`, the tap of the quick panel's Bluetooth
    bt_act/             Bluetooth's acting connection: the only place alpheus changes anything on BlueZ
      bt_event.rs       `BtEvent`, what Bluetooth's acting connection tells the loop
  fake/                 A system bus in memory for the tests: the fake bus, its recorded workstation, its steps and a fake charge call
    fake_bus.rs         A system bus in memory for the tests, never a real bus
    fake_bus_scenes.rs  The variations a test makes on the recorded workstation: a service started, a device added
    fake_charge_act.rs  `FakeChargeAct`, a charge-limit connection that records its calls
    step.rs             `Step`, a signal the fake bus plays and what it changes first
    workstation.rs      The recorded workstation: the fake services' unique names, its devices and what its battery reads as
  machine/              The machine's own state: the power profile and systemd's count of failed units
    power.rs            power-profiles-daemon's active profile and the profiles it offers, read only
    units.rs            systemd's failed-units count, `NFailedUnits` of the Manager object, and nothing else
    units_link.rs       `UnitsLink`, one session's subscription to systemd's manager and its piggyback reads
    units_options.rs    `UnitsOptions`, how a session follows the failed-units count
  nm/                   NetworkManager's readers: the link and its reach, the uplink, the Wi-Fi panel and the VPNs
    network.rs          NetworkManager: the kind of the primary connection, how many other VPNs are active, connectivity
    uplink/             The Wi-Fi uplink, read only while `[auto] shield` is set
      trusted.rs        `Trusted`, the SSIDs `[auto] shield` trusts, shared with the D-Bus thread
    vpn/                VPN profiles for the quick panel, read from NetworkManager's `GetSettings`
      vpn_tap.rs        `VpnTap`, the tap of the quick panel's VPNs
    wifi/               NetworkManager's Wi-Fi for the quick panel, read only while the panel is open
      wifi_change.rs    `WifiChange`, what a signal changes in the open Wi-Fi panel
      wifi_tap.rs       `WifiTap`, the tap of the quick panel's Wi-Fi
  session/              The D-Bus thread: its start, its supervision, one connection's life, what a session publishes and the taps
    charge.rs           The charge limit's turn inside a session
    connected.rs        One session on one connection: the initial reads, the publish, then each signal
    publish_gate.rs     What lets a session publish or read a panel again: a changed state, a tap that spoke, a reopened panel
    reads.rs            What a session reads into its state: one domain, every wanted domain, the panels' readings
    run.rs              The supervisor of the D-Bus thread: sessions again with a growing delay
    session_options.rs  `SessionOptions`, what a session is told besides its domains
    start.rs            The system D-Bus thread, READ ONLY: one connection that starts every reader
    system_state.rs     `SystemState`, what the domains say, as one session publishes it
    units.rs            The failed-units count in a session: its read made non-fatal, and the loop told it was read
    taps/               What the loop asks the D-Bus thread: a panel's scope, the failed-units count again, a full charge
      charge_tap.rs     `ChargeTap`, the battery row's ask for a full charge or for the limit back
      tap.rs            What the loop asks the D-Bus thread for the quick panel's Wi-Fi and Bluetooth readings
      units_tap.rs      `UnitsTap`, the loop's word to read the failed-units count again
      wake.rs           `Wake`, what the D-Bus thread polls beside the bus's socket, and the draining of a tap's socket
  wire/                 The system bus as a reader sees it: its names, values, signals and outages, and the real connection
    bus.rs              `Bus`, what the bar asks of the system bus: reads, and waiting for a signal
    domain.rs           `Domain`, one system service the D-Bus thread follows, and the list of them all
    domain_log.rs       `DomainLog`, the per-domain rate limit of the outage log lines
    names.rs            The names of the system bus: the services the readers follow, the bus driver and its interfaces
    objects.rs          `Objects`, the answer of `GetManagedObjects`: each object's interfaces and their properties
    outage.rs           Why a session ended (`Outage`), a service gone, and the per-domain log rate limit
    prop.rs             `Prop`, one D-Bus value as the readers take it
    props.rs            D-Bus property values, reduced to what the bar reads
    signal.rs           Which signals matter: the allowlists of properties per object, and what a `Signal` says
    dbusrs_bus/         The system bus through dbus-rs, the only file of the daemon that knows the D-Bus library
      errors.rs         D-Bus errors turned into `io::Error`s: an absence, a service gone, a lost connection
      messages.rs       The messages of the reading connection: a call built, a signal read, a method call refused
      method.rs         `Method`, the calls the reading connection may send
      replies.rs        Replies decoded into the readers' values: properties, objects, paths, saved settings
      rules.rs          The match rules the reading connection subscribes to, per domain and for the open panel
```
