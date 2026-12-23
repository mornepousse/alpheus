# alpheus-arch

The judge: tests that read the workspace's sources, manifests and documents as text. Nothing here is built into
alpheus.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: no crate.
- Read first: `crates/alpheus-arch/tests/it/main.rs`, `crates/alpheus-arch/tests/it/edges.rs`,
  `crates/alpheus-arch/rules.toml`.

## Tests

- Its own: `crates/alpheus-arch/tests/it/`: one file per check, each with a canary. `test_counts_hold` is ignored and
  run by name; the other ignored tests are recorders.
- Guards that read its files: none: it is the guard. A new crate needs a row of `CRATES` (`tests/it/edges.rs`), a new
  request or module a row of `classify.toml`. A crate that has been tidied gets a row of `TIDY` (`tests/it/tidy.rs`),
  which holds it to constants first, types before functions, one public type per file, no folder for one module and
  its tests, a tree by role, and a role folder's `mod.rs` that is a list.
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
