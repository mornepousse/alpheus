# alpheus-wifi-qr

The Wi-Fi QR card (`alpheus-wifi-qr`): the connected network's profile and password read through `nmcli`, encoded as a
QR code, drawn on the shared card. No D-Bus.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-card`, `alpheus-common`.
- Read first: `crates/alpheus-wifi-qr/src/lib.rs`, `crates/alpheus-wifi-qr/src/network/nm.rs`,
  `crates/alpheus-wifi-qr/src/network/payload.rs`.
- Never in a log: the password and the SSID: never in an argument, a log line or a `Debug`; buffers that held the
  password are wiped.

## Tests

- Its own: each role's `tests/` folder, and `crates/alpheus-wifi-qr/src/card/qr/tests.rs` (the driver's private fields);
  fixtures in `crates/alpheus-wifi-qr/tests/fixtures/`.
- Guards that read its files: `the_capture_buffer_is_wiped`, `nothing_that_holds_the_secret_derives_debug`
  (`crates/alpheus-daemon/tests/guardrails_wifi_qr.rs`), `qrcodegen_stays_in_the_wifi_qr_program`
  (`crates/alpheus-common/tests/boundaries.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
