# alpheus-vocab

Data that two crates both need and neither owns: the views the bar paints, the asks, the popup kinds. Types, constants
and accessors of a few lines; no logic, no I/O.

- Layer: L2, the vocabulary. It may name L0 and L1, and names no crate today
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: no crate.
- Read first: `crates/alpheus-vocab/src/lib.rs`, then the subject folder of the type (`power/`, `notify/`, `popup/`...).

## Tests

- Its own: none: it is data.
- Guards that read its files: its public lines are a snapshot: a new public item is a reviewed change.
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `vocab_api_is_snapshotted`, `vocab_is_data` (it holds the crate to the exact list `FILES` of
  `crates/alpheus-arch/tests/it/vocab.rs`).
