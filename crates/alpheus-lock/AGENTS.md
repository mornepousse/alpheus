# alpheus-lock

The lock screen (`alpheus-lock`): `ext-session-lock-v1`, PAM in a forked authentication child, the password only in a
locked buffer. Every way out but a checked password leaves the session locked.

- Layer: L6, a root (a program). It may name any layer below; another root only by a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: common, paint, surface, and card (its silent panic hook).
- Read first: `crates/alpheus-lock/src/lib.rs`, `crates/alpheus-lock/src/session/app/mod.rs`,
  `crates/alpheus-lock/src/auth/child/children.rs`. Five roles: `auth/` the check (children, PAM, wire), `password/`
  what is typed, `process/` the locker's own, `screen/` the drawing, `session/` the lock on Wayland.
- Never in a log: the password, or anything typed; it never leaves `crates/alpheus-lock/src/password/secret.rs`'s
  buffer.

## Tests

- Its own: `crates/alpheus-lock/tests/guardrails.rs`, `crates/alpheus-lock/tests/acceptance.rs`,
  `crates/alpheus-lock/tests/headless_lock.rs` (ignored), inline (`a_child_never_holds_the_lock_file`).
- Guards that read its files: `the_lock_depends_on_no_daemon` (`crates/alpheus-lock/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
