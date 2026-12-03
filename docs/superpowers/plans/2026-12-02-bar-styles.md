# Bar styles Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository a lot (3 tasks) goes to one `alpheus-implementer`, then one `alpheus-reviewer` reviews the lot (AGENTS.md).

**Goal:** Repair `powerline` and `underline`, turn `translucent` into `ghost`, and add the named
styles of the spec, 23 in all, each costing nothing when not chosen.

**Architecture:** `BarStyle` (alpheus-common) grows to 23 values and maps each to a fixed triple
`StyleParts { shape, surface, decoration }`. Every consumer (placement, layout spacing, opaque
region, painter passes, reload, the control center's chrome and preview) matches on the part it
cares about, never on the 23 names. Each part is drawn once, in its own painter file.

**Tech Stack:** Rust, smithay-client-toolkit layer-shell, the in-house pixel passes
(`alpheus_paint`, `painter/blocks.rs`), ratatui for the control center.

**Spec:** `docs/superpowers/specs/2026-12-02-bar-styles-design.md` (mockups:
`docs/superpowers/specs/2026-12-02-bar-styles-mockups.html`; letters below refer to them).

## Global Constraints

- `flat` stays the default; `flat`, `islands`, `floating` render pixel-identical to `main` (their
  existing painter tests stay green unchanged).
- Every old value of `style` keeps working; `"translucent"` parses as `Ghost`; the Theme tab never
  writes `translucent`.
- No new dependency, thread, timer or polling. At rest, no wake-up under any style.
- Every colour is a theme role, a hue, or a mix of them; no literal colour except black shadows
  and the white top highlight of `raised` (alpha only).
- States win over hues in every style (low battery `warn`, etc.).
- Tests over styles iterate `BarStyle::ALL`; no per-style test written by hand where a table works.
- Opaque region never claims a transparent pixel, a corner or a shadow. Exclusive zone never
  reserves a shadow.
- One layer surface per output. If a shape seems to need more, stop the lot and write it in the
  plan's "Questions for the owner".
- English in the repository. Log lines are fixed words.
- All cargo work except `fmt` runs on pc-simu (remote `pc-simu-vpn`, remote worktree
  `~/projets/alpheus/.worktrees/bar-styles`); memory suites under `flock -o /tmp/alpheus-memory.lock`.

## Prior art (2026-12-02, one Craft Anything study)

- i3status-rust and starship draw powerline joins as a glyph whose fg is the previous block's bg and
  whose bg is the next block's: the seam disappears because the joint cell carries the next block's
  colour. Our pixel version: paint the next block first, the arrow or cap in the previous colour
  over it (Task 2.1, 2.2). i3status-rust has no per-side direction; ours mirrors by side.
- i3status-rust themes are one parameter struct with overrides; ashell has a two-value surface enum;
  ironbar is CSS only. Same conclusion as the spec: one enum mapped to a small parts struct, no
  branching on names inside drawing code.
- Layer-shell: input is the whole surface unless a region is set; one surface with transparent gaps
  is the usual way; the exclusive zone counts the margin (as `floating` already relies on).
- HyprPanel's chip structure could not be fetched; Task 5.1 follows the spec and mockup R.

## Review Focus

1. A bar narrower than its content under every new style (tiny output, many modules): no panic, no
   drawing outside the buffer, the drop order still applies — test
   `every_style_paints_a_tiny_bar_without_panic` (Task 1.2).
2. Scale 2 (HiDPI) for every new pixel pass: outlines, rails, caps and dots stay whole logical px
   and inside the band — test `every_style_paints_at_scale_two_inside_its_band` (Task 1.2, grows
   with each lot through the table).
3. Switching styles live between any two of the 23 (placement changes, surface resize): no leak,
   no stale exclusive zone — `style_switches_no_growth` extended to cycle all 23 (Task 7.2).
4. A bar with no group at all (empty `modules`) and a bar with only the clock, under each split
   shape and `notch` — test `split_shapes_with_no_or_one_group` (Task 6.1, 6.3).
5. Light mode presets (pale bar): the new strokes (rails, brackets, underline, outline) stay
   visible — contrast test `every_stroke_reads_on_light_presets` (Task 4.3).

---

## Lot progress

- [x] Lot 1 : foundations (enum, parts, routing)
- [x] Lot 2 : powerline, powerline-round, underline
- [x] Lot 3 : ghost, gradient, stripe, fade, raised
- [x] Lot 4 : halo, capsules, wells, rails, brackets
- [x] Lot 5 : chips, dots, dividers (+ hover)
- [x] Lot 6 : float-islands, wings, tab, notch
- [x] Lot 7 : docs, renders, measurements

---

## Lot 1: foundations

### Task 1.1: `BarStyle`'s 23 values and their parts

**Files:**
- Modify: `crates/alpheus-common/src/theme/settings.rs:98-135`
- Test: `crates/alpheus-common/src/theme/settings/tests.rs`

**Interfaces — Produces:**
```rust
pub enum BarStyle { Flat, Underline, Powerline, PowerlineRound,
    Floating, Ghost, Gradient, Stripe, Halo, Fade, Raised, Capsules, Rails, Wells, Chips, Dots, Brackets, Dividers,
    Islands, FloatIslands, Wings, Tab, Notch }
impl BarStyle {
    pub const ALL: [BarStyle; 23];            // the order above = the Theme tab's order
    pub fn name(self) -> &'static str;        // "powerline-round", "float-islands", ... (spec table)
    pub fn from_name(name: &str) -> Option<BarStyle>; // + "translucent" -> Some(Ghost)
    pub fn family(self) -> Family;
    pub fn parts(self) -> StyleParts;
}
pub enum Family { Plain, Band, Split }
pub enum Shape { Full, Islands, Band, TwoBands, Wings, Tab, Notch }
pub enum Surface { Solid, Ghost, Gradient, Stripe, Halo, Fade, Raised }
pub enum Decoration { Separators, Underline, Arrows, RoundCaps, Blocks, None,
    Capsules, Rails, Wells, Chips, Dots, Brackets, Dividers }
pub struct StyleParts { pub shape: Shape, pub surface: Surface, pub decoration: Decoration }
```
Mapping: Flat = Full/Solid/Separators; Underline = Full/Solid/Underline; Powerline = Full/Solid/Arrows;
PowerlineRound = Full/Solid/RoundCaps; Islands = Islands/Solid/Blocks; Floating = Band/Solid/None;
Ghost..Raised = Band/<that surface>/None; Capsules..Dividers = Band/Solid/<that decoration>;
FloatIslands = TwoBands/Solid/None; Wings, Tab, Notch = their shape/Solid/None. All `Copy, Eq, Debug`.
(`Shape` may need another name if it clashes in a crate that imports it; the center already has a
`Shape`: import as `settings::Shape as StyleShape` there.)

- [ ] **Step 1: failing tests** — `every_name_round_trips` (for each of `ALL`, `from_name(name()) == Some(s)`,
  names unique, 23 of them); `translucent_reads_as_ghost` (`from_name("translucent") == Some(Ghost)`,
  `Ghost.name() == "ghost"`, no style is named `translucent`); `parts_of_the_old_styles`
  (the six old mappings above); `families_in_tab_order` (`ALL` is Plain×4, Band×14, Split×5 in that order);
  `an_unknown_style_lists_the_23_names` (the existing warning's list, `translucent` absent).
- [ ] **Step 2: run** `ssh pc-simu-vpn 'cd ~/projets/alpheus/.worktrees/bar-styles && nix develop -c cargo test -q -p alpheus-common theme::settings'` — FAIL (no such variants).
- [ ] **Step 3: implement.** Every `match` on `BarStyle` elsewhere in the workspace now fails to
  compile: in this task only, make them compile by matching the new variants with the arm of the
  old style they resemble (Ghost → Translucent's arm; other Band styles → Floating's; Split → Islands'
  ; PowerlineRound → Powerline's). Task 1.2 and 1.3 replace those arms.
- [ ] **Step 4: run** the same command plus `cargo build --workspace` — PASS.
- [ ] **Step 5: commit** `feat(theme): twenty-three bar styles, each a shape, surface and decoration`.

### Task 1.2: the daemon matches on parts

**Files:**
- Modify: `crates/alpheus-daemon/src/placement.rs`, `layout.rs:79-91` (`spacing`), `background.rs:75-125`
  (`opaque_rects`), `painter.rs:348-404` (`paint_bar`), `watch.rs:480-496` (`shape_change`).
- Test: `placement.rs` tests, `layout/tests.rs`, `background.rs` tests, `painter/shape_tests.rs`, `watch/tests.rs`.

**Interfaces — Consumes:** Task 1.1. **Produces:**
- `Placement::for_style(style: BarStyle, bar_height: u32) -> Placement` matches on `parts().shape`
  and `parts().surface` (later lots add arms; this task: Band, TwoBands, Notch → today's floating
  placement; everything else → plain).
- `pub(crate) fn band_rows(style: BarStyle, surface_height: u32, scale: i32) -> (u32, u32)` in
  `painter.rs`: the physical rows of the bar band inside the surface (floating today: `0..height − shadow`).
  Every pass draws the band through it; later lots change it for Halo, Raised, Notch.
- `shape_change` sets `placement: Placement::for_style(old) != Placement::for_style(new)` (any bar
  height, compare at a fixed 30) and notes the opacity when `new.style.parts().surface == Surface::Ghost`.
- `spacing`: `Separators` only for `Decoration::Separators`; `Blocks` for every other.
- `blocks::pills(bg)` decided on parts: true under `module_colors = pills` for Islands, FloatIslands,
  Capsules, Wells, Chips (text part), Brackets (inside), Powerline; false elsewhere (looks like
  `full`, as under `flat` today). `PowerlineRound` is hued already.
- `paint_bar` dispatches background by `decoration`/`surface`, cell clip by decoration, edges by shape.
  New parts without a pass yet draw as `Floating` (Band) or `Islands` (Split) do. Ghost keeps
  translucent's drawing until Lot 3.

- [ ] **Step 1: failing tests** — `placement_follows_the_shape` (every Band/TwoBands/Notch style
  gets floating's placement, every Full/Islands style the plain one); `only_flat_uses_separators`
  (spacing table over `ALL`); `a_placement_change_is_noticed_between_any_two_styles` (table over
  pairs of `ALL`: `placement` true iff the two placements differ); `every_style_paints_a_tiny_bar_without_panic`
  (each of `ALL`, widths 1, 7, 40 px, scale 1 and 2); `every_style_paints_at_scale_two_inside_its_band`
  (no non-transparent pixel below `band_rows().1` + shadow rows, none outside the buffer);
  `pills_applies_where_the_spec_says` (table over `ALL`).
- [ ] **Step 2: run** `cargo test -q -p alpheus-daemon --lib` on pc-simu — FAIL.
- [ ] **Step 3: implement** as above; the old six keep their exact pixels.
- [ ] **Step 4: run** the lib tests — PASS, and the existing painter snapshots unchanged.
- [ ] **Step 5: commit** `refactor(bar): route every style pass through its parts`.

### Task 1.3: the control center knows the 23 styles

**Files:**
- Modify: `crates/alpheus-center/src/app/appearance.rs:50-66` (`STYLES`, `style_label`),
  `ui/appearance.rs:62-170` (the `Style` row) and `:295-480` (`fill`, `mini_blocks`), `theme.rs:77-85` (`Shape::of`),
  `app/mouse.rs` (style chips' targets).
- Test: `ui/appearance/tests.rs` (+ insta snapshots), `app/appearance/tests.rs`, `theme.rs` tests.

**Interfaces — Consumes:** Task 1.1 (`family()`, `parts()`).
- `style_label(s)` is the name in title case with the hyphen as a space (`"Powerline round"`).
- `Shape::of(style)`: Plain → as today (`Flat`, `Line`, `Arrow`, PowerlineRound → `Arrow`); Band → `Float`;
  Split → `Round`.
- The `Style` row becomes three labelled lines, `Plain`, `Band`, `Split`, each the family's chips,
  wrapping like the current row. ←/→ move through the 23 in `ALL` order across lines; a click picks.
- The preview is built from parts: shape first (full row, floating inset row, islands holes, two
  bands, wings at the edges, tab inset, notch with the clock centred), then decoration in cells
  (`│` before a group for rails/dividers, `(`…`)` for brackets, `●` for the icon under dots, a
  filled first cell for chips, holes for capsules/wells as islands do), surface not shown.
  One function per part; no 23-arm match.

- [ ] **Step 1: failing tests** — `the_style_rows_list_every_style_once_by_family`;
  `arrows_walk_the_23_styles_in_order` (wraps at both ends as the row does today);
  `a_click_on_any_chip_applies_it` (table over `ALL`, extends the `mouse.rs` test);
  `the_tab_never_writes_translucent` (load `style = "translucent"`, apply, file says `ghost`);
  `shape_of_each_style` extended to `ALL`; one insta snapshot per family of the preview
  (`appearance_preview_<name>` for powerline-round, capsules, dots, float-islands, notch).
- [ ] **Step 2: run** `cargo test -q -p alpheus-center` on pc-simu — FAIL.
- [ ] **Step 3: implement.**
- [ ] **Step 4: run** — PASS; review the new snapshots by eye (`cargo insta review` locally is not
  available: read the `.snap.new` files) and accept.
- [ ] **Step 5: commit** `feat(center): the Theme tab offers the 23 bar styles by family`.

---

## Lot 2: powerline, powerline-round, underline

### Task 2.1: `powerline` repaired (mockup B)

**Files:** Modify `crates/alpheus-daemon/src/painter/powerline.rs`; Test `painter/shape_tests.rs`.

Decisions:
- Fills: `pill_bg` and `raised` alternating as today (`base`); under pills, hues as today.
- Joins: the free cell between two neighbouring blocks of the same side is painted with the *next*
  block's fill, and the arrow is drawn over it in the previous block's fill (left side points
  right, right side points left). No `bar_bg` shows between two blocks of one side.
- The outermost arrow of each side (into the free middle) is drawn over `bar_bg` as today.
- All fills are painted before any arrow, so no later fill cuts an arrow's tip.
- Icons follow `module_colors` like every style (the default `icons` gives the mockup).

- [ ] **Step 1: failing tests** — `powerline_joins_show_no_bar_between_blocks` (at every joint
  column between two left blocks, no pixel equals `bar_bg`); `powerline_arrow_tip_is_whole`
  (the tip row's pixel at the joint cell's far edge −1 is the arrow's fill, at scale 1 and 2);
  `powerline_arrows_point_to_the_centre` (left blocks' arrow right, right blocks' left).
- [ ] **Step 2: run** `cargo test -q -p alpheus-daemon --lib painter` — FAIL.
- [ ] **Step 3: implement** in `powerline::background`.
- [ ] **Step 4: run** — PASS. Mutation: swap the joint fill back to `bar_bg`, see the first test fail.
- [ ] **Step 5: commit** `fix(bar): powerline blocks join without gaps, arrows whole`.

### Task 2.2: `powerline-round` (mockup D)

**Files:** Create `crates/alpheus-daemon/src/painter/roundcaps.rs`; Modify `painter.rs` dispatch; Test `painter/shape_tests.rs`.

Decisions: each block filled with its hue (no hue → `accent`), text and icons inked with
`blocks::on_fill`; between two blocks of one side, a half-disc of radius = band height / 2 in the
previous block's fill, its flat side on the block's edge, overlapping the next block (left side caps
bulge right, right side caps bulge left); the outermost caps over `bar_bg`. Anti-aliased like
`arrow_coverage`. Opaque region: the full bar (Full shape).

- [ ] **Step 1: failing tests** — `round_caps_bulge_toward_the_centre`; `round_caps_are_antialiased`
  (an edge pixel is strictly between the two fills); `round_blocks_ink_reads_on_their_hue` (every
  glyph ink vs its fill ≥ 3:1 on all presets, dark and light).
- [ ] **Step 2–4:** run, implement, run (mutation: draw the cap at the wrong side).
- [ ] **Step 5: commit** `feat(bar): powerline-round style`.

### Task 2.3: `underline` repaired (mockup G)

**Files:** Modify `background.rs` (`underline_blocks`, `underline_lines`), `painter.rs` (Clip::Underline);
Test `painter/shape_tests.rs`, `layout/tests.rs`.

Decisions: no `·` separators (Blocks spacing, from Task 1.2); no `pill_bg` fills; the bar on
`bar_bg`; under every group a 2 logical px line in the group's hue (no hue → `accent`) whatever
`module_colors` says; above it, a vertical gradient of that colour from alpha 0.22 at the line to
0 at 70 % of the band height; the 1 px bottom border line across the bar kept; the active
workspace keeps today's marking (accent text, accent underline).

- [ ] **Step 1: failing tests** — `underline_has_no_separator_dots`; `every_group_is_underlined_in_its_hue`
  (table over a grid with hued and unhued groups, `module_colors = none` included);
  `the_glow_fades_upward` (alpha at line > mid > 70 % row = bar_bg exactly).
- [ ] **Step 2–4:** run, implement, run (mutation: gate the lines on `module_colors` again).
- [ ] **Step 5: commit** `fix(bar): underline marks every group in its hue, no dots, no fills`.

---

## Lot 3: band surfaces I

All three tasks add passes to a new `crates/alpheus-daemon/src/painter/surfaces.rs`, called by
`paint_bar` for `Shape::Band` after the band's rounded silhouette is known (reuse
`floating::edges` corner masks; the silhouette is the same for every Band surface).

### Task 3.1: `ghost` (mockup K)

Decisions: inside the band, `bar_bg` at alpha `0.5 × opacity` (default opacity 0.8 → 0.4); a
1 logical px outline in `accent` following the rounded silhouette, opaque; no shadow; no blocks;
`floating`'s placement and spacing. Opaque region: empty. `shape_change` notes an opacity change
under Ghost only.

- [ ] **Step 1: failing tests** — `ghost_claims_no_opaque_region`; `ghost_veil_follows_opacity`
  (centre pixel alpha = round(255 × 0.5 × opacity) for 0.3, 0.8, 1.0); `ghost_outline_is_accent_and_whole`
  (top row inside the corners is accent, at scale 1 and 2); `ghost_has_no_shadow`.
- [ ] **Step 2–4:** run, implement, run.
- [ ] **Step 5: commit** `feat(bar): ghost style replaces translucent`.

### Task 3.2: `gradient` and `stripe` (mockups N, P)

Decisions: `gradient` = floating + a 2 logical px outline along the silhouette whose colour runs
linearly in x from `purple` (left end) through `blue` (middle) to `cyan` (right end).
`stripe` = floating + a 2 logical px `accent` line along the band's bottom, between the two corner
arcs (not into them). Opaque region and placement: floating's.

- [ ] **Step 1: failing tests** — `gradient_outline_runs_purple_blue_cyan` (sampled at x = r, w/2, w−r−1
  on the top row); `stripe_stays_between_the_corners`; both at scale 2.
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): gradient and stripe styles`.

### Task 3.3: `fade` and `raised` (mockups V, W)

Decisions: `fade` = floating with, over `bar_bg`, `purple` at alpha 0.2 at the left end falling
linearly to 0 at 35 % of the width, and `blue` likewise from the right end. `raised` = band filled
with a vertical gradient from `raised` (top row) to `bar_bg` (bottom row), a 1 logical px top
highlight of white at alpha 0.13 between the corners, and a 6 px shadow from alpha 0.5
(`RAISED_SHADOW = 6`): `Placement` gives Raised a surface `bar + 6`, `band_rows` follows. Opaque
region: floating's (the gradient is opaque).

- [ ] **Step 1: failing tests** — `fade_tints_only_the_ends` (centre pixel == bar_bg);
  `raised_is_lighter_at_the_top`; `raised_shadow_is_deeper_and_unreserved` (placement: surface
  bar + 6, exclusive zone bar).
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): fade and raised styles`.

---

## Lot 4: halo and decorations I

### Task 4.1: `halo` (mockup S)

Decisions: the glow needs room on top and sides: `Placement` for Halo has margin
`HALO_MARGIN = 2` (top, left, right) and draws the band inset `FLOAT_MARGIN − HALO_MARGIN = 4`
logical px from the surface's top, left and right, so the band sits exactly where `floating`'s
does; surface height `4 + bar + 4`; exclusive zone `4 + bar` (windows start where they do under
floating); input region the band's rows from the top. Glow: `accent`, alpha 0.4 at the band's
edge falling linearly to 0 at 4 px out, following the rounded silhouette; then floating's shadow.
Opaque region: the band without corners, offset by the inset.

- [ ] **Step 1: failing tests** — `halo_band_sits_where_floating_does` (band's on-screen rect
  = floating's for the same output); `halo_glow_fades_outward`; `halo_reserves_no_glow`.
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): halo style`.

### Task 4.2: `capsules` and `wells` (mockups L, Q)

New file `painter/decorations.rs`. Decisions: `capsules` = floating; each group a capsule in the
islands rows (`island_y`) and radius (`island_radius`), filled with its hue mixed 18 % over
`bar_bg` (no hue → `pill_bg`); under pills, the full hue and pill inks. `wells` = band filled with
`pill_bg`; each group a well in the islands rows filled with `bar_bg` darkened 35 % toward black,
its top 2 logical px shaded by a black gradient alpha 0.45 → 0 (inner shadow). Both clip cell
backgrounds to their block like `islands`.

- [ ] **Step 1: failing tests** — `capsules_are_tinted_by_their_hue`; `wells_are_darker_than_the_band`;
  `wells_top_rows_are_shaded`; pills: `pills_fill_capsules_with_the_full_hue`.
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): capsules and wells styles`.

### Task 4.3: `rails` and `brackets` (mockups M, U)

Decisions: `rails` = floating; in the free cell before each group, a 2 logical px vertical line
centred in the cell, 55 % of the band's height, centred vertically, in the group's hue (no hue →
`muted`). `brackets` = floating; around each group, two 1 logical px rounded brackets (vertical
stroke 65 % of the band's height, top and bottom hooks 3 px long, radius 3 px) in the group's hue
(no hue → `muted`), in the free cells on each side of the group.

- [ ] **Step 1: failing tests** — `rails_stand_before_each_group`; `brackets_hug_each_group`;
  `every_stroke_reads_on_light_presets` (rails, brackets, underline, ghost outline vs `bar_bg`
  ≥ 1.5:1 on every light preset — contrast helper of the existing contrast tests).
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): rails and brackets styles`.

---

## Lot 5: decorations II

### Task 5.1: `chips` (mockup R)

Decisions: floating band; each group a chip in the islands rows, radius 6 logical px, filled
`pill_bg`; its first cell (the icon; for groups that start with text, no square) gets a square
background in the group's hue (no hue → `accent`) from the chip's left edge to that cell's right
edge, and the icon glyph inked with `blocks::on_fill` of that hue. Pills: the chip's text part takes
the hue.

- [ ] **Step 1: failing tests** — `chips_icon_sits_on_its_hue`; `chips_text_on_pill_bg`;
  `a_group_without_icon_gets_no_square`.
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): chips style`.

### Task 5.2: `dots` (mockup T)

Decisions: floating band; for each hued group, the glyph of its first cell (its icon) is not
drawn; instead a filled anti-aliased disc, diameter 0.4 × band height (whole logical px), centred
in that cell, in the group's hue; states still win (a `warn` battery's dot is `warn`). Groups
without hue keep their glyphs. The text pass learns "skip this cell's glyph" through a small
fixed array of columns (no allocation per frame).

- [ ] **Step 1: failing tests** — `dots_replace_the_icon`; `a_warn_state_colours_the_dot`;
  `dots_allocate_nothing_per_paint` (the existing no-allocation test pattern of the painter).
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): dots style`.

### Task 5.3: `dividers` and its hover (mockup X)

Decisions: floating band; a 1 logical px `border` vertical hairline in the free cell between two
groups, full band height minus 6 px top and bottom. Hover: the group under the pointer gets a
`pill_bg` fill in the islands rows. It reuses the pointer handling the tooltips use
(`session_bus/hover.rs`, `HoverChange`): a repaint happens only when the hovered *group* changes
(enter, leave, cross a group boundary), never on motion inside one, never under any other style.
No timer.

- [ ] **Step 1: failing tests** — `dividers_sit_between_groups`; `hover_repaints_only_on_group_change`
  (a sequence of motion events inside one group asks for no repaint; crossing asks for one; leave
  asks for one); `no_hover_repaint_under_other_styles`.
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): dividers style with hover highlight`.

---

## Lot 6: split shapes

### Task 6.1: `float-islands` and `wings` (mockups H, J)

Decisions: one surface. Left band: from the first group's start to the last left-side group's end
(`Grid::split`), plus the usual pad; right band: from the first right-side group's start to the end.
`float-islands`: floating placement; each band rounded `FLOAT_RADIUS` on all corners with floating's
shadow. `wings`: plain placement (top edge, full width, zone = bar); each band square at the screen
edge and top, its inner bottom corner rounded `FLOAT_RADIUS`, shadow below. Between bands:
transparent; input stays the whole bar's rows (spec: clicks in the gap reach the bar). Opaque region:
each band without its rounded corners. No group on one side → no band there; no group at all → nothing
drawn, opaque region empty.

- [ ] **Step 1: failing tests** — `two_bands_leave_the_middle_transparent`;
  `wings_touch_the_screen_edges`; `split_shapes_with_no_or_one_group`; opaque-region table over both.
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): float-islands and wings styles`.

### Task 6.2: `tab` (mockup I)

Decisions: `Placement` margin `(0, TAB_INSET, 0, TAB_INSET)` with `TAB_INSET = 48` logical px, surface
`bar + FLOAT_SHADOW`, exclusive zone `bar`, input the bar's rows; one band, square top corners,
bottom corners `FLOAT_RADIUS`, floating's shadow. An output narrower than `2 × TAB_INSET + 200` px
uses inset 0 (the band then spans the width).

- [ ] **Step 1: failing tests** — `tab_hangs_from_the_top_inset`; `tab_on_a_narrow_output_spans_it`;
  `tab_top_corners_are_square`.
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): tab style`.

### Task 6.3: `notch` (mockup O)

Decisions: `Placement` margin `(0, FLOAT_MARGIN, 0, FLOAT_MARGIN)`, surface
`FLOAT_MARGIN + bar + FLOAT_SHADOW`, exclusive zone `FLOAT_MARGIN + bar`, input the top
`FLOAT_MARGIN + bar` rows; `band_rows` = `FLOAT_MARGIN..FLOAT_MARGIN + bar`. Layout (`layout.rs`,
`lay_out_styled`): under `notch` the clock group is taken out of the order and placed centred on the
surface; the left modules must end and the right modules start at least 2 cells away from it,
else the clock goes back to its place in the order and the bar draws as `float-islands`. Painter:
the clock group sits in a tab from row 0 to the band's bottom, 2 cells of pad each side, bottom
corners `FLOAT_RADIUS`, top square, shadow; the rest as `float-islands`' two bands. No clock module →
`float-islands`.

- [ ] **Step 1: failing tests** — `notch_centres_the_clock`; `notch_falls_back_when_too_narrow`;
  `notch_without_clock_is_two_bands`; `notch_reaches_the_top_edge` (row 0 of the clock's tab is
  opaque, row 0 elsewhere transparent); click zones: `a_click_on_the_centred_clock_opens_the_calendar`
  (the zone moved with the clock).
- [ ] **Step 2–4.** - [ ] **Step 5: commit** `feat(bar): notch style, the clock in a centred tab`.

---

## Lot 7: docs, renders, measurements

### Task 7.1: the documentation

Files: `docs/features/themes.md` ("Bar styles": the 23, by family, sizes and choices recorded by
each task, pills per style, opacity under ghost, translucent's rename), `docs/configuration.md`
(`style` table and default comment), `docs/decisions.md` (one entry: named styles over internal
parts; translucent → ghost; shadows never reserved; gap clicks reach the bar), `CHANGELOG.md`
(Unreleased: Changed powerline, underline, translucent → ghost; Added 18 styles),
`docs/features/bar.md` line 10–12 if it names the styles. Module docs (`//!`) of every new painter
file follow `docs/STYLE.md`. Commit `docs(themes): the twenty-three bar styles`.

### Task 7.2: measurements (own agent, budget 45 min / 150k tokens)

- `tests/memory/bar_modules.rs`: `startup_pss_per_style` and `at_rest_no_wakeups_under_each_style`
  iterate `BarStyle::ALL` names (the crate is a dev-dependency there, else a literal list checked
  against `ALL` by a unit test); `style_switches_no_growth` cycles all 23.
- Run on pc-simu, release, `nice -n 19`, `flock -o /tmp/alpheus-memory.lock`, back to back with
  `main` built in its own target dir: per-style PSS, 0 wake-ups at rest per style, switches, and the
  size of `alpheus-demon` and `alpheus` binaries (base vs branch). Before starting: check, read-only,
  who holds the lock and leftover `fake-record`/`sleep` processes; report, never kill.
- Record in `docs/measurements.md` and the README's Memory table if a figure moves.
- Commit `test(memory): every bar style measured; docs(measurements): figures`.

### Task 7.3: renders

- An `#[ignore]`d test `render_every_style_for_the_docs` in `painter/tests.rs` (or the place the
  painter's PNG tests live) that paints the sample bar (anonymised data as in today's images:
  "Page web — Mozilla Firefox", 92 %, 8 %, 8.0G, 67°, 3 notifications, Sun 15 Nov 13:17) under each of
  `ALL` on Catppuccin dark, real font, ×2, over a fictional gradient wallpaper, and writes
  `docs/images/style-<name>.png` through the `png` crate already in the tree; only when
  `ALPHEUS_RENDER_DIR` is set.
- Replace the six old images (keep the names that still exist; remove `style-translucent.png`,
  add `style-ghost.png`), `themes.md` shows all 23; README shows `flat`, `floating`, `powerline`,
  `capsules`, `float-islands`, `notch`.
- Commit `docs(images): renders of the twenty-three bar styles`.

---

## Questions for the owner

(Filled during execution: product-visible choices taken without the owner because he asked for an
unattended night run. Each says what was chosen and why; all are reversible.)

- Ghost's veil is `0.5 × opacity` (0.4 by default) so that the default `ghost` looks like the
  mockup; `opacity = 1.0` gives a veil of 0.5, never opaque.
- `TAB_INSET = 48` px, `HALO_MARGIN = 2`, `RAISED_SHADOW = 6`, rails 55 %, brackets 65 %:
  taken from the mockups.
- The Theme tab's `Style` row is three labelled lines (Plain, Band, Split).
- `dots`: every icon of a hued group becomes a dot in its own colour; groups without a hue
  (launcher, bell, power, everything under `module_colors = "none"`) keep their glyphs.
- `site/images/styles.png` and `docs/images/themes.png` still show the old styles: not regenerated.
- `powerline-round`: blocks without a hue (launcher, workspaces) take the two alternating greys of
  `powerline`, not the accent as mockup D shows: with the accent, the active workspace vanished
  (`accent_container == accent` in most presets) and two hueless neighbours merged.

## Progress notes

- Lot 1 done (7bac1be5..849e493b), reviewed and approved. Kept deviations: underline keeps
  Separators until Task 2.3 (then `only_flat_and_underline_use_separators` changes); `pills` keeps
  Floating and Ghost as before (Ghost loses it in Task 3.1, no blocks); arrow keys clamp (existing
  behaviour), not wrap; Ghost keeps translucent's placement and blocks until Task 3.1 (`floats()`).
  Review minors carried: preview right-band test `appearance.rs:573` (Lot 2); `style_tests.rs`
  tautological shadow assert (Lot 2); stale `translucent` comments in `blocks.rs`, `background.rs`,
  `theme.rs:62`, `ui/shape.rs` (Task 3.1); `window-87x26` fixture name and control-center.md:136
  scrolling note (Task 7.1).
- Lot 2 done (9b974d50..0e0c5454), reviewed; one fix round (powerline-round hueless blocks
  alternate `pill_bg`/`raised`). Underline now lays out with Blocks spacing.
- Lot 3 done (`ba99fb21..4d215209`), reviewed and approved; commits rewritten so each builds alone.
  `CornerMask::shrunk_at` (alpheus-paint) draws strokes without new cache entries. Minors carried
  to Lot 4: add Gradient, Stripe, Fade, Raised to `every_claimed_opaque_px_is_painted_opaque`
  (`shape_tests.rs:853`); unroll the one-element loop at `shape_tests.rs:144`; the Theme tab
  preview draws pills for every band style while the daemon only does for Floating
  (`ui/appearance.rs:345-352`): align the preview on `blocks::pills`' table.
- Lot 4 done (33288034..92f8400d), reviewed and approved, one fix round (halo glow takes no
  input; tiny surfaces saturate; stroke contrast test reads painted ink). Halo plumbs a
  `band_inset` (4) through placement, painter, columns, pointer (`bar_pointer.rs`) and popup
  anchors. For Lot 7: add a headless test comparing halo and floating (a window's y from
  `get_tree`, and the calendar popup's rectangle after a click on the clock: both equal).
- Lot 5 done (f43fe8ef..2466012b), reviewed and approved. Icon cell = first private-use glyph
  of a group; chips stay `pill_bg` under pills; dots' disc has an even diameter; hover keeps
  `(output, first cell)` on `Bar.hover`. Minors carried to Lot 6: `bar_pointer.rs:80-85` reads the
  groups from `surfaces[i].last`, which it clears itself: take them from `bar.grid(...)` (or leave
  the slot when `last` is None) so a failed draw does not toggle repaints; comment at
  `state.rs:196` on the stale-start-column limit; `dots_replace_the_icon`: plain `assert_ne!`.
- Lot 6 done (e2e871af..c71e0a05), reviewed and approved. `Placement::for_output` (tab inset 0
  under 296 px), re-placement on output resize, `placed_from = u32::MAX` for same-height
  re-placements; `band_top`/`band_offset`, `split`/`centred` geometry; notch clips the title, centred
  from 69 columns with default modules. Carried to Lot 7: re-place before drawing in
  `update_output` (`wayland.rs:1142-1149`); stale doc at `wayland/placing.rs:50-53,71-73`; record in
  `themes.md` that under notch the 6 px strip above the side bands takes clicks.
- Lot 7 headless tests (from the Lot 4 and Lot 6 reviews), in `tests/headless_session/`:
  halo vs floating (a window's y from `get_tree`, calendar popup rectangle after a clock click:
  equal); tab on a wide output (inset 48, zone = bar), then output resized under 296 px (re-placed
  with margin 0, painted, not frozen); runtime switches wings ↔ tab ↔ floating (each bar repaints
  after its configure, open popup closed); notch (surface at y 0, zone 28, a window's top at 28,
  clock click opens the calendar at 28); float-islands (a gap click changes no window focus, zone =
  floating's); wings (zone = bar).
- Lot 7 done: headless tests of the placed shapes (6, full suite 357/357), renders of all 23
  (`docs/images/style-*.png`, `painter/doc_renders.rs`), measurements (every style within +314 KB
  of flat, 0 wake-ups at rest, switches +2…+22 KB, `alpheus-demon` +52 KB, `alpheus` +8 KB), and
  the docs. A headless test red since Lot 3 (translucent log line) fixed in 32c70269.
