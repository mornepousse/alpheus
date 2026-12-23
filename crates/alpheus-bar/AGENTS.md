# alpheus-bar

What the bar paints: its state and messages, the modules' table, the layout, the segments, the clicks' actions, the
tooltips, the painter; and `run`, how a command is started.

- Layer: L4, a model or kit. It may name L0 to L3, never another L4 crate, a leaf or the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, compositor, config, paint, sources,
  surface, vocab.
- Read first: `crates/alpheus-bar/src/lib.rs`, `crates/alpheus-bar/src/state.rs`,
  `crates/alpheus-bar/src/modules/mod.rs`.
- Never in a log: a log line is a fixed word: never a program, an error text or a panic payload; a tooltip shows no
  private field.

## Tests

- Its own: beside each file; snapshots under `crates/alpheus-bar/src/painter/tests/`.
- Guards that read its files: `tooltips_name_no_private_field`,
  `no_log_line_names_a_program_an_error_text_or_a_panic_payload` (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
