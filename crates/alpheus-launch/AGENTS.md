# alpheus-launch

The small client of the daemon's socket (`alpheus-launch`): it sends one request and waits for the answer. No Wayland,
no fonts.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-common`.
- Read first: `crates/alpheus-launch/src/main.rs`, `crates/alpheus-launch/src/client/run.rs`,
  `crates/alpheus-launch/src/args/parse.rs`.

## Tests

- Its own: `crates/alpheus-launch/src/args/tests/`, `crates/alpheus-launch/src/client/tests/`,
  `crates/alpheus-launch/tests/client.rs`, `crates/alpheus-launch/tests/alpheus_wm.rs`.
- Guards that read its files: `alpheus_launch_stays_tiny` (`crates/alpheus-common/tests/boundaries.rs`); the exit
  codes and the socket's text are goldens of `crates/alpheus-arch/golden/`.
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
