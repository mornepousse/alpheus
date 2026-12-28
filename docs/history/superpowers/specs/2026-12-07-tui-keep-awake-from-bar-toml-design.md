# The control center's Keep awake follows bar.toml's `[quick] keep_awake`

Short design (small change). Decided with the owner on 2026-12-07.

## Why

The control center's Keep awake tile runs `tools-menu "Garder éveillé"`, hard-wired in
`crates/alpheus-common/src/backends/energy.rs:66`, and reads its state from the hard-wired flag
`$XDG_RUNTIME_DIR/garder-eveille` (`KEEP_AWAKE_FLAG`). The owner's configuration removed
`tools-menu` on 2026-12-06, so the button now fails with "tools-menu not found", while the bar,
which reads `[quick] keep_awake` from bar.toml, keeps working. A grep of the configuration
repository could not see the call: it lives in this binary. One setting must drive both the bar
and the control center, and the binary must name none of the user's scripts.

## Goals

- The control center's Keep awake runs `[quick] keep_awake.toggle` (argv, run as given, never
  through a shell) and reads its state from `[quick] keep_awake.state`, with the same meaning as the
  bar: `""` unknown, `file:<path>` on while the file exists, `process:<name>` on while a process
  with that `comm` runs.
- `toggle` empty, or bar.toml absent: the Home tab hides the Keep awake tile, as the bar hides its
  row and the Power tab hides a button whose command is empty (owner's choice, option A).
- `state` empty: the tile is shown with no on/off mark, and pressing it still runs the command,
  as in the bar.
- `tools-menu` and `garder-eveille` no longer appear in the control center's code.

## Non-goals

- Do not disturb: the TUI still calls `shell-ctl dnd-*` (`backends/notifications.rs`). It works on
  the owner's setup (`shell-ctl` stays and routes to `alpheus-launch --dnd`). Moving it to
  `alpheus-launch --dnd` directly is a later portability step, noted in `docs/compositors.md`.
- Night light in the control center: not added.
- Rereading bar.toml while the control center runs: it is read at start, like the Power tab's
  commands today.

## Anti-goals

- A new hard-wired name (`garder-eveille toggle`) in place of the old one.
- The control center depending on the daemon's whole configuration: it refuses unknown keys, so
  every new bar option would break the TUI.
- A second implementation of the state forms that could drift from the bar's.

## Approaches

1. **Extend the existing `[quick]` reader (chosen).** `SessionCommands`
   (`alpheus-common/src/backends/power.rs`) already reads the four session commands of bar.toml's
   `[quick]` for the Power tab, ignoring every other key. It gains `keep_awake` (`toggle`, `state`).
   `state_form` (`alpheus-daemon/src/config/quick.rs:105`) and `read`
   (`alpheus-daemon/src/quick/state.rs:85`, already a pure function of the state, a proc root and
   an environment) move to `alpheus-common`; the daemon imports them from there. The `Energy`
   backend takes the toggle config instead of the hard-wired names. One read of bar.toml, one state
   code: the bar and the control center cannot diverge.
2. Make the control center read the daemon's configuration: rejected (no dependency from
   `alpheus-center` to the daemon, strict unknown-key refusal).
3. Replace the hard-wired name with `garder-eveille toggle`: rejected (the cause of the bug).

## Decided

- Keep awake only (owner).
- Tile hidden when `toggle` is empty or bar.toml is absent (owner).
- Approach 1 (owner).
- Two commits: the move of `state_form` and `read` to `alpheus-common` alone (a move is its own
  commit), then the control center's wiring (technical call).

## Left to the builder

- The names: whether `SessionCommands` is renamed (for example to a name covering the quick
  commands) and where the moved state code lives in `alpheus-common`.
- How the Home tab's tile row lays out three tiles instead of four, and the hit-testing indexes
  that follow from it.
- How the toggle is run (with the executor's time limit like the other TUI actions, or detached
  like the Power tab's commands): follow what the bar does for the same command.
- A bar.toml whose `[quick] keep_awake` is invalid: report it through the existing
  "bar.toml invalid" message and hide the tile; the daemon's checks (`quick.rs:143-164`) are the
  reference for what is invalid.
- Tests first, through `FakeExecutor` and a temporary runtime directory and proc root; the existing
  tests of `energy.rs` (lines 139-155) are rewritten against the configured command and state.
- Docs: `docs/compositors.md` (the `tools-menu` row and the paragraph on hard-wired TUI tools),
  `docs/configuration.md` (`[quick] keep_awake` now also drives the control center),
  `docs/features/control-center.md`, `docs/features/quick-settings.md` if it says the setting is
  the bar's alone, `docs/features/tools-menu.md` if it mentions the TUI's call, `CHANGELOG.md`.
- A guardrail stays green: no log line carries the command or its arguments.

## Cost

No new dependency, thread, timer or polling. The control center reads the state when it already
reads it today (one `stat`, or one `/proc` scan for `process:`), and parses one more table of a
file it already parses. To be confirmed by the memory measurement of the TUI and the daemon, back
to back against the base commit.
