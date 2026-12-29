# alpheus-bar: map

What the bar paints, by role. One line per file, from the file's own `//!` first sentence; a role folder's line
is its `mod.rs`'s (`the_map_lists_every_file`, `the_map_says_what_the_file_says`).

```
src/
  lib.rs              What the bar paints and how a command is started, one folder per role.
  input/              What the pointer does on the bar: buttons, wheel, clicks, the zone under it, tooltips.
    button.rs         `Button`, a pointer's button on the bar or over a popup, wheel directions included.
    pointer.rs        Where a pointer is on a bar, in the band's own coordinates: the geometry, no event.
    popup_pointer.rs  `PopupPointer`, what a pointer does over an open popup.
    tooltips.rs       The one-line text shown when the pointer rests on a module: its glyphs spelled out.
    wheel.rs          `Wheel`, scroll events added up into notches, and a notch as a tray item's gesture.
    actions/
      mod.rs          `ClickAction`, a click or a wheel turn turned into a command.
      bound.rs        `Bound`, what a button the user bound does (`[bindings.<module>]`).
      click.rs        What a click at a position reaches: the zone under it, its module and its action.
      direct.rs       The clicks the daemon answers itself, starting no command.
      run.rs          A command started through the executor, without waiting for it.
  launch/             How a command is started: the runner, the session's entries, the question, the delays.
    confirm.rs        `ConfirmStep`, the question before a reboot, a power off or anything that asks first.
    run.rs            `RunContext`, what every feature that starts a program shares.
    session.rs        `Session`, the entries the quick panel and the power menu share.
    shutdown.rs       The scheduled shutdown's words: the chip's minutes and the Tools menu's choices.
  layout/             From the state to a screen's grid: segments, blocks, and what a narrow bar drops.
    bar.rs            The layout's entry, `Bar::grid`: from the state to one screen's grid.
    battery.rs        The battery's chip and its tooltip: the laptop's charge, then the peripherals.
    grid.rs           `Grid`, the cell grid of `alpheus-surface` with the `Target` a click on a zone reaches.
    icons.rs          The glyph that stands for an application, from the name the compositor gives it.
    piece.rs          `Piece`, one run of a segment's text, in one style, with its own zone if it has one.
    placement.rs      `Placement`, where a bar's layer surface sits, per style.
    segment.rs        `Segment`, what one module gives the layout: pieces, click zone, whether it stretches.
    spacing.rs        The cells between the segments: separators, pads, gaps, and where the free space goes.
    target.rs         `Target`, what a click on a zone reaches: a workspace, a module or a tray icon.
    zone.rs           `Zone`, a span of the bar's grid and the target a click on it reaches.
    segments/
      mod.rs          The cells of each system module and of the small blocks beside them.
      glyphs.rs       The glyphs of the modules, one constant each.
      resources.rs    The resources' segment: an icon and a figure per item, and a byte rate.
      tray.rs         The tray's segment: one piece and one click zone per icon.
      workspaces.rs   The workspaces' segment: one piece and one click zone per workspace of the output.
  paint/              The bar's painting: the painter, its per-style passes, the look, the geometry.
    background.rs     `Background`, the bar's shapes: everything of a style that is not text.
    bar_frame.rs      `BarFrame`, a bar's last frame, kept so that the next one draws only the columns that changed.
    bar_geometry.rs   `BarGeometry`, a bar's cells in logical px, and the opaque region each style claims.
    canvas.rs         `Canvas`, the band one frame's passes paint, with what every pass reads to paint it.
    decorations.rs    The decorations of the band styles: what is drawn around or under each group.
    doc_renders.rs    The documentation's images: the sample bar under every style, on a wallpaper.
    look.rs           What a bar's style asks of its background pass, and the cell-background clip it implies.
    painter.rs        `BarPaint`, the grid drawn into a shared-memory buffer, cell by cell.
    rect.rs           `Rect`, a rectangle of a surface in logical px: what an opaque region is made of.
    spans.rs          `Spans`, the runs of columns a frame draws again, and the runs it skips around them.
    surfaces.rs       The band surfaces: how the one rounded band `floating` draws is filled and edged.
    styles/
      mod.rs          The passes of the bar styles, one file per look.
      blocks.rs       The block styles' passes, `islands` and `pills`, and the shared pixel helpers.
      floating.rs     The `floating` pass: one rounded band, its pills blocks and the shadow below it.
      halo.rs         The `halo` pass: `floating`'s band moved to its spot, and the glow around it.
      powerline.rs    The `powerline` pass: full-height blocks joined by anti-aliased arrows.
      roundcaps.rs    The `powerline-round` pass: `powerline`'s blocks joined by half-discs, not arrows.
      split.rs        The split shapes' silhouettes: `float-islands`, `wings`, `tab`, the notch's side bands.
  state/              The bar's pure state: what the sources have said, and nothing else.
    bar.rs            `Bar`, the state itself: what each source last said, and `apply`, which changes it.
    capture_view.rs   `CaptureView`, what the bar paints of the privacy indicators, set by the daemon.
    failed.rs         `Failed`, the failed units of the two managers, and their total.
    feed.rs           `Feed`, the three states of what the bar keeps of a source: waiting, down, ready.
    msg.rs            `Msg`, what a source can say to the bar.
    modules/
      mod.rs          `ModuleSpec`, every per-module fact of the bar: one row of `MODULES` per `ModuleId`.
      needs.rs        `NeedsOf`, what the configured modules ask for together, and the OSD's kinds.
      row.rs          `ModuleRow`, the lookup of a module's row: `ModuleId::spec`.
      table.rs        `MODULES`, the table itself: one row per `ModuleId`, in its declaration order.
  widgets/            The small pieces a popup's grid is made of: the list, the level bar, the switch.
    boxed.rs          `Boxed`, a boxed surface's content with the bar's targets.
    level.rs          The level row of the OSD's pill and the quick panel's sliders: glyph, bar, percentage.
    list.rs           Lists drawn as rows of cells, shared by every box and menu.
    row.rs            `Row`, one row of a list, and how it is written into a grid.
    switch.rs         The switch a row shows on its right: the quick panel's toggles, the launcher's rows.
```

Tests: each role's `tests/` folder holds one test file per tested file; snapshots in
`crates/alpheus-bar/src/layout/tests/snapshots/`. `crates/alpheus-bar/src/paint/testing.rs` is the PNG writer the
crates above use in their tests.
