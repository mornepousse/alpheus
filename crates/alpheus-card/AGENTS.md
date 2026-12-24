# alpheus-card

The card the prompts draw: its rows, its painting, the field that edits a password, the locked buffer that holds it
(`Secret`), `harden`.

- Layer: L4, a model or kit. It may name L0 to L3, never another L4 crate, a leaf or the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-common`, `alpheus-paint`.
- Read first: `crates/alpheus-card/src/lib.rs`, `crates/alpheus-card/src/secret.rs`,
  `crates/alpheus-card/src/harden.rs`.
- Never in a log: anything a user types or a request says; a password lives only in `Secret`, which has no `Debug`.

## Tests

- Its own: a `tests/` folder in each role's folder (`wipe_text_zeroes_the_typed_text_in_place`), and a `tests.rs` beside
  the field and the picture, whose private buffers it reads.
- Guards that read its files: `the_polkit_password_stays_in_its_buffer`
  (`crates/alpheus-daemon/tests/guardrails_polkit.rs`), `nothing_that_holds_the_secret_derives_debug`
  (`crates/alpheus-daemon/tests/guardrails_wifi_qr.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
