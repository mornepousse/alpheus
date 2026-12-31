# The Tools menu

One box for "do something to my session", drawn as the launcher's own box. This page says what it
does, how to use it, how to configure it, how it is built, which rules the tests enforce on it, and what
it costs. It describes the code as it is today. This page covers the menu's glue (`features/tools/app/mod.rs`
and `join.rs`); the other files of the folder are summarized in "How it is built".

## What it does

`alpheus-launch --tools` (Super+X), or a right click on the bar's launcher button, opens the launcher
on the command panel: a search field, a strip of
tabs (All, then each category), the open tab's tools on two lines each (name, then what the tool
does) beside a detail card for the selected one, and a footer of keys. Each tool may carry a letter
that runs it in one key. The search looks at every tool of every category at once. Typing `/` as
the whole query in Mod+Space jumps into the Tools mode too (as a plain list, never the panel), so
typing a path that starts with `/` does as well, from its first character (`[prefixes] tools = ""`
gives the key back). Nothing is resident while it is closed: no thread, no timer, no catalog.

- **Built-in entries**, each shown when it can work, and a few shown dim with the reason they cannot
  (see "Rows that cannot run" below): Sound, Wi-Fi, Wi-Fi QR code (in Quick settings, no default letter; shown when `alpheus-wifi-qr` is on the `$PATH` or beside the daemon; it shares the active Wi-Fi, see [the network's extras](network.md)), Bluetooth, VPN, Shield, Do not
  disturb, Keep awake and Night light, the control center's tabs (Settings included), Notes, Timer, Clipboard, Emoji, Notifications (with the
  `notifications` module: `--popup notifications`),
  Wallpaper (dim without `[wallpaper]` set: its level lists the folder's images by
  name, see [wallpaper.md](wallpaper.md)), the captures (Screenshot, Area, Area (save), Annotate, Record screen, Record area, Stop recording, Colour
  picker, Text from area (OCR): a tool's row dim when its `[captures]` program is unset or not found, the
  Record rows only while nothing records, Stop only while a recording runs), Schedule power off, Kill a
  process, Keybindings (on Mango, Sway, Hyprland and niri), Lock, the Power menu, "Reload the bar" (always there), and
  the Diagnostics entries (network scan, USB events and reset, the journal presets). The table has 48 (the Theme row is Appearance and the shutdown row Schedule power off; the ids are unchanged).
- **Rows that cannot run** stay, dim, and say why instead of their description: Annotate, Text from
  area (OCR), Record screen and Record area (`off · [captures] ocr` when the key is empty, `needs
  tesseract` when its program is not on the `$PATH`),
  Wallpaper (`set a folder · Settings`) and Clipboard (`off · Settings`, or `no clipboard
  protocol`). Such a row has no letter, no switch and no choices, and Recent skips it; the search
  finds it, here and in Mod+Space. Enter on one with a place runs that place's own row (the
  Settings tab); on the others the box stays open and the help line says the reason. A row that
  waits on a state (Record while a recording runs), the compositor (no screencopy), a module that
  is off or your own command (Shield, Diagnostics, Lock, Power menu) still hides, and
  `[tools] hide` hides any row.
- **Your own entries**, declared in `launcher.toml`: a command with no shell, optionally in the terminal,
  with a confirmation, an on/off state, choices, or a text typed in the box.
- **A way in from a key:** `alpheus-launch --power` opens the ⏻ menu directly.

## Using it

### The command panel

**The box.** It is sized once, at open, for the output it opens on: about 106 cells wide and 30 rows
tall on a wide output, never narrower than the launcher's usual box, at most 90 % of the output's
width and 80 % of its height. It keeps that size for the whole open: the search and the levels draw
inside it. A Kill a process picked from the panel reopens the box at the kill list's own size.
`launcher.toml`'s `rows` does not size it. Its frame is measured to the shapes at its edges (the
search field, the footer's capsules, the panes), not to letters: they sit as far from the frame on
all four sides, as text does in every other box. Half a row sets the search field apart from the tab strip
under it (the rows from there to the footer's line are drawn half a row higher, which the panes get back:
22 lines and a half in the 30-row box), and a small gap (3 eighths of a row) separates a two-line tool
from the two-line tool under it, and from the section label under it: the box keeps its height and
shows a tool or two fewer. A label at the top of the list, a tool under a label and one-line rows
have no gap. The rows move by eighths of a row, not by blank grid rows (the painter's
`nudge`), and the detail card's lines keep their own rows, so the list's gaps never move them. A click
lands on the row drawn under the pointer: one in a gap, or in the half row, hits nothing.

**Tabs.** All is the tab at open. It lists `PINNED` (the built-ins of `[tools] root` and your entries
with no `category`), `RECENT` (the last 4 distinct tools run, read from the launcher's existing
history, so a tool run from Mod+Space's search counts too; a pinned tool is not repeated there, and a
tool that no longer shows is skipped), then one section per category, in category order, under its
name in capitals and its colour dot. An empty section is not shown. A category tab lists that
category's tools alone. **Tab** and **Shift+Tab** move between tabs, wrapping; a click on a tab opens
it (and ends a search). ↑ ↓, PageUp, PageDown and the wheel move the selection; the list scrolls to
keep it in view.

**A tool's row** has its glyph on a tile in its category's colour, its name, and under it its
description (a built-in's is fixed; an entry of yours shows its `description`, else its category's
name). At the right: a drawn switch for a tool whose state is known (the slot is kept while the
state is read), `›` for one that opens a level, and its letter's capsule.

**The detail card**, at the right of the list (the list takes the box alone when it is narrower than
80 cells), shows the selected tool: its tile, its name in bold, `<Category> · built-in` or `· yours`,
its description, then its actions derived from what the tool is (`Run ⏎` or `Open ⏎`, `Choose →`,
`Type <label> ⏎`, `Turn on/off ⏎`, `Confirm ⏎ ⏎`, `Quick key <letter>`), and `Pinned` for a pinned
tool. The levels below a tool (its choices, its prompt) keep the card.

**Letters.** A letter acts on the tool whose capsule is drawn on screen as Enter on its row
would: it runs it and closes the box, opens its level, or asks its question first (`confirm`). A tool shown twice (pinned and in its category)
keeps one letter. Letters are given in display order: Pinned first, then each category in order; a
user entry wants its `key`, a built-in its `[tools] keys` letter, else its default. A letter wanted
twice goes to the first, and one log line counts the letters taken twice (`tools: N letters taken
twice`), never which. A tool the open tab lists but has
scrolled out of the pane (or a box drawn shorter cuts off) is not drawn: its letter starts the
search, as a letter without a capsule does, until the list scrolls to it. A letter is never live:

- after `/` or Space, which start the search (the letters then are text);
- for a letter with no capsule in the open tab: it starts the search with itself;
- in Mod+Space: its box never shows the panel, and its `/` jump has no live letters;
- held: the repeat of a key never acts twice (a letter that opened a level types nothing below).

**Searching.** Typing (after `/` or Space, or a character with no capsule) filters every tool of every
category. The results are grouped by category, the groups ordered by their best result, each under its
label; tools with no category sit under `PINNED`. The matched characters are drawn in the accent
colour. Erasing the query, then ⌫ once more after `/` or Space, gives the letters back; Esc closes
the box. Esc on a level opened from the search goes back to the tool's row in the open tab.
A few built-ins carry a word the search matches and never draws, for the name people reach for:
`shutdown` finds Schedule power off, `theme` Appearance, `bt` Bluetooth and `diag` Diagnostics. It is
a field of the built-in's table row (`words`), matched with the category's words (ranked below a hit on
the name) and shown nowhere.

**Chips.** In the search, an entry with fixed choices shows them as chips on its second line. No chip is
ever picked by default: a chip is picked by ← and →, by a click on it (which never runs it), or by a
query whose every word is found, case aside, in the chip's own text (`quick ports` picks
`Quick scan (common ports)`). Enter runs the entry with the picked chip; with none picked, Enter opens
its choices as a level. A `choices_cmd` entry has no chips: Enter or → opens its level.

**Confirming** works as below; while a question waits for its second Enter, the box's frame turns
to the urgent colour.

**Turned off.** `[tools] panel = false` keeps the category list described next, with no letters.

### The category list

**Browsing.** With `panel = false` and the query empty the box lists categories by their order (`Quick settings` 10,
`Control center` 20, `Utilities` 30, `Captures` 40 (only with screencopy), `Diagnostics` 70, `System` 80,
`Session` 90, and your own, 50 by default; a category with nothing to show is not listed). Enter or → opens one; ← or Esc goes back up; Esc at the root
closes. Every action closes the box: a run, a built-in opening its feature, a toggle. Only opening a
level, going up, a confirmation question and a program not on the `$PATH` (said in the box) keep it open.

**Searching.** In the category list, typing filters the current level: at the root, every entry of every category, the
category dimmed after the entry and fixed choices as `Entry · Choice`; inside a category or a list of
choices, that level only. Entries also rank in Mod+Space's normal search.

**Confirming.** An entry with `confirm = true` turns into `Name? ⏎` on the first Enter and runs on a
second one between 0.4 s and 3 s later. A double Enter never runs it.

**Typing a value.** An entry with `ask = "Target"` has a prompt step: Enter on it (or, when it has
choices, on one of its choices) opens a level with one row, the label, and what you type goes in the
box's own input line, not into a filter. Enter runs with the text; Esc goes back (dropping the text, empty or not), and ← or ⌫ does
the same on an empty line: to the choices, or to the category (the root for an entry with none). A blank text runs nothing
and the prompt stays. Clicking another mode with the prompt open drops the text and the prompt. The text
reaches `run` as the one whole element `{text}`, the same rule as `{choice}`: spaces, quotes and `;`
stay inside that one argument, and alpheus never passes it through a shell. A leading `-` is still
an option to the program it reaches, so an entry of your own should put `--` before it
(`run = ["ping", "--", "{text}"]`). It is never logged and
never kept in the history (the history records the entry, and its fixed choice if it has one). A
launch that fails keeps the box open, but the typed text is gone: type it again. An
entry with `ask` and `confirm` is refused: the typed text is the confirmation.

**A held Enter** does nothing in the Tools mode, so the repeat of the key that ran a built-in does not
act in the popup it just opened.

### Kill a process

`alpheus-launch --kill`, or Tools › System › Kill a process, opens the box on a list of your own
processes: the name, the command line (dim), the pid, the CPU and the memory. At open the rows are
sorted by memory; 300 ms later one more read of `/proc` fills in the CPU and sorts by it, then by
memory, and the highlighted process stays highlighted (by its pid, not its place). Nothing more is
read while the list is open. Typing filters on the name and the whole command line (its first 512
bytes).

- **Enter** asks the process to quit (SIGTERM).
- **Ctrl+Enter** asks `Force kill <name>? Enter again`; a second Enter between 0.4 s and 3 s later
  sends SIGKILL, and any other key cancels the question.
- A held key never signals, and keys within 0.4 s of a signal do nothing: a double tap signals once.
- What the signal did is said in the box only (`asked <name> to quit`, `killed <name>`,
  `<name>: already gone`, `<name>: not allowed`, `<name>: pid reused, nothing sent`,
  `<name>: could not signal`). A signalled row stays, marked, so a process that ignored the request
  stays reachable and no neighbour slides under the highlight; a process that is gone leaves the
  list, and then no row is selected until a key moves.
- **Never offered:** another user's process, PID 1, alpheus, the session leader, the compositor (by
  the pid of its socket's peer, and by its name), every ancestor of alpheus and of the compositor,
  and a process named `systemd` (the user manager). At most 4,096 processes are read.
- **A reused pid is never hit.** Before a signal, a pidfd is opened on the pid and its start time
  (field 22 of `/proc/<pid>/stat`) is read again: a start time that differs from the listed one
  sends nothing, and the signal goes through that pidfd, which names the process it was opened on
  for ever. `kill(2)` by pid is used only on a kernel without `pidfd_open`.
- No log line and no notification carries a name, a pid or a command line.

A second `--kill` less than 250 ms after the one that opened it is ignored; an older daemon exits 3.

### Schedule power off

Tools › System › Schedule power off (shown when `timer` is in `modules` and `[quick] poweroff` is
set) has the choices `30 min`, `1 h`, `1 h 30`, `2 h` and `3 h`; while a shutdown is pending, a first
choice `Cancel shutdown (in 1h20)` cancels it. A duration replaces the shutdown pending. The rest (the
chip, the warning a minute before, the state file, `--timer shutdown`) is the timer's: see
[the focus timer](timer.md#the-scheduled-shutdown).

### Keybindings

Tools › System › Keybindings lists the compositor's key bindings, read from its config files when the
level opens (shown on Mango, Sway, Hyprland and niri; without a detected compositor the entry hides). Enter opens it in
the box; Esc, ← on an empty query or Backspace go back to where it was opened, the panel on the tab it
was on. Nothing of it is kept once it is left. `alpheus-launch --binds` opens the same level alone,
from a key (see "From a key"); then Esc, or ← on an empty query, closes the box.

- **Sources:** `[tools] binds_files` when set (at most 8 paths, each absolute or starting with `~/`,
  your home folder; a relative one makes `launcher.toml` invalid), else the
  compositor's own config:
  - Mango: `$XDG_CONFIG_HOME/mango/config.conf` (else `~/.config/mango/config.conf`), following its
    `source=` lines (relative to the file that names them, or `~/…`).
  - Sway: `$XDG_CONFIG_HOME/sway/config` (else `~/.config/sway/config`), and only when that one
    cannot be read, `/etc/sway/config`, as Sway itself does. `include` lines are followed (relative,
    `~/…`, `$HOME/…`, or `${HOME}/…`); a `*` or `?` in the last component reads matching files in
    name order (hidden ones only for a pattern starting with `.`), within the same 8 files.
  - Hyprland: `$XDG_CONFIG_HOME/hypr/hyprland.conf` (else `~/.config/hypr/hyprland.conf`),
    following `source = …` lines with the same relative, `~/…`, `$HOME` and last-component glob
    rules.
  - niri: `$XDG_CONFIG_HOME/niri/config.kdl` (else `~/.config/niri/config.kdl`), falling back to
    `/etc/niri/config.kdl` when the user's cannot be read, and following top-level
    `include [optional=true] "…"` lines with the same path and glob rules.
- **What a line becomes, on Mango:** `bind`, `bindl`, `bindsl` and `bindr` (`MODS,key,function[,args]`) are
  listed; `mousebind`, `axisbind`, `gesturebind` and every other key are skipped silently. `$NAME`
  is replaced when an `env=NAME,value` of the files read defines it, else kept as written.
- **What a line becomes, on Sway:** `bindsym` and `bindcode` (`[--flags] combo action`, alone or in
  a `bindsym { … }` block) are listed, their flags (`--release`, `--locked`, `--to-code`, …) skipped
  over; a `bindcode` key shows as `code:N`. `set $name value` defines a variable the lines after it
  expand (an undefined one is kept as written). The bindings inside a `bar { … }`, `input { … }` or
  any other block are skipped; a line ending in `\` goes on with the next.
- **What a line becomes, on Hyprland:** `bind` and its flag variants (`bindl`, `binde`, `bindel`,
  `bindr`, `bindd`, …) at the top level are listed; mouse binds (`bindm*` and `mouse:*` /
  `mouse_up`… keys) and `{ … }` blocks (`general { … }`, `binds { … }`) are skipped. `$name = value`
  defines a variable expanded longest-name first. `bindd*` uses its inline description field first.
- **What a line becomes, on niri:** entries inside top-level `binds { … }` blocks (`COMBO [props…]
  { action [args…]; }`, single-line or multi-line) are listed; pointer/scroll binds (`WheelScroll*`,
  `TouchpadScroll*`, `Mouse*`), slashdash nodes (`/- …`), `/* … */` block comments and all other
  top-level blocks are skipped. `hotkey-overlay-title="..."` is used as the description first.
- **Groups:** a comment line `# ── Name ──` (or `// ── Name ──` on niri) opens the group `Name`; the
  binds before any are in `General` on Mango, `Default` on Sway, Hyprland and niri. On Sway, the
  bindings of a `mode "name" { … }` block are the group `name`, and after its `}` the group before
  goes on. On Hyprland, `submap = name` opens the group `name` until `submap = reset`. All lists
  every group as a section, in the order the groups are first met; **Tab** and **Shift+Tab** move to
  one group's own tab and back, wrapping.
- **Descriptions:** on Hyprland `bindd`'s description and on niri `hotkey-overlay-title="..."` win
  first; else the bind's trailing `#` / `//` comment, else the comment line right above it (not
  across a blank line, not a group's header), else the function in words (`spawn,firefox` is
  `Run firefox`, `view,2` is `Go to desktop 2`, `killclient` is `Close window`; on Sway `exec foo`
  is `Run foo`, `workspace number 3` is `Go to workspace 3`, `move container to workspace number 3`
  is `Move window to workspace 3`, `kill` is `Close window`, `mode "resize"` is `Enter mode resize`;
  on Hyprland `exec foot` is `Run foot`, `killactive` is `Close window`, `movefocus l` is
  `Focus left`; on niri `spawn foot` is `Run foot`, `close-window` is `Close window`,
  `focus-workspace 1` is `Go to workspace 1`; an unknown function shows as written).
- **What you see:** in the command panel's box, the search field, a tab strip (`All`, then one tab
  per group; a click opens one as Tab does), the list on the left and the selected binding's card on
  the right. Each binding takes two lines: its combo in a capsule, then its description (the
  descriptions in one column), and its command dim under it. The card shows the combo, the group
  dim, the description, a thin line, `Command` and the whole command wrapped (a word wider than the
  card is broken, never cut; only past the card's foot does a last `…` say it goes on), then
  `From <file name>` dim, by name only. The footer offers `Tab Group · type to search · Esc Back`
  (Tab only with two groups or more). Under the list, `N lines not understood` when the parser
  skipped some; `No keybindings found` when nothing was found, `no match` for a search that finds
  nothing. With `[tools] panel = false` the level is the plain one-line list.
- **Keys:** each row is `<combo>  <description>`, the combo as `Super+Shift+A`; letters are always
  text here, so typing filters at once, by description first, then by combo and command, the results
  grouped by group in the order of their best match. Enter and → on a binding do nothing: it is shown,
  never run.
- **Bounds:** 8 files, 512 KiB in all, 1,000 bindings, 32 groups, 64 variables, a line cut at
  1 KiB; past one, the first are kept and the log says `tools: binds cut (…)` in counts. A file
  sourced twice is read once; a FIFO, a device or a folder named as a file is refused. Control
  characters are dropped from what is shown.
- **What the log says**, in counts only: `tools: binds shown (N binds, M groups)`, `tools: binds N
  lines not understood` when a bind line lacks its key or function, and `tools: binds no source`
  when no file was readable.
- **How it is laid out** (the design left these to the build): the list takes about three fifths
  of the box's inner width and the card the rest, one blank column between, side by side only from
  80 columns (below, the list alone, as at the panel's home). The combos' column is as wide as the
  widest combo shown plus its capsule, at most two fifths of the list, so every description starts
  at the same column; a longer combo is cut there and shows whole on the card. The footer is the
  panel's key hints, `Tab Group · type to search · Esc Back`, without `Tab Group` for one group;
  the empty pane says `No keybindings found` (nothing read) or `no match` (a search), dim, and
  `N lines not understood` takes the pane's last line. The phrases for a bind without a comment
  are two closed tables in `crates/shell/alpheus-launcher/src/tools/binds/describe.rs`, one per dialect (Mango's functions,
  Sway's commands); anything else shows as written.

### The diagnostics tools

The scans, the USB events and the USB reset run in `terminal_hold`, so `sudo` can ask there and the
output stays readable; alpheus itself never runs as root.

- **Network scan** (only with `nmap` on the `$PATH`): ten fixed choices, in this order:
  `Host discovery (ping sweep)`, `Quick scan (common ports)`, `Full scan (all ports)`,
  `Services and versions`, `Default scripts and versions`, `Specific ports`,
  `UDP scan (top 20, sudo)`, `Vulnerabilities (--script vuln)`, `OS detection (sudo)`,
  `Aggressive scan -A (sudo)`. Every scan but the sweep asks `Target (IP or host)`; `Specific ports`
  asks `Target, then ports (host 22,80,443)`, the first word being the target and the rest the ports
  (digits, commas and dashes only). The target comes after `--`, so one that starts with `-` is a host,
  never an option. The sweep (`nmap -sn`) takes the subnet of the default route's interface from
  `/proc/net/route`; with no connected route, a link-local one, or a net narrower than /30 or wider
  than /16, the box says `no network` and nothing runs.
- **USB events:** `udevadm monitor --udev --subsystem-match=usb` and `journalctl -kf -n 30 --grep=usb`
  side by side in one held terminal (a fixed `sh -c` script whose trap stops both together).
- **Reset USB (xHCI):** asks `Reset USB (xHCI)? ⏎` and runs `[tools.builtin] usb_reset` on a second
  Enter (default `sudo modprobe -r xhci_pci && sudo modprobe xhci_pci`); `[]` hides it.
- **The journal presets** (`Errors this boot`, `USB`, `Suspend and resume`, `Out of memory`,
  `Thermal and throttling`, `NetworkManager`, `Live journal`, `Logs of a service…`), shown when the
  control center's Diagnostics tab is: each asks the managed window for the Diagnostics tab and that preset,
  whatever `[actions] open_tab` says (it takes only a tab; see [the control center](control-center.md)).

### Captures

The Captures category (only when the compositor offers screencopy) replays
`alpheus-launch --capture <word>` after the box has closed: Screenshot (`full`), Area, Area (save),
Annotate, Record screen, Record area, Stop recording, Colour picker (`pick`) and Text from area
(OCR). Annotate, OCR and the two Record rows show only when their `[captures]` program is set and
on the `$PATH`; the Record rows hide while a recording runs, and Stop shows only then. What each does
is on [the captures page](captures.md).

### From a key

**`alpheus-launch --tools`** replaces any other open launcher mode, then toggles; it exits 3 when the
bar is not running or is older than the verb, the one code on which a script falls back to another menu.
`alpheus-launch --power` exits 2 when the ⏻ menu has no row (no `[quick]` session command shown and
no `[[power.entry]]`).

**`alpheus-launch --binds`** opens the Keybindings level alone, with nothing beneath it: Esc, or ← on
an empty query, closes the box. It replaces any other open launcher, the Tools menu at another level
included, then toggles like `--tools`: it closes the box whenever the Keybindings level shows, also
when the level was reached from the panel (a second `--binds` within 250 ms of its open is ignored, and a
`--tools` closes it too). It exits 2 with `no key bindings source for this compositor` on Hyprland,
niri or a compositor not detected, and then replaces nothing; 3 as `--tools` does.

## Configuration

`[tools]` and its tables in `launcher.toml` (the struct is `ToolsConfig` in `crates/shell/alpheus-config/src/tools/tools_config.rs`),
and `[prefixes] tools` (default `/`; `""` turns the prefix off).

| Key | Default | What it does |
| --- | --- | --- |
| `builtins` | `true` | `false` shows no built-in entry |
| `hide` | `[]` | Built-in ids never shown (`"tab.power"`, `"quick.shield"`, …); an unknown id is logged and ignored |
| `root` | `[]` | Built-in ids also listed at the root, first, in this order (the panel's Pinned) |
| `panel` | `true` | `false` keeps the category list, with no letters |
| `keys` | `{}` | A built-in id to its letter, `{ "quick.wifi" = "w" }`; an unknown id is logged and ignored |
| `reload` | `[]` | The argv of "Reload the bar"; empty: the daemon starts itself again in place (same pid, as a Settings restart), reading `bar.toml` anew. The row asks for a second Enter, as USB reset does: a restart drops the notification and clipboard histories. `hide = ["reload"]` hides the row |
| `[tools.builtin] usb_reset` | `sh -c 'sudo modprobe -r xhci_pci && …'` | The argv of "Reset USB (xHCI)", run in `terminal_hold`; `[]` hides the entry |

`[[tools.category]]` (at most 16) has `name`, `icon` (one character) and `order`. `[[tools.entry]]` (at
most 128) has:

| Key | What it does |
| --- | --- |
| `name`, `category`, `icon`, `order` | How the entry is listed; no `category` puts it at the root (the panel's Pinned). `icon` is a Nerd Font glyph or a character the bar's font has; one it lacks, and an entry without one, shows its category's icon |
| `key` | One letter, `a` to `z`, that runs the entry from the command panel |
| `description` | One line (1 to 80 characters) under its name in the panel; none shows its category's name |
| `run` | The argv, run as written (no shell); with choices, exactly one element is `{choice}`; with `ask`, exactly one element is `{text}` |
| `terminal`, `hold` | Run in launcher.toml's `terminal`, or its `terminal_hold` |
| `confirm` | Ask `Name? ⏎` first (see above); not with `ask` |
| `ask` | A label: the entry asks for a text first, after its choice if it has choices (see "Typing a value") |
| `state` | An argv run once when the Tools mode is entered; exit 0 is on, any other exit off. At most 16 entries have one |
| `choices` | Fixed choices, at most 32 |
| `choices_cmd` | An argv whose output lines are the choices, run at each drill-in |

A command's reads (`state`, `choices_cmd`) are cut at 1 s, 2,000 lines and 256 KiB; a `state` that hangs is
killed at 1 s and shows nothing (neither on nor off). Past a bound the first
ones are kept and one line of counts is logged. Invalid structure makes `launcher.toml` invalid, as for
every other key. A built-in that opens a tab asks the managed window, or runs `[actions] open_tab` with `{tab}` when
that is set. An entry of a category cut by the 16-category bound is dropped,
not moved to the root.

**Binding it.** Bind `alpheus-launch --tools` yourself (Mango `bind=SUPER,x,spawn,alpheus-launch --tools`,
Sway `bindsym $mod+x exec alpheus-launch --tools`), and the cheatsheet the same way (Mango
`bind=SUPER+SHIFT,slash,spawn,alpheus-launch --binds`, Sway
`bindsym $mod+Shift+slash exec alpheus-launch --binds`). Exit 3 means the daemon is too old or not running, and
a bind can fall back to a menu of your own on that code. Names, commands and lines are never logged (an
entry is named by its position in the file).

**The `/` caveat.** A typed path (`/etc/hosts`) in Mod+Space's All mode jumps into the Tools menu;
`[prefixes] tools = ""` gives the key back. A `tools` prefix the file never sets that clashes with your
`commands` or `windows` prefix is turned off with a note; one the file sets is refused.

**Moving from a menu script.** `[[sources]]` keeps working beside the Tools menu (an entry in both shows
twice in Mod+Space's search: drop the source once the menu is yours).

## How it is built

The pure parts are a module of the launcher's crate, `crates/shell/alpheus-launcher/src/tools/` (`catalog/`, `nav/`,
`panel/`, `binds/`, `read/`, `diag/`), which names no Wayland object, loop or socket; the configuration is
`crates/shell/alpheus-config/src/tools/`; the glue is `crates/shell/alpheus-daemon/src/features/tools/` (`app/` and
`join.rs`). A bare name below is a file of the first, the last two bullets before `diag/mod.rs` of the glue:

- the configuration, `catalog/mod.rs`, `nav/mod.rs`: pure. The configuration and its bounds; the table of the 48
  built-ins (`BUILTINS`), the `Context` that decides which show, ready or dim (`catalog/blocked.rs`: why), and the merged categories and
  entries; the levels (including the prompt level of an `ask` entry), rows and confirmation question.
- `panel/`: pure. The command panel's model: its tabs (`Tab`), the rows of the open tab (All's
  Pinned, Recent and category sections, or one category's tools), `recent_entries` (the last 4
  distinct tools of the history that still show) and `actions`, the detail card's actions derived from
  what a tool is. `nav/mod.rs`'s `ToolsState` holds the panel, its box size (fixed for the open), the
  picked chips and the tab moves; `catalog/mod.rs` holds the descriptions, the default letters and
  `claim_letters`.
- `binds/`: pure. The Keybindings level's parser (`mod.rs`: `roots`, `load` and its bounds behind the
  `Files` seam, `rows` and `group_hits` for the level's list, `notes` for its log lines; `mango.rs`;
  `sway.rs`;
  `describe.rs`: combos and the functions in words). `nav/mod.rs` holds the level (`Level::Binds`) and
  the bindings while it is open; the glue's `app/binds_disk.rs` is the one file that reads the disk for it (`RealFiles`),
  at once and once per open, on `Outcome::OpenBinds`.
- `read/`: the reader. One short-lived thread named `alpheus-tools` per read of states or of a
  `choices_cmd`, through the executor's `capture`, or of the wallpaper folder (`Job::Folder`: one
  `read_dir`, at most 2,000 names, delivered as a choices read's lines).
- `app/mod.rs` (the glue): the wiring on the daemon's state. `context` builds the `Context` from the configuration and
  what the app knows; `tab_argv` and `builtin_argv` say what a built-in spawns; `Scheduler` is the
  reader's one-job-at-a-time queue; `ToolsApp` holds the question's `DeadlineTimer` and the scheduler;
  and the methods of `App` open the menu, adopt the reader's mail, run a built-in after the box closed and
  arm the timer.
- `join.rs` (the glue): the only file of the folder that calls the clipboard's, the shield's and the diagnostics
  tab's own functions and types; `app.rs` still has a `Join` struct carrying their three answers and
  reads `join::DIAGNOSTICS_TAB`.
- `diag/mod.rs`: pure. The ten scans (`Scan`), the argv of each (`scan_argv`), the check of a typed port
  list, the USB events script, and the `Subnet` seam whose real form (`ProcSubnet`) reads
  `/proc/net/route` once, when the sweep is chosen.

The drawing is the launcher's view: `crates/shell/alpheus-launcher/src/view/panel/mod.rs` draws the panel in the box's cells
(search field, tab strip, the list beside the detail card, footer) and maps a click to a tab, a row
or a chip; `crates/shell/alpheus-launcher/src/view/binds.rs` draws the Keybindings level in the same box with the same pieces
(the tab strip takes names, so the groups are its tabs) and maps a click to a tab or a binding;
`view::box_layout::tools_layout` sizes the box once per open. Its rounded parts are the painter's
shapes (`boxed::ShapeKind`: `Card` for the detail card, `Tile` for a tool's tile, `Chip` for a
capsule, `Ringed` for the search field and the tabs (a chip inside the tile's ring), `Key` for the
`Super` and `X` capsules inside a ringed field (inset so the ring passes them unbroken), `Band` for
the selection over a tool's two lines, `Switch` for a known state), drawn in pixels under the
cells. A tile is `pill_bg` inside a ring of `fg_dim` over whatever it lies on: it stands out of the
list, the band and the card alike (a luminance ratio of 1.5 at least), and its glyph keeps 3:1 on
its fill in every hue. An off switch's track is `fg` at 62 % over what it lies on, with its knob
in `popup_bg`: the track keeps 1.5 against the surface and the knob 3:1 against the track. One
font, one size for the text: the card's title is bold, not larger. A tile's glyph alone is drawn
larger, 1.75 times, from the same face and the same shaping (cosmic-text scales the size in its
glyph cache's key; no second font or font system), and at the text's size when that would not fit
inside its ring.
`crates/shell/alpheus-launcher/src/matching/tool_groups.rs`'s `holds_every_word` decides which chip a query picks.

**The visual pass** (the panel's pixels only; its structure, keys and levels are as before):

- *Nudges, in eighths of a row.* A row, a shape (`Shape::nudge`, top and bottom edges) and an
  overlay row of a `Boxed` carry a vertical offset in eighths of a row (`list::EIGHTHS`, from
  `alpheus-paint`'s `overlay`). The painter turns `n` eighths into `(n * row_height).div_euclid(8)`
  physical px (`alpheus-surface`'s `paint/shapes.rs`), and the hit test reads the eighth under the pointer from the same
  rounding, so a click lands on the row drawn under it. The view never needs a pixel size. A fraction
  of a row is a nudge, never a blank grid row. Every other surface has every nudge at 0 and no
  overlay, which is today's drawing.
- *One placement.* `crates/shell/alpheus-launcher/src/view/panel/layout.rs` places the list (`list`, `covers`, `row_nudge`)
  for both `render_sheet` and `hit_sheet`; `tools/panel/page.rs`'s `panel_page(pane_rows)` gives the page
  (its capacity in eighths and the gap) to the view, the model's navigation and `fit`, so the letters
  reach exactly the tools drawn.
- *`Look`.* The `Sheet` carries a `Look`: `Classic` (the launcher's modes, which share
  `render_sheet`: unchanged chips, 3-cell tiles, the stacked card) or `Panel` (the Tools sheet only).
  Only `Panel` has the half row under the field, the gaps, the rings, the 4-cell tiles and the card
  beside its tile. The Keybindings level and the levels below the home (choices, prompt) are
  drawn `Classic` (the whole blank row, no gaps, plain chip tabs, the stacked card): a later pass.
- *The half row and the gap.* Under the field the blank row stays in the grid and every row from the
  tabs down to the footer's line is nudged up 4 eighths; the pane's capacity is `pane_rows * 8 + 4`
  eighths. Two consecutive two-line tools, and a label right after a tool, are `ITEM_GAP = 3` eighths
  apart. A click in a gap, or in the half row, is `Click::Inside` and hits nothing.
- *The overlay.* The detail card's rows would inherit the list's gaps, so they are drawn in the
  `Boxed`'s overlay, each at its own slot and nudge; their blank cells paint nothing.
- *The margin column.* The selection band, the tile's left edge, the search field and the tabs share
  one left edge, and the section labels (`PINNED` and `RECENT` too, which carry a `fg_dim` dot like
  the categories' hue dots) start at the same column.
- *Tiles and card.* A panel tile is 4 cells by 2 rows (about square); the name and description start
  one cell further right. The card opens with its tile on the left and, on the tile's two rows, the
  name in bold and `<Category> · built-in|yours` dim, cut at the card's width; the description, the
  line and the actions follow after one blank row. Nothing is drawn under the card's bottom row.
- *Rings and keys.* The search field and each tab are `ShapeKind::Ringed`: the tile's ring (`fg_dim`
  over what lies under it) around their fill. The `Super` and `X` capsules at the field's right end
  are `ShapeKind::Key`, two logical px more at the top and one at the bottom than a chip's inset, so the field's ring passes them
  unbroken and their descenders stay inside.

The kill list is a mode of the launcher (`Mode::Processes`), not a file of the Tools folder:

- `alpheus-launcher-kit/processes/`: pure. The snapshot of one user's processes from a `/proc`-shaped folder,
  the rows built from one or two snapshots, the exclusions, and `send`, the one way a signal leaves,
  through the `Signaller` seam (a test records the signal instead of sending it).
- `features/processes/app/mod.rs`: the wiring. The first read at open, the second 300 ms later, the
  exclusions worked out once per open, the real `Signaller` (pidfd, start time, signal; in
  `features/processes/app/signaller/`), and one
  `DeadlineTimer` that follows the earlier of the second sample and the end of a force-kill question,
  removed whenever no kill list is open. `launcher.toml`'s `proc_dir` only narrows which pids are
  listed (the headless test's seam); start times, ancestors and signals always use the real `/proc`.
- `crates/shell/alpheus-compositor/src/sessions/peer.rs`: the compositor's pid, from the kernel's peer credentials of a connection to its
  socket made and dropped at once (non-blocking: a wedged compositor answers "no" at once). It lives
  under `sources/` because only there may the compositor's sockets be opened.

The Schedule power off entry only maps a choice to `crates/shell/alpheus-timer/src/poweroff/shutdown_choice.rs` (see the timer's page).

**The path of a built-in.** Enter on its row; `tools_prepare` checks, while the box is still open, that
the program it would spawn is on the `$PATH` (a missing one is said in the box, which stays open).
Otherwise the launcher closes; `run_builtin` then replays the daemon's own verb (the quick panel, Notes, Timer, the
power menu, Do not disturb), opens the clipboard history or the Shield detail through `join.rs`, reopens
Mod+Space with `:` typed (Emoji), or hands the argv to the launcher's start function through
`tools_spawn`, in its own `systemd-run --user --scope` (a bare spawn when there is no systemd). One log
line names the built-in by its id; a refusal (`refused`) or a spawn that could not start (`could not
start`) is another.

**The reader's schedule.** `tools_offer` hands a job to `Scheduler::offer`. A choices read that a
drill-in asks for goes first; a running states read stops after its current entry and its unread entries
wait behind the choices. A job whose open is gone is never started. Each delivery comes back as a `Mail`
and reaches `tools_state`, `tools_states_done` or `tools_choices`; a stale delivery still frees the slot.

**The timer.** `tools_timer_sync` arms the one `DeadlineTimer` to the pending question's end and removes
it when there is none; `tools_tick` expires the question. `launcher_close` and `launcher_fail` both sync it.

### Notes the source files' headers used to carry

- **Kill list** (`processes/snapshot.rs`, `processes/rows.rs`, `processes/signaller.rs`, `processes/app/mod.rs`, `processes/app/signaller/`): `snapshot` reads a `/proc`-shaped folder and keeps only one user's processes, at most `MAX_PROCESSES`; `rows` sorts by memory, or by CPU once a second snapshot (300 ms later) gave a figure; `send` is the only way a signal leaves, through a `Signaller` so a test records it. One `DeadlineTimer` follows the next of two moments (the second sample, the end of a force-kill question) and exists only while the list is open and one is pending. The real signal is `kill(2)` plus a start-time read.
- **Built-ins** (`tools/app/mod.rs`, with `commands.rs`, `context.rs` and `scheduler.rs` beside it): the catalog is built from the configuration and the app's state at open; states and choices are read on the reader's short-lived thread, one at a time, and adopted into the open launcher; Enter first reaches `tools_prepare`, which checks the program while the box is open (a missing one is said in the box), then the box closes and `run_builtin` replays the daemon's verb or `tools_spawn` hands the argv to the launcher's own start function, in its own scope. One `DeadlineTimer`, armed only while a confirmation question is pending.
- **Diagnostics** (`tools/diag/`): `Scan` is the ten nmap scans, in order; `scan_argv` builds the exact argv from a typed target and ports; `Subnet` is the seam to the network, its real form (`ProcSubnet`) reads `/proc/net/route` once, when the sweep is chosen, and takes the connected route of the default route's interface, so nothing parses the output of `ip`.
- **Hook points** (`tools/join.rs`): the clipboard, the shield and the diagnostics tab are features of their own, built in parallel with the menu; this file gives, for each, a function that says whether its row shows and one that opens it (the diagnostics tab is a constant).
- **Keybindings** (`tools/binds/`): `roots` names the first files (`binds_files`, else the dialect's own config); `load` walks them breadth-first, each file's includes queued after it; the dialect's parser (`mango.rs`, `sway.rs`, `hyprland.rs`, `niri.rs`) turns each line into a `Bind`. Mango: `bind`, `bindl`, `bindsl`, `bindr`, `source=`, `env=`; mouse, axis and gesture binds are skipped. Sway: `bindsym`, `bindcode`, `set`, `include` (a `*` or `?` in the last component lists a folder), `mode` blocks as groups, every other block skipped whole (a bar's `bindsym` are mouse buttons); a line ending in a backslash goes on. Hyprland: `bind*` (`bindd*` description field first, `bindm*` and `mouse:*` skipped), `$var = val`, `source =` (globs supported), `submap` groups, `{ … }` blocks skipped. niri: top-level `binds { … }` (`hotkey-overlay-title` first, pointer/scroll binds and `/-` slashdash skipped), `include`, `/* … */` and `//` comments.
- **Reader** (`tools/read/`): commands through `sources::capture_*` (1 s, 2,000 lines, 256 KiB, the group killed and reaped), the wallpaper folder by one `read_dir` (2,000 names). States arrive one entry per delivery; a waiting choices job stops a states job after its current entry and gets the unread ones back.

## Rules it keeps

- `the_tools_pure_parts_have_no_panicking_path_and_log_nothing`: `config.rs`, `catalog/mod.rs` and `nav/mod.rs`
  never panic and log nothing.
- `the_tools_logs_are_fixed_words`: a log line of the menu is a fixed word, a built-in's id, an entry's
  position or counts, never a name, a command, a choice or a line.
- `the_typed_text_is_one_whole_argv_element`, `text_is_never_recorded_in_history_nor_shown_by_debug`,
  `a_built_ins_choice_is_recorded_under_its_key_and_its_text_never`,
  `a_typed_scan_target_never_shows_in_debug_output`, `a_mode_click_from_the_prompt_drops_the_typed_text`:
  a typed text is one argv element, neither the history nor a `{:?}` of the action shows it, and it
  never becomes another mode's query. The log lines are held to fixed words by
  `the_tools_logs_are_fixed_words`.
- `the_kill_list_logs_fixed_words`: of the files of `processes/`, `processes/app/mod.rs`, `processes/app/signaller/` and
  `crates/shell/alpheus-compositor/src/sessions/peer.rs`, the pure ones and the peer lookup log nothing, the glue fixed words only.
  clippy denies `unwrap`, `expect` and `panic!` there (a panic's message would carry a process's name). `pid_1_alpheus_and_the_session_leader_are_never_offered`,
  `every_ancestor_of_the_compositor_and_of_alpheus_is_excluded`,
  `an_excluded_pid_is_refused_even_when_asked_for`, `a_reused_pid_is_never_signalled`,
  `a_pid_that_could_reach_a_group_or_init_is_refused` and `only_a_kernel_without_pidfd_falls_back_to_kill`
  pin what may be signalled; `closing_the_list_drops_its_timer`, that nothing stays.
- `the_shutdown_is_wired_through_one_path`: see [the focus timer](timer.md#rules-it-keeps).
- `the_tools_menu_hides_the_captures_without_screencopy`: no Captures row without the protocol.
- A row that cannot run is dim with its reason (`each_dim_row_says_why`), runs nothing of its own
  and has no letter (`a_dim_row_carries_nothing_to_run_and_no_letter`), and Recent skips it
  (`recent_skips_a_dim_row`); Enter opens its place or says why
  (`enter_on_a_dim_row_with_a_place_runs_that_tab`, `enter_on_a_dim_row_without_a_place_says_why_and_stays`);
  its name is muted (`a_dim_tool_is_muted_and_says_why`).
- `the_tools_glue_spawns_only_through_launch`: `app.rs` starts no process itself and calls the
  launcher's start function exactly once.
- `every_builtin_argv_stays_on_the_allowlist`: a built-in's argv is the configured command,
  `[actions] open_tab` when set, nothing for a journal
  preset (it asks the managed window), or one of the scans' exact `nmap` lines, never through a shell except two `sh -c` scripts in the held terminal: the USB events (two streams
  share one terminal, fixed) and the USB reset (`modprobe -r` then `modprobe`, chained; the default of
  `[tools.builtin] usb_reset`, which the owner may replace). Nothing typed ever goes into either.
- `the_parallel_branches_are_named_only_in_tools_join`, `the_join_hooks_are_filled_in`: the folder's other
  files never name `clipboard_availability`, `launcher_open_clipboard`, `shield_open_detail`,
  `ShieldConfig` or the `"diagnostics"` slug, so `join.rs` is the one file that calls the clipboard's and
  the shield's own functions; and its three answers are real.
- `the_tools_timer_is_disarmed_by_close_and_by_a_panic` and
  `the_tools_reads_belong_to_the_tools_mode_and_stop_with_the_box`: the timer and the reads end with the
  box, however it ends.
- The thread and timer inventory in `guardrails.rs` counts the reader's `thread::Builder` and the one
  `DeadlineTimer`.
- The command panel's pure tests: `all_lists_pinned_recent_then_categories`,
  `recent_is_deduplicated_and_skips_pinned`, `recent_holds_at_most_four` and
  `recent_skips_tools_that_do_not_show` (`tools/panel/tests.rs`) pin the tabs and sections;
  `a_letter_runs_the_tool_its_capsule_shows`, `a_letter_of_a_tool_not_in_the_tab_starts_the_search`,
  `a_letter_without_a_capsule_starts_the_search_with_it`, `a_held_letter_space_or_slash_runs_and_types_nothing`,
  `a_tool_shown_twice_keeps_one_letter`, `a_mod_space_jump_into_tools_never_runs_a_letter` and
  `panel_off_keeps_today_s_root` (`state/launcher/tests/tools.rs`) pin when a letter acts;
  `enter_without_a_picked_chip_opens_the_choices`, `a_query_picks_the_matching_chip_of_each_entry`,
  `a_click_on_a_chip_picks_it_and_runs_nothing` and `a_click_on_a_picked_chip_selects_its_row` pin
  that a choice runs only once the user picks it; `crates/shell/alpheus-launcher/src/view/tests/panel.rs` pins the spacing (the
  half row, the gap, the card's own rows, no ink under the footer's line, a letter reaching only the
  tools drawn), `the_launcher_s_modes_keep_every_nudge_at_zero` that the other modes keep today's drawing,
  `a_click_in_a_gap_hits_nothing` and `a_click_on_the_lower_half_of_a_tab_hits_it` the hit test,
  `the_list_starts_where_the_field_starts` and `the_panel_s_content_is_as_far_from_the_frame_on_every_side`
  (`view/tests/frame.rs`) the equal margins, `the_field_and_each_tab_have_a_ring`,
  `the_field_s_ring_is_unbroken_past_its_capsules` and `the_field_s_key_capsules_hold_their_descenders`
  the rings, and `the_card_s_title_sits_on_the_tile_s_rows`, `a_long_name_is_cut_beside_the_tile` and
  `a_short_card_draws_nothing_under_its_bottom` the card and `every_drawn_tool_is_hit_where_it_is_painted` that a click lands on the row drawn; `every_description_starts_with_a_verb` the
  descriptions' style. The view's snapshots (`panel_home`, `panel_category`, `panel_search`) and
  `a_panel_drawn_in_a_narrower_box_keeps_its_shapes_inside` keep the drawing inside the box.
- `crates/shell/alpheus-launcher/src/tools/panel/mod.rs` is in the pure files of
  `the_tools_pure_parts_have_no_panicking_path_and_log_nothing`.
- The headless tests `tools_a_letter_runs_its_builtin_after_the_box_closed`,
  `tools_panel_slash_then_letters_search` (after `/` or Space a letter is text; the letters taken
  twice are one count in the log), `tools_panel_tab_changes_the_tab` and
  `launcher::tools_panel_at_rest_no_wakeups_after_a_cycle_with_and_without_a_wallpaper` drive the panel through a disposable Sway.
- The headless tests (`tools_opens_and_a_builtin_runs_after_the_box_closed`,
  `tools_drills_runs_and_keeps_argv_whole`, `tools_confirm_needs_a_second_enter_after_0_4_s`,
  `tools_states_are_read_and_a_hung_one_killed`, `tools_choices_cmd_filters_and_runs`,
  `tools_a_held_enter_drills_once_and_runs_nothing`, `tools_at_rest_no_wakeups_after_a_cycle`,
  `kill_list_opens_and_signals_by_enter` (its `proc_dir` lists only the test's own children),
  `a_diag_preset_entry_opens_the_tab_on_it` and the built-in tests for Wi-Fi, clipboard, emoji, the
  tabs, the shield and diagnostics) use a recorder
  script on a private `PATH`; none runs a real command of the session.
- The reasons are in [decisions.md](../decisions.md): "The Tools menu reaches the clipboard, the shield
  and the diagnostics tab through one file", "A built-in replays the daemon's own verb after the box has
  closed", "A tab opens in the managed window unless `[actions] open_tab` is set", "Everything a built-in
  spawns runs in its own scope", "The Tools menu reads states and choices one job at a time on a short-lived
  thread", "Only the user's own processes are offered, and a reused pid is never signalled", "A typed
  text is one argv element and is never logged", "The diagnostics tools run in the held terminal, and
  the scan's target is typed", "The Tools menu opens on a command panel; a letter runs only a tool
  whose capsule shows, never after `/` or Space nor from Mod+Space; a choice runs only once the user
  picks it".

## What it costs

The visual pass, 5 to 6 release runs of `tools_pss_open_and_closed` back to back against its base
(1dfba3eb): cold PSS 9,661 / 9,705 KB (reruns 9,705 / 9,737 / 9,637) against 9,501 / 9,573 / 9,597,
about +50…+100 KB, the code; the daemon's own anonymous memory after 20 cycles within noise
(1,712 / 1,736 KB, reruns 1,740 / 1,748 / 1,680, against 1,628 / 1,684 / 1,680); 5 threads and the same
shm pools on both. No thread, timer or dependency; allocations only on events.

The command panel, 6 release runs back to back against `main` (c2f53bdd, the category list) built in
its own target directory, the same cycle on both sides (four moves per open; the [memory
tables](../measurements.md) have the figures):

- **Open, 20 cycles:** PSS +2,005…+2,209 KB open over closed (main +1,115…+1,235), of which the shm
  pools +1,792 KB (main +878: the larger box), back to 56 KB closed; the daemon's own anonymous
  memory +304…+504 KB open (main +328…+448), +20…+104 KB closed again (main +0…+152; bound 256),
  +16…+156 KB after 20 more cycles (main −68…+88; bound 128, read over once in 6 runs while another build ran, a cause not verified; +60…+120 in 3 runs alone on an idle machine);
  5 threads before and after (`tools_pss_open_and_closed`).
- **60 cycles:** the anonymous memory levels off, +84 KB over the first ten cycles then +8 KB over
  the last twenty: a plateau, not a leak.
- **At rest, closed:** PSS about +250 KB cold over main before any open (the panel's code and
  descriptions in the binary); the steady state stays at 11.1 MB against the 15 MB budget
  (`pss_under_budget_and_stable`). No second font size is loaded.
- **A `choices_cmd` of 2,000 lines:** anonymous memory +1,444…+1,812 KB open, +164…+256 KB closed
  again (main +144…+256) (`tools_choices_2000_lines`).
- **At rest:** 0 loop wake-ups in 5 s after a question closed with the box, after one left to expire,
  and after moves and a letter that ran its tool (`at_rest_no_wakeups_after_tools`).
- **The kill list**, 3 release runs on the branch with no base (new code): PSS +990…+994 KB at the
  first open, +418…+422 KB over cold once closed (the first open's code and glyph pages); the daemon's
  own anonymous memory +4…+24 KB closed again and −8…+20 KB after 20 more cycles; 5 threads before
  and after (`kill_list_pss_open_and_closed`); 0 wake-ups in 5 s at rest after
  (`at_rest_no_wakeups_after_a_kill_list`).
- **The diagnostics entries** add rows to the table and nothing resident: their commands run in the
  terminal, outside the daemon.
