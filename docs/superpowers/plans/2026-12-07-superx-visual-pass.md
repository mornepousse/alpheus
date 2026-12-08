# Super+X panel visual pass: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development, in batches
> (`AGENTS.md`, "Token economy"): one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot,
> the final review of the branch in its own session. Steps use checkboxes for tracking.

**Goal:** the eight pixel fixes of the spec on the Super+X panel, with its structure, keys and
behaviour unchanged and every other surface's pixels unchanged.

**Architecture:** rows and shapes of a `Boxed` gain a vertical *nudge* in eighths of a row, read by
the painter and by the hit test from one layout function, so the panel can place rows half a row
up (field → tabs) and leave a fraction of a row between tools. The card, whose rows would otherwise
inherit the list's gaps, is drawn in an overlay of its own rows. A `Look` on the `Sheet` keeps the
launcher's modes (which share `render_sheet`) on today's drawing; only the Tools sheet takes the
new one.

**Tech stack:** Rust, the daemon's grid → painter pipeline (`grid.rs`, `list.rs`, `painter.rs`),
`launcher/view/panel.rs`, `launcher/tools/panel.rs`, insta snapshots, the painter's pixel tests.

**Spec:** `docs/superpowers/specs/2026-12-07-superx-visual-pass-design.md` (read it whole first).

**Branch / worktree:** `feat/superx-visual-pass` in `.worktrees/superx-visual-pass`.

## Global constraints

- Pixels only: no change to what the panel shows, its tabs, search, keys, letters or levels.
- No second font size, no new colour role, no theme key.
- Every surface other than the Super+X panel paints the same pixels as before (launcher modes,
  quick settings, centre, bar, menus): a zero nudge and an empty overlay are today's drawing.
- Every fix holds in Ink (dark) **and** the default theme, at scale 1 and 2.
- Fractions of a row are nudges, never blank grid rows.
- No memory, thread, timer or wake-up for a visual change; the panel still renders only on events.
- Owner's pick (2026-12-07): the selection band stays at the common margin column and the tile's
  left edge sits on the band's left edge.
- House rules: each test red first, then a mutation that proves it bites (`CONTRIBUTING.md`);
  `nix develop -c` for every cargo command; English everywhere; one logical change per commit
  with the session's trailers.

## Decisions this plan makes (technical, the spec left them to the builder)

- **Unit:** an *eighth* of a row (`EIGHTHS = 8` per row). The view never needs a pixel size; the
  painter turns `n` eighths into `(n * row_height).div_euclid(8)` physical px, and the hit test
  uses the same formula.
- **Values:** the gap field → tabs is 4 eighths (0.5 row: the blank row stays in the grid and
  every row from it down to the footer's line is nudged −4); the gap between consecutive two-line
  items is `ITEM_GAP = 3` eighths (≈ 8 logical px at the default 22 px row), tunable to 2 or 4 on
  the renders. The pane's capacity is `pane_rows * 8 + 4` eighths.
- **A click in a gap hits nothing** (`Click::Inside`); written in `docs/features/tools-menu.md`.
- **The launcher's modes keep `Look::Classic`**: the spec's non-goals keep them untouched, so the
  field and pill rings, the 4-wide tile and the card layout are `Look::Panel` only. Whether the
  launcher takes the same pass later is the owner's call (note it in the final report).

## Review focus

1. **A click lands on the row drawn under it**: at scale 1 (odd pixel arithmetic) a pointer in the
   lower half of the lifted tab row, or on the last pixel row of a tool after three gaps, hits that
   tab or tool, not its neighbour (Task 6).
2. **Letters reach exactly the tools drawn** once gaps shrink the page: the model's window and the
   view's window agree, scrolled to the end and at the top (Task 5).
3. **The launcher's modes are untouched**: their `Boxed` has every nudge 0 and no overlay; their
   snapshots and pixels match (Task 4).
4. **A box without a tab row** (one mode) and **a narrow box without a card** still draw the half
   row and the gaps without overlap (Task 4, Task 5).
5. **The card in a short pane or with a long name**: the name beside the tile is cut at the card's
   width, nothing is drawn under the card's bottom row (Task 8).

---

- [x] Lot 1: painter foundations (Tasks 1–3), no visible change

### Task 1: review renders of the panel

**Files:** Modify `crates/alpheus-daemon/src/launcher/view/tests.rs` (the `painted` helper);
Create `crates/alpheus-daemon/src/launcher/view/renders.rs` (`#[cfg(test)] mod renders;` in
`view.rs`).

- [x] Give `painted` a `roles: &Roles` parameter (callers pass `Roles::default()`); move it to a
  `pub(super)` helper the new module can use.
- [x] Add `#[ignore] fn render_the_tools_panel_for_review()`: inert unless `ALPHEUS_RENDER_DIR` is
  set (as `painter/doc_renders.rs`); writes `superx-<theme>-<view>.png` at scale 2 for Ink dark and
  the default theme, views `home` (`panel_box(PINNED)`), `search` and `category` (the fixtures the
  snapshot tests already build). Reuse `doc_renders`' `write_png` (make it `pub(crate)`).
- [x] Run it once into a `mktemp -d` and keep that folder as the **before** set; its path goes in
  the lot's report.
- [x] Commit `test(launcher): render the Super+X panel for review`.

### Task 2: nudged rows, nudged shapes, an overlay

**Files:** `crates/alpheus-daemon/src/grid.rs`, `crates/alpheus-daemon/src/list.rs`,
`crates/alpheus-daemon/src/painter.rs`, `crates/alpheus-daemon/src/launcher/view.rs`
(`ring_shape`); Test: `crates/alpheus-daemon/src/painter/tests/shapes.rs` (or a new
`painter/tests/nudge.rs` wired like the others).

**Interfaces (produced):**
- `pub const EIGHTHS: i32 = 8;` in `list.rs`.
- `Grid::set_nudge(&mut self, eighths: i16)`, `Grid::nudge(&self) -> i16` (default 0): the row is
  drawn `eighths` eighths of a row below its slot (negative: above).
- `Shape.nudge: (i16, i16)`: eighths its top and bottom edges move; `ring_shape` sets `(0, 0)`.
- `Boxed.overlay: Vec<(usize, Grid)>`: rows painted after the main ones, at slot `usize` (in
  `Boxed` coordinates, as `rows`) and their own nudge; cells left blank paint nothing. Empty on
  every surface but the panel.
- In `painter.rs`: `fn row_y(top: u32, slot: usize, nudge: i16, row_height: u32) -> u32` (top +
  slot × rh + `(nudge * rh).div_euclid(8)`, saturating at 0); used for rows, overlay rows, shapes
  (each edge with its own nudge), separators (the nudge of the separator's row), and the
  first/last-row bleed of `paint_boxed`. Graphs keep row 0 nudges.

- [x] Tests first: `a_row_nudged_half_a_row_draws_its_ink_half_a_row_lower` (a `Boxed` with one
  `x` cell, nudge +4: its ink's top moves by `rh / 2` at scale 1 and 2);
  `a_shape_nudge_moves_each_edge` (`Band` with `(−4, 0)`: its top rises `rh/2`, bottom stays);
  `a_separator_follows_its_row_s_nudge`; `an_overlay_row_paints_over_blank_cells_only` (main row's
  text kept where the overlay row is blank); `zero_nudges_paint_the_same_pixels` (a busy `Boxed`
  painted with nudges set to 0 explicitly equals the same one built without touching them).
- [x] Run: `nix develop -c cargo test -q -p alpheus-daemon nudge 2>&1 | tail` → red.
- [x] Implement; mutate (`row_y` ignoring the nudge) and see the first two go red.
- [x] Full daemon suite green (`cargo test -q -p alpheus-daemon | tail`), clippy clean.
- [x] Commit `feat(painter): rows and shapes nudged by eighths of a row, an overlay of rows`.

### Task 3: hit tests at an eighth of a row

**Files:** `crates/alpheus-daemon/src/launcher/surface.rs` (`hit_cell`), `crates/alpheus-paint/src/overlay.rs`
(only if the eighth is computed there), `crates/alpheus-daemon/src/launcher/view.rs` (`hit`),
the `hit` functions it dispatches to; Test: `launcher/surface/tests.rs`.

**Interfaces (produced):**
- `hit_cell(...) -> Option<(u16, u16, u8)>`: the cell and the eighth of its row under the pointer
  (`0..8`, `floor(8 × (y_phys − row_top) / row_height)`, from the same fitted frame).
- `view::hit(l, b, column, row, eighth: u8) -> Option<Click>`; `panel::hit`/`hit_sheet` and
  `panel::launcher_hit` take `eighth` too; `binds::hit` and the list's path ignore it.

- [x] Test first: `a_press_reports_the_eighth_of_its_row` (row top → 0, middle → 4, last pixel
  row → 7, at scale 1 and 2); existing hit tests updated to the new tuple and still green.
- [x] Implement; mutate (eighth always 0), red, restore.
- [x] Commit `feat(launcher): a press knows the eighth of the row it lands on`.

- [x] Lot 1 reviewed, fixes in, lot ticked and committed.

  Progress note (Lot 1, 2026-12-07): before renders in `/tmp/tmp.MkcCwToGdm/` (scale 2, Ink and
  default, home/search/category; regenerate from `4a204f69` (render test, nothing else changed) if the folder
  is gone). Changes from the plan after review: `EIGHTHS` and the eighth under the pointer live in
  `alpheus-paint/src/overlay.rs` (`cell_and_eighth_under_fitted`, `list::EIGHTHS` re-exports it);
  the eighth is the largest `k` with `row_y(k) ≤ d`, i.e. `((8*(d+1)).div_ceil(rh) - 1).min(7)`,
  so a click agrees with the painter's `div_euclid` rounding; `row_y` and shape painting moved to
  `painter/shapes.rs` (size ceilings); `Grid::without_edges` keeps the nudge; the bottom bleed ends
  at the unnudged frame edge. `hit_sheet`'s `_eighth` is unused until Task 6.

---

- [x] Lot 2: the half row and the gaps (Tasks 4–6)

### Task 4: `Look`, the window in eighths, the half row under the field

**Files:** `launcher/view/sheet.rs` (`Look`, `Sheet.look`), `launcher/view/panel.rs`
(`geometry`, `render_sheet`, `model_rows`, `fit`), `launcher/view/panel/tools.rs` (`Look::Panel`),
`launcher/view/panel/launcher.rs` (`Look::Classic`), `launcher/tools/panel.rs` (`window_of`,
`window`), `launcher/tools/nav.rs` and `launcher/model/tools.rs` (`set_pane_lines`); Tests: a new
`launcher/view/panel_tests.rs` (`#[cfg(test)] mod panel_tests;` in `view.rs`) for every new view
test of Lots 2–3 (`view/tests.rs` is already 1,500 lines).

**Interfaces (produced):**
- `pub enum Look { Classic, Panel }` in `sheet.rs`; `Sheet.look: Look`.
- In `launcher/tools/panel.rs`: `pub const HEAD_LIFT: usize = 4; pub const ITEM_GAP: usize = 3;`
  and `pub fn pane_eighths(pane_rows: usize, look_panel: bool) -> usize` (`pane_rows * 8`, `+ 4`
  for the panel).
- `window_of(rows: impl Iterator<Item = (bool, usize)>, top, selected, capacity)` unchanged in
  shape, its heights and capacity now in eighths (a label 8, an item `lines * 8`); `Slot.at` and
  `Slot.lines` in eighths.
- `Launcher::set_pane_eighths(usize)` / `nav`'s field renamed `pane_eighths`, the same unit the view
  uses, so a letter still reaches only the tools drawn.

- [x] Tests first (in `panel_tests.rs`): `the_tabs_sit_half_a_row_under_the_field` (the tab row's
  nudge is −4 and the field's 0: gap in rows = (3·8 − 4 − 2·8)/8 = 0.5, asserted within
  0.4..=0.6); `without_tabs_the_line_sits_half_a_row_under_the_field`;
  `the_launcher_s_modes_keep_every_nudge_at_zero` (All, Apps, a prefix: every `Grid::nudge`, every
  `Shape.nudge` 0 and `overlay` empty); `a_letter_reaches_only_the_tools_drawn` (home scrolled to
  its end: the model's lettered tools = the items `render_sheet` drew).
- [x] Implement: rows from the blank row (index 2) to the footer's line (exclusive) nudged −4 under
  `Look::Panel`, their shapes `(−4, −4)`, the card's shape `(−4, 0)`; capacity from
  `pane_eighths`. `Look::Classic` passes the old numbers × 8.
- [x] Snapshots: text snapshots do not show nudges; any change in `panel_*`/`tools_*` must be
  explained in the commit body, launcher snapshots must not change.
- [x] Mutate (`HEAD_LIFT` 0), red; commit `feat(launcher): half a row between the panel's field and tabs`.

### Task 5: a gap between tools, the card in the overlay

**Files:** `launcher/view/panel.rs` (`render_sheet`, `draw_card`, `model_rows`),
`launcher/tools/panel.rs` (`window` heights), tests in `panel_tests.rs` and the box-size test of
`view/tests.rs` (`the_box_holds_six_tool_rows_when_the_output_allows`).

**Interfaces:** a two-line item directly after a two-line item carries `ITEM_GAP` eighths above it,
counted in its height in both `window` (nav) and the view's call of `window_of`; one-line rows and
labels carry none. `model_rows` for the panel: `(capacity + ITEM_GAP) / (16 + ITEM_GAP)`, at least 1.
The card's lines are written in `Boxed.overlay` rows (slot = their pane row, nudge −4) instead of
the main rows; the card's shapes take `(−4, −4)`.

- [x] Tests first: `consecutive_tools_are_a_gap_apart` (second tool's first row nudge − first
  tool's second row nudge = `ITEM_GAP`); `a_label_follows_its_tool_without_a_gap`;
  `one_line_rows_keep_no_gap` (a level's choices); `the_box_keeps_its_height` (layout rows
  before = after for the same output); `the_card_s_lines_stay_evenly_spaced` (overlay rows' nudges
  all −4, whatever the list's gaps); `no_ink_under_the_footer_s_line` (painted: nothing of the pane
  drawn past the separator's top).
- [x] Update `the_box_holds_six_tool_rows_when_the_output_allows` to the count the gap leaves
  (the spec: one fewer row shows, the box keeps its height); say so in the commit body.
- [x] Implement; mutate (`ITEM_GAP` 0), red; commit `feat(launcher): a gap between the panel's tools`.

### Task 6: a click lands on the row drawn under it

**Files:** `launcher/view/panel.rs` (`hit_sheet`), tests in `panel_tests.rs`.

**Interfaces:** `hit_sheet(s, b, column, row, eighth)`: position `y8 = row * 8 + eighth`; a drawn
grid row covers `[slot * 8 + nudge, slot * 8 + nudge + 8)`; the tab row, the list's rows and the
chips map through the same layout `render_sheet` drew (one shared function, e.g.
`fn placed(s, &g) -> Placement`, not a second computation); in a gap → `Click::Inside`.

- [x] Tests first: `a_click_in_a_gap_hits_nothing`; `a_click_on_the_lower_half_of_a_tab_hits_it`;
  `every_drawn_tool_is_hit_where_it_is_painted` (via `painted` at scale 1 and 2: the band's
  first and last pixel rows of each drawn tool, converted back through `hit_cell`, give its
  `Click::Result`); `a_chip_is_hit_on_its_nudged_row`.
- [x] Implement; mutate (ignore `eighth`), red; commit `fix(launcher): the panel's hit test follows its nudged rows`.

- [x] Lot 2 reviewed, renders checked by the implementer (gap 2, 3 or 4 eighths picked on the Ink
  and default renders, the pick in the report), lot ticked and committed.

  Progress note (Lot 2, 2026-12-07): owner's picks on the renders: `ITEM_GAP = 3` (two tools fewer
  on a 232×49 category, accepted), and **a label right after a tool carries the same gap** (spec
  and `tools-menu.md` updated; `a_label_after_a_tool_is_a_gap_apart`). Built as: one placement in
  `launcher/view/panel/layout.rs` (`list`, `covers`, `row_nudge`) shared by `render_sheet` and
  `hit_sheet`; one page in `tools/panel.rs` (`panel_page(pane_rows) -> (capacity, gap)`) shared by
  `Look::Panel`, nav, `fit` and `model_rows`; existing clicks press eighth `MID = 3`. Renders after
  Lot 2: `/tmp/tmp.WlKE7EPipy/` (gap trials in `/tmp/tmp.dKRskOdmMV/gap{2,3,4}/`).
  For the final report, deferred by the owner: the Keybindings level (`binds.rs`) and the levels
  below the home (choices, prompt) keep today's whole blank row and no gaps, so entering a level
  moves the content down half a row; a later pass, with the launcher's modes.

---

- [x] Lot 3: the look (Tasks 7–9)

### Task 7: the list starts at the common margin; every label has a dot

**Files:** `launcher/view/panel.rs` (`draw_label`, `item_row`, the empty text), `launcher/view/panel/tools.rs`
(lines 104–105), tests in `panel_tests.rs`.

- [x] Tests first: `the_list_starts_where_the_field_starts` (painted, scale 1 and 2, Ink and
  default: the leftmost ink of the list pane outside the band — label dot, tile ring — is at the
  field chip's left pixel, ±1); `pinned_and_recent_start_at_the_categories_label_column` (their
  dot is `●` in `Tint::FgDim`, their text at the same column as a category's).
- [x] Implement under `Look::Panel`: labels, tiles and one-line names from `list.0` (was
  `list.0 + 1`); the band unchanged at `list.0` (owner's pick: the tile's edge on the band's);
  `Label::Pinned`/`Label::Recent` → `Some(Tint::FgDim)`.
- [x] Mutate, red; commit `fix(launcher): the panel's list starts at the common margin`.

### Task 8: square tiles, the card's title beside its tile

**Files:** `launcher/view/panel.rs` (`push_tile`, `item_row`, `chip_columns`, `draw_card`),
`painter.rs` only if the glyph zoom changes, tests in `panel_tests.rs`.

**Interfaces:** `push_tile(t, y, x, width: u16, shapes)`; `TILE_COLUMNS_PANEL: u16 = 4`
(`Look::Classic` keeps 3). Name and description at `tile + 5` (today's column, the tile now
starts one cell left).

- [x] Tests first: `a_panel_tile_is_four_cells_by_two_rows`; `the_name_column_moves_with_the_tile`
  (name and description start at `list.0 + 5`); `the_card_s_title_sits_on_the_tile_s_rows`
  (card tile at `(top + 1, x)`, the name bold at `x + 5` on its first row, `<Category> · built-in`
  dim on its second, then one blank row, the description); `a_long_name_is_cut_beside_the_tile`;
  `a_short_card_draws_nothing_under_its_bottom`; launcher cards keep today's stacked layout.
- [x] Implement; on the renders decide whether `TILE_GLYPH_ZOOM` grows (it is shared by every tile:
  only if the launcher's 3-wide tiles still pass `a_tile_glyph_is_larger_than_the_text_and_stays_inside_its_tile`);
  say which in the report.
- [x] Mutate, red; commit `feat(launcher): square tiles and the card's title beside its tile`.

### Task 9: a visible off switch; rings on the field and the tabs

**Files:** `painter.rs` (`OFF_TRACK_ALPHA`, `ShapeKind` arms, a shared ring-then-fill helper),
`list.rs` (`ShapeKind`), `launcher/view/panel.rs` (`field`, `tab_strip`, `capsule` inside the
field), `painter/tests/shapes.rs`, tests in `panel_tests.rs`.

**Interfaces:** `ShapeKind::Ringed(Tint)`: a chip with the tile's ring (`fg_dim` at
`TILE_RING_ALPHA` over what is under it, 1 logical px, then the fill), used by the field and every
tab pill under `Look::Panel`. `ShapeKind::Key(Tint)`: a capsule inset 2 logical px more than a chip
at top and bottom, used for the field's `Super` `X` capsules under `Look::Panel`, so the field's
ring passes them unbroken. The off track: `mix(roles.fg, under, OFF_TRACK_ALPHA)` with
`OFF_TRACK_ALPHA = 62` (tuned on renders, not below what passes the tests).

- [x] Tests first: update `a_switch_draws_its_knob_on_the_side_of_its_state` to the `Fg` track;
  `the_off_track_and_a_tile_stand_out_of_the_surface_under_them` keeps ≥ 1.5 on the list, the band
  and the card, Ink and default, **and its knob ≥ 3.0 against the track**;
  (ring part done in `0d88a789` and `3648908a`) `the_field_and_each_tab_have_a_ring` (painted, Ink and default: ring pixel vs surface ≥ 1.5);
  `the_field_s_ring_is_unbroken_past_its_capsules` (the ring's top and bottom pixel rows are ring
  colour at every column under the capsules); the launcher's field and tabs still `Chip`.
- [x] If no track tone gives both track ≥ 1.5 and knob ≥ 3.0 in both themes, **stop: BLOCKED**,
  report the measured ratios; the knob bound is not loosened without the owner.
- [x] Mutate (ring alpha 0, `Key` inset 0), red; commit
  `fix(painter): the off switch shows, the panel's field and tabs get the tiles' ring`.

- [x] Lot 3 reviewed, lot ticked and committed.

  Progress note (Lot 3, 2026-12-07): Tasks 7, 8 and the ring half of Task 9 done, reviewed,
  fixes in (frame tests moved to `launcher/view/frame_tests.rs` for the size ceiling; the `Key`
  capsule is inset `(2, 1)` logical px so `Super`'s descender stays inside; Recent's dot tested).
  Owner's pick: the margin guardrail paints without the rows' text (`painted_with(.., false)`), so
  the label dot's anti-aliasing fringe at scale 1 no longer counts; shapes moved 2 px still fail it.
  `TILE_GLYPH_ZOOM` unchanged (2.0 barely differs and would change the launcher's tiles). Ring
  contrast: Ink 3.31, default 2.86, both scales. Renders: `/tmp/tmp.0fy6vsiDEe/` (rings),
  `/tmp/tmp.rs3jh585Xj/` (Tasks 7–8), zoom 2.0 trial `/tmp/tmp.pIMDAimSDp/`.
  **Off switch BLOCKED, owner's call:** sweeping `mix(fg, under, a)` with the knob in `fg`, only
  a = 22–23 passes track ≥ 1.5 and knob ≥ 3.0 (scale 2: default band 1.51 / 3.05), and that track
  is weaker than today's `fg_dim` at 70 % (default list 2.86, band 1.53, card 1.92; Ink 3.31, 2.40,
  2.86). Options: (A, implementer's pick) the `Fg` track at 62 % with the off knob in the dark
  surface colour (`popup_bg` or `pill_bg`), ≈ 5:1 on the Ink list, but the spec keeps the knob
  "as now"; (B) keep today's track. Also for the owner: the Keybindings level's tabs stay plain
  chips (one line in `binds.rs` to ring them); the margin guardrail no longer sees text placed
  one column into the margin (only PINNED's column is pinned elsewhere).

  Resolution (2026-12-08, owner's picks): **option A** for the off switch (`4e643c8f`): the off
  track is `mix(fg, under, 62)`, the off knob `popup_bg` (better than `pill_bg`: default list 5.20
  vs 3.99). Same at scale 1 and 2, track vs surface / knob vs track: Ink list 6.20 / 6.20, band
  4.55 / 7.35, card 5.35 / 6.84; default list 5.20 / 5.20, band 2.80 / 6.89, card 3.51 / 6.31.
  Only the panel's tools sheet produces `ShapeKind::Switch`, so no other surface changes (a
  `PanelSwitch` split, `0e6ce598`, guarded nothing and was reverted in `989dea6f`). The
  Keybindings level's tabs (`3de789f9`) and field (`234ad10f`) are ringed too; test renamed in
  `22c5855b`, docs in `7f1e51e8`. Reviewed: no critical issue; both review points fixed. Left for
  a later pass: the other levels below the root keep a plain chip field and the classic card,
  so Keybindings now differs from its siblings. No render shows the switch or Keybindings level
  (renders of this round: `/tmp/tmp.scEa6RmsbA/`).

---

- [x] Lot 4: renders, cost, docs (Task 10)

### Task 10: after renders, measurement, documentation

**Files:** `docs/features/tools-menu.md` (construction: nudges, overlay, `Look`, the gap and the
click-in-gap rule; the rules its tests enforce), `docs/ARCHITECTURE.md` only if it describes
`Boxed`'s fields, `CHANGELOG.md` (Unreleased), `docs/decisions.md` (the eighth unit and `Look`,
one entry).

- [x] Run Task 1's render into a new `mktemp -d` (the **after** set); report both folders' paths
  for the owner. Nothing goes into `docs/images/` without the owner (no panel picture is there today).
- [x] Memory: `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1 --exact tools::tools_pss_open_and_closed`
  against the branch's base built in its own target dir (`docs/measurements.md`); no growth beyond
  noise; also `alpheus-launch` is untouched (no measurement needed, say so).
- [x] Full checks: `cargo fmt --all --check` on touched files, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, the headless suite at `nice -n 19`.
- [x] Commit `docs(launcher): the Super+X panel's visual pass`.

- [x] Lot 4 reviewed; then the final review of the branch in a dedicated session.

  Progress note (Lot 4 and final review, 2026-12-07): docs in `d463e5c2` and `4054f97d`. After
  renders `/tmp/tmp.T9e7tepiKq/` (before: `/tmp/tmp.MkcCwToGdm/`). Memory on the P16 against
  `1dfba3eb`: PSS +50…+100 KB (code), anonymous within noise (one leak-bound miss of 4 KB, three
  clean reruns alone). Full checks green except the headless `tray::no_hover_timer_where_none_may_arm`,
  which fails on `main` too (its config still uses the retired `[tray] tooltips`; a separate fix).
  Final review (one reviewer for Lot 4 and the branch, owner's overnight go): no critical or code
  defect; doc fixes in `4054f97d`. Verdict: ready to merge once the owner settles the off switch.
  Left for the owner: the off switch (Lot 3 note); the 18 commits of the spec, plan and Lots 1–2
  lack the `Claude-Session:` trailer and `74c299b1` has no body (a rebase would rewrite the hashes
  the notes cite); the changelog's day "(7)" follows the merge day.
