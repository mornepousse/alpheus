# alpheus-common

The foundation shared by every program: the injectable executor (`exec`), configuration, theme, backends, displays. No
ratatui, no Wayland.

- Layer: L0, the base. It names no crate above L0; its edges inside L0 are rows of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: no crate.
- Read first: `crates/alpheus-common/src/lib.rs`, `crates/alpheus-common/src/exec/executor.rs`,
  `crates/alpheus-common/src/config/center/mod.rs`.
- Never in a log: a backend's output is data, never a log line; tests use `FakeExecutor`, never a real tool.

## Tests

- Its own: `crates/alpheus-common/tests/boundaries.rs` (`the_foundation_carries_no_display_dependency`),
  `crates/alpheus-common/tests/durability.rs`, `tests/timezone.rs` and `tests/connect_now_descriptors.rs`
  (each alone in its process: they change what the whole process shares), `tests/commands_are_argvs.rs`
  (no command field of a config struct is a list of words), inline tests.
- Guards that read its files: `the_quick_model_and_its_state_reader_only_read`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
