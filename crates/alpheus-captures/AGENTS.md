# alpheus-captures

The captures' pure half: the flow of one capture, the frame and its maths, the paths, the delivery, the selector's and
the picker's models, the recorder, the external tools.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: base, common, config, surface.
- Read first: `crates/alpheus-captures/src/lib.rs`, `crates/alpheus-captures/src/steps/flow/mod.rs`,
  `crates/alpheus-captures/src/pixels/frame.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/captures/`.
- Never in a log: a path, a recognised text, a command or its arguments.

## Tests

- Its own: `crates/alpheus-captures/src/steps/flow/tests.rs` and each role's `tests/` folder
  (`a_cancel_is_silent_and_never_copies`).
- Guards that read its files: `the_capture_flow_and_paths_are_pure`, `the_capture_logs_fixed_words_only`
  (`crates/alpheus-daemon/tests/guardrails_captures.rs`), `the_selector_model_is_pure_and_cannot_panic`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`.
