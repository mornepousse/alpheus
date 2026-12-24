# alpheus-paint

The painting core: fonts loaded once and capped glyph caches, pixel primitives over an ARGB buffer, corner masks, the
frame of a boxed surface. It knows neither a grid nor a widget.

- Layer: L0, the base. It names no crate above L0; its edges inside L0 are rows of `ALLOWED`
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-common`.
- Read first: `crates/alpheus-paint/src/lib.rs`, `crates/alpheus-paint/src/fonts.rs`,
  `crates/alpheus-paint/src/pixels.rs`.

## Tests

- Its own: inline, at the foot of the file tested; the overlay's in `crates/alpheus-paint/src/overlay/tests/`.
- Guards that read its files: `the_paint_crate_carries_neither_ratatui_nor_dbus`
  (`crates/alpheus-common/tests/boundaries.rs`), `the_painting_crate_starts_no_thread_timer_watch_or_command`
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
