# alpheus-launcher

The launcher's pure half: matching and ranking, the model and its modes, the queries, the run of a choice, the recent
files, the Tools menu, the view.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: the kit, bar, compositor, sources, vocab, config, base,
  common, paint, surface.
- Read first: `crates/alpheus-launcher/src/lib.rs` (six roles: `matching`, `files`, `state`, `run`, `tools`, `view`),
  `crates/alpheus-launcher/src/state/launcher/mod.rs`, `crates/alpheus-launcher/src/tools/catalog/mod.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/launcher/`,
  `crates/alpheus-daemon/src/features/tools/`, `crates/alpheus-daemon/src/features/clipboard/`,
  `crates/alpheus-daemon/src/features/processes/`.
- Never in a log: the query's text, clipboard text, a command or its arguments, a file's path.

## Tests

- Its own: a `tests/` folder per role, one file per file tested (deeper for `state/launcher/`, `view/panel/`, the
  tools' catalog and navigation); a `tests.rs` beside the deeper folders whose tests read private items (the preview,
  the queries, the tools' binds, diag, panel and read). Pixel tests: `crates/alpheus-launcher/src/view/tests/panel.rs`.
- Guards that read its files: `every_file_of_the_launcher_crates_logs_fixed_words`
  (`crates/alpheus-daemon/tests/guardrails_launcher.rs`), `every_builtin_argv_stays_on_the_allowlist`
  (`crates/alpheus-daemon/tests/guardrails_tools.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`.
