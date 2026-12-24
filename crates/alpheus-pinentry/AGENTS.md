# alpheus-pinentry

gpg-agent's PIN card (`alpheus-pinentry`): the Assuan protocol on stdin and stdout, drawn with the shared card.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-card`, `alpheus-common`.
- Read first: `crates/alpheus-pinentry/src/lib.rs`, `crates/alpheus-pinentry/src/protocol/assuan.rs`,
  `crates/alpheus-pinentry/src/protocol/session.rs`.
- Never in a log: anything gpg-agent sends (descriptions, titles, key info); a PIN lives only in `Secret`.

## Tests

- Its own: `crates/alpheus-pinentry/tests/no_display.rs`, each role's `tests/` folder, and
  `crates/alpheus-pinentry/src/card/pinentry/tests.rs` (the driver's private fields).
- Guards that read its files: `pin_never_in_a_string`, `the_pinentry_hardens_itself_before_reading`
  (`crates/alpheus-daemon/tests/guardrails_keyring.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
