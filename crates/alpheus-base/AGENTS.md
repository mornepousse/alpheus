# alpheus-base

The daemon's plain helpers: the log, the clock, state files, system calls, text width. Nothing that names a feature, a
surface, a bus or a protocol.

- Layer: L0, the base. It names no crate above L0; its edges inside L0 are rows of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-common`.
- Read first: `crates/alpheus-base/src/lib.rs`, `crates/alpheus-base/src/log.rs`,
  `crates/alpheus-base/src/files/state_file.rs`.
- Never in a log: an error is logged as a word, never its text (`an_error_logs_as_a_word_never_its_text`).

## Tests

- Its own: each role's `tests/` folder, inline elsewhere (`a_stale_temporary_symlink_is_never_followed`).
- Guards that read its files: `the_panic_hook_is_installed_before_anything_else`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
