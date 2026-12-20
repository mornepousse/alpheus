# UX pass 4: configuration errors are said on screen, once

Short design, from R7 in `docs/superpowers/notes/2026-12-19-ux-remedies.md` (approved by the owner on
2026-12-19, this design on the same day). Parent design: `2026-12-19-ux-passes-design.md`.

## Intent

One typo in `bar.toml` silently resets the whole bar to its defaults: the grid's worst Q4. Today
the error only reaches the log (`startup::load_settings`), as does an invalid `launcher.toml` (at
each open, `launcher/host.rs::read_config`) and a bar click whose command cannot start
(`actions.rs::run_logged`, e.g. `actions.resources` naming an absent `btop`). The user sees a bar
that ignores them and has no reason to read the journal.

## What changes

1. **`bar.toml`**: when the file is invalid or unreadable at start, one bubble from `alpheus`:

   ```
   bar.toml ignored, defaults in use
   line 12: unknown key `modles`
   ```

   Summary as shown; body the first error, with its line when the parser gives a span (the key
   errors do; a value out of bounds may say only its key, which is enough). It goes through the
   daemon's own server like the failed-units notice (`notify/app.rs::failed_deliver`): armed until
   the server holds the name, said once, then disarmed. Defaults turn `notifications` on, so after
   a typo the daemon serves the bubbles itself; when another server (mako…) holds the name, the
   notice is never given and the log line stays the only trace, as today. At each start while the
   file is still wrong it is said again: that is the point.
2. **`launcher.toml`**: when the open reads an invalid file, the box's help line says it in the
   error style (`Launcher::message`, cleared at the first key): `launcher.toml ignored: line 4:
   unknown key `rowz``. No bubble: the launcher is on screen. The warning is said at each open while
   the file stays wrong, like the log line already is.
3. **A bar click whose command could not start** (`actions.resources`, a `[bindings.<module>]`
   command, `wpctl` for the volume's middle click and wheel): one bubble, `Could not start the
   command of this click` with the module and the reason in the body (`Resources · right click:
   not found`). Once per module and button while the daemon runs: a second click that fails again
   says nothing; a click that starts clears it. The reason is the error's kind word
   (`log::exec_word`), never the program or its arguments.

The log lines do not change: they stay fixed words. Only the screen carries the error's text.

## Approaches

- **A bubble at the event, through the daemon's own server** (chosen): the server and the
  "armed until served" pattern exist; nothing resident, no timer, no watch. Cost `static`.
- **A mark on the bar** (a `⚠ bar.toml` segment until restart): always visible, also without our
  server, but a segment to lay out, test and theme for a rare state, and it would say nothing more.
- **A D-Bus client to whichever server holds the name**: covers mako, but a client path in the daemon
  for the one case where the user chose another server, who then still has the log.

## Not in this pass

- `theme.toml` warnings and saved settings that no longer apply (the control center already names
  the theme's; the stale saved keys are R6's page).
- `config.toml` already says its warning on the control center's status line.
- Keeping the valid keys of an invalid `bar.toml`: the "whole file falls back" rule is settled
  (`config.rs`, Never).

## Constraints

- Tests first, each proven to bite: the bubble is given exactly once for an invalid `bar.toml`,
  never for a valid or absent one, and not before the server holds the name; the launcher's message
  is set at open for an invalid file and cleared by a key; the click notice is given once per
  module and button, again after a success then a failure, and its text never holds the argv.
- No private data: the bubbles carry the file's error (the user's own key) and the module's name;
  no command. The guardrail tests for the touched files stay as they are.
- `docs/features/bar.md` or `docs/configuration.md` (how an error is said), `docs/features/launcher.md`
  and `CHANGELOG.md` (Unreleased) say what changed.

## Left to the builder

- Where the armed `bar.toml` notice lives (beside `failed_notice` on the notify object is the
  natural place) and how the line number is taken from the parser's span.
- The exact module wording in the click bubble (the module's display name from `modules.rs`).
