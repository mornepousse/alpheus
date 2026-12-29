# alpheus-compositor

The normalised compositor model and the four sessions that read it (Hyprland, niri, Mango, Sway), and `peer`.

- Layer: L3, a source. It may name L0 to L2; an edge to another L3 crate is a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-base`, `alpheus-common`.
- Read first: `crates/alpheus-compositor/src/lib.rs`, `crates/alpheus-compositor/src/state/compositor_state.rs`,
  `crates/alpheus-compositor/src/sessions/sway.rs`.
- Never in a log: a window's title or app, a monitor's make or model (a connector name is allowed).

## Tests

- Its own: each model's `tests.rs`, the sessions' and the state's `tests/` folders; recorded answers in
  `crates/alpheus-compositor/tests/fixtures/`; fakes behind the `testing` feature.
- Guards that read its files: `the_daemon_only_reads_from_the_compositor`, `mango_writes_only_its_request_lines`,
  `sway_writes_only_its_messages` (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_dialect_row_has_a_fixture`.
