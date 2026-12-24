# alpheus-daemon

The resident bar (`alpheus-demon`): the loop, Wayland, the socket, startup, and the glue of every feature (the files
that name `App`).

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: every crate below it; `alpheus-launch` and
  `alpheus-keyring-prompt` in its tests only.
- Read first: `crates/alpheus-daemon/src/lib.rs`, `crates/alpheus-daemon/src/startup/run/mod.rs`,
  `crates/alpheus-daemon/src/features/mod.rs`.
- Never in a log: a log line is a fixed word (the list is in the root `AGENTS.md`); each feature's guardrail pins its
  files.

## Tests

- Its own: `crates/alpheus-daemon/tests/guardrails.rs` and `crates/alpheus-daemon/tests/guardrails_*.rs`,
  `crates/alpheus-daemon/tests/ratchets.rs`, `crates/alpheus-daemon/tests/size_ceiling.rs`;
  `crates/alpheus-daemon/tests/headless_session.rs`, `crates/alpheus-daemon/tests/memory.rs`,
  `crates/alpheus-daemon/tests/cpu.rs` are ignored and heavy.
- Guards that read its files: the ratchets count `App`'s fields and methods and the root's files; a figure only goes
  down.
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `boot_order_is_the_documented_order`, `route_has_no_catch_all`, `every_request_is_classified`.
