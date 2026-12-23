# alpheus-status

The pure halves of four status leaves, one module each: the battery's alert, the media players and their popup, the
privacy indicators, the on-screen display's pill.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: bar, base, common, compositor, config, sources, surface,
  vocab.
- Read first: `crates/alpheus-status/src/lib.rs`, `crates/alpheus-status/src/battery/mod.rs`,
  `crates/alpheus-status/src/media/mod.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/battery/`,
  `crates/alpheus-daemon/src/features/media/`, `crates/alpheus-daemon/src/features/privacy/`,
  `crates/alpheus-daemon/src/features/osd/`.
- Never in a log: a track or an artist, an app that captures, a device's name.

## Tests

- Its own: a `tests.rs` in `media/`, `media/popup/`, `osd/` and `privacy/`; the battery's are inline in `battery/mod.rs`.
- Guards that read its files: `the_media_files_have_no_panicking_path`, `the_privacy_module_has_no_panicking_path`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`;
  `the_leaves_of_a_family_crate_name_no_sibling`: its modules do not name each other.
