# alpheus-polkit-prompt

The polkit card, one process per request: the helper's line protocol and the identities a request may use, over
`alpheus-card`.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-base`, `alpheus-card`, `alpheus-common`.
- Read first: `crates/alpheus-polkit-prompt/src/lib.rs`, `crates/alpheus-polkit-prompt/src/helper/conversation.rs`,
  `crates/alpheus-polkit-prompt/src/helper/line.rs`.
- Never in a log: anything of a request or of what the helper says; a password lives only in `Secret`.

## Tests

- Its own: each role's `tests/` folder, and `crates/alpheus-polkit-prompt/src/card/polkit/tests.rs` (the driver's
  private fields).
- Guards that read its files: `the_polkit_prompt_hardens_itself_before_reading`,
  `the_polkit_password_stays_in_its_buffer` (`crates/alpheus-daemon/tests/guardrails_polkit.rs`),
  `the_polkit_prompt_carries_no_dbus` (`crates/alpheus-common/tests/boundaries.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
