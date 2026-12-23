# alpheus-launcher-kit

The sources the launcher lists, each self-contained: calculator, desktop entries and their scan, configured sources,
recent files' readers, symbols, usage history, clipboard history, process table.

- Layer: L4, a model or kit. It may name L0 to L3, never another L4 crate, a leaf or the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, config.
- Read first: `crates/alpheus-launcher-kit/src/lib.rs`, `crates/alpheus-launcher-kit/src/sources.rs`,
  `crates/alpheus-launcher-kit/src/desktop/mod.rs`.
- Never in a log: clipboard text, a query, a command's output; a row's `Debug` prints ids and flags only.

## Tests

- Its own: a `tests.rs` in each folder; fixtures in `crates/alpheus-launcher-kit/tests/fixtures/`.
- Guards that read its files: `the_calculator_has_no_panicking_path`, `the_launcher_files_log_fixed_words`
  (`crates/alpheus-daemon/tests/guardrails_launcher.rs`), `the_clipboard_sensitive_hint_type_is_never_received`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`.
