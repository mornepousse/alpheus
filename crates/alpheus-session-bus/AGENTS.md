# alpheus-session-bus

The session bus: the one connection, its codec, the tray's watcher and host, MPRIS, the notification server's wire,
the user's units, the appearance setting.

- Layer: L3, a source. It may name L0 to L2; an edge to another L3 crate is a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, config, vocab, sources, and
  `alpheus-sources-dbus` for the D-Bus plumbing.
- Read first: `crates/alpheus-session-bus/src/lib.rs`, `crates/alpheus-session-bus/src/conn/session_conn/mod.rs`,
  `crates/alpheus-session-bus/src/wire/call/mod.rs`.
- Never in a log: an app, a track or an artist, a notification's text, an address or object path, a unit name.

## Tests

- Its own: a `tests/` folder in each role folder of `crates/alpheus-session-bus/src/`; `wire::messages::testing` is behind the
  `testing` feature.
- Guards that read its files: `tray_d_bus_is_confined_and_allowlisted`,
  `the_notification_server_has_no_panicking_path`, `the_user_manager_is_asked_for_one_property_and_subscribed_to`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `the_session_bus_is_opened_in_one_place`.
