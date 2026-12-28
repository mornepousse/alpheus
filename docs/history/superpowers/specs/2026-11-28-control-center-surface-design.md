# Control center as a layer-shell surface: design

Date: 2026-11-28. Status: drafted from the conversation with the owner; calls marked
*(writer's call)* are the writer's and open to correction.

## Intent

Super+A opens the control center (`alpheus`, a ratatui program) inside a terminal. The owner no
longer wants the control center to depend on a terminal. The content is not in question: the eight
tabs (Home, Sound, Network, Bluetooth, Power, Displays, Theme, Diag), their keys, the palette and the
search stay as they are. Only the medium changes.

This carries out the decision "The control center becomes its own layer-shell program"
(`docs/decisions.md`, 2026-11-26; spec `2026-11-26-superx-overview-design.md`, "Related
decisions"): launched on demand, outside the resident daemon, reusing the daemon's painter through
a shared crate.

## Goals

- Super+A, and a click on a bar module with a tab, open the control center as a centred layer-shell
  box, with no terminal.
- The terminal version stays, as a fallback: over SSH, on a TTY, under a compositor without
  layer-shell, or by choice.
- One drawing for both: `crates/alpheus/src/ui/` is not rewritten nor duplicated. The surface
  paints the cell buffer that `ui/` already produces. Every snapshot test of `ui/` keeps covering
  both versions.
- Every behaviour of the terminal version is kept in the surface: tabs, rail, keymap (arrows,
  optional Dvorak), mouse and clicks, palette, help, toasts, the refresh rule, the display trial,
  the external tools.

## Non-goals

- Changing the content or layout of any tab.
- Pixel shapes (rounded fills, drawn switches, cards as in Super+X). Kept possible (see "The door
  to pixel shapes") but each one is a later, separate change.
- A resizable window, a panel docked to an edge, animations, a second font size.

## Anti-goals (a failure even if it works)

- Any cost in the resident daemon: no new thread, timer, buffer or dependency there. The resident
  budget (15 MB at rest) is untouched.
- Two drawings to maintain: a tab change that has to be written twice.
- A surface that behaves differently from the terminal for the same key or click.
- A loosened guardrail. The boundaries test moves (below); it is not weakened.

## Constraints

- Lightness: the surface is started on demand and exits on close; nothing of it stays. Its memory
  is measured like the terminal version (`crates/alpheus/tests/memory.rs`), a figure recorded in
  `docs/measurements.md`, "Parts that are not resident". The terminal version's measured figure
  must not grow from linking the surface code. No wake-ups beyond today's loop while open; none
  after close (the process is gone).
- No new dependency in the workspace: ratatui, smithay-client-toolkit, cosmic-text and calloop are
  already there.
- Session safety: headless tests only through the isolated sway harness; never the owner's session.
- Logs: fixed words, as today (guardrails).
- English in the repository.

## Approaches considered

1. **A ratatui backend painted by the daemon's painter (picked).** The surface implements ratatui's
   `Backend`: on each frame it receives the cell buffer `ui/` drew (symbol, foreground, background,
   modifiers) and paints it with cosmic-text and the painter shared with the daemon. `ui/` does not
   change. Limit: the look stays cell-based (the round caps stay Nerd Font glyphs, as in the
   terminal today).
2. **Rewrite `ui/` in the daemon's model** (rows of cells plus pixel overlays, as Super+X), with a
   terminal output for that model. Best look, but about 7 400 lines and every snapshot rewritten:
   weeks of work.
3. **Approach 1 plus optional pixel shapes**: `ui/` publishes, beside its buffer, a list of shapes
   the surface paints and the terminal ignores. Starts as 1.

The owner picked **1, with the door open to 3**: it removes the terminal quickly without
duplicating the drawing.

## The design

### How it opens

- Two programs, `alpheus` and `alpheus-surface`, installed side by side; `alpheus` stays the only
  command typed or bound *(owner's decision, 2026-11-28: the terminal version must not pay for the
  surface)*. Started from a terminal (standard input is a TTY) `alpheus` runs the terminal version,
  as today, and links none of the Wayland half. Started without one (a key bind, the bar) it execs
  `alpheus-surface` (found next to it, not on the `PATH`; same PID and process group, arguments
  passed through), which opens the surface. `--terminal`
  forces the terminal version *(writer's call: a `--surface` flag to force the other way is left
  to the builder)*. Without a Wayland display, or when the compositor lacks layer-shell, it falls
  back to the terminal version if it has one, else exits with a message on standard error.
- `--tab <name>` and `--preset <slug>` work the same in both versions.
- One instance: a second `alpheus` started for the surface while one is open closes the open one
  (Super+A toggles) and exits *(writer's call: with `--tab` and an open surface, switch to that tab
  instead of closing; the builder may pick the mechanism, a lock file plus a socket under
  `XDG_RUNTIME_DIR` or the like)*.
- The default of `[actions] open_tab` becomes `["alpheus", "--tab", "{tab}"]`. The external
  `alpheus-toggle` script is no longer needed; `docs/compositors.md` and `docs/configuration.md`
  say so. A user's own `open_tab` keeps working. The `{tab}` names the bar sends (`sound`,
  `network`, `bluetooth`, `home`, `diagnostics`) are all accepted by `--tab` today; a test pins it.
- The Tools menu's Diagnostics entries (`launcher/tools/app.rs`, `BuiltinAction::Preset`) run
  `alpheus --tab diagnostics --preset <slug>` bare, no longer wrapped in `terminal`, so they open the
  surface too *(writer's call: the point of the change is no terminal)*.

### The window

- A centred `Overlay` layer surface with exclusive keyboard focus, like the launcher (see
  `docs/features/launcher.md`, `surface.rs`): a transparent scrim per output catches a click
  outside, which closes the box. Esc on the root and `q` close it, as in the terminal *(owner's decision: on the surface, Esc on Home closes; in the terminal it only goes back)*.
- Fixed size: 87 × 26 cells, enough for the rail layout (rail from 84 × 26), at the bar's font and
  scale; the box is sized once per open and never jumps. On an output too small for it, the
  largest size that fits, and `ui/` picks its classic layout as it already does below 84 × 26
  *(writer's call)*.
- When the output under the box changes scale or mode (a display trial from the Displays tab, a
  hotplug), the box keeps 87 × 26 cells, is re-centred and redrawn at the new scale, as the
  launcher does on a scale change *(writer's call)*.
- The bar's font (the theme's monospace, with the Nerd Font glyphs the bar already needs) and the
  theme's colours.

### The drawing

- `ui/` keeps drawing into a ratatui `Buffer` of 87 × 26. The surface's backend paints each cell:
  background fill, glyph with cosmic-text, and every modifier `ui/` uses (bold, italic, underline,
  reversed, dim): a modifier left out would make the surface differ from the terminal. A symbol
  wider than one cell spans two, as in the terminal.
- The daemon's painter today draws `grid::Style` cells (theme roles `Tint`, bold only). The surface
  needs a cell painter that takes RGB colours and those modifiers: a new function in the shared
  crate, built on the same font loading and glyph rasterising; the daemon's own path keeps working
  unchanged *(writer's call)*.
- Colours: the control center's theme already resolves to `Color::Rgb`. A cell left at
  `Color::Reset`, or a named or indexed colour, maps to the theme's roles (background, foreground,
  and a fixed table for the 16 named colours from the theme) *(writer's call; the exact table is
  the builder's, tested)*.
- Damage: repaint only the cells that changed between two buffers, as ratatui's diff already
  provides *(builder's call how far to take it; a full repaint per frame is acceptable if measured
  as cheap)*.

### Input

- Wayland keys go through xkb to the same `KeyEvent` values (`KeyCode`, `KeyModifiers`) the `App`
  receives from crossterm today; the `App` and its tests do not change. Key repeat follows the
  compositor's repeat info, like the launcher.
- Pointer: a position in pixels becomes a cell (column, row) and a `MouseEvent` (press, release,
  wheel), handed to `App::on_mouse` with the `HitMap` the last frame returned. Same clicks, same
  regions.

### The loop

- Same turn as `app/run.rs` (requests out, draw, external tools, wait for input, worker answers,
  tick), with the wait done in a calloop over the Wayland socket and the worker's channel instead of
  crossterm's 100 ms poll *(builder's call how; the tick cadence while open stays at most today's)*.
- On close: the same shutdown as today (queued requests sent, up to 2 s for a displays action, ask
  the daemon to revert an open trial), then the process exits.

### What needs a terminal

- The external tools (wiremix, nmtui, bluetui) and a system unit's action, which today take over
  the terminal in the foreground, open in `launcher.toml`'s `terminal` (tools) or `terminal_hold`
  (system unit actions, so `sudo` can ask and the output stays readable). alpheus never runs as
  root.
- While such a tool runs, the box hides (its surface is unmapped, keyboard focus released) and
  comes back when the spawned terminal exits, on the same tab, re-read: the same hand-over and
  take-back as the terminal version today (owner's choice). The process stays alive meanwhile, as
  today; the loop watches the child's exit without polling *(builder's call how, for example a
  pidfd in the calloop)*. Super+A while hidden brings the box back and leaves the tool running
  *(writer's call)*. A terminal command that fails to start shows a toast and the box stays.
- In the terminal version nothing changes.

### Crates and the boundaries test

- A shared crate holds what the daemon and the surface both need: fonts, glyph drawing, colours,
  shm buffers, corner masks, and the launcher's surface pieces (centred overlay, scrim per output,
  key repeat), extracted from the daemon rather than imitated *(name and exact cut are the
  builder's)*. It carries no ratatui. The daemon uses it with no change in behaviour.
  `painter.rs` today leans on daemon-internal modules (`grid`, `list`, `background`, `placement`,
  `config::FontConfig`): the extraction untangles what cell painting needs from them.
- The settings the surface reads that are parsed in the daemon today (the bar's font from
  `bar.toml`, `terminal` and `terminal_hold` from `launcher.toml`) move their parsing to
  `alpheus-common`, so the surface reads the same files with the same defaults *(writer's call)*.
- `boundaries.rs` checks whole packages (the closure of a package in `Cargo.lock`), so the
  control center's state and drawing (`app/`, `ui/`) move to **a new package** that carries no
  Wayland; the `alpheus` package becomes the binary that links it and the surface. The move is its
  own commit; `tests/memory.rs`, the guardrails and the flake's `.#alpheus` follow it.
- `crates/alpheus-common/tests/boundaries.rs`: `the_tui_does_not_carry_wayland` is retargeted to
  that new package (the state and drawing stay Wayland-free); `the_daemon_does_not_carry_ratatui`
  stays; a new check that the shared painting crate carries neither ratatui nor zbus. The
  decision "The displays are changed by the daemon, and its trial lives there" stays true: the
  trial remains in the daemon; its source line is updated to the retargeted test.
- A move or rename of files is its own commit.

### The door to pixel shapes (later)

Not built now. The shape it would take, so this design does not close it: `ui/` may return, beside
the `HitMap`, a list of shapes in cell rectangles (as the launcher's `Boxed` overlays), which the
surface paints under the text and the terminal ignores. Nothing in this change may assume the
surface paints only cells.

## Tests (house rules: tests first, mutated to prove they bite)

- Pure: TTY / no-TTY / `--terminal` mode choice; the colour mapping (Reset, named, indexed, RGB);
  key translation (a table of xkb keysyms and modifiers to `KeyEvent`, Dvorak keys included);
  pixel-to-cell mapping at scales 1 and 2; one instance toggling.
- Backend: a known `Buffer` painted into an shm-sized pixel buffer, checked for glyph and fill
  positions inside their cells and nothing outside the frame.
- Headless (isolated sway): the surface opens centred at 87 × 26 cells, a key switches tab, a
  click on the rail switches tab, a click outside closes, a second start closes the first, an
  external tool (a fake terminal command) hides the box and its exit brings it back; after
  close no process of ours remains (`pgrep` on our own PIDs). External tools run through
  `FakeExecutor` or a fake terminal command, never a real tool.
- Memory: a release test for the surface (open, walk every tab, close); the terminal version's
  existing bound unchanged.
- Guardrails: boundaries retargeted as above; logs fixed words; the commands allowlist unchanged
  except the terminal wrapper.

## Docs to update with the change

`docs/features/control-center.md` (both versions, how it opens), `docs/configuration.md`
(`open_tab` default), `docs/compositors.md` (`alpheus-toggle` no longer needed, the bind becomes
`alpheus`), `docs/cli.md` (`--terminal`), `docs/decisions.md` (this design's choices, the decision
of 2026-11-26 gets its source), `docs/ARCHITECTURE.md` (the shared painting crate),
`docs/measurements.md`, `CHANGELOG.md`.

A note for the owner, not a change made by the agent: the compositor binds (Mango, Sway) and any
`alpheus-toggle` in the NixOS configuration move to `alpheus`.

## Left to the builder

The shared crate's name and exact cut, the instance mechanism, the calloop wiring, the damage
strategy, the named-colour table, the order of the work, within the design above.
