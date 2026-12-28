# Super+X panel: visual pass

The polish owed since the P1 panel merged (2026-11-27, `2026-11-26-superx-panel-design.md`): the
panel keeps its structure, behaviour and keys; only pixels change. Every pick below was made on
renders of the real painter (Ink dark and the default theme, scale 2), kept outside the repository.

## Why

On the owner's first look after the merge: margins, the off switch, the icons and the detail card
did not look finished. A fresh render on 2026-12-07 confirmed those and showed four more defects of
the same kind. The project's rule is that a TUI look is no excuse for uneven spacing or parts that
vanish on the background.

## Goals

1. **The list starts where the rest starts.** The box's outer margins are already equal (27 / 28 /
   27 / 27 px at scale 2, outer edge to the first chip or ink); the list's content (section labels,
   tiles) starts at 44 px from the left. It is brought in line with the search field, the tabs
   and the footer, on the same rule as the outer margins.
2. **The off switch is visible** on the list background and on the selection band, in Ink and in
   the default theme: its track is filled with a lighter tone (the render used 62 % `Fg` over the
   surface under it; 45 % looked unchanged in Ink), the knob as now. (Render: switch C.)
3. **Tiles are close to square**: 4 cells × 2 rows (≈ 67 × 80 px at scale 2) instead of 3 × 2, the
   name and description one cell further right, the same ring and glyph zoom (the zoom may grow if
   the wider tile allows it, builder's call on a render). The card's tile follows. (Render: tiles B.)
4. **The detail card opens with the tile and the title side by side**: the tile on the left; on
   its two rows, the name in bold and `<Category> · built-in|yours` dim; then one blank row, the
   description, the line, the actions, the hint, as now. (Render: card B.)
5. **Half a row between the search field and the tabs**, instead of the full blank row of the last
   pass (about 26 logical px, larger than every other gap).
6. **A small gap between consecutive two-line rows** (the render used 16 px at scale 2, about 8
   logical px; builder's call between a quarter and half a row). The box keeps its height: one
   fewer row shows, not a taller box. A section label right under a tool carries the same gap above
   it (owner's decision, after the first renders). One-line rows (levels below, choices) are unchanged.
   (Render: spacing C.)
7. **The search field and the tab pills stand out in Ink**: they get the tiles' ring (same alpha,
   same mechanism). The field's ring runs unbroken around the `Super` and `X` capsules at its right
   end (the spike's ring was cut there).
8. **Every section label starts at the same column**: `PINNED` and `RECENT` get a dot in `FgDim`,
   like the categories' hue dots.

## Non-goals

- No change to what the panel shows, its tabs, search, keys, letters or levels.
- No second font size, no new colour role, no theme key.
- Other surfaces (launcher modes, quick settings, centre) are untouched, except through shared
  painter code that must leave their pixels as they are.

## Anti-goals

- A fix that holds in Ink and fails in the default theme (or the reverse).
- Spacing faked with blank grid rows where the goal is a fraction of a row: the card's aired
  variant showed how loose full rows look.
- Memory or wake-ups for a visual change.

## Approaches considered

- **Tiles**: square 4 × 2 (picked: a stable icon column and the same ring as the field and tabs,
  one drawing language); the glyph alone with no frame (lightest look, the real alternative; drops
  the ring the field and tabs now share); 3 × 2 with a softer ring (keeps the tall shape the owner
  noticed).
- **Off switch**: lighter filled track (picked: visible in both themes and on the band); an
  outlined track (good in Ink, nearly gone on the default theme's band).
- **Card**: tile and title side by side (picked); today's order aired with blank rows (too loose,
  a half row being impossible in the grid).
- **Between rows**: a gap (picked: the most legible); a hairline with no gap (keeps every row but
  busier).

The owner left the picks to the agent on 2026-12-07 after seeing the boards.

## Constraints

- The fractional gaps (5 and 6) need the painter to place rows at pixel offsets, which it does not
  do today (the last pass chose a blank row for that reason). Hit tests, the box sizing and the
  equal-margins test must follow the same offsets: a click lands on the row drawn under it.
- `ShapeKind::Switch` and `ShapeKind::Tile` are drawn only by this panel today
  (`painter.rs`, `OFF_TRACK_ALPHA`, `TILE_RING_ALPHA`); the field's and pills' ring must not change
  the launcher's other modes unless the same defect is there.
- House rules: tests first and mutated to prove they bite (`CONTRIBUTING.md`); renders checked
  before delivery, the before/after kept for the owner.

## Tests the builder adds (each red first)

- Margins: the list's first ink sits at the same distance from the box edge as the field's chip
  (scale 1 and 2).
- Contrast: the off track against the list background and against the band, Ink and default,
  at least the ratio the tiles' ring has today (1.5).
- Ring: the field and each tab pill have a ring ≥ 1.5 to the surface in Ink and default; the
  field's ring is continuous past the capsules.
- Geometry: tile 4 cells wide; name column moved; the card's title on the tile's rows.
- Spacing: the gap field→tabs is between 0.4 and 0.6 of a row; consecutive two-line rows are
  separated by the chosen gap; a click in the gap hits nothing (or the nearest row, builder's
  call stated in the docs); the box height is unchanged.
- Labels: `PINNED` and `RECENT` start at the categories' label column.
- Snapshots updated; the other launcher modes' snapshots unchanged.

## Cost

Pixels only. Measured anyway (`docs/measurements.md`): the Tools PSS test before and after, no
growth beyond noise; no new thread, timer or allocation per frame.

## Left to the builder

- The exact off-track tone and gap sizes, within the ranges above, chosen on renders in both
  themes.
- How row offsets are carried from the grid to the painter and the hit tests.
- Whether the glyph zoom changes with the wider tile.
- Updating `docs/features/tools-menu.md` (construction, the rules its tests enforce) and
  `docs/images/` if the panel has a picture there.
