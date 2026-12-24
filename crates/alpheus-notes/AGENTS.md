# alpheus-notes

The notepad's pure half: the text and its lines, the marks, the keys, the model of one pad, the tabs and their files,
the switch between them, the drawing.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: bar, base, common, surface.
- Read first: `crates/alpheus-notes/src/lib.rs`, `crates/alpheus-notes/src/edit/notes/mod.rs`,
  `crates/alpheus-notes/src/disk/store.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/notes/`.
- Never in a log: the text of a note, a tab's name.

## Tests

- Its own: the `tests/` folder of each role of `crates/alpheus-notes/src/`, and `edit/notes/tests.rs`.
- Guards that read its files: `the_notes_pure_parts_have_no_panicking_path_and_log_nothing`,
  `the_notes_glue_never_logs_the_text`, `notes_files_are_written_only_through_state_file`
  (`crates/alpheus-daemon/tests/guardrails_notes.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`.
