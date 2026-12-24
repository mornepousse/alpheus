# alpheus-popups

The pure halves of three popups, one module per leaf: the calendar's month, the resources rows, the power menu.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: bar, base, common, config, sources, surface.
- Read first: `crates/alpheus-popups/src/lib.rs`, `crates/alpheus-popups/src/calendar/popup.rs`,
  `crates/alpheus-popups/src/power/menu.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/calendar/`,
  `crates/alpheus-daemon/src/features/resources/`, `crates/alpheus-daemon/src/features/power/`.

## Tests

- Its own: a `tests/` folder in each leaf, one file per file tested, with its snapshots.
- Guards that read its files: `the_resources_popup_has_no_panicking_path`, `the_power_menu_has_no_panicking_path`
  (`crates/alpheus-daemon/tests/guardrails.rs`), `power_countdown_closed_popup_disarms_the_timer`
  (`crates/alpheus-daemon/tests/guardrails_power.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`;
  `the_leaves_of_a_family_crate_name_no_sibling`: its modules do not name each other.
