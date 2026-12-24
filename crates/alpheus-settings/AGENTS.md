# alpheus-settings

The settings family's pure halves, two leaves: `settings` (the saved file, its laying over `bar.toml`, what a change
restarts) and `center` (the managed control-center window's press).

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: bar, base, common, compositor, config.
- Read first: `crates/alpheus-settings/src/lib.rs`, `crates/alpheus-settings/src/settings/mod.rs`,
  `crates/alpheus-settings/src/center/press.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/settings/`,
  `crates/alpheus-daemon/src/features/center/`.
- Never in a log: an app's name (`apps_never_logged`).

## Tests

- Its own: `crates/alpheus-settings/src/settings/tests/`, `crates/alpheus-settings/src/center/tests/`, one file per file tested.
- Guards that read its files: `the_settings_file_is_written_only_through_state_file`,
  `launcher_config_is_loaded_only_through_the_overlay` (`crates/alpheus-daemon/tests/guardrails_settings.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`;
  `the_leaves_of_a_family_crate_name_no_sibling`: its modules do not name each other.
