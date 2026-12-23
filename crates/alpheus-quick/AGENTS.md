# alpheus-quick

The quick settings panel's pure half: its rows, keys and drawing, the Wi-Fi, Bluetooth, VPN and Shield details, the
battery panel.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: bar, base, common, config, sources, surface, vocab.
- Read first: `crates/alpheus-quick/src/lib.rs` (the three roles: `panel`, `layout`, `details`),
  `crates/alpheus-quick/src/panel/quick/mod.rs`, `crates/alpheus-quick/src/layout/rows.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/quick/`.
- Never in a log: an SSID, a password, a device name or address, a VPN profile name.

## Tests

- Its own: `crates/alpheus-quick/src/panel/tests/` (one file per row or subject), `crates/alpheus-quick/src/details/tests/`
  (one file per detail).
- Guards that read its files: `the_quick_panel_has_no_panicking_path`
  (`crates/alpheus-daemon/tests/guardrails_quick_panic.rs`), `every_quick_command_stays_on_the_allowlist`
  (`crates/alpheus-daemon/tests/guardrails_quick.rs`), `the_bluetooth_logs_name_no_device`
  (`crates/alpheus-daemon/tests/guardrails_quick_bt.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`.
