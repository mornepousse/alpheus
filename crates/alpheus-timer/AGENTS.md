# alpheus-timer

The focus timer's pure half: the countdown, Pomodoro and stopwatch model, its popup, the shutdown countdown, the lock
screen's lookup, the steps the wiring takes.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: bar, base, common, config, sources, surface, vocab.
- Read first: `crates/alpheus-timer/src/lib.rs`, `crates/alpheus-timer/src/focus/timer.rs`,
  `crates/alpheus-timer/src/steps/mod.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/timer/`.

## Tests

- Its own: `crates/alpheus-timer/src/focus/tests/timer.rs` (`a_timer_change_never_touches_the_shutdown`), a `tests/`
  folder in each role.
- Guards that read its files: `the_timer_has_no_panicking_path`, `the_shutdown_is_wired_through_one_path`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`.
