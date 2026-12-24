# alpheus-keyring-prompt

gcr's system prompter on the session bus: the keyring unlock card and the `sx-aes-1` secret exchange.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-card`, `alpheus-common`.
- Read first: `crates/alpheus-keyring-prompt/src/lib.rs`, `crates/alpheus-keyring-prompt/src/prompt/prompter.rs`,
  `crates/alpheus-keyring-prompt/src/wire/exchange/mod.rs`.
- Never in a log: anything a caller sends (title, message, labels); a password lives only in `Secret`.

## Tests

- Its own: `crates/alpheus-keyring-prompt/tests/private_bus.rs` (ignored, a private bus),
  `crates/alpheus-keyring-prompt/src/prompt/tests/`, and a `tests.rs` beside the card, the bus and the exchange
  (their private items).
- Guards that read its files: `no_secret_in_a_string`, `crypto_stays_in_the_keyring_prompt`,
  `the_keyring_prompt_hardens_itself_before_serving` (`crates/alpheus-daemon/tests/guardrails_keyring.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
