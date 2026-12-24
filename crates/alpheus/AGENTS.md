# alpheus

The control center program (`alpheus`): a thin binary over `alpheus-center` that, without a TTY, asks the daemon for
its managed terminal window.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-center`, `alpheus-common`.
- Read first: `crates/alpheus/src/main.rs`, `crates/alpheus/src/start/mod.rs`.

## Tests

- Its own: `crates/alpheus/src/start/tests/mode.rs` (`no_tty_asks_the_daemon`), `crates/alpheus/tests/cpu.rs`,
  `crates/alpheus/tests/memory.rs` (release only, ignored).
- Guards that read its files: `the_terminal_binary_does_not_carry_painting_or_wayland`
  (`crates/alpheus-common/tests/boundaries.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
