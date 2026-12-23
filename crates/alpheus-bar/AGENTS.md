# alpheus-bar

What the bar paints and how a command is started, one folder per role: `state/` (the state, its messages, the modules'
table), `layout/` (the grid, the segments, the placement), `input/` (the buttons, the wheel, the clicks' actions, the
pointer, the tooltips), `paint/` (the painter, its styles, the background), `widgets/` (the list, the level, the
switch), `launch/` (`run`).

- Layer: L4, a model or kit. It may name L0 to L3, never another L4 crate, a leaf or the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, compositor, config, paint, sources,
  surface, vocab.
- Read first: `crates/alpheus-bar/MAP.md` (every file, one line each), then `crates/alpheus-bar/src/lib.rs`,
  `crates/alpheus-bar/src/state/bar.rs`, `crates/alpheus-bar/src/state/modules/table.rs`.
- Never in a log: a log line is a fixed word: never a program, an error text or a panic payload; a tooltip shows no
  private field.

## Tests

- Its own: each role's `tests/` folder, one file per file tested (`crates/alpheus-bar/src/input/tests/actions.rs`);
  tests of 80 lines or fewer end their file. Snapshots: `crates/alpheus-bar/src/layout/tests/snapshots/`.
- Guards that read its files: `tooltips_name_no_private_field`,
  `no_log_line_names_a_program_an_error_text_or_a_panic_payload` (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
