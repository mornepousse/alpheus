# alpheus-center

The control center's state and drawing, a ratatui library: `app` is the state and logic, `ui` the drawing.

- Layer: L4, a model or kit. It may name L0 to L3, never another L4 crate, a leaf or the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-common`.
- Read first: `crates/alpheus-center/src/lib.rs`, `crates/alpheus-center/src/app/center/mod.rs`,
  `crates/alpheus-center/src/ui/render.rs`.

## Tests

- Its own: `crates/alpheus-center/tests/guardrails.rs` (`no_suspend_anywhere_in_the_center`,
  `the_control_center_starts_the_known_tools_only`), `crates/alpheus-center/tests/first_render.rs`.
- Guards that read its files: `the_tui_does_not_carry_wayland` (`crates/alpheus-common/tests/boundaries.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
