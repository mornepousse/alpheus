# UX pass 3: the bar says what its clicks do

Short design, from R4 and the calendar part of R3 in `docs/superpowers/notes/2026-12-19-ux-remedies.md`
(approved by the owner on 2026-12-19). Parent design: `2026-12-19-ux-passes-design.md`.

## Intent

The bar's right click, middle click and wheel do something different on each module (a tab, mute,
play/pause, do-not-disturb, the timer's pause, the volume, the track), and nothing on screen says so.
Several modules have no tooltip at all. The calendar's month keys are unsaid.

## What changes

1. **A module's tooltip ends with its secondary clicks**, on the same line (the tooltip is one row),
   joined by ` · `:

   ```
   Volume 40 % · right: Sound tab · middle: mute · wheel: volume
   ```

   The left click is left out: it is the module's primary action and opens what the module shows.
   Each part follows the click dispatch (`actions.rs`), and a `[bindings.<module>]` button shows what
   it is bound to (`your command`, `mute`, `popup`, `quick panel`, `launcher`, `do not disturb`, the
   tab; `none` hides the part). The wheel reads as one part when both directions keep their default,
   else one part per direction.
2. **Media, privacy, Shield and the timer get a tooltip**, so their clicks are said: `Playing` or
   `Paused`, `Capture in progress`, `Shield mode on`, `Focus timer` (with its state, never its time:
   the tooltip is not refreshed while shown), each followed by its clicks. The launcher, workspaces, window, tray and power keep theirs
   (or none): their only click is the left one, or the tray's applications speak for themselves.
3. **The calendar popup names its keys** in a dim last row: `← → month` (`· esc close` does not fit
   the popup's 20 cells, and Esc closes every popup alike).

## Approaches

- **Appended to the tooltip's line** (chosen): the tooltip and its hover timer exist; nothing new is
  resident. A second row would change the tooltip's surface and its tests for no more information.
- **A legend popup on a modifier**: a new surface and a key to learn, the opposite of the goal.
- **Docs only**: the anti-example of waybar and i3status-rust.

## Not in this pass

- The `[failed] notify` row in Settings moves to R6's pass, which adds the Settings rows: a row
  touches the settings table, its apply path, its tests and two doc pages.
- The left click stays unsaid; the bar page documents it.

## Constraints

- A test ties the legend to the dispatch: under the default configuration, a module's tooltip names a
  button exactly when that button does something on it.
- The tooltip still tells only what the bar draws (`tooltips_name_no_private_field`): no track title,
  no app capturing.
- `docs/features/bar.md` (Tooltips) and `CHANGELOG.md` (Unreleased) say what changed.
