# alpheus-shield

The Shield family's pure halves, two leaves: Shield mode's model, worker and USB listing (`shield`), and the automatic
behaviours' machines (`auto`).

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, config, sources, vocab.
- Read first: `crates/alpheus-shield/src/lib.rs`, `crates/alpheus-shield/src/shield/mod.rs`,
  `crates/alpheus-shield/src/auto/mod.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/shield/`,
  `crates/alpheus-daemon/src/features/auto/`.
- Never in a log: a USB device's name or id, an SSID, a command or its arguments.

## Tests

- Its own: `crates/alpheus-shield/src/shield/tests/` and `crates/alpheus-shield/src/auto/tests/`, one file per file
  tested; the headset's stay its child (`crates/alpheus-shield/src/auto/headset/tests.rs`).
- Guards that read its files: `auto_logs_carry_no_private_value` (`crates/alpheus-daemon/tests/guardrails_auto.rs`),
  `a_shield_action_is_never_a_capture_and_shutdown_stops_the_commands`
  (`crates/alpheus-daemon/tests/guardrails_shield.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`;
  `the_leaves_of_a_family_crate_name_no_sibling`: its modules do not name each other.
