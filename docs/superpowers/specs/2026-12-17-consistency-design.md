# Consistency: one way into each place, one word for each thing — design

Source: `docs/superpowers/notes/2026-12-16-consistency-audit.md` (33 findings) and the owner's
answers at its end (2026-12-16 and 2026-12-17). Those answers are settled; this spec states them
precisely and does not reopen them. Finding numbers (#n) refer to the audit. The audit's line
numbers predate the cleanup that moved daemon modules into `crates/alpheus-daemon/src/features/`:
every place is re-located with `grep`.

## Intent

A daily user should meet the same rule wherever they reach something: the same click does the same
kind of thing on every module, every way into the quick panel lands on the same section, a session
action asks the same question everywhere, every popup can be opened from a key, and the same thing
has the same name in the bar, the Tools menu, the control center and the docs.

## Goals

The findings in scope: 1, 2, 3, 4, 5 (the `--popup` verb and a Tools entry only), 6, 7, 8, 10, 11,
12, 13, 14, 15, 16, 17, 23, section E (25 to 32), the key-grammar page of 9 with only the two fixes
the owner named, and a dedicated quick-settings button in the bar.

## Non-goals

- The verb-shape renames of #5 (`--clear-notifications` / `--clipboard-clear`, `--timer popup`):
  later.
- #9 beyond the page and its two fixes: the control center's palette stays on Ctrl+P, notes keep
  Ctrl+W for closing a tab, Tab keeps its per-surface meanings. The page records them as they are.
- #18 (`[]` meanings), #19 (session commands in `[quick]`), #21 (copy and type commands), #22 (how
  features turn on), #24 (the bar wheel's step), #33 (exit codes when a module is off): later.
- #20 (one sleep checker) is not in scope either; only the control center's Suspend button goes.
- No new configuration key except `[quick] glyph`.

## Decided behaviour

### Bar buttons (#1, #2, #3, #4, #29)

One rule for every module, written once in `docs/features/bar.md`. The user's own `[bindings]` still
win over all of it.

| Module | Left | Right | Middle |
|---|---|---|---|
| `quick` (new cell) | the whole quick panel, first row selected (`Focus::Top`) | the control center (no tab: the managed window as it opens) | nothing |
| volume | the panel, Volume row (with `quick`); else the Sound tab | Sound tab | **mute** (`wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle`), with or without `quick` |
| network | the panel, Wi-Fi detail open at once (with `quick`); else Network tab | Network tab | nothing |
| Bluetooth | the panel, Bluetooth detail open (with `quick`); else Bluetooth tab | Bluetooth tab | nothing |
| Shield | the panel, Shield **detail** open (with `quick`); else Network tab | Network tab | nothing |
| battery | the panel, **Battery row** selected (with `quick`); else Power tab | **Power** tab | nothing |
| failed | Diagnostics tab | Diagnostics tab | nothing |
| resources | its popup | `[actions] resources` (btop), unchanged — see Q3 | nothing |
| media, privacy, timer, clock, bell, power | their popup | nothing | unchanged (play/pause, mic mute, timer pause, DnD) |

- The right click never mutes any more; the wheel on volume is unchanged (#24 is out).
- "Tab" means `[actions] open_tab` when set, else the managed window (the existing `open_tab`).
  For the `quick` cell's right click with `[actions] open_tab` set, `{tab}` is `home`.
- The `quick` module draws one cell: `[quick] glyph`, a string, default `"\u{F062E}"` (Nerd Font
  Material Design "tune"), in the status group, at its place in `modules`. Validation: at most one
  character (`glyph` with two or more characters is a load error naming `[quick] glyph`). The empty
  string: see Q5.

### The quick panel's entry points (#1, #6, #32)

Each entry opens its own section, harmonised; a detail is left with Esc or ← as today.

| Entry | Opens |
|---|---|
| `quick` cell, `--quick`, Tools › Quick settings | the whole panel, first row |
| volume module, `--quick sound`, Tools › Sound | Volume row selected, no detail (see Q1) |
| network module, `--quick wifi`, Tools › Wi-Fi | the Wi-Fi detail **at once**; its list reads `…` until NetworkManager's state arrives; no later jump |
| `--quick vpn`, Tools › VPN | the VPN detail at once, `…` until the state arrives (the same "no jump" rule) |
| Bluetooth module, `--quick bluetooth`, Tools › Bluetooth | the Bluetooth detail |
| Shield module, `--quick shield` (new), Tools › Shield | the Shield detail |
| battery module, `--quick battery` (new) | Battery row selected, no detail |
| `--quick dnd` (new) | the Do-not-disturb detail (the six durations) |

- A word whose row is not shown (no battery, no notifications, no Shield, ...) opens on the first
  row, as `--quick wifi` already does without Wi-Fi. Exit 0, as `--quick` today.
- Tools › Shield goes through `QuickVerb::Shield`; `BuiltinAction::Shield` and the separate
  `shield_open_detail` path go.
- New Tools entry, first of the Quick category: id `quick`, label `Quick settings`, description
  `Open the quick settings panel`, `QuickVerb::Top`, shown with the `quick` module.
- Tools › Sound's description becomes `Set the volume in quick settings`.

### Opening any popup from a key (#5)

- `alpheus-launch --popup <module>` does exactly what a left click on that module's cell does on the
  focused output (toggle its popup; or, where the table above says so, open a tab). The words are
  the module names of `modules` that have a popup or a left click: `media`, `privacy`, `shield`,
  `volume`, `network`, `bluetooth`, `battery`, `resources`, `notifications`, `timer`, `clock`,
  `power` (see Q4). Any other word: `unknown option`, exit 1, as other bad words.
- The module not in `modules`, or with no cell on the focused output: exit 2, `the <module> module is
  not on the bar`. A `--popup` less than 250 ms after the one that opened the same popup is
  ignored (the existing debounce).
- New Tools entry: id `notifications`, label `Notifications`, Quick category, description
  `Open the notification history`, the `notifications` popup; shown with the `notifications`
  module.

### Tools: Voice (#7)

- `tab.voice`, `Voice`, Control center category, `Open the control center's Voice tab`, always shown
  (the tab is always listed).
- `voice.read`, `Read selection`, Utilities, `Read the selected text aloud` (`--read selection`),
  shown only when `[voice] tts` is set.
- `voice.dictate`, `Dictate`, Utilities, `Turn your speech into text` (`--dictate toggle`), shown
  only when `[voice] stt` is set.

### Session actions (#8, #14)

- Words: `Reboot` and `Power off` everywhere. The control center's questions become `Reboot?` and
  `Power off?`; Tools' `Schedule shutdown` becomes `Schedule power off` (id `shutdown` unchanged);
  the scheduled power off's failure notice becomes summary `Power off`, body `Power off failed`.
- A question before Reboot and Power off only, on every surface (quick panel, ⏻ menu, control
  center); never before Lock or Log out. The control center's Log out runs at once.
- No Suspend in the control center: the button, `PowerAction::Suspend` and the `systemctl suspend`
  fallback go. `docs/decisions.md` records why (alpheus never handles sleep).
- `[power] builtins = false` hides the four session buttons in the quick panel too (the panel's
  session row then shows nothing; `[[power.entry]]` rows stay in the ⏻ menu only).
- Space activates on the quick panel's session row as Enter does (#8; done with the keys, Lot D).
- `[power] countdown` outside the ⏻ menu: see Q2.

### Keys (#9 page, #10, #11, #12)

- A page, `docs/keys.md` ("Key grammar"), linked from `docs/features/README.md` and `docs/STYLE.md`:
  for each chord (Enter, Space, ← →, ↑ ↓, Ctrl+P/Ctrl+N, Tab/Shift+Tab, Esc, Ctrl+U, Ctrl+W,
  Ctrl+Backspace, Ctrl+Enter, Home/End, digits), its role, and every surface where it means
  something else, named as a deliberate exception (the palette's Ctrl+P, notes' Ctrl+W, Tab per
  surface). New work follows the page.
- Ctrl+U clears the field on every card (polkit, keyring, pinentry, Wi-Fi QR if it has a field), as
  on the lock screen; Esc keeps its cancel meaning on the cards.
- The quick panel's Power profile row draws `‹ Balanced ›` (no lone `›`) and Enter, Space and →
  step to the next profile, ← to the previous one, as the headset row does. No wrap change: it
  cycles as today.
- Every bar popup with a list selects its first row at open (the notifications panel: the newest
  entry), and hovering a row selects it; lists still never wrap. Today this changes the ⏻ menu
  (nothing selected at open), the resources popup (same), the media popup (hover did nothing) and
  any other popup the builder finds that differs (the quick panel's hover is checked).

### Words and notices (#13, #15, #16, #17)

- `Power profile` everywhere: the control center's `Energy profile` row and its operation label.
- Control center tab titles: `Bluetooth`, `Diagnostics`, `Appearance` (were `BT`, `Diag`, `Theme`),
  in the rail, the Tools entries (`Appearance`: `Open the control center's Appearance tab`;
  `Diagnostics`: `Open the control center's Diagnostics tab`) and the docs. The rail widens to fit
  `Diagnostics`.
- Notices: a click on `N units failed` opens the Diagnostics tab, its body `Click to open
  Diagnostics`; a click on `Battery low` or `Battery critical` opens the Power tab, body unchanged
  (`19 % left`). Both through a `default` action, as the portal and shutdown notices do.
- Every failure reads `<thing> failed`, no period: captures `Copy failed` (was `Not copied: the copy
  command failed`), `Save failed` (was `Not saved: the file could not be written`); Shield's two
  failure bodies `Command failed` (was `The command failed or was cancelled.`); the power off's
  failure as above.
- Docs say `Esc`, never `Escape`, for the key. Spelling is Oxford English: British `-our`
  (`colour`, as the UI already writes) with `-ize` (`recognizer`, `authorization`). `docs/STYLE.md`
  states both.

### Docs that no longer match (#23, #25-#32)

- #23: the Type column of `docs/configuration.md` says `path (~/ allowed)` or `absolute path`
  consistently; the `*_dir` test seams stay absolute-only.
- #25: tools-menu.md gives the real number of built-ins (after the new entries).
- #26: `tab_1`…`tab_9`. #27: the hue list includes Voice (`accent2`). #28: the Shield subsection
  moves under Network. #29: bar.md's mouse rule is the table above; quick-settings.md and shield.md
  agree with it. #30: failed.md's click goes to the managed window by default. #31: cli.md and
  power.md list `--power` among the 250 ms debounced verbs. #32: Tools › Sound's description (above).

## Constraints

- **Lightness:** no new thread, timer, poll or dependency. The `quick` cell is a static glyph: no
  source, no redraw of its own. `--popup` reuses the click path.
- **Guardrails are never loosened.** `crates/alpheus-daemon/tests/guardrails.rs` is at its line
  ceiling: a new guard goes in a topical `guardrails_<x>.rs` (`guardrails_quick.rs`,
  `guardrails_tools.rs`, a new `guardrails_session.rs`, ...).
- **Ratchets only go down:** `crates/alpheus-daemon/tests/ratchets.rs` (`APP_FIELDS`,
  `APP_METHODS`), `tests/ratchets/long_functions.rs`, `tests/size_ceiling.rs`. `App` gains no field
  and no method: a new verb is a free function in the feature's `app.rs`; a method removed
  (`shield_open_detail`) lowers `APP_METHODS`. `popup.rs` is at 766 of 800 lines: room is made by a
  move, its own commit, before it grows.
- Every log line stays a fixed word; no module or popup log carries more than the module's name.
- Never a real session tool, bus or daemon in a test (`FakeExecutor`, the headless harness).

## Technical calls left to the builder

- How the network module's "detail at once" is drawn while the state is absent (a `…` row), and
  whether `focus_pending` survives for anything.
- Where `--popup` is parsed and coded (`launcher_ipc` `Request::Popup(PopupVerb)` is the expected
  shape) and how the daemon finds the module's cell on the focused output.
- How a notice's `default` action is routed to a tab without a new `App` method (a tag-to-tab table
  in the existing click hook is the expected shape).
- The rail's new width and whether `RAIL_MIN_W` moves; the snapshots follow.
- How Ctrl+U reaches the card's field (`Key::Text('\u{15}')` or a new `Key` variant).
- The glyphs of the new Tools entries (the Voice one matches the rail's Voice glyph).

## Open questions for the owner

- **Q1. The volume module's section.** Today: the Volume row, outputs detail closed. Recommended:
  keep it (the row is the section; the wheel and ← → act on it), only fix Tools' description.
- **Q2. `[power] countdown` outside the ⏻ menu.** Recommended: it also applies in the quick panel
  (after the confirming press the button reads the countdown, as the menu's row does); the control
  center keeps its modal dialog without a countdown (a ticking TUI dialog would need a timer).
- **Q3. Resources' right click.** The rule says "its tab, else nothing", but resources has no tab
  and today runs `[actions] resources` (btop). Recommended: keep btop (it is that module's full app).
- **Q4. The words of `--popup`.** Recommended: the module names of `modules` (`clock` opens the
  calendar, `notifications` the panel), no aliases.
- **Q5. `[quick] glyph = ""`.** Recommended: allowed, and draws no cell (the panel stays reachable
  from the other modules and `--quick`), for users who do not want the new button.
