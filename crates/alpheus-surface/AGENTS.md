# alpheus-surface

What a layer-shell surface shares, for the bar and the lock: the cell grid and its painting, the keys, the deadline
timer, retired Wayland objects. No D-Bus, no thread.

- Layer: L0, the base. It names no crate above L0; its edges inside L0 are rows of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, paint.
- Read first: `crates/alpheus-surface/src/lib.rs`, `crates/alpheus-surface/src/grid/cells.rs`,
  `crates/alpheus-surface/src/deadline.rs`.

## Tests

- Its own: each role's `tests/` folder, inline elsewhere.
- Guards that read its files: `the_surface_crate_carries_no_dbus_thread_or_command`,
  `the_surface_crate_paints_with_roles_never_the_legacy_palette`
  (`crates/alpheus-daemon/tests/guardrails_surface.rs`), `the_surface_crate_carries_neither_ratatui_nor_dbus`
  (`crates/alpheus-common/tests/boundaries.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
