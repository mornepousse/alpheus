# Two families of menus: one native panel, one terminal window

Date: 2026-12-01 · Status: for the owner's approval

## Intent

alpheus has grown several menus with several looks and several ways of reaching the same setting.
The owner feels it in daily use and sees it in the code after the lightening pass:

- The launcher (Super+Space) and the Tools menu (Super+X) already share one layer-shell box and
  one host, but draw two different layouts: the launcher a plain one-line list with a text footer,
  the Tools menu the command panel (framed search field, tab strip, tiles, two-line rows, detail
  card, key capsules). Two looks for the user, two drawings to maintain.
- The control center (Super+A) was designed for the terminal and is today drawn in its own
  layer-shell box (`alpheus-surface`, ratatui cells painted in pixels). It keeps the limits of a
  terminal (a cell grid, frames in characters) without its advantages (scrollback, selection, a
  real TTY for child programs) and without a native drawing's finish. The owner never uses it in a
  real terminal.
- The deep tools (`nmtui`, `nmtui-edit`, `wiremix`, the Bluetooth TUI, the Diag actions) open as
  separate terminal windows, from the quick panel's `More…` rows and from the control center's
  buttons. They are badly handled: position, focus, windows that stay open, a theme that is not
  alpheus's. In the Diag tab the actions stack consoles that never close, because the box is not a
  terminal that could host them.

Replacing `nmtui`, `wiremix` and the others by native code is too large and is not wanted. So the
deep tools stay terminal programs, and the control center goes back to being one of them.

## The shape: two families

| Family | What | Drawn |
|---|---|---|
| **Short gestures** | launcher, Tools menu, quick panel, ⏻ menu, bar popups | natively in the daemon, one visual language: the command panel's |
| **Deep tools** | the control center, `nmtui`, `wiremix`, the Bluetooth TUI, Diag's actions, the journal | in a real terminal, in **one** terminal window that the daemon manages |

## Goals

1. **One look for the launcher and the Tools menu**: the launcher takes the command panel's
   layout (option A, chosen on mockups): framed search field, tab strip, a tile in a colour per
   row, two-line rows (name, then description), the detail card at the right with the actions,
   the footer's key capsules. One view in the code; the launcher's old list view is removed.
2. **The control center runs in a terminal only.** `alpheus-surface` is removed. Super+A opens
   `alpheus` in the terminal window below.
3. **One managed terminal window for the deep tools.** The daemon starts it, with a fixed app id,
   and remembers what it started. A second press brings it to the front if it is not focused, and
   closes it if it is. The quick panel, the Tools menu, Super+A and the `alpheus` command without
   a TTY all go through the same path.
4. **Child tools run inside that window.** From the control center, `Choose a network`,
   `Per-app mixer`, `Pair a device` and every Diag action leave the TUI, run the program on the
   same TTY, wait for it, and come back to the TUI. No more stacked consoles.
5. **One entry per setting in the Tools menu.** The quick panel's `More…` rows open the managed
   window straight on the tool (the window then lands on the matching control-center tab when the
   tool exits).

## Non-goals

- Native replacements for `nmtui`, `nmtui-edit`, `wiremix` or the Bluetooth TUI.
- Restyling the quick panel, the ⏻ menu or the bar popups. They are already native; they may
  reuse the panel's pieces (rows, switches, capsules) when touched, but are not redone here.
- Choosing a recommended terminal emulator (a separate study, already noted by the owner).
- Editing the owner's compositor configuration. The floating rules are written in the docs and
  as a note for the owner.
- The retrospective of the lightening pass (its own session, `/flow bilan`).

## Anti-goals (a failure even if it works)

- Anything resident while closed. The launcher keeps "nothing stays resident while it is
  closed"; the managed window costs the daemon at most a few fields (the child it started),
  no thread, no timer, no polling.
- Two drawings left for the launcher box after the change.
- The daemon killing, focusing or closing a window it did not start.
- A terminal-specific behaviour that breaks a user whose `terminal` is not foot: an unknown
  terminal must still open the window; it may lose the app id or the theme, never the function.

## Constraints

- `CONTRIBUTING.md` and `AGENTS.md` in full: tests first, mutations that bite, `FakeExecutor`,
  no real session tool in tests, guardrails never loosened, the 800 / 1 500 line ceilings,
  one change per commit, a move is its own commit.
- Every part is measured (`docs/measurements.md`): the daemon resident, the launcher open on the
  panel view, `alpheus` in the terminal, against a base build of `main`.
- Logs stay fixed words: no command line, no tool name, no tab content in a log line.
- The terminal window must outlive the bar (started in a systemd user scope, like an app today).

## Approaches considered

**Launcher look.**
- *1a — one view (chosen).* The launcher's modes (All, Apps, Windows, Commands, the calculator,
  emoji, web search, script and dmenu menus) become sources of the command panel already written
  for the Tools menu (`launcher/view/panel.rs`). The list view is deleted. One drawing, which is
  the reason for the change.
- *1b — restyle the list view* to look like A. Less change at once, but two drawings that drift.
  Rejected for that reason.

**Who manages the terminal window.**
- *2a — the daemon (chosen).* Every door asks the daemon. It starts the terminal with the
  app id, remembers its child, and on a second press focuses or closes it through the compositor
  backends the launcher's Windows mode already uses (Hyprland, niri, Sway, Mango: see the
  support matrix in `docs/compositors.md`). The quick panel and the Tools menu can drive it.
- *2b — `alpheus` itself* re-launches into a terminal when it has no TTY, with a lock for one
  instance. Simpler for the daemon, but it can neither bring the window to the front nor be driven
  from the quick panel. Rejected.

**Child tools:** in both cases they run in the same window (suspend the TUI, run on the TTY,
restore). This is the pattern of lazygit or ranger with `$EDITOR`.

## Decisions, as the owner made them

- The control center is never used in a real terminal today; the box version goes, the TUI stays.
- The external TUIs are kept; the control center joins them in the terminal.
- Option A for the launcher's look (mockups of 2026-12-01: A all Tools-menu style, B all
  launcher style, C a shared frame with one-line rows).
- Approaches 1a and 2a.
- A second press on the managed window: to the front if not focused, closed if focused.
- **A door asking for something else while the window is open** (Displays from the Tools menu
  while it shows Sound, `More…` Wi-Fi while the mixer runs): the window comes to the front **and**
  switches to what was asked. So `alpheus` keeps a small control channel with the daemon (today's
  surface socket, `control-center.sock`, is the model; its single-instance role moves to it). When
  a child tool is running, the switch waits: the window only comes to the front.
- **A second press on a focused window while a child tool runs does not close it.** The tool is
  quit first, then a press closes. An edit in progress is never killed by a reflex press.
- **The launcher's variants without descriptions or actions** (dmenu, `--password`, script menus,
  clipboard, notes, the window switcher) take a **reduced panel**: the same frame, search field
  and key capsules; no tab strip when there is one mode; no detail card when it would be empty;
  one-line rows when there is no description.

## Calls left to the builder (marked as such)

These were proposed in the conversation and not contradicted; the builder may refine them:

- **The terminal** is `launcher.toml`'s `terminal`. The app id flag and the theme options are
  known per emulator in `alpheus_common::config::terminals` (foot first); an unknown emulator gets
  neither and still works.
- **The app id** is one fixed word (e.g. `alpheus`), documented with ready-made floating rules
  for Mango and Sway in `docs/compositors.md`.
- **The verb**: a new `alpheus-launch` verb opens the window on a tab and, optionally, on a tool
  (name and syntax are the builder's, `docs/cli.md` updated). `alpheus` without a TTY asks the
  daemon through it; with no daemon it starts the terminal itself.
- **The quick panel's `More…` defaults** change from "terminal + `nmtui`/`nmtui-edit`/`wiremix`"
  to the managed window on that tool. A `wifi_more`, `vpn_more` or `mixer` the user set is still
  run as given.
- **The Tools menu keeps the `quick.*` entries** (the short gesture, with their letters) and drops
  `tab.sound`, `tab.network`, `tab.bluetooth`; the tabs with no quick equivalent (Home, Power,
  Displays, Theme, Diag) stay as entries that open the managed window on that tab.
- **The launcher's `rows`** no longer sizes the box (the panel sizes itself at open, as the Tools
  menu does today); what becomes of the key (kept as a cap on the result count, or retired with a
  warning) is the builder's, recorded in `docs/decisions.md`.
- **Child tool commands** for the control center are bare commands (no terminal prefix), since
  they run on its own TTY; their configuration keys are the builder's.
- **Superseded decisions** (`The control center is two programs…` and the surface entries) are
  marked superseded in `docs/decisions.md`, not deleted; the feature pages, `CHANGELOG.md`,
  `docs/cli.md` and the screenshots in `docs/images/` follow (`control-center-surface.png`
  retired, `launcher.png` retaken on anonymised data).
- **When the daemon cannot follow its window** (the started process exits at once because the
  terminal shares one instance, like foot `--server`/`footclient`, kitty single-instance, wezterm;
  or the compositor gives no window list): each press opens a new window, nothing is focused or
  closed. The docs ask for a terminal that runs one process per window (`foot`, not `footclient`).
  After a daemon restart the old window is forgotten, never adopted.
- **Closing** is done on the process the daemon started, by its PID (or its scope), never by a
  pattern or by app id alone.
- **Return from a child tool**: interactive TUIs (`nmtui`, `wiremix`, the Bluetooth TUI) give the
  TUI back at once; actions that print an output (Diag, unit actions, the journal) wait for a key
  first, as `terminal_hold` does today. Whether `terminal_hold` survives as a key is recorded in
  `docs/decisions.md`.
- **Order of the work** is the plan's. A sensible one: the managed window and the verb; then
  child tools inline and the quick panel and Tools menu wiring; then the launcher on the panel
  view; last the removal of `alpheus-surface` and the docs.

## What success looks like

- Super+Space and Super+X look like one product.
- Super+A, `More…` and the Tools menu's deep entries always land in the same floating terminal,
  themed, one at a time, that a second press brings back or closes.
- A Diag action or `nmtui` runs in that window and gives it back; nothing is left open behind.
- The workspace has one crate less.
- Memory, measured back to back against `main`: the resident daemon does not grow; the launcher
  open on the panel view is measured and any growth is stated and justified in the commit; the
  terminal window with `alpheus` is measured against the old `alpheus-surface` box and reported.
