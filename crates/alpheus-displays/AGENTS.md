# alpheus-displays

The outputs' model and the decisions of the displays control: heads, modes, targets, profiles and the trial. No
Wayland.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-common`.
- Read first: `crates/alpheus-displays/src/lib.rs`, `crates/alpheus-displays/src/model/head.rs`,
  `crates/alpheus-displays/src/control/controller/mod.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/displays/`.
- Never in a log: a monitor's make or model (a connector name is allowed).

## Tests

- Its own: `crates/alpheus-displays/src/model/tests/`, `crates/alpheus-displays/src/control/controller/tests.rs`
  (`a_noop_is_never_sent`).
- Guards that read its files: `the_tray_spawns_no_thread` (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`.
