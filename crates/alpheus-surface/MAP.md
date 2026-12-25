# alpheus-surface: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs           What a layer-shell surface of alpheus shares: the pieces the bar and the lock both use
  deadline.rs      One calloop timer at a deadline while something is pending, and none otherwise
  boxed/           A boxed surface's content: rows of cells and the pixel shapes, lines and graphs around them
    content.rs     `Boxed`, a boxed surface's content, and the rows it is built from
    edge.rs        What a box's outermost content is: the frame's margins are measured to it
    graph.rs       A graph over a rectangle of cells, drawn in pixels
    series.rs      One series of a graph: points in permille, oldest first
    shape.rs       A rounded shape under a rectangle of cells, drawn in pixels before the cells
    shape_kind.rs  What a `Shape` is, which sets its fill and its corners
  grid/            The grid of cells: what one screen shows, and where a click lands
    cell.rs        `Cell`, one character of a grid and its style
    cells.rs       `Grid`, the cells of one row, written only through `Grid::write`, with its zones and its blocks
    group.rs       `Group`, one block of the bar's grid
    group_kind.rs  `GroupKind`, what a block of the bar holds
    hue.rs         `Hue`, one of the theme's seven hues
    style.rs       `Style`, how a cell is drawn: its tints and its weight
    tint.rs        `Tint`, the role of the theme a cell is drawn in
    truncate.rs    A text cut to a number of cells, at its end or in its middle
    zone.rs        `Zone`, the cells a click reaches a target through
  keys/            The keys a keyboard surface understands: a keysym with the layout applied, and its text
    composing.rs   `Composing`, whether a compose sequence may be half typed
    key.rs         `Key`, what a keyboard surface understands of a key press
    mods.rs        `Mods`, the modifiers held with a key
    translate.rs   A keysym, its text and its modifiers turned into a `Key`
  paint/           Painting a grid of cells, and a boxed surface, into a shared-memory buffer
    boxes.rs       What a flat grid and a boxed surface add to the cell loops
    color.rs       A tint resolved to its colour in the theme's roles
    fill.rs        `Fill`, what is painted for one cell's background
    grid_paint.rs  `Fonts` painting a flat grid and a boxed surface: the lock's two drawings and the bar's `flat`
    on_block.rs    The pills' text colours over a block's cells, and the cells whose own colours win
    pieces.rs      The loops over a grid's cells: the backgrounds a policy picks, and the glyphs
    plot.rs        A graph's series in pixels: whole-pixel columns that tile the width exactly at any scale
    round.rs       Rounding a block's corners onto what lies outside it, in premultiplied ARGB8888 pixels
    shapes.rs      Painting the shapes of a `Boxed` and where its rows start
  retired/         Wayland objects whose last reference must not be dropped inside calloop's dispatch
    list.rs        `Retired`, the released objects still held elsewhere, dropped after the dispatch
    shared.rs      `Shared`, whether someone else still holds a Wayland object
```
