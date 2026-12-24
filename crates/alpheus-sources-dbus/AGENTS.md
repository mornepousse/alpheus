# alpheus-sources-dbus

The system bus readers (NetworkManager, UPower, BlueZ, power profiles, systemd's units) and the battery's charge-limit
core.

- Layer: L3, a source. It may name L0 to L2; an edge to another L3 crate is a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, config, vocab, paint, and `alpheus-sources`
  beside it.
- Read first: `crates/alpheus-sources-dbus/src/lib.rs`, `crates/alpheus-sources-dbus/src/session/start.rs`,
  `crates/alpheus-sources-dbus/src/wire/bus.rs`, `crates/alpheus-sources-dbus/src/wire/dbusrs_bus/mod.rs`.
- Never in a log: an SSID, a device name, an address or object path, a VPN profile name, a unit name.

## Tests

- Its own: a `tests.rs` beside each reader, the session's in `crates/alpheus-sources-dbus/src/session/tests/`;
  recorded answers in `crates/alpheus-sources-dbus/tests/fixtures/`; the fake bus is behind the `testing` feature.
- Guards that read its files: `d_bus_is_confined_to_sources_and_read_only`, `no_acting_systemd1_method_in_the_daemon`
  (`crates/alpheus-daemon/tests/guardrails.rs`), `the_charge_limit_connection_sends_only_enable_charge_threshold`
  (`crates/alpheus-daemon/tests/guardrails_charge.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
