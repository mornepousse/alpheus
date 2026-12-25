# alpheus-paint: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs             The painting core of the bar daemon and its overlays
  fonts.rs           The font system and glyph rasterising: fonts loaded once, glyphs shaped and cached
  memory.rs          `release_memory`: the pages of a one-off peak handed back to the system
  pixels.rs          Pixel primitives over a premultiplied ARGB8888 buffer (bytes B, G, R, A), as `wl_shm` takes it
  border/            The border of a boxed surface: its frame, the ink the frame is measured from and its colour
    frame.rs         The pixel frame of a boxed surface: its measures and its drawn edge
    frame_ink.rs     `FrameInk`, the colour a boxed surface's frame is drawn in
    ink.rs           `Ink`, where the ink of a capital letter sits in its row
  glyphs/            What the fonts are made of: the faces kept, a glyph shaped, its pixels blended
    blend.rs         A glyph's pixel blended onto the buffer
    inventory.rs     The faces worth loading: the inventory of a font directory and the database kept from it
    shaped_glyph.rs  `ShapedGlyph`, one glyph shaped for a character, and the code points that draw nothing
  masks/             The anti-aliased corner masks of rounded shapes, cached per radius and scale
    corner_mask.rs   `CornerMask`, the anti-aliased coverage of one rounded corner
    mask_cache.rs    The anti-aliased corner masks of rounded shapes, cached per radius and scale (a few hundred bytes each)
  overlay/           The pieces every overlay surface is made of: its grid, its decisions, its box and its scrim
    cells.rs         The cells of a boxed surface: how many fit, the box they make, the one under a point
    redraw.rs        `Redraw`, what a surface must do before it paints: resize, wait for its configure, size its pool
    repeat.rs        `Repeat`, what runs for each repeated key, and the keyboard bound with it
    scrim.rs         `Scrim`, a 1×1 surface stretched over one output: it catches a click outside the box, or dims
    scrim_fill.rs    `ScrimFill`, what a scrim is painted with
```
