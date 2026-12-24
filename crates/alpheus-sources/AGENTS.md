# alpheus-sources

The readers below the buses (resources, backlight, sound, the PipeWire graph), the supervision of a source thread, and
the plain models the bus crates fill so that readers link no D-Bus.

- Layer: L3, a source. It may name L0 to L2; an edge to another L3 crate is a row of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: vocab, config, base, common, paint.
- Read first: `crates/alpheus-sources/src/lib.rs`, `crates/alpheus-sources/src/supervise/source.rs`,
  `crates/alpheus-sources/src/sound/pipewire/mod.rs`.
- Never in a log: a device's name, an app that captures, a track or an artist.

## Tests

- Its own: inline, `tests.rs` files and `resources/tests/`; recorded answers in `crates/alpheus-sources/tests/fixtures/`.
- Guards that read its files: `the_only_stream_is_pw_dump_monitor`, `the_privacy_module_has_no_panicking_path`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
