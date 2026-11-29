# Control center as a layer-shell surface Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Per `AGENTS.md`, execution goes by batch: one `alpheus-implementer` per batch below, then one `alpheus-reviewer` for that batch; tick the batch's box when it is reviewed and merged into the plan's branch.

**Goal:** `alpheus` started without a terminal (Super+A, a bar click, the Tools menu) opens the
control center as a centred layer-shell box painted by the daemon's painter; started from a terminal
(or with `--terminal`) it runs the terminal version as today. One drawing (`ui/`) for both.

**Architecture:** Three packages change shape. `alpheus-center` (new) holds the state and the
drawing (`app/`, `ui/`, themes, fuzzy, external tools), with no Wayland. `alpheus-paint` (new) holds
what the daemon and the surface both paint with: fonts, glyphs, pixel primitives, corner masks, the
frame, the launcher's overlay pieces, and a new RGB cell painter; no ratatui, no D-Bus. `alpheus`
becomes the binary: mode choice, single instance, and the surface front (a ratatui `Backend` whose
buffer `alpheus-paint` paints, xkb keys and pointer turned into crossterm events, a calloop loop
running the same turn as `app/run.rs`).

**Tech Stack:** Rust 2024, ratatui 0.30 (crossterm types), smithay-client-toolkit 0.21 (layer
shell, xkbcommon, calloop), cosmic-text 0.19, xkeysym, libc. No new dependency.

**Spec:** `docs/superpowers/specs/2026-11-28-control-center-surface-design.md`.

**Branch and worktree:** `feat/control-center-surface` in `.worktrees/control-center-surface`.
Batches B and C are independent once A is merged into the branch: each may run in its own worktree
(`.worktrees/ccs-paint`, `.worktrees/ccs-input`), merged back before D.

## Global Constraints

- Every cargo command in `nix develop -c …`; headless and memory suites at `nice -n 19`; the memory
  suites release only.
- Tests first, each failing for the stated reason, then mutated to prove it bites.
- No new dependency in the workspace; no new thread, timer, buffer or dependency in the resident
  daemon; the resident budget (15 MB at rest) untouched.
- `ui/` is neither rewritten nor duplicated: every snapshot test of `ui/` passes unchanged at every
  commit. A task that needs to edit a `ui/` snapshot is wrong.
- The surface behaves like the terminal for the same key or click: `App::on_key`, `App::on_mouse`
  and their tests do not change.
- While open, no wake-up beyond today's loop (one turn per 100 ms at most, `run.rs`'s poll); after
  close the process is gone.
- Never call a session tool for real: `FakeExecutor`, or fake tools on the test's private `PATH`
  (the fixtures of `crates/alpheus-common/tests/fixtures`). Never touch the owner's session or
  daemon; headless tests only through the isolated sway harness; afterwards `pgrep` on the PIDs you
  started finds nothing. No `pkill`, `killall` or pattern kill.
- Logs are fixed words (guardrails): never a tab's content, an argv, a unit name, a device.
- Never loosen a guardrail. `the_tui_does_not_carry_wayland` is retargeted (Task 2), not weakened.
- A move or rename of files is its own commit, with no other change in it.
- English everywhere; one logical change per commit, `type(scope): …`, a body saying why, the
  session's two trailers; stage by name, read `git diff --cached` before committing.
- **Every task ends with a RAM measurement of each part it touches, recorded in
  `docs/measurements.md`**: the daemon by `crates/alpheus-daemon/tests/memory.rs`, the terminal
  control center by `crates/alpheus/tests/memory.rs`, the surface by Task 15's test once it exists;
  release, back to back against `main` 38b79019 built in its own target directory, 3 runs each;
  trust deltas. A task with no measurement is not done.
- Docs listed in the spec's "Docs to update" change in the commit of the task that changes what they
  describe; Task 16 completes them.

## Review Focus

1. **Run from a terminal, or over SSH with `WAYLAND_DISPLAY` inherited.** A TTY on stdin and
   stdout must give the terminal version whatever the environment → Task 8
   (`a_tty_runs_the_terminal_even_with_a_wayland_display`).
2. **Wide symbols (Nerd Font icons, CJK) and the cell ratatui leaves blank after them.** The glyph
   spans two cells, the shadow cell paints no glyph over it → Task 5
   (`a_wide_symbol_spans_two_cells`) and Task 7 (`the_cell_after_a_wide_symbol_paints_no_glyph`).
3. **A crashed instance left its socket file.** The next start must open a box, not hang or exit
   silently → Task 10 (`a_stale_socket_without_the_lock_is_replaced`).
4. **An output too small for 87 × 26 cells** (1366 × 768 at scale 2 is 683 × 384 logical). The box
   fits and `ui/` draws its classic layout → Task 7 (`box_cells_shrinks_to_the_output_and_never_exceeds_it`).
5. **A stop (SIGTERM, logout) while a tool's terminal is open and the box hidden.** The same close
   runs: queued requests sent, an open display trial reverted → Task 13
   (`a_stop_while_hidden_runs_the_same_close`).

---

## Batch A: Shared ground, no visible change (Tasks 1–4)

- [x] **Batch A done** (implemented, reviewed, merged into `feat/control-center-surface`)

After this batch nothing a user sees has changed; the daemon's painter tests, its memory suite and
the control center's memory suite are the proof.

### Task 1: The settings the surface reads move to `alpheus-common`

**Files:** Create `crates/alpheus-common/src/config/font.rs`, `crates/alpheus-common/src/config/terminals.rs` (or the module layout `config.rs` already uses); modify `crates/alpheus-daemon/src/config.rs` (`FontConfig` becomes a re-export), `crates/alpheus-daemon/src/launcher/config.rs` (`terminal`, `terminal_hold` defaults from common), `docs/configuration.md` only if a default's wording moves.

**Interfaces — Produces:**
```rust
// alpheus_common::config::font
#[derive(Debug, Clone, PartialEq, Deserialize)] pub struct FontConfig { pub family: String, pub size: f32, pub fallback: Vec<String> } // moved verbatim, same Default, same serde attributes
pub fn bar_font(path: &Path) -> (FontConfig, Option<String>);   // reads only `[font]` of bar.toml; other tables ignored; missing file → default, no warning; invalid `[font]` → default + fixed warning
// alpheus_common::config::terminals
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Terminals { pub terminal: Vec<String>, pub terminal_hold: Vec<String> }
impl Default for Terminals { /* ["foot","-e"], ["foot","--hold","-e"] */ }
pub fn launcher_terminals(path: &Path) -> (Terminals, Option<String>); // only those two keys of launcher.toml, same validation as the daemon's (non-empty argv)
```

- [ ] Failing tests (common): `bar_font_reads_only_the_font_table` (a bar.toml with `[font]` and unknown tables → the font, no warning); `a_missing_bar_toml_gives_the_default_font`; `an_invalid_font_table_gives_the_default_and_a_warning`; `launcher_terminals_default_to_foot`; `an_empty_terminal_is_refused_like_the_daemon_does`.
- [ ] Failing test (daemon, has both readers): `the_daemon_and_common_read_the_same_font_and_terminals` (three fixture texts: `BarConfig::from_text(t).font == bar_font(..)`, `LauncherConfig` terminals == `launcher_terminals(..)`).
- [ ] Run `nix develop -c cargo test -q -p alpheus-common font` and `-p alpheus-daemon same_font` → fail (absent).
- [ ] Implement; the daemon parses through the same types, its behaviour unchanged (`config/tests.rs` passes untouched).
- [ ] Mutate: change the common default family → the parity test fails.
- [ ] Measurement: daemon `startup_pss_per_source` and control center memory test, back to back, 3 runs (expect noise); row in `docs/measurements.md`.
- [ ] Commit `refactor(config): the bar font and the launcher's terminals are read in alpheus-common`.

### Task 2: The control center's state and drawing move to `alpheus-center`

**Files:** Move `crates/alpheus/src/{app,ui,theme.rs,theme_file.rs,fuzzy.rs,external_tools.rs,lib.rs}` and `crates/alpheus/tests/{first_render.rs,guardrails.rs,fixtures}` to `crates/alpheus-center/`; create `crates/alpheus-center/Cargo.toml`; modify root `Cargo.toml` (member, `alpheus-center` in `[workspace.dependencies]`), `crates/alpheus/Cargo.toml` (depends on `alpheus-center`), `crates/alpheus/src/main.rs`, `crates/alpheus/src/lib.rs` (new, thin: `pub use alpheus_center::*;` for now), `crates/alpheus-common/tests/boundaries.rs`, `flake.nix` (`.#alpheus` tests list), guardrail file paths, `docs/ARCHITECTURE.md` (package map).

**Interfaces — Produces:** package `alpheus-center` (lib, no binary) with today's public paths (`alpheus_center::app::run::{Options, parse_options, run, build_app}`, `alpheus_center::ui::{render, HitMap}`…). Package `alpheus` = binary `alpheus` + lib re-exporting it. `crates/alpheus/tests/memory.rs` stays in `alpheus` (it measures the binary).

- [ ] Commit 1 (move only): `git mv` the files; fix nothing else but `Cargo.toml`s and `use` paths needed to compile. `refactor(center): the control center's state and drawing move to their own package`.
- [ ] Failing test first for commit 2: in `boundaries.rs`, `the_tui_does_not_carry_wayland` now takes `closure(&graph(), "alpheus-center")` with the same forbidden list; `dbus_stays_in_the_daemon` lists `alpheus-center` too → passes already; mutate by adding `smithay-client-toolkit` to `alpheus-center`'s deps → the retargeted test fails. Revert the mutation.
- [ ] Guardrails whose paths named `crates/alpheus/src/…` read `crates/alpheus-center/src/…`; their assertions unchanged (diff shows only paths).
- [ ] `flake.nix`: `.#alpheus` runs `tests = [ "alpheus" "alpheus-center" "alpheus-common" ]`.
- [ ] Run `nix develop -c cargo test -q --workspace` and `nix build .#alpheus` → pass; every `ui/` snapshot unchanged (`git status` shows no `.snap` change).
- [ ] Measurement: control center memory test, back to back, 3 runs (same binary content: expect equal); row.
- [ ] Commit 2 `test(boundaries): the Wayland-free check follows the state and drawing to alpheus-center`.

### Task 3: The painting core moves to `alpheus-paint`

**Files:** Create `crates/alpheus-paint/{Cargo.toml,src/lib.rs,src/fonts.rs,src/pixels.rs,src/masks.rs,src/frame.rs,src/memory.rs}`; move from `crates/alpheus-daemon/src/painter.rs` the font loading (`Fonts::load`, `from_dir`, `useful_faces`, `find_replacement`, `no_upright_face`…), shaping and glyph rasterising (`shape`, `ShapedGlyph`, `glyph`, `blend`, the shape cache), `fill`, `rect`, `pixel`, `mix`, `plot`, `draw_frame`, `Ink`, `Frame`, `FrameInk`; from `background.rs` `CornerMask`, `MaskCache`, `premultiplied`, `fill_rect`, `cell_edge`; `memory::release_memory`. Modify `crates/alpheus-daemon/src/painter.rs` (grid painting stays), `boundaries.rs`.

**Interfaces — Produces:**
```rust
// alpheus_paint::fonts
pub struct Fonts { /* as today */ }
impl Fonts {
    pub fn load(font: &FontConfig, height: u32) -> Result<(Fonts, Option<String>), String>; // FontConfig from alpheus_common (Task 1)
    pub fn from_dir(dir: Option<&Path>, font: &FontConfig, height: u32) -> Result<(Fonts, Option<String>), String>;
    pub fn set_scale(&mut self, scale: i32); pub fn advance(&mut self, scale: i32) -> f32; pub fn frame(&mut self, scale: i32) -> Frame;
    pub fn glyph(&mut self, ch: char, bold: bool, x0: f32, ink: Rgb, px: &mut [u8], width: u32, rows: (u32, u32));
    // + whatever the daemon's grid painting needs today (zoomed glyph, masks, row height), made pub, nothing more
}
```
The daemon's grid painting (`paint`, `paint_bar`, `paint_boxed`, blocks, powerline, shapes, floating) becomes `pub trait GridPaint` in `crates/alpheus-daemon/src/painter.rs`, implemented for `alpheus_paint::Fonts`, so call sites only gain a `use`.

- [ ] Commit 1 (move only): the new crate with the moved code, daemon `use` paths; `refactor(paint): fonts, glyphs and pixel primitives move to alpheus-paint`.
- [ ] Failing test for commit 2: `the_paint_crate_carries_neither_ratatui_nor_dbus` in `boundaries.rs` (closure of `alpheus-paint`: no `ratatui`, `crossterm`, `dbus`, `dbus-crossroads`, `zbus`; contains `cosmic-text`); mutate by adding `ratatui` to its deps → fails.
- [ ] `crates/alpheus-daemon/src/painter/tests.rs` and `shape_tests.rs` pass with only `use` lines changed (`git diff` on them shows nothing else).
- [ ] Measurement: daemon memory suite, full, release, back to back against `main`, 3 runs: at-rest PSS and anonymous within noise (a crate boundary must cost nothing; if the binary grows, say by how much); row.
- [ ] Commit 2 `test(boundaries): the shared painting crate stays free of ratatui and D-Bus`.

### Task 4: The launcher's overlay pieces move to `alpheus-paint`

**Files:** Create `crates/alpheus-paint/src/overlay.rs` (+ `overlay/tests.rs`); move from `crates/alpheus-daemon/src/launcher/surface.rs` `output_cells`, `plan_redraw`/`Redraw`, `plan_configure`, `pool_size`, `scrim_layer`, `adds_scrim`, `Scrim`, `FALLBACK_OUTPUT_SIZE`; from `popup.rs` `box_size`, `cell_under`, `cell_under_fitted`; modify both daemon files to use them.

**Interfaces — Produces:**
```rust
pub const FALLBACK_OUTPUT_SIZE: (u32, u32) = (1280, 720);
pub fn output_cells(width: u32, height: u32, advance_phys: f32, row_height: u32, scale: i32) -> (u16, u16);
pub fn box_size(columns: u16, rows: u16, advance_phys: f32, row_height: u32, scale: i32, frame: &Frame) -> (u32, u32);
pub fn cell_under_fitted(/* today's parameters */) -> Option<(u16, u16)>;
pub enum Redraw { /* as today */ } pub fn plan_redraw(..) -> Redraw; pub fn plan_configure(..) -> Option<(u32, u32)>;
pub fn pool_size(frame_bytes: usize, outputs: usize) -> usize;
pub struct Scrim { /* layer surface + viewport */ }
impl Scrim { pub fn new<D>(/* compositor, layer shell, viewporter, output */ qh: &QueueHandle<D>, namespace: &'static str) -> Option<Scrim> where D: /* the sctk Dispatch bounds the daemon's App meets */; }
pub fn keyboard_with_repeat<D>(/* seat state, seat, loop handle */) -> Result<WlKeyboard, KeyboardError>; // the sctk call the daemon makes today, one place
```
The scrim namespace becomes a parameter (`alpheus-launcher-scrim` for the daemon; the surface passes its own, Task 11).

- [ ] Commit 1 (move only): the pieces and their existing tests move; `refactor(paint): the launcher's overlay pieces move to alpheus-paint`.
- [ ] The tests that moved (`output_cells_counts_whole_cells_at_any_scale`, `redraw_resizes_on_a_new_size_and_waits_for_the_first_configure`, `a_configure_with_another_size_is_obeyed`, `pool_size_carries_two_frames_and_a_scrim_share_per_output`, `scrims_share_the_box_s_overlay_layer_not_top`, `adds_scrim_needs_both_an_open_launcher_and_wp_viewporter`) pass in `alpheus-paint`; the launcher's own tests pass unchanged.
- [ ] Headless proof, unchanged behaviour: `nix develop -c nice -n 19 cargo test -q -p alpheus-daemon --test headless_session launcher -- --include-ignored` passes.
- [ ] Measurement: daemon memory suite including the launcher cycle tests (`launch_memory.rs`), back to back, 3 runs; row.
- [ ] Commit 2 (only if a generic bound or a parameter was needed beyond the move) `refactor(paint): the scrim takes its namespace and any event loop`.

---

## Batch B: Painting a ratatui buffer (Tasks 5–7)

- [x] **Batch B done** (implemented, reviewed, merged into `feat/control-center-surface`)

Pure work: pixel buffers in memory, no Wayland. Can run beside Batch C.

### Task 5: An RGB cell painter in `alpheus-paint`

**Files:** Create `crates/alpheus-paint/src/cells.rs`, `crates/alpheus-paint/src/cells/tests.rs`.

**Interfaces — Produces:**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellStyle { pub fg: Rgb, pub bg: Rgb, pub bold: bool, pub underline: bool }
pub struct CellGeometry { pub origin: (u32, u32), pub advance: f32, pub row_height: u32 } // physical px, origin = top-left of cell (0,0)
impl Fonts {
    /// Fills the cell's rectangle (`span` cells wide: 1, or 2 for a wide symbol) with `bg`, draws `ch` in `fg`, then an underline.
    pub fn paint_cell(&mut self, px: &mut [u8], size: (u32, u32), g: &CellGeometry, col: u16, row: u16, span: u8, ch: char, style: CellStyle);
}
```
Cell edges come from `cell_edge` (same rounding as the bar). Underline: one line `max(1, scale)` px thick at the row's baseline + 1 scaled px (the font's ink, `Ink::bottom`, gives it). Reversed and dim never reach here (resolved by the caller, Task 6).

- [ ] Failing tests (fonts from the dev shell's `ALPHEUS_POLICES`, as the daemon's painter tests load them): `a_cell_paints_its_background_inside_its_rectangle_only` (cell (3,2) on a 10×4 grid: every pixel of its rectangle is `bg`, none outside); `a_glyph_stays_inside_its_cell` (`'M'`: inked pixels only within the cell); `bold_inks_more_than_regular` (count of inked pixels); `an_underline_is_a_line_at_the_bottom_of_the_cell`; `a_wide_symbol_spans_two_cells` (span 2: background over both, ink allowed over both); `nothing_is_painted_outside_the_buffer` (a cell past the right edge leaves `px` unchanged, no panic); scale 1 and 2 each.
- [ ] Run `nix develop -c cargo test -q -p alpheus-paint cells` → fails (absent).
- [ ] Implement on top of `glyph` and `rect`.
- [ ] Mutate: drop the clip to the buffer → `nothing_is_painted_outside_the_buffer` fails; ignore `span` → the wide test fails.
- [ ] Measurement: daemon memory suite at rest (the new code is unused there: expect equal; the binary may not grow if it is dead code in the daemon); row.
- [ ] Commit `feat(paint): an RGB cell painter for buffers drawn elsewhere`.

### Task 6: Colours and modifiers, from ratatui to RGB

**Files:** Create `crates/alpheus/src/surface/mod.rs`, `crates/alpheus/src/surface/colors.rs` (+ `colors/tests.rs`); modify `crates/alpheus-center/tests/guardrails.rs`.

**Interfaces — Consumes:** `alpheus_center::theme::Theme` (fields `bg`, `fg`, `muted`, `red`, `green`, `yellow`, `blue`, `purple`, `cyan`, `orange`). **Produces:**
```rust
pub fn rgb(c: ratatui::style::Color, side: Side, theme: &Theme) -> Rgb;   // pub enum Side { Fg, Bg }
pub fn cell_style(cell: &ratatui::buffer::Cell, theme: &Theme) -> CellStyle; // applies REVERSED (swap) then DIM (fg mixed 50 % towards bg, `alpheus_paint::pixels::mix`)
```
The table (writer's call, owned here): `Reset` → `theme.fg` / `theme.bg` by side; `Rgb` as is; named: Black→bg, Red→red, Green→green, Yellow→yellow, Blue→blue, Magenta→purple, Cyan→cyan, Gray→fg, DarkGray→muted, LightRed→red, LightGreen→green, LightYellow→yellow, LightBlue→blue, LightMagenta→purple, LightCyan→cyan, White→fg; `Indexed(0..=15)` → the same table in ANSI order; `16..=231` the xterm 6×6×6 cube (0, 95, 135, 175, 215, 255); `232..=255` the grey ramp `8 + 10·(n−232)`. A theme field that is not `Color::Rgb` falls back to the default theme's value.

- [ ] Failing tests: `reset_follows_the_side` ; `rgb_is_kept`; `every_named_colour_maps_to_its_theme_role` (16 asserts); `indexed_low_matches_named`; `indexed_cube_and_ramp` (16 → (0,0,0), 231 → (255,255,255), 232 → (8,8,8), 255 → (238,238,238)); `reversed_swaps_fg_and_bg`; `dim_mixes_fg_halfway_to_bg`; `bold_and_underline_carry_over`.
- [ ] Guardrail (`alpheus-center/tests/guardrails.rs`): `ui_uses_only_the_modifiers_the_surface_paints` (every `Modifier::X` under `src/ui/` and `src/app/` is in `BOLD | UNDERLINED | REVERSED | DIM`; today only BOLD and UNDERLINED are used). A later `ITALIC` must then come with an italic face in `alpheus-paint` (today `useful_faces` loads regular and bold only).
- [ ] Run → fail; implement; run → pass.
- [ ] Mutate: map `Reset` to black on both sides → `reset_follows_the_side` fails; add `Modifier::ITALIC` to one `ui/` style in a scratch edit → the guardrail fails (revert).
- [ ] Measurement: control center memory test (the binary links new code; terminal path unchanged), back to back, 3 runs; row.
- [ ] Commit `feat(surface): ratatui colours and modifiers resolved to the theme's RGB`.

### Task 7: The surface's ratatui backend and its box geometry

**Files:** Create `crates/alpheus/src/surface/backend.rs` (+ `backend/tests.rs`), `crates/alpheus/src/surface/geometry.rs` (+ tests).

**Interfaces — Consumes:** Task 5 `paint_cell`, Task 6 `cell_style`, Task 4 `output_cells`, `box_size`. **Produces:**
```rust
pub const CELLS: (u16, u16) = (87, 26);
pub fn box_cells(fit: (u16, u16)) -> (u16, u16);              // per axis min(CELLS, fit)
pub struct BoxGeometry { pub cells: (u16, u16), pub frame: Frame, pub advance: f32, pub row_height: u32, pub scale: i32, pub size: (u32, u32) } // size: logical px of the layer surface
pub fn geometry(fonts: &mut Fonts, output_logical: (u32, u32), scale: i32) -> BoxGeometry; // frame = fonts.frame(scale); fit = output_cells(output minus frame)
pub fn cell_at(x_logical: f64, y_logical: f64, g: &BoxGeometry) -> Option<(u16, u16)>;    // through cell_under_fitted; the frame's room hits none
pub struct SurfaceBackend { /* buffer: Buffer, changed: bool, size: (u16, u16) */ }
impl SurfaceBackend { pub fn new(cells: (u16, u16)) -> Self; pub fn resize(&mut self, cells: (u16, u16)); pub fn take_changed(&mut self) -> bool; pub fn buffer(&self) -> &Buffer; }
impl ratatui::backend::Backend for SurfaceBackend { /* draw: copy cells, set changed if any; size: cells; window_size: cells and pixels; flush, cursor: no-ops; clear: changed */ }
pub fn paint(fonts: &mut Fonts, buf: &Buffer, theme: &Theme, border: Rgb, g: &BoxGeometry, px: &mut [u8]);
```
`paint` fills the frame's room with `theme.bg`, draws the frame stroke and corners in `border` (the launcher's frame colour, `FrameInk::Border`, from the same theme files), then every cell. Damage strategy (builder's call, decided): full repaint of the box on a turn where ratatui reported a changed cell, a configure or a scale change; nothing at all otherwise. ratatui's own diff tells whether anything changed.

- [ ] Failing tests: `box_cells_shrinks_to_the_output_and_never_exceeds_it` ((200,60) → (87,26); (80,30) → (80,26); (60,20) → (60,20)); `the_box_is_87_by_26_cells_on_a_1080p_output_at_scale_1_and_2`; `a_drawn_frame_reports_a_change_and_an_identical_one_does_not` (a `Terminal<SurfaceBackend>` draws `ui::render` of `ready_app()` twice: `take_changed` true then false); `the_backend_buffer_matches_the_test_backend` (same app, same size: `SurfaceBackend::buffer()` equals `ui` test helper `buffer_at(..)`); `a_painted_buffer_keeps_each_glyph_in_its_cell_and_nothing_outside_the_frame` (known 10×3 buffer with `X` at (2,1) on a blue bg: blue only in that cell's rectangle, ink only there, pixels outside the surface size untouched); `the_cell_after_a_wide_symbol_paints_no_glyph`; `a_press_maps_to_its_cell_and_the_frame_hits_none` (scale 1 and 2: the centre of cell (10,5) → (10,5); a point in the frame's side room → `None`).
- [ ] Run → fail; implement; run → pass.
- [ ] Mutate: drop the frame offset in `cell_at` → the press test fails at scale 2; `box_cells` returns `CELLS` always → the shrink test fails; set `changed` on every `draw` call even when empty → the change test fails.
- [ ] Measurement: control center memory test (terminal), back to back, 3 runs; row (the surface's own figure arrives with Task 15).
- [ ] Commit `feat(surface): a ratatui backend painted by alpheus-paint, in a box of 87 by 26 cells`.

---

## Batch C: Command line, input and the single instance (Tasks 8–10)

- [x] **Batch C done** (implemented, reviewed, merged into `feat/control-center-surface`)

Pure work, no Wayland. Can run beside Batch B.

### Task 8: Which version runs

**Files:** Create `crates/alpheus/src/mode.rs` (+ tests); modify `crates/alpheus/src/main.rs`, `crates/alpheus-center/src/app/run.rs` (usage string), `docs/cli.md`.

**Interfaces — Produces:**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Mode { Terminal, Surface }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Cli { pub options: Options, pub terminal: bool }
pub fn parse_cli(args: &[String]) -> Result<Cli, String>;   // strips `--terminal`, the rest to `parse_options`
pub fn choose(tty: bool, cli: &Cli) -> Mode;                  // terminal if cli.terminal or tty
pub fn stdio_is_tty() -> bool;                                // isatty(0) && isatty(1)
```
No `--surface` flag (writer's call left to the builder: not needed, YAGNI). Surface chosen but unavailable (no `WAYLAND_DISPLAY`, connection refused, no `zwlr_layer_shell_v1`): there is no terminal by construction, so `alpheus: no Wayland layer-shell, run it from a terminal` on stderr and exit code 1. Usage string: `alpheus [--terminal] [--tab <name>] [--preset <slug>]`.

- [ ] Failing tests: `a_tty_runs_the_terminal_even_with_a_wayland_display`; `no_tty_opens_the_surface`; `terminal_flag_forces_the_terminal_without_a_tty`; `terminal_flag_mixes_with_tab_and_preset` (`--tab diagnostics --terminal --preset usb`); `the_bars_tab_names_are_all_accepted` (`sound`, `network`, `bluetooth`, `home`, `diagnostics` through `parse_cli`); `an_unknown_option_names_terminal_in_the_usage`.
- [ ] Run → fail; implement; `main` dispatches on `choose`; the surface arm calls a stub returning the stderr message until Task 11.
- [ ] Mutate: `choose` ignores `tty` → the first test fails.
- [ ] Measurement: control center memory test, back to back, 3 runs; row.
- [ ] Docs: `docs/cli.md` gains `--terminal` and the TTY rule.
- [ ] Commit `feat(center): alpheus runs the terminal version from a terminal and the surface otherwise`.

### Task 9: Wayland keys and pointer become crossterm events

**Files:** Create `crates/alpheus/src/surface/input.rs` (+ `input/tests.rs`).

**Interfaces — Produces:**
```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub struct Mods { pub ctrl: bool, pub alt: bool, pub shift: bool }
pub fn key_event(sym: xkeysym::Keysym, utf8: Option<&str>, mods: Mods) -> Option<KeyEvent>; // kind Press; a repeat is another Press, as crossterm reports
pub enum Pointer { Press(u32), Release(u32), Wheel(i32), Motion }   // linux button codes; Wheel: discrete steps, negative = up
pub fn mouse_event(p: Pointer, cell: (u16, u16), mods: Mods) -> Option<MouseEvent>;
```
(The pixel-to-cell half, `cell_at`, is Task 7's: it needs `BoxGeometry`, and this batch must not
wait for Batch B.)
Key table: Return/KP_Enter→Enter, Escape→Esc, Tab→Tab, ISO_Left_Tab→BackTab, BackSpace, Delete, Insert, Home, End, Prior→PageUp, Next→PageDown, arrows, F1–F12; otherwise the xkb text's first char → `Char(c)` (the layout decides, so Dvorak's letters are Dvorak's); Ctrl+letter → `Char(lowercase)` + CONTROL, as crossterm reports it; SHIFT kept on `Char` for an upper-case letter, as crossterm does; a keysym with no text and no row → `None`. Buttons 0x110/0x111/0x112 → Left/Right/Middle. `Motion` maps only if `app/mouse.rs` matches `Moved` or `Drag` (check with `grep -n 'MouseEventKind::' crates/alpheus-center/src/app/mouse.rs`); otherwise `None`.

- [ ] Failing tests: `the_navigation_keys_map_to_crossterm_codes` (table); `the_layout_decides_the_char_not_the_position` (keysym `comma`, text `","` → `Char(',')`; keysym `w` with text `"w"` → `Char('w')`); `ctrl_letter_is_lowercase_with_control`; `shift_tab_is_backtab`; `a_bare_modifier_key_is_none`; `buttons_and_wheel_map_to_mouse_events`.
- [ ] Cross-check: `every_key_the_keymap_names_has_a_wayland_source` (for every `KeyCode` the default and Dvorak `Keymap` bind, one keysym in the table produces it).
- [ ] Run → fail; implement; run → pass.
- [ ] Mutate: swap PageUp/PageDown → the table test fails; drop the CONTROL bit → the Ctrl test fails.
- [ ] Measurement: control center memory test, back to back, 3 runs; row.
- [ ] Commit `feat(surface): xkb keys and pointer events turned into the events the App reads`.

### Task 10: One surface at a time

**Files:** Create `crates/alpheus/src/instance.rs` (+ `instance/tests.rs`).

**Interfaces — Produces:**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Request { Toggle, Show { tab: Tab, preset: Option<Preset> } }
pub fn request_for(cli: &Cli, tab_given: bool) -> Request;   // `--tab` given → Show, else Toggle
pub fn encode(r: &Request) -> String;                        // "toggle\n" | "show <tab-slug>[ <preset-slug>]\n"
pub fn decode(line: &str) -> Option<Request>;                // at most 64 bytes, slugs through Tab::from_slug / Preset::from_slug
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Answer { Close, Show, Switch(Tab, Option<Preset>) }
pub fn answer(r: Request, hidden: bool) -> Answer;           // Toggle+shown → Close; Toggle+hidden → Show; Show{..} → Switch (and shown)
pub enum Claim { First(Owner), Sent }
pub struct Owner { /* flock'd lock file + UnixListener, nonblocking */ }
impl Owner { pub fn listener(&self) -> &UnixListener; }
pub fn claim(dir: &Path, r: &Request) -> io::Result<Claim>;
```
Mechanism (builder's call, decided): `dir` = `alpheus_common::paths::runtime_dir().join("alpheus")` (created 0700 if missing); `control-center.lock` held with `flock(LOCK_EX | LOCK_NB)` for the life of the surface; `control-center.sock` bound by the lock holder (an existing file unlinked first: without the lock it is stale). Lock busy → connect, write `encode(r)`, exit 0 (`Sent`); connect failing while the lock is busy (the owner is starting) → retry for at most 500 ms, then open nothing and exit 1 with a fixed message. Terminal-version runs take no part. Dropping `Owner` unlinks the socket.

- [ ] Failing tests: `requests_round_trip` and `a_long_or_unknown_line_is_refused`; `answer_table` (the four cases); `the_first_claim_owns_and_the_second_sends` (temp dir: first `First`, second `Sent` and the first's listener reads `"toggle\n"`); `a_stale_socket_without_the_lock_is_replaced` (a socket file left from a dropped listener, no lock holder → `First`); `dropping_the_owner_removes_the_socket`; `the_runtime_dir_is_owner_only`.
- [ ] Run → fail; implement; run → pass.
- [ ] Mutate: skip the unlink of a stale file → the stale test fails (bind error).
- [ ] Measurement: control center memory test, back to back, 3 runs; row.
- [ ] Commit `feat(surface): one surface at a time, a second start toggles or switches it`.

---

## Batch D: The surface, live (Tasks 11–13)

- [x] **Batch D done** (implemented, reviewed, merged into `feat/control-center-surface`)

Needs Batches A–C. Headless tests live in `crates/alpheus-daemon/tests/center_surface.rs`, which has
the sway harness; the harness gains `center_binary()` (env `ALPHEUS_CENTER_UNDER_TEST`, else
`daemon_binary().with_file_name("alpheus")`, panicking with `cargo build -p alpheus` if absent) and
the control center's private-`PATH` fakes (extract the builder of `crates/alpheus/tests/memory.rs`
into `crates/alpheus/tests/support/fakes.rs`, included by both through `#[path]`). The test config
sets a distinctive theme `bg` so the box is found on a grim screenshot.

### Task 11: The window and the loop

**Files:** Create `crates/alpheus/src/surface/window.rs` (Wayland state, box + scrims), `crates/alpheus/src/surface/run.rs` (the loop); modify `crates/alpheus-center/src/app/run.rs` (make `close`, `build_app`, `backends_for`, `should_exit`, `TOOL_TIMEOUT`, `CLOSE_WAIT` public for reuse, no behaviour change), `crates/alpheus/src/main.rs`, `crates/alpheus-daemon/tests/common/mod.rs`, `crates/alpheus-daemon/tests/center_surface.rs`, `docs/features/control-center.md`.

**Interfaces — Consumes:** Tasks 4–9. **Produces:**
```rust
pub fn run_surface(cli: Cli, owner: Owner) -> io::Result<()>;      // Task 12 passes the Owner; until then main claims and passes it
pub const TURN: Duration = Duration::from_millis(100);              // = run.rs's poll
const NAMESPACE: &str = "alpheus-center"; const SCRIM_NAMESPACE: &str = "alpheus-center-scrim";
```
The window: an `Overlay` layer surface, centred (no anchor), exclusive keyboard, one `Scrim` per output (Task 4); size `geometry(..)` on the output the compositor puts it on, decided once per open; on that output's scale or mode change, the same cell count re-centred and repainted at the new scale (`plan_configure` / `plan_redraw` as the launcher). Fonts: `Fonts::load(&bar_font(config_dir/bar.toml).0, row_height)` once per process. Keys through `keyboard_with_repeat`, the repeat a `Press` (Task 9). A click on a scrim closes; Esc on the root and `q` close through the App, as in the terminal.
The loop: `calloop::EventLoop` with the Wayland source; each turn `dispatch(Some(TURN))`, then the body of `run.rs`'s `event_loop` in the same order (stop check → `close`; send requests; `terminal.draw` on `Terminal<SurfaceBackend>`, keep the `HitMap`; repaint and commit only if `take_changed`; external tools (Task 13); `rx.try_recv` updates; `on_tick`). Close: `close(..)` as today (queued requests, up to 2 s for a displays action, revert an open trial), then drop the window and return. `install_signals` as today; the terminal-only SIGHUP guard thread is not started in surface mode.
Focus loss (another exclusive layer opens over the box) does not close it, as the terminal window stays open when unfocused *(writer's call; owner to confirm)*.

- [ ] Headless failing tests (`#[ignore = "headless sway and grim (nix develop)"]`): `center_opens_centred_at_87_by_26_cells` (the theme-`bg` rectangle's centre within 1 px of the output's, its size `box_size(87, 26, ..)`); `center_a_key_switches_tab` (wtype `l` or Right, per the rail: the accent row moves to the next tab); `center_a_click_on_the_rail_switches_tab`; `center_a_click_outside_closes` (process exits 0, no layer surface left in `swaymsg -t get_outputs`'s layers or on the screenshot); `center_escape_closes`; `center_no_process_remains` (after each test, `pgrep -g <group>` on the harness's own process group is empty).
- [ ] Unit: `the_surface_turn_is_the_terminal_turn` (the turn body is one shared function or the order is pinned by a test on a `FakeDisplays` app: requests sent before draw, close before draw on stop).
- [ ] Run `nix develop -c nice -n 19 cargo test -q -p alpheus-daemon --test center_surface -- --include-ignored` → fail.
- [ ] Implement.
- [ ] Mutate: skip the scrim → `center_a_click_outside_closes` fails; repaint without `take_changed` → Task 15's wake-up test will fail (note it in the commit body).
- [ ] Measurement: control center memory test (terminal, must not grow beyond noise from linking the surface), plus a first surface PSS read by hand from the headless test (open, walk tabs, close) until Task 15 automates it; row.
- [ ] Docs: `docs/features/control-center.md` describes both versions and how each opens.
- [ ] Commit `feat(surface): the control center opens as a centred layer-shell box`.

### Task 12: The instance in the loop

**Files:** Modify `crates/alpheus/src/surface/run.rs`, `crates/alpheus/src/main.rs`, `crates/alpheus-daemon/tests/center_surface.rs`.

**Interfaces — Consumes:** Task 10 `claim`, `Owner::listener`, `decode`, `answer`.

The listener is a calloop `Generic` source (readable): accept, read one line (nonblocking, 64 bytes max, a slow writer dropped), `answer(decode(line)?, hidden)`: `Close` → the close path; `Show` → recreate the window (Task 13's hidden state); `Switch(tab, preset)` → `app.go_tab(tab, now)` and, with a preset, the same `diag_activate(DiagItem::Preset(p))` the start does, then show.

- [ ] Headless failing tests: `center_a_second_start_closes_the_first` (both processes exit 0); `center_a_second_start_with_a_tab_switches_it` (`alpheus --tab sound` while open on Home: still open, Sound selected); `center_a_crashed_instance_does_not_block_the_next` (SIGKILL the PID we started, then start again → a box opens).
- [ ] Run → fail; implement; run → pass.
- [ ] Mutate: answer `Switch` with `Close` → the tab test fails.
- [ ] Measurement: surface by hand as in Task 11, control center terminal test; row.
- [ ] Commit `feat(surface): a second start toggles the box or switches its tab`.

### Task 13: Tools that need a terminal

**Files:** Create `crates/alpheus/src/surface/handover.rs` (+ tests); modify `crates/alpheus/src/surface/run.rs`, `crates/alpheus-center/src/app/diagnostics.rs` (one method, below), `crates/alpheus-center/tests/guardrails.rs` (commands allowlist: the terminal wrapper only), `crates/alpheus-daemon/tests/center_surface.rs`.

**Interfaces — Consumes:** `Terminals` (Task 1), `Executor::spawn_watched` and `Watched::exit_fd` (`alpheus_common::exec`), `App::{take_external, external_argv, external_done, take_system_unit, system_unit_argv}`. **Produces:**
```rust
pub enum HandOver { Tool(External), Unit((UnitAction, String)) }
pub fn argv(h: &HandOver, app: &App, t: &Terminals) -> Vec<String>; // terminal ++ external_argv  |  terminal_hold ++ system_unit_argv
// alpheus-center, app/diagnostics.rs:
pub fn system_unit_returned(&mut self, job: &(UnitAction, String), now: Instant); // re-reads the tab, no "Restarted" toast
```
Flow: take a hand-over → `spawn_watched_free(argv[0], &argv[1..])` through the process's `SystemExecutor`; failure → `external_done(ext, Err(msg))` / `system_unit_done(job, Err(msg))` (toast, box stays); success → drop the window (box, scrims, pool; App and Fonts kept: "hidden"), register `exit_fd` as a calloop `Generic` source; on exit → recreate the window on the same tab and call `external_done(ext, Ok(()))` or `system_unit_returned`. Super+A while hidden → `answer(Toggle, hidden=true)` = Show: the window comes back, the tool keeps running, its exit later re-reads the tab. One hand-over at a time (a second request while one runs waits in the App's slot, as the terminal's blocking call made it). A stop while hidden runs the same close. *(Owner's decision, 2026-11-28: the tool survives the box. The terminal is started with `spawn_watched_free` (no PDEATHSIG, own process group) and `release()`d on close, never killed; no polling while hidden.)*
`system_unit_returned` exists because through `terminal_hold` the surface cannot learn `systemctl`'s exit status; the re-read Diag tab shows the unit's state *(writer's call; owner to confirm: the terminal version keeps its "Restarted:" toast)*.

- [ ] Failing tests (unit, `FakeExecutor::watch_ok`): `a_tool_runs_in_the_configured_terminal` (`["foot","-e","wiremix"]`); `a_unit_action_runs_in_terminal_hold` (`["foot","--hold","-e","systemctl","restart","--","x.service"]`); `a_terminal_that_fails_to_start_toasts_and_keeps_the_box`; `the_tool_s_exit_re_reads_the_tab`; `system_unit_returned_refreshes_without_a_toast`; `a_stop_while_hidden_runs_the_same_close` (hidden state + `STOP_REQUESTED` → `close` called once, a trial reverted through `FakeDisplays`).
- [ ] Headless failing tests (a fake terminal script `fake-term` on the private `PATH` that records its argv and `exec sleep 600`, ended by the test by the PID the script wrote): `center_a_tool_hides_the_box_and_its_exit_brings_it_back`; `center_super_a_while_hidden_shows_the_box_and_leaves_the_tool` (second start → box visible, `fake-term` still alive).
- [ ] Guardrail: the allowlist test of `crates/alpheus-center/tests/guardrails.rs` accepts the terminal wrapper in front of the existing entries and nothing else new.
- [ ] Run → fail; implement; run → pass.
- [ ] Mutate: recreate the window before the child exits → the hide test fails.
- [ ] Measurement: surface by hand (open, hand over, back, close) and control center terminal test; row.
- [ ] Commit `feat(surface): tools needing a terminal open in the configured one, the box comes back on exit`.

---

## Batch E: Callers, proof and docs (Tasks 14–16)

- [x] **Batch E done** (implemented, reviewed, merged into `feat/control-center-surface`)
- [x] **Final branch review done** (findings fixed: controlling-terminal rule, one fallback copy, failed start on a missing exit fd, the surface picture; awaiting the owner's go to merge)

### Task 14: The bar and the Tools menu open the surface

**Files:** Modify `crates/alpheus-daemon/src/config.rs` (default `open_tab`), `crates/alpheus-daemon/src/config/tests.rs:84`, `crates/alpheus-daemon/src/launcher/tools/app.rs:331-338` (preset), `crates/alpheus-daemon/tests/guardrails.rs` (commands allowlist), `docs/configuration.md`, `docs/compositors.md`, `docs/features/tools-menu.md`.

- [ ] Failing tests: `open_tab_defaults_to_alpheus_with_the_tab` (`["alpheus","--tab","{tab}"]`); `a_users_open_tab_is_kept` (existing test at `config/tests.rs:87`, unchanged); `a_diagnostics_preset_runs_alpheus_bare` (`builtin_argv` for `diag.preset.usb` → `["alpheus","--tab","diagnostics","--preset","usb"]`, no terminal in front); `every_bar_tab_name_is_a_center_tab` (daemon side: every `{tab}` `actions::open_tab` can send is in the list Task 8's `the_bars_tab_names_are_all_accepted` pins; both lists are the spec's five).
- [ ] Guardrail: the daemon's allowlist drops the `terminal … alpheus --tab diagnostics --preset …` form and adds the bare one; nothing else changes.
- [ ] Run → fail; implement; run → pass.
- [ ] Mutate: keep `in_terminal` for presets → the preset test fails.
- [ ] Measurement: daemon `startup_pss_per_source`, back to back, 3 runs (a default string changes: expect equal); row.
- [ ] Docs: `docs/configuration.md` (`open_tab` default), `docs/compositors.md` (the bind is `alpheus`; `alpheus-toggle` no longer needed), `docs/features/tools-menu.md` (presets open the surface).
- [ ] Commit `feat(actions): the bar and the Tools menu open the control center without a terminal`.

### Task 15: Memory and wake-ups of the surface

**Files:** Create `crates/alpheus-daemon/tests/center_memory.rs`; modify `docs/measurements.md`.

- [ ] Tests (release only, `#[ignore]`, under the harness, private `PATH` of fakes): `center_surface_pss_open_walk_close` (open, every tab once with keys, 20 more cycles, close; PSS at open, after the walk, after the cycles; anonymous growth over the cycles ≤ 1 MB as the terminal's `CYCLES_GROWTH_MAX_KB`); `center_surface_at_rest_wakes_at_most_once_per_turn` (5 s open and idle: loop wake-ups counted from `/proc/<our pid>/status` `voluntary_ctxt_switches` ≤ 5 s / `TURN` + 10 %; the same window on the terminal version for comparison, from `crates/alpheus/tests/memory.rs`'s pty); `center_surface_leaves_nothing_after_close` (our PID gone, no child of our group). First bounds: about twice the highest of the first three runs, rounded up to the MB (the house rule of `crates/alpheus/tests/memory.rs`).
- [ ] `crates/alpheus/tests/memory.rs` bounds unchanged and passing: the terminal version did not grow from linking the surface.
- [ ] Run `nix develop -c nice -n 19 cargo test -q --release -p alpheus-daemon --test center_memory -- --include-ignored --test-threads=1`; a failing total-PSS test is rerun alone three times with `--exact`.
- [ ] Daemon memory suite, full, back to back against `main`, 3 runs: unchanged at rest.
- [ ] Docs: `docs/measurements.md`, "Parts that are not resident": the surface's three figures, the terminal's, the daemon's delta.
- [ ] Commit `test(surface): memory and wake-ups of the control center's surface`.

### Task 16: The docs, the decisions and the owner's note

**Files:** `docs/features/control-center.md`, `docs/cli.md`, `docs/decisions.md`, `docs/ARCHITECTURE.md`, `docs/GLOSSARY.md` (surface, hand-over, if absent), `CHANGELOG.md`, `README.md` only if it says the control center needs a terminal.

- [ ] `docs/decisions.md`: "The control center paints its ratatui buffer on a layer surface through the daemon's painter (2026-11-28)" with the why (no terminal, one drawing), the instance mechanism, the full-repaint-on-change choice, the colour table's home; the 2026-11-26 decision gets its source line (`alpheus-paint`, `crates/alpheus/src/surface/`); "The displays are changed by the daemon…" points to the retargeted boundaries test.
- [ ] `docs/ARCHITECTURE.md`: the package map (`alpheus-paint`, `alpheus-center`, `alpheus`) and the one-event walk for a key in the surface; `docs/tour.md` if it walks the control center.
- [ ] Feature page complete: what, using it (both versions), configuration (`bar.toml` font, `launcher.toml` terminals, `open_tab`), how it is built, the rules its tests enforce (test names from Tasks 5–15), cost (Task 15's figures).
- [ ] `CHANGELOG.md` entry; a screenshot of the surface from the headless run, anonymised data, in `docs/images/` and the README's control-center image if it shows a terminal frame.
- [ ] Owner's note at the end of the feature page's PR description, not a change made: the compositor binds (Mango, Sway) and any `alpheus-toggle` in the NixOS configuration move to `alpheus`.
- [ ] Final checks: `nix develop -c cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, the headless suites touched (`headless_session` launcher tests, `center_surface`), `nix build .#alpheus-demon .#alpheus .#alpheus-launch`, `nix flake check`; `.#alpheus` gets `env.ALPHEUS_POLICES = fontDir pkgs`, `thirdParty = true`, `pkg-config` and `libxkbcommon` like `.#alpheus-demon` (done in Task 11 if the build needs it then).
- Note (final review): `.#alpheus` deliberately omits `thirdParty = true`: only the daemon embeds Unicode data (the emoji table); `alpheus-paint`, `alpheus-center` and `alpheus-surface` embed none and read fonts at runtime from `ALPHEUS_POLICES`, so no NOTICE and no `unicode-30` licence belong to this package.
- [ ] Commit `docs(center): the control center's surface`.

## Self-review

- **Spec coverage.** How it opens → 8, 10, 12, 14; window → 7, 11; drawing → 5, 6, 7; input → 9, 11;
  loop and shutdown → 11, 13; what needs a terminal → 13; crates and boundaries → 1–4; door to pixel
  shapes: nothing here assumes cells only (`paint` fills the room, then cells; a shape list can be
  painted between) → noted for 7's reviewer; tests → 5–15; docs → each task and 16; owner's note → 16.
- **Choices taken here (builder's calls of the spec):** package names `alpheus-paint` and
  `alpheus-center`; grid painting as a `GridPaint` trait on the shared `Fonts`; instance by `flock`
  plus a Unix socket in `$XDG_RUNTIME_DIR/alpheus`; calloop dispatch with a 100 ms timeout and the
  worker channel read by `try_recv` each turn, as today; full repaint only on a changed frame; the
  colour table of Task 6; the surface's headless and memory tests in the daemon package beside the
  harness.
- **For the owner to confirm (product-visible):** focus loss does not close the box (Task 11); after
  a system unit action run in `terminal_hold`, the tab is re-read but no "Restarted:" toast (Task 13);
  the box's frame takes the launcher's border colour (Task 7).
