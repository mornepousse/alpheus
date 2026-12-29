# alpheus-polkit

The polkit agent's resident (`alpheus-polkit`): it registers with polkitd, holds each request and starts one prompt
per request. No Wayland, no font, no thread, no timer.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-base`, `alpheus-common`.
- Read first: `crates/alpheus-polkit/src/lib.rs`, `crates/alpheus-polkit/src/process/resident/mod.rs`,
  `crates/alpheus-polkit/src/polkitd/agent.rs`. Two roles: `polkitd/` what is spoken with polkitd (the registration,
  the dispatch of its calls), `process/` the resident's loop and the prompt child it starts.
- Never in a log: anything of a request (action, message, cookie, identities, paths); the request goes on the prompt's
  stdin, never a command line.

## Tests

- Its own: `polkitd/tests/`, one file per file tested; the prompt's and the resident's `tests.rs` beside them (they
  read private items).
- Guards that read its files: `the_polkit_agent_logs_fixed_words_only`,
  `the_polkit_request_never_goes_on_a_command_line` (`crates/alpheus-daemon/tests/guardrails_polkit.rs`),
  `the_polkit_agent_carries_no_wayland_nor_fonts` (`crates/alpheus-common/tests/boundaries.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
