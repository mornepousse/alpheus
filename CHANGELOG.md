# Changelog

All notable changes to alpheus, in the layout of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Deliveries are listed under their version, by the month they were merged, newest first; what is
not released yet goes under a new *Unreleased* heading above the latest version. Each entry links to its feature page (or, when there is none, to the
code it touches). Costs are measured in release builds, back to back with the build before; the method and the
tables are in [docs/measurements.md](docs/measurements.md). The number in parentheses after a title is the day of the month the delivery merged.

## Unreleased

### Added

- **Quieter bar looks** (01). Two borderless styles: `scrim` (a soft vertical fade of the bar's
  background) and `veil` (one even translucent layer); both follow `opacity` and mark the active
  workspace with a thin accent line. `[clock] center = true` centers the clock on any style,
  `[workspaces] dots = false` drops the window-count dots, `[resources] display = "bars"` draws
  three 3 px inline gauges (`"auto"` shows the exact figure once a metric crosses its alert), and
  `[volume] compact` / `[bluetooth] compact` keep the icon alone. All are off by default but
  `[clock] center`, on since the calm default below
  ([themes](docs/features/themes.md), [bar](docs/features/bar.md)).
- **`Ctrl+K` on apps, windows and clipboard rows** (02). The launcher's action list now opens on an
  app (Open, its `.desktop` actions, Open in terminal, Copy command), a window (Focus, Copy class,
  Copy title) and a history entry (Copy, Type for a one-line entry, Copy as one line, Open URL or folder, Send to Notes),
  with nothing resident ([launcher](docs/features/launcher.md), [clipboard](docs/features/clipboard.md)).
- **Named timers from the launcher** (02). `timer 15m tea`, or `in 20m call`, then Enter starts a
  countdown; its name shows in the timer popup and in the end notification. No new timer, and the
  name is never written to disk ([timer](docs/features/timer.md)).
- **`--dmenu --columns`** (02). A script's `title<TAB>description` lines draw on two rows with a
  detail card; the whole line is still printed ([launcher](docs/features/launcher.md),
  [CLI](docs/cli.md)).

### Changed

- **A calm default bar** (02). The default style is the new `calm`: no separator and no block, two
  blank cells inside a zone and three between zones, a thin line under the active workspace.
  `module_colors` defaults to `"none"` and `[clock] center` to `true`. The default `modules` order
  puts the title on the left, what comes and goes (tray, media, timer, privacy, failed units,
  peripheral batteries, Bluetooth, VPN, Shield) before a fixed block at the right edge (resources,
  network, volume, battery, notifications, quick settings, power). The fixed block's values keep one
  width under every style, the blanks after the value, and a muted volume reads `—` instead of
  `muted`, so with the default list the fixed block never moves. On a narrow screen `calm` drops
  everything else it may before any module of that block. The VPN count and the peripheral batteries are their own modules, `vpn` and `peripherals`. A
  `modules` list of your own, hand-written or saved from the control center, is left as it is:
  without `vpn`, `network` still draws the VPN badge (and grows with several VPNs), and without
  `peripherals`, `battery` still draws the peripherals. For the look closest to the former one, set
  `style = "flat"` and `module_colors = "icons"` in `theme.toml`, and in `bar.toml`
  `[clock] center = false` and the former order, `modules = ["launcher", "workspaces", "window",
  "media", "privacy", "shield", "failed", "volume", "network", "bluetooth", "battery", "resources",
  "tray", "notifications", "osd", "quick", "displays", "timer", "clock", "power"]`; the fixed widths,
  the resource figures one cell apart and the muted `—` stay under every style
  ([bar](docs/features/bar.md), [themes](docs/features/themes.md)).

## [0.4.14] - 2027-01-01

### Added

- **Quick notepad wiki links, screen-sharing privacy, clipboard-to-notes & `--notes-append --tag`** (01).
  Added plain-text `[[Note Title]]` wiki links (`Ctrl+O`, `Ctrl+click`, or `Ctrl+K` → *Open linked
  note*, jumping to a matching tab or creating a new `# Title` tab), automatic `● sharing` indicator
  and sidebar preview redaction while the `privacy` module reports screen sharing, *Send to Notes*
  (`Ctrl+K` / `Ctrl+Enter`) on launcher clipboard history rows, and `--tag TAG` on
  `alpheus-launch --notes-append` (client-side `#TAG`, no wire change), with zero resident cost
  ([notes](docs/features/notes.md), [CLI](docs/cli.md)).
- **Quick notepad notebook sidebar, global `#tag` search, pinning & `Ctrl+K` actions palette** (01).
  Added a collapsible 2-pane notebook sidebar (`Ctrl+\`, adaptive `96×20` layout auto-collapsing on
  narrow screens) with smart filters (`All`, `★` pinned, `☑` open tasks, and hierarchical `#tag`
  pills), global full-text and `#tag` search across all notes (`Ctrl+Shift+F`, hydrated on demand
  and freed on close), persistent note pinning (`Ctrl+Shift+P` via `notes-pins`, remapped on tab
  renumbering), a contextual `Ctrl+K` actions palette (including removing checked items and copying
  the whole note), and `Ctrl+N` as an alias for new note, with zero resident cost when closed
  ([notes](docs/features/notes.md)).
- **Quick notepad smart checklists, Markdown highlights, collapsible headings & Math Notes** (01).
  Added checklist progress counter (`done/total ✓`) in the title row, stable sorting of checked
  items to the bottom (`Ctrl+Shift+S`, keeping indented sub-items attached), auto-continued `- `,
  `* ` and `1. ` lists, Markdown marks (`## `, `### `, `> `, `---`, fenced code) and inline
  highlights (`` `code` ``, `#tag`, URLs), view-only collapsible heading sections (`Ctrl+.` with
  `▸ +N` badge), and inline Math Notes (`Ctrl+=` with local variables via `alpheus-launcher-kit::calc`),
  all in plain text with zero resident cost ([notes](docs/features/notes.md)).
- **Quick notepad editor upgrades (Undo/Redo, line moves, smart indent, mouse selection)** (01).
  Added bounded in-memory undo/redo (`Ctrl+Z`, `Ctrl+Shift+Z` / `Ctrl+Y`, 64 steps / 512 KiB max,
  dropped on close), line reordering (`Alt+↑`/`Alt+↓`), smart multi-line and list indentation
  (`Tab`/`Shift+Tab`), line deletion (`Ctrl+Shift+K`), and mouse selection (drag, `Shift+click`,
  double-click word, triple-click line), with zero resident cost when closed
  ([notes](docs/features/notes.md)).
- **Quick notepad capture (`alpheus-launch --notes-append TEXT|-`)** (01). Appends cleaned UTF-8
  text (inline or from standard input with `-`, up to 4 KiB) to the active notepad tab without
  opening the pad — or updates, saves synchronously and redraws the open pad — keeping the 64 KiB
  cap, read-only protection, atomic private writes and zero resident cost
  ([notes](docs/features/notes.md), [CLI](docs/cli.md)).
- **Launcher text snippets (`snippets.toml`, `;` prefix)** (01). `$XDG_CONFIG_HOME/alpheus/snippets.toml`
  (`[[snippet]]` entries with `name`, optional `key`, and `text`) adds a `;` prefix to the app
  launcher when at least one snippet is configured: exact key matches rank first, `{date}`,
  `{time}`, `{datetime}` and `{uuid}` expand in a single pass on activation, `Enter`/`Ctrl+C` copy
  on stdin and `Shift+Enter` types via `type` after closing the box. Read on open and dropped on
  close (zero resident cost when absent or closed, never logged or recorded in history)
  ([launcher](docs/features/launcher.md)).
- **Interactive media seek (`CanSeek`)** (01). In the media popup and the notifications panel's
  media card, players reporting `CanSeek = true` now allow seeking by ±5 seconds (`←`/`→` with the
  progress row selected) or clicking directly on the progress bar (`MPRIS Seek` + immediate
  position resync), with zero resident cost ([media](docs/features/media.md)).
- **Progress bar hint (`value`) in notification bubbles** (01). Notifications carrying an integer
  `value` hint (e.g. `notify-send -h int:value:65`, clamped to `0..=100`) now render a single-row
  progress bar and percentage in the bubble, updated in place by `replaces_id` or synchronous tag,
  with zero cost when absent ([notifications](docs/features/notifications.md)).
- **Toggle bar visibility (`--bar toggle|show|hide`)** (01). `alpheus-launch --bar toggle|show|hide`
  hides or restores the bar on every output on demand: hiding destroys the bar layer surfaces
  (releasing their exclusive zones, closing bar-anchored popups, cancelling any hover tooltip timer
  and shrinking the SHM pool back to its floor) while keeping the daemon, launcher, notification
  bubbles, OSD and quick notepad running, with zero resident cost ([bar](docs/features/bar.md),
  [CLI](docs/cli.md)).
- **Calendar world clocks and local `.ics` agenda** (31). `[clock] zones` shows up to 8 IANA world
  clocks below the calendar grid (pure-Rust TZif reader, optional `"Label=Zone"` custom labels,
  `+1d`/`-1d` day delta, refreshed on the bar's existing clock tick while open), and `[clock]
  calendars` reads up to 8 local `.ics` files or folders on open (read-only, no network, bounded,
  common `RRULE` recurrences and `EXDATE`, accent day markers, click or `↑`/`↓` day selection,
  `Home`/`t` for today). Empty by default: zero resident cost and unchanged layout when unused
  ([calendar](docs/features/calendar.md), [configuration](docs/configuration.md#clock)).
- **A pill for your scripts** (31). `alpheus-launch --osd show` shows a level (`--level 70`) or a
  label and a word (`--label WireGuard --word on`) in the on-screen display
  ([on-screen display](docs/features/osd.md#a-scripts-pill)).
- **The battery's power draw and time left** (31). The battery's tooltip and the quick panel's
  Battery detail show the watts and the time to empty or to full, from what UPower already answered
  ([bar](docs/features/bar.md), [quick settings](docs/features/quick-settings.md)).
- **The lock screen shows the keyboard layout** (31). With more than one layout, the active one is
  named under the password field ([lock screen](docs/features/lock.md)).
- **In-pad search (`Ctrl+F`) in the quick notepad** (31). `Ctrl+F` opens a case-insensitive search
  bar in the notepad's help row (pre-filled from a single-line selection, working on read-only tabs
  too), highlighting the active match and other matches on screen; `Enter`, `F3`/`Ctrl+G` and
  `Shift+F3`/`Ctrl+Shift+G` step through matches with wrap-around, and `Esc` leaves search before
  closing the pad, with zero resident cost ([notes](docs/features/notes.md)).
- **Named actions and live filter in the notifications panel** (31). Live notifications with named
  actions now show `›` in the panel and open an inline action picker on `→` (or `Enter` when no
  `default` action is offered), emitting `ActionInvoked` with the chosen key while bubbles stay
  minimal. Typing in the panel filters the history live across app, summary and body (`Backspace`
  and `Ctrl+U` edit, `Esc` clears before closing), with zero resident cost
  ([notifications](docs/features/notifications.md)).
- **Push-driven `custom` bar module** (31). External scripts can update or clear up to 8 declared
  `[[custom]]` slots with `alpheus-launch --custom <id> --icon … --text … --hue … --tooltip … --ttl …`
  or `--clear`, with per-slot click commands and optional TTL expiry (0 polling, 0 wake-ups at rest,
  opt-in) ([bar](docs/features/bar.md#the-modules-described-here),
  [configuration](docs/configuration.md#custom), [CLI](docs/cli.md)).
- **Calculator percentages and developer conversions** (31). The launcher's calculator now accepts
  trailing percentages on `+` and `-` (`200 + 15%`, `100 + 10% - 10%`), colour conversions
  (`#rgb`, `#rrggbb`, `rgb()`, `hsl()`), Unix permission modes (`chmod 755`, `chmod rwxr-xr-x`,
  and 10-character `ls -l` strings), and IPv4 CIDR subnets (`192.168.1.0/24`), with zero resident
  cost ([launcher](docs/features/launcher.md#the-calculator)).
- **Web search shortcuts under `[search_shortcuts]`** (31). `launcher.toml` now accepts up to 64
  keyword-to-URL templates for the `?` prefix (`?docs serde`), matched case-insensitively before
  whitespace and a query, with fallback to `search` or shortcuts-only mode when `search = ""`.
  Empty by default ([launcher](docs/features/launcher.md#the-prefixes),
  [configuration](docs/configuration.md)).
- **Keybindings cheatsheet for Hyprland and niri** (31). Tools › System › Keybindings and
  `alpheus-launch --binds` now also read Hyprland (`hypr/hyprland.conf`, `bind*`/`bindd*`, `$var`,
  `submap`, `source =` with globs) and niri (`niri/config.kdl`, `binds { … }`,
  `hotkey-overlay-title`, `include`), with zero resident cost
  ([Tools menu](docs/features/tools-menu.md#keybindings), [compositors](docs/compositors.md)).

## [0.4.13] - 2026-12-30

### Changed

- **The control center draws what it reads as soon as it comes** (30). It waited out its 100 ms
  turn before drawing an answer that had already arrived; it now waits in 10 ms slices while a read
  is under way. On pc-simu the Home tab's network shows 21 ms after the first frame instead of
  102 ms; the opening CPU is unchanged (2.1 ms) and the Tab walk takes 12.3 ms instead of 11.1 ms;
  at rest the window wakes as before ([control center](docs/features/control-center.md)).
- **Without PipeWire the bar asks for it less often** (30). `pw-dump` was started again every 30 s
  for as long as the session lasted; the delay now grows to 5 minutes, 12 attempts an hour instead
  of 120. A PipeWire started late can take up to 5 minutes to show ([bar](docs/features/bar.md)).

### Fixed

- **A missing Nerd Font is said on screen** (30). With the configured `[font] family` not
  installed, icon-only modules could draw blank and only the log said why; a bubble now names the
  font, once, as for a wrong `bar.toml` ([bar](docs/features/bar.md#when-a-file-is-wrong)).
- **The control center says when it has no terminal** (30). With `foot` (or the configured
  `terminal`) not installed, opening it did nothing on screen, and under systemd the log even read
  `opened`. The program is now looked up first, and a bubble names it, once
  ([bar](docs/features/bar.md#when-a-file-is-wrong)).
- **A polkit card no longer outlives its agent** (30). When `alpheus-polkit` died without
  running its cleanup, the card it had opened stayed up and kept the keyboard until Escape; the card
  now gets SIGTERM from the kernel as the agent goes ([polkit](docs/features/polkit.md)).

## [0.4.12] - 2026-12-29

### Security

- **A dropped password buffer no longer unlocks another's** (21). The card's `Secret` was `mlock`ed
  in a 520-byte box that shared its page with other data, and `munlock` works on whole pages: dropping
  one buffer could unlock the field's other one (pinentry's new passphrase and its confirmation).
  Each `Secret` now owns a page-aligned, page-sized allocation behind a `Box`, as the lock's does, so
  moving one out of its box moves only a pointer. Cost: one 4 KiB
  page per live `Secret` (one to three per card: the Wi-Fi QR code holds two, pinentry two for a
  confirmation and a third briefly for the `D` line)
  ([polkit](docs/features/polkit.md)).
- **The lock screen's panics no longer print their message** (28): a message can quote a PAM line
  or a user name; the lock now installs the cards' panic hook first, which prints only the thread
  and the place ([lock](docs/features/lock.md)).
- **Saving a file no longer follows a planted link** (28). Saving the theme, the screen profiles
  or the launcher's history writes a fresh file beside the old one and renames it over, keeping the
  old file's permissions, and no longer follows a link planted at the temporary name
  ([configuration](docs/configuration.md#where-the-files-are-and-when-they-are-read)).

### Changed

- **The bar starts about 0.4 MB larger** (29). Not the heap: where the release build places the
  code, so more of its pages are touched at start and on the launcher's first open
  (`launcher_calc_pss_open_and_closed` goes over its 768 KB warm-up bound on the build machine).
  Building for size would save about 1.2 MB but cost 15 to 40 % more CPU while typing or
  decoding; the release keeps speed.
- **The code is split into layered crates** (23). Internal, no change of behaviour: each
  feature's pure half is a crate of its own or a module of a family crate, and
  `crates/alpheus-daemon` keeps the loop, Wayland, the socket and the glue; `alpheus-lock` depends
  on `alpheus-surface` and `alpheus-paint` only, so it no longer links libdbus. The layers are in
  [the architecture](docs/ARCHITECTURE.md).
- **The bar repaints only what changed** (28). Each bar surface keeps its last frame: a clock tick
  or a volume step redraws only the glyphs near the changed cells, and under the `flat` style only
  the repainted spans are damaged; the result is the same pixel for pixel. Cost: one frame per bar
  surface (110 KiB for a 1280 × 22 bar, about 330 KiB on three outputs); a held volume key spends
  8 % fewer cycles ([measurements](docs/measurements.md#the-bars-kept-frame-2026-12-28)).
- **Super+X, the symbol search and the control center cost fewer cycles** (28). The Tools panel is
  drawn once per frame for all its state answers (reopening −20 %, opening −9 %), so its switches
  can appear together; the symbol search scans each table once (typing −8 %); the control center
  flushes the terminal once per frame (first frame −23 %, the Tab walk −10 %)
  ([measurements](docs/measurements.md#the-cpu-batch-1-2026-12-28)).
- **The glyph cache and the sound reader do less work** (24). A full glyph cache keeps the half it
  used most recently instead of emptying itself and drawing the icons again (up to about 100 KB
  more); the PipeWire reader parses each array from one reused buffer. Not measured back to back.
- **Setting a wallpaper no longer stalls the bar** (22). The decode thread makes the shared-memory
  frame and draws into it; the loop only attaches it. The loop thread's 6 ms burst of a set is gone
  and the peak holds one 4K frame less ([wallpaper](docs/features/wallpaper.md)).
- **`alpheus-lock` is the default lock command** (21), in place of `loginctl lock-session`, which
  only emits logind's Lock signal and locks nothing unless an idle daemon listens. It is the
  default of `[quick] lock`, so of the Lock button, the ⏻ menu and the launcher's `lock` entry, and
  of the control center's Power tab. A `[quick] lock` in your config keeps priority. Without the
  PAM service `alpheus-lock` refuses and fails open: the Lock button then does nothing visible.
  The locker runs the lock itself, not through logind: no Lock signal, so `LockedHint` and its
  listeners (idle daemons, the keyring) do not react to the button; set
  `[quick] lock = ["loginctl", "lock-session"]` to keep that path. Under systemd the session
  commands of the quick panel, the ⏻ menu and the Power tab start in their own scope, so the lock
  survives a restart of the daemon; a lock command that is not installed is still reported as not
  found ([lock](docs/features/lock.md)).
- **`alpheus-wm` is the default workspace and focus command** (20). The shipped POSIX shell script
  replaces the owner's private `wm-set` as the default `[workspaces] command` and launcher `focus`:
  it switches a workspace and focuses a window through `swaymsg` (Sway), `mmsg` (Mango), `hyprctl`
  (Hyprland) or `niri msg` (niri), picked from the session's environment. Only the Sway path is run
  against a real compositor; the Mango path is exercised against fakes, and the Hyprland and niri
  paths are unverified on a real session. A `command` or `focus` in your config keeps priority
  ([compositors](docs/compositors.md#alpheus-wm)).
- **The packages carry all nine programs, the `alpheus-wm` script and the lock's PAM service**
  (20), not only the daemon and the control center ([releasing](docs/releasing.md)).
- **A release is built only after the full CI passes on the tagged commit** (20) (the reusable CI
  job, headless suite included) ([releasing](docs/releasing.md)).
- **A command run costs no polling and no thread** (20). `SystemExecutor::run` waits in the calling
  thread on one `poll(2)` over the child's pidfd and its two pipes, instead of two reader threads
  and a 5 ms sleep loop: a 300 ms command costs 3 wake-ups, not 63, and `true` returns in 1 ms, not
  5.6 ms. A grandchild that keeps the pipes open after the child ended no longer holds `run` back,
  and what it keeps writing is not read past the child's end
  ([measurements](docs/measurements.md#a-command-run-without-polling-2026-12-20)).
- **The control center reads each domain at its own pace** (20). On the Home tab each domain refreshes
  at its own period (volume 1 s, brightness and Do not disturb 2 s, Keep awake, network and
  Bluetooth 5 s, profiles, keyboard backlight and night light 10 s); on every tab, reads run five
  times slower while the terminal is unfocused. The Home tab spawns 132 processes a minute instead
  of 360.
  See [`Tab::domain_period`](crates/alpheus-center/src/app/action.rs).

### Removed

- **Voice** (23). Read aloud and dictation are removed, to make alpheus lighter: the `[voice]`
  section of `bar.toml`, the `--read` and `--dictate` options of `alpheus-launch`, the control
  center's Voice tab (Settings is now the ninth tab, on `9`) and the `tab_10` key, the Tools rows
  and the `voice.max_seconds` setting. A `[voice]` section left in `bar.toml` is ignored and the
  rest of the file is kept and applied; one error is reported until the section is deleted (`the
  voice feature was removed: delete the [voice] section`, under the bubble title `bar.toml: a
  section is ignored`) ([decisions](docs/decisions.md)).

### Fixed

- **A file alpheus could not read is no longer written over** (29). A control center settings file
  that was refused at start (not ours, too large, not TOML) was replaced, whole, by the first change
  made in Super+A; it is now kept, and a change answers that the file must be fixed first
  ([settings](docs/features/settings.md)). The launcher's usage history, when it could not be read
  whole, was saved back with one entry; it is now left as it is.
- **Fewer silent failures elsewhere** (29): `--wallpaper next` skips an image it cannot read instead
  of landing on it at every press, with a bubble ([wallpaper](docs/features/wallpaper.md)); a symbol
  whose typing program cannot start is copied instead ([launcher](docs/features/launcher.md)); a
  failed capture copy or save says why ([captures](docs/features/captures.md)); a file preview that
  could not start no longer stays on `…`; the lock retries a background it could not show.
- **A command is checked when its file is read** (29): one that is empty where one is required, has
  a blank program or holds a NUL makes the whole file invalid (the defaults apply), in `bar.toml`,
  `config.toml` and `launcher.toml` alike, instead of failing at the click; the message gives the
  line and never quotes the value, in the bar and the control center alike (the control center no
  longer hides a button for a blank command).
  Every command of `bar.toml` follows it (hooks, shield, captures, bindings, actions, workspaces, the
  quick panel, the timer, the portal), and so does every command of `launcher.toml` (terminals,
  focus, copy, open, type, sources, file actions, Tools entries, `[wallpaper] then`); the message
  gives the line, no longer the key. An application whose `Exec` line expands to nothing, a blank
  program or a NUL is no longer listed in the launcher (a desktop action with such a line is
  skipped); a `[[diagnostics.checks]]` whose `run` is not a list drops only that check, with fixed
  words that never quote it (before, the whole `config.toml` was refused); a bar click whose filled
  command is refused (a NUL from the compositor, a blank workspace name in place of the program) is
  logged and runs nothing, instead of a failed start.
- **The Wi-Fi list says when no saved network could be read** (29), instead of showing every
  known network as new.
- **The control center no longer hides its failures** (29): a worker that stopped ends the program
  with `alpheus: the worker stopped` instead of drawing into a restored terminal, a window that
  could not be focused is answered as an error instead of a silent success, and without a running
  bar an invalid `launcher.toml` is said before the defaults are used
  ([control center](docs/features/control-center.md)).
- **A signal no longer breaks a socket exchange** (28). `alpheus-launch` and the control center read
  again after an interrupted read, within the same deadline, instead of failing with
  `Interrupted system call` or dropping the line.
- **A config file that is not a regular file no longer freezes anything** (28). A named pipe, a
  device or a directory in place of `bar.toml`, `launcher.toml`, `theme.toml`, `config.toml` or
  `displays.toml` made its reader wait forever (the bar on a theme reload, the control center, the
  launcher); it is now refused at once, with a warning and the defaults, and a configuration file
  over 1 MiB is refused too (the theme files and the daemon's `displays.toml` were cut at 64 KiB
  without a word, while the control center refused the same `displays.toml`). A config linked to `/dev/null` now warns that it is unreadable
  ([configuration](docs/configuration.md#where-the-files-are-and-when-they-are-read)).
- **The control center ends on SIGTERM even while blocked** (28): a guard thread waits for the stop
  signal and forces the exit (128 + the signal) when the loop does not end in time.
- **A command that panicked no longer stops the executor** (28): a poisoned lock is recovered.
- **A bug in one bar reader no longer stops the bar from updating** (22). Each reader of a bar
  message and each step of a session-bus message runs under its own guard: a panic skips that
  reader or step only.
- **A lock with a bad `[font]` falls back to the default** (22). A size of 0, an infinite one or
  10^9 made the lock's painter assert or allocate without end once the session was locked, leaving
  you on a TTY; the same check as the bar's now runs first ([lock](docs/features/lock.md)).
- **The notifications panel's Do not disturb row always toggles** (22), like the quick panel's row,
  and a Shield or Do not disturb ask from the quick panel is no longer lost
  ([notifications](docs/features/notifications.md)).
- **A selector or picker whose buffer fails no longer closes other surfaces** (22). The launcher, the
  notepad and a popup stay open: the buffer is made before anything is closed.
- **The lock refuses to lock without its PAM service** (21). With no `alpheus-lock` file in
  `/etc/pam.d`, `/usr/lib/pam.d` or `/usr/etc/pam.d`, PAM answers with its `other` service, which
  denies every password on Fedora and NixOS: the session locked and never unlocked. `alpheus-lock`
  now checks before it locks, says so on standard error and exits 1; the lock page gives the setup
  of each distribution ([lock](docs/features/lock.md)).
- **The control center's Bluetooth tab can power on a blocked radio** (21). It now unblocks a blocked radio
  (`rfkill unblock bluetooth`, then power on) and treats an already-connected device as connected,
  like the quick panel; the rules are decided once in `alpheus-common`
  ([control center](docs/features/control-center.md)).

## [0.4.11] - 2026-12-20

### Changed

- **The launcher says what it can do.** In the All mode the empty field lists, dim, the prefixes
  that work as configured (web search, symbols, Tools, files, shell, clipboard, commands) and the
  calculator, cut after a whole item in a narrow box; the footer names what `Ctrl+Enter` does where
  it differs from Enter (detached, in a terminal, copy the expression too). The install guide binds
  every surface to a key, for each compositor, instead of three
  ([launcher](docs/features/launcher.md), [install](docs/install.md#compositor-wiring)).
- **"Reload the bar" works out of the box.** With no `[tools] reload` the row is shown and the daemon
  starts itself again in place, same pid, reading `bar.toml` anew; the bubble of an invalid
  `bar.toml` ends `Fix it, then Reload the bar (Tools)` ([tools menu](docs/features/tools-menu.md)).
- **The Tools menu has a mouse entry.** A right click on the launcher button opens it, and the
  button's tooltip says so; the empty Files tab says GTK apps fill it
  ([bar](docs/features/bar.md), [launcher](docs/features/launcher.md)).
- **The failed-units notice has a switch in Settings.** Settings › Notifications gains
  "Notify on failed units" (`[failed] notify`), dim with what to add while the `failed` or
  `notifications` module is off ([failed](docs/features/failed.md)).
- **The notepad and the notifications panel name their keys.** From two tabs the notepad's help
  row names the tab keys (`ctrl+w close tab · alt+1-9 tab`); the notification history ends with
  `⏎ run · del remove · esc close`; the install guide gives the one line that shows the Log out
  button ([notes](docs/features/notes.md), [notifications](docs/features/notifications.md),
  [install](docs/install.md#compositor-wiring)).
- **A Tools row that cannot run says why.** OCR, Annotate and the recordings without their
  program, Read and Dictate without a voice engine, Wallpaper without a folder and Clipboard with
  the history off now show dim in the Tools menu with what they need (`needs tesseract`, `set up in
  Voice`, `off · Settings`) instead of vanishing; Enter opens the Voice or Settings tab, or says the
  reason. The Control center category gains a Settings row, and `"` alone in Mod+Space says when
  the clipboard history is off ([Tools menu](docs/features/tools-menu.md)).
- **A wrong configuration is said on screen.** An invalid `bar.toml` no longer resets the bar in
  silence: one bubble says it is ignored, with the first error and its line, when alpheus serves
  the notifications. An invalid `launcher.toml` is said on the open launcher's help line. A bar
  click whose command could not start (`btop` absent for the resources' right click) says so once,
  with the module, the button and the reason, never the command. Errors of both files now name
  their line and hide quoted values in the log too ([bar](docs/features/bar.md#when-a-file-is-wrong),
  [launcher](docs/features/launcher.md#configuration)).
- **The bar says what its clicks do.** A module's tooltip ends with what its right click, middle
  click and wheel do (`right: Sound tab · middle: mute · wheel: volume`), following your
  `[bindings]`; media, privacy, Shield and the timer now have a tooltip, so their middle click and
  wheel are said too; the calendar's last row names its month keys ([bar](docs/features/bar.md),
  [calendar](docs/features/calendar.md)).

## [0.4.10] - 2026-12-18

### Added

- **Settings in the control center.** A tenth tab (`0`, `alpheus --tab settings`) changes the everyday
  settings of the bar, the launcher, the notifications and the automations from menus: four pages
  (Bar, Launcher, Notifications, Automations), each row with its saved, file or default origin, Reset
  per row (`r`) and per page, `Show as TOML` to copy a page's lines into your own configuration, and
  every setting in the command palette. Changes apply to the running bar at once and are kept in a
  settings file in the state directory, laid over `bar.toml` and `launcher.toml`: your files are never
  written, so it works when they are read-only links. An ordered list moves with `Shift+↑` / `Shift+↓`.
  A change that starts or stops a source (modules, the resources shown, the on-screen display's pills,
  the power saver, the headset pause) restarts the daemon after a confirmation, and so do the charge
  limit and the trusted Wi-Fi list; the notification and clipboard histories are lost on a restart.
  A saved value that no longer passes the checks is dropped alone and shown as `not applied`.
  See [docs/features/settings.md](docs/features/settings.md).
- **Appearance.** An Opacity row (under the `ghost` style), and the theme, mode, style and module
  colours are saved in the settings file when `theme.toml` is read-only. See
  [docs/features/themes.md](docs/features/themes.md#saved-theme-keys).
  Cost: no settings file holds nothing; the daemon at start is +48 to +92 KB PSS against the base
  (10.6 MB, anonymous memory lower, the binary 232 KiB larger), no timer, thread or wake-up added. See
  [docs/measurements.md](docs/measurements.md#settings-in-the-control-center-2026-12-18).

### Security

Fixes from a Claude Security scan of 0.4.9 (1 medium and 12 low findings); each has a test that failed before it.

- **Confirmation cards.** gpg's Allow/Deny card and the keyring's confirm card take Enter only as a
  fresh press 0.4 s after they get the keyboard, so the Enter of a command typed elsewhere can no
  longer allow an SSH key use. Escape still denies at once. See [docs/decisions.md](docs/decisions.md).
- **Notifications.** No other program can replace, close or take over alpheus's own notices (battery,
  power-off warning, portal), and only alpheus's own warning can cancel a scheduled power off. Between
  apps, replacing a notification works as before, so `notify-send` scripts keep working.
- **Tray.** One process holds at most 16 icons however many bus connections it opens, an icon that
  never answers gives way when the tray is full, and the watcher's list no longer keeps stale entries.
  See [docs/features/tray.md](docs/features/tray.md).
- **Microphone indicator.** Every stream that records the microphone lights it; one that calls itself
  a meter or a filter is shown unnamed. **Peak meters and audio filters now light it too.** See
  [docs/features/privacy.md](docs/features/privacy.md).
- **Sound and camera.** A malformed PipeWire object is skipped instead of stopping the sound source,
  and the camera scan reads at most 32,768 descriptors, so a crowd of processes can no longer freeze the bar.
- **Launcher.** Typing an app's name and pressing Enter launches the app: a window whose class claims
  that app ranks below it, and its card shows its own class. See [docs/features/launcher.md](docs/features/launcher.md).
- **Wi-Fi.** One network whose name holds a line break no longer blanks the list, and such names are
  refused for new profiles.
- **Keyring and session bus.** Only the bus daemon can answer a call made to the bus daemon, so a forged
  reply can no longer end another app's keyring prompt.
- **Bug report.** Invisible characters that could hide text in the copied report are dropped; emoji
  sequences are kept whole.

### Removed

- **The site's demo desktop.** Its theme picker drew every preset almost in one colour (no module
  icons, so no hues), which did not show what a theme looks like. The home page shows the real
  bar and bar styles instead, and links to [docs/features/themes.md](docs/features/themes.md).

## [0.4.9] - 2026-12-17

### Changed

- **Bar clicks.** One rule for every module (the table is in [docs/features/bar.md](docs/features/bar.md#using-it)):
  left is the module's popup, else its tab; right is its tab (Shield and battery now have one: Network
  and Power). **The right click on the volume no longer mutes: mute is on the middle button**, with or
  without `quick`. A new `quick` button (`[quick] glyph`, one character that is not a control one, empty for none) opens the whole panel, and
  the battery's left click opens it on the Battery row. Every way into the panel lands on its own
  section: the Wi-Fi and VPN details open at once (`…` until the state arrives, no later jump), Shield
  and Do-not-disturb open their detail, and `--quick` gains `shield`, `dnd` and `battery` plus a
  Tools › Quick settings entry. See [docs/features/quick-settings.md](docs/features/quick-settings.md).
- **Session actions.** One rule on the three surfaces: Reboot and Power off ask (`Reboot?`,
  `Power off?`), Lock and Log out run at once; the control center no longer asks before Log out and
  speaks the bar's words. The control center's Suspend button is gone (alpheus never handles
  sleep). `[power] countdown` now also counts down in the quick panel, by the menu's rules (Enter and Space do nothing during it, anything else cancels it). `[power] builtins = false` now hides the quick panel's session row too (your
  `[[power.entry]]` rows stay in the ⏻ menu). See [docs/features/power.md](docs/features/power.md).
- **Keyboard reach.** `alpheus-launch --popup <module>` opens a bar module's popup from a key, as
  its left click does (`media`, `privacy`, `shield`, `volume`, `network`, `bluetooth`, `battery`,
  `resources`, `notifications`, `timer`, `clock`, `power`); a module not on the bar exits 2. The Tools
  menu gains Notifications, Voice, Read selection and Dictate, the Theme row is Appearance and
  Schedule shutdown is Schedule power off; searching `shutdown`, `theme`, `bt` or `diag` finds Schedule power off, Appearance, Bluetooth and Diagnostics. See [docs/cli.md](docs/cli.md) and
  [docs/features/tools-menu.md](docs/features/tools-menu.md).
- **Keys.** Ctrl+U clears the field of every card (polkit, keyring, pinentry), as on the lock
  screen; Esc still cancels. The quick panel's Power profile row draws `‹ Balanced ›`: Enter, Space
  and → step to the next profile, ← to the previous one, and Space acts on the session row. Every
  bar popup with a list opens on its first row (the notifications panel on the newest entry) and
  hovering a row selects it: the power menu now opens on Lock, and the resources popup on
  `Monitor…`. One page, [docs/keys.md](docs/keys.md), says what each chord means on every surface.
- **Words.** The control center's tabs are named in full (`Bluetooth`, `Appearance`, `Diagnostics`,
  in the rail, the palette and the docs; the rail is three columns wider, and a terminal too
  narrow for nine full titles keeps the short ones on its tab bar), the Power tab's row and the Home card read
  `Power profile`, and the profiles are `Power saver`, `Balanced` and `Performance` everywhere
  (the bar's panel and popups, the OSD, the control center). Clicking the `N units failed` notice opens the Diagnostics tab (its body is now
  `Click to open Diagnostics`) and clicking `Battery low` or `Battery critical` opens the Power
  tab, through `[actions] open_tab` or the managed window. Failures read `<thing> failed`: `Copy
  failed`, `Save failed`, Shield's `Command failed`, and the scheduled power off's `Power off` /
  `Power off failed`. See [docs/features/notifications.md](docs/features/notifications.md) and
  [docs/features/control-center.md](docs/features/control-center.md).
- **Docs.** `tab_1`…`tab_9`, the Voice hue and the Shield subsection under Network in the control
  center's page, the failed module's click going to the managed window by default, `Esc` and Oxford
  spelling (`-ize`) across the docs with the rule in `docs/STYLE.md`, and one Type for path keys in
  `docs/configuration.md` (`path (~/ allowed)` or `absolute path`).
- **The site opens on a living desktop and reads the docs.** The home page shows an alpheus
  desktop the visitor can recolour and restyle, with the `theme.toml` line that gives the same
  look, and says how the project is made. Every user doc is read on the site itself, fetched from
  GitHub at the release tag (`site/docs.html`); the Features cards lead to the feature pages and
  `install.html` is folded into the docs. One version across every footer, checked by
  `site/check.sh`. See [docs/releasing.md](docs/releasing.md).

### Fixed

- **Voice pill.** `nothing to read` now goes after its 2 s like the other notes; it used to stay on
  screen until the next read or dictation, because that note was set without an end and the timer
  was never armed for it.
- **Read aloud, wrapped text.** A sentence wrapped over several lines (a terminal, a PDF, a page) is
  read as one sentence again, and a word cut by a hyphen at a line's end is read whole; every line
  break used to end a piece, so the reading paused mid-sentence and read `im-` and `portance` apart.

## [0.4.8] - 2026-12-16

### Added

- **The battery and the power menu's own rows in the control center's Power tab.** A Battery section
  (health, limit, `Charge to 100 % until unplugged` / `Keep the limit`) with the quick panel's own
  rule, answered by the daemon from memory (`battery`, `battery full|keep`; nothing new resident,
  nothing wakes), and the `[[power.entry]]` rows of the bar's menu after the five buttons, with
  their `confirm`. See [docs/features/control-center.md](docs/features/control-center.md#power).

- **Shield in the control center.** The Network tab has the quick panel's Shield row: a switch and,
  while the mode is on, the blocked USB devices, Enter allowing one. Two new verbs of the daemon's
  socket carry it (`shield devices`, `shield allow <id>`, the latter only for an id of the last
  listing). Hidden without `[shield]`. See [docs/features/control-center.md](docs/features/control-center.md#shield)
  and [docs/features/shield.md](docs/features/shield.md).

- **Home and Sound in the control center reach more of the quick panel.** Do not disturb for a while
  (the panel's six durations, Enter or → on the tile, `until HH:MM` when timed), the keyboard
  backlight as a slider after Brightness, the `[quick]` night light switch beside Keep awake, and
  `m` to mute any audio node on the Sound tab (`mute` in `[keys]`). Nothing new is resident. See
  [docs/features/control-center.md](docs/features/control-center.md).

- **The night light and the paired Bluetooth devices in the control center.** The Displays tab has a
  *Night light* row (`auto`, `on until 07:12`, `off until 07:12`, cycled with the arrows, hidden without
  `[auto] night_light`), answered by the daemon (`night-light`, `night-light auto|on|off`); the BT tab
  lists the paired devices, connected first, and Enter connects or disconnects one. See
  [docs/features/control-center.md](docs/features/control-center.md).

- **The control center reaches the panel's network rows.** The Network tab gains airplane mode, the
  Wi-Fi networks in range (join, leave, share, `Log in…`) and the saved VPN profiles, each with the
  panel's own command and hiding rule; `portal login` is a new verb on the daemon's socket. See
  [docs/features/control-center.md](docs/features/control-center.md).

- **A Voice tab in the control center, and a voice list in `[voice]`.** The ninth tab (`9`, `alpheus --tab
  voice`) keeps a default reading speed and a voice among `[voice] voices = [{ name, value }]` (`{voice}` in
  `tts`) in `$XDG_STATE_HOME/alpheus/voice`, reads a sample (`[voice] sample`, `alpheus-launch --read sample`),
  opens the pronunciation file in `$VISUAL` or `$EDITOR` and resets; a speed stepped with the pill is saved when
  the reading ends. `contrib/*-tts-lines --print-voices` prints the cached voices as `voices` lines. At rest the
  daemon holds nothing more: 5 threads, 0 wake-ups, +0 to +12 KB anonymous with voices and a saved state; the
  control center's PSS at start is +76 KB with nine tabs. See [docs/features/voice.md](docs/features/voice.md),
  [docs/measurements.md](docs/measurements.md#control-center-parity-voice-2026-12-16).

- **Kyutai TTS 1.6B for read aloud.** `contrib/kyutai-tts-lines` feeds Kyutai TTS (en_fr) one sentence
  per line, on an NVIDIA GPU with CUDA (no CPU fallback), with the same recording `estelle` comes
  from. See [docs/features/voice.md](docs/features/voice.md).

## [0.4.7] - 2026-12-16

### Fixed

- **A program alpheus starts no longer inherits an ignored signal** (16). Under `nohup`, or started with
  `&` from a script, the daemon ignores SIGINT, and the programs it started ignored it too: a recording
  could not be stopped and outlived the bar. Every child now starts with the default dispositions.
  [exec](crates/alpheus-common/src/exec/system.rs)

### Added

- **The launcher finds files.** The Files tab (and `~`) lists the files and folders GTK applications
  recorded in `recently-used.xbel`, read at each open and never indexed, and up to three of them join
  a query of two characters or more in All when the name starts with it. `Ctrl+K` lists a file or
  symbol row's actions: Open (`Enter`), Open folder (`Ctrl+Enter`, `gdbus` to the file manager, with
  `open` of the folder as the fallback), Copy path (`Ctrl+C`), Copy name (`Ctrl+Shift+C`), Preview
  (`Ctrl+Space`) and your own `[[file_actions]]` on `Alt+1` to `Alt+9`. Quick Look shows an existing
  thumbnail (`x-large`, `large`, `normal`) or the head of a text file, loaded on a short-lived thread.
  `query_history` (off by default) keeps the searches that led to an action for `Ctrl+R`. New keys
  `recent_files` (500; `0` turns the files off entirely), `query_history`, `prefixes.files` and
  `[[file_actions]]`. Nothing runs while the box is closed. See [docs/features/launcher.md](docs/features/launcher.md).
- **Read aloud and dictation.** `[voice] tts` reads the selection (or an area's text) aloud, one sentence
  at a time, with a pill to pause, change the speed, skip and stop: `alpheus-launch --read selection|area|pause|faster|slower|next|stop`.
  `[voice] stt` records and types what you say, or copies it when typing fails: `--dictate`. The
  engines are programs of your own behind an argv; `contrib/pocket-tts-lines` feeds Pocket TTS one
  sentence per line. Nothing is bound while `[voice]` is absent. See [docs/features/voice.md](docs/features/voice.md).
- **Symbol picker.** `:` in the launcher now searches emoji, everyday Unicode symbols (arrows, maths,
  currency, box drawing, Greek...) and, when `[font]` has a Nerd Font, the 10,615 Nerd Font glyphs,
  in English and French, with folding (`:fleche` finds `→`). `Enter` and `Ctrl+C` copy, `Ctrl+Enter`
  copies the name, `Shift+Enter` types the symbol through the new `type` key of `launcher.toml`
  (`["wtype", "-"]`), `skin_tone` tints hands and people, the bare `:` lists the symbols you picked
  last, and a glyph the fonts lack is dimmed with its code point instead of hidden. No popularity rank
  ships: no source of one may be redistributed. Cost: the binary grows by 660 KiB, nothing at start or
  while the launcher is closed; the first `:` of a session pages in about +0.5…+0.8 MB of file-backed
  tables, and a keystroke ranks in 0.6…1.2 ms on a build machine (about 3…3.6 ms estimated on the
  X230t, under its 4 ms budget). See [docs/features/launcher.md](docs/features/launcher.md).
- **The Wi-Fi QR code.** `alpheus-wifi-qr`, a program of its own that shows the connected network's QR code,
  name and password on a card, so a phone joins it with its camera; closes on Esc, Enter, `q`, a click and
  after 2 minutes. Started by `s` or a click on the `share` tag of the connected row in the Wi-Fi detail, or by
  `Wi-Fi QR code` in the Tools menu, when the program sits beside the daemon. Enterprise, Enhanced Open and
  networks whose password NetworkManager does not keep get a message and no code. Not resident; the encoder is
  the `qrcodegen` crate, in that program alone. See [docs/features/network.md](docs/features/network.md).
- **Captive portal.** When NetworkManager reports a portal, alpheus's notification server gives one
  `Wi-Fi login needed` bubble per episode whose click opens the login page through `[network] portal`
  (default `["xdg-open"]`, `[]` turns it off); the Wi-Fi detail gains a `Log in…` row, the network tooltip reads
  `login needed`, and opening the detail asks NetworkManager for one fresh check. Nothing opens without the
  click. NetworkManager reports a portal only when a connectivity check URI is set (NixOS sets none: see the
  page). No new source, thread or timer. See [docs/features/network.md](docs/features/network.md).
- **Tabs in the notepad.** The pad `alpheus-launch --notes` holds up to nine notes, one file each
  (`notes.txt`, `notes-2.txt` to `notes-9.txt`), with a tab row in its title row from two tabs on:
  Ctrl+T a new tab, Ctrl+W close (asks once when the tab has text), Ctrl+Shift+T bring back the tab
  closed last (a closed tab is set aside in `notes-closed.txt`, not deleted, one slot), Ctrl+Tab,
  Ctrl+Shift+Tab and Ctrl+Page Up and Down to switch, Alt+1 to Alt+9 by key position, and a click on a
  tab. The pad opens on the tab it was closed on. Costs nothing while closed; nine tabs open in about
  2 ms on pc-simu (+0.5 ms against one tab), the binary grew by 32 KiB, no new timer, thread or
  dependency. See [docs/features/notes.md](docs/features/notes.md).
- **Automatic power saving.** `[auto] power_saver = 20` (5 to 50): once, when the battery is discharging
  and at or under that percent, alpheus sets the `power-saver` profile and lowers the backlight one step,
  and tells you in a bubble if the notification server already runs. When the charger comes back it
  restores what it changed, unless you changed it in between. A key that is left out costs nothing. See
  [docs/features/auto.md](docs/features/auto.md).
- **Automatic Shield.** `[auto] shield = { trusted_wifi = [...] }`: Shield goes on when the Wi-Fi is not in
  the list, and off on a trusted Wi-Fi or Ethernet, only if alpheus turned it on. Names are compared
  exactly and never reach a log line. A Shield you set by hand is left alone. Needs a configured
  `[shield]`. See [docs/features/auto.md](docs/features/auto.md).
- **Smart audio.** `[auto] headset_pause = true`: the players that play are paused when the Bluetooth
  headset that was the default output disconnects, and resumed if it is the default again within 10
  minutes and nobody touched the player. See [docs/features/auto.md](docs/features/auto.md).
- **Automatic night light.** `[auto] night_light = { ... }` warms the screen through the compositor's
  `wlr-gamma-control-unstable-v1`, by the sun (`latitude`, `longitude`) or by the clock (`from`, `to`),
  at `temperature` kelvin (1000 to 6499, default 4000), in 30-minute ramps. Not together with
  `[quick] night_light`. Needs a compositor that serves the protocol; see
  [docs/compositors.md](docs/compositors.md). Keeping the screen awake in full screen stays the
  compositor's job: the options are in [docs/features/auto.md](docs/features/auto.md).

## [0.4.6] - 2026-12-14

### Removed

- **The four retired keys are refused** (14), as announced since 0.4.4. They now fail through the file's
  ordinary rule, with the usual log line naming the key (for `colors.toml`, the first missing role)
  and the fallback; write instead:
  - `style = "translucent"` in `theme.toml`: an unknown style, the bar falls back to `flat`. Write `ghost`.
  - the 7-key `colors.toml` (`bg fg accent muted surface error ok`): a colour file with roles missing, the
    theme falls back to the default. Write the 16 roles (four of the seven names, `fg`, `accent`, `error`
    and `ok`, are roles, so a 16-role file reads as before).
  - `[tray] tooltips` in `bar.toml`: an unknown key, the whole file falls back to the defaults. Write the
    top-level `tooltips`.
  - `[resources] graph` in `bar.toml`: an unknown key, same fallback. Remove it.

  See [docs/configuration.md](docs/configuration.md).

### Added

- **Checkboxes and line marks in the notepad.** Typing `[]` and a space makes a box, Ctrl+Enter ticks
  or unticks it (or adds one), a click on a box ticks it and Enter continues the list. `# ` is
  bold, `/ ` and `// ` green, `! ` the error colour, a ticked box green; the file stays plain text.
  No resident cost (the notepad's PSS is within the harness's spread, back to back). See
  [docs/features/notes.md](docs/features/notes.md).

## [0.4.5] - 2026-12-08

### Added

- **The battery's charge limit** (7). `[battery] charge_limit` (unset, `true` or `false`) turns UPower's
  charge limit on or off at start and after every reconnection to UPower; unset never touches it. The
  quick settings gain a Battery row (the limit, `Limited to 80 %`, and a detail with the battery's health,
  its cycles and, with the key `true` on mains, a one-shot `Charge to 100 % until unplugged` that puts the
  limit back at the next unplugged reading). Needs `battery` in `modules`. See
  [docs/features/quick-settings.md](docs/features/quick-settings.md).

### Changed

- **The Super+X panel's pixels** (7). Half a row between the search field and the tabs; a small gap
  between two-line tools (a tool or two fewer shows, the box keeps its height); the list, its labels
  and its tiles start at the margin column of the field and the tabs, and `PINNED` and `RECENT` carry
  a dot like the categories; tiles are 4 cells by 2 rows (about square); the detail card opens with its
  tile and its title side by side; the search field and the tabs get the tiles' ring, unbroken around the
  `Super` and `X` capsules. Pixels only: no new key, thread, timer or wake-up; PSS +50…+100 KB (code), anonymous
  memory unchanged. The launcher's modes and every other surface draw as before. The home of the
  Tools menu only: the levels below the home (choices, prompt) keep the whole blank row, no gaps,
  plain chip tabs and the stacked card, for a later pass. The Keybindings level's field and tabs
  get the same ring. An off switch's track is lighter (`fg` at 62 % over the surface) with a
  dark knob, so the state shows on every surface.
  [Details](docs/features/tools-menu.md#how-it-is-built).
- **The four retired keys are refused from 0.4.6, not 0.4.5** (8): the 7-key `colors.toml`,
  `style = "translucent"`, `[tray] tooltips` and `[resources] graph` still work in 0.4.5 with their
  warning, one release longer than announced in 0.4.4. Move them now: see the 0.4.4 notes below.

### Security

- **serde_json 1.0.157** (8). The lock file moves from 1.0.154 past three advisories (RUSTSEC-2026-0649,
  -0650 and -0659: unchecked `RawValue`, a stack overflow on deep input, a non-UTF-8 error message).
  alpheus parses JSON from its own config and from local tools only; no code changes.

## [0.4.4] - 2026-12-07

### Deprecated

- **The 7-key `colors.toml`** (6) (`bg fg accent muted surface error ok`). It still works and now warns
  once per start (a log line in the daemon, the status line in the control center); from 0.4.5 it is
  refused like any invalid colour file, and the theme falls back to the default with that warning if
  the file is left in. Write the 16 roles instead.
- **`style = "translucent"`** (6) in `theme.toml`, the old name of `ghost`. It still gives `ghost` and now
  warns once per start; from 0.4.5 it is an unknown style: the bar falls back to `flat` with a
  warning if it is left in. Write `ghost`.
- **`[tray] tooltips`** (6) in `bar.toml`, the old spelling of the top-level `tooltips`. It still works
  (`false` in either place turns every tooltip off) and now logs one line per start; from 0.4.5 it
  is an unknown key, and a `bar.toml` that still holds it falls back to the defaults as a whole.
  Move it to the top level.
- **`[resources] graph`** (6) in `bar.toml`, ignored for a long time (the sparkline is gone). Any integer
  from 0 to 65535 is accepted and ignored, with one log line per start; from 0.4.5 it is an unknown key, and a
  `bar.toml` that still holds it falls back to the defaults as a whole. Remove it.

### Removed

- **`[wallpaper] set` and `restart`.** (6) They are no longer accepted: a `launcher.toml` that still
  holds one falls back to the defaults as a whole, with one log line naming the key.

### Fixed

- **The timer's lock check knows `alpheus-lock`.** (6) The idle timer's check for a running lock screen
  now recognises alpheus's own lock, not only the other lockers it knew.
- **The control center's two tiles.** (7) The Do not disturb tile now reads and changes the daemon's
  own state, so it needs the daemon running (a change says so when it is not). The Keep awake tile
  follows `bar.toml`'s `[quick] keep_awake`, is hidden when bar.toml gives it no toggle (and a
  bar.toml whose `keep_awake` the bar refuses now hides it too), and shows `·` instead of off when
  its state cannot be told.

## [0.4.3] - 2026-12-05

### Added

- **`alpheus-keyring-prompt` and `alpheus-pinentry`** (5), the password and PIN cards of the session.
  The first serves gcr's prompter interface on the session bus (`org.gnome.keyring.SystemPrompter`
  and `PrivatePrompter`), so gnome-keyring, oo7 and any gcr client ask through alpheus; it speaks
  gcr's `sx-aes-1` secret transport and exits 5 seconds after its last prompt. The second is a
  pinentry for gpg-agent (Assuan by hand, no passphrase cache). Both draw the polkit card, take a
  request for at most 5 minutes and leave nothing resident. With a card up: 5.4 MB of PSS for the
  pinentry and 5.8 to 6.1 MB for the keyring prompt on the P16
  ([measurements](docs/measurements.md#the-keyring-prompt-and-the-pinentry)). On the X230t, a
  quarter of `gcr-prompter`'s PSS (6.0 against 25.5 MB) and a fifth of pinentry-gnome3 with its
  prompter (5.5 against 28.8 MB), the first frame 50 to 61 ms after the request against 155 to
  162 ms (keyring) and 21 to 23 against 172 to 188 ms (gpg). Shipped as the Nix packages
  `alpheus-keyring-prompt` and `alpheus-pinentry`; the tarball, `.deb` and `.rpm` do not carry them
  yet. [Page](docs/features/keyring-prompt.md).

### Changed

- **The card library is its own crate** (5), `alpheus-card`, shared by the polkit prompt and the two new
  programs; one card is on screen across alpheus at a time (a lock file under the runtime
  directory).

### Security

- **The polkit card no longer takes the keys from a lock screen** (5). Under sway, a polkit request
  that came while the screen was locked mapped a card that sway focused through the lock: the unlock
  password went to the polkit helper and the lock got nothing. The card now asks for the keyboard
  only once the compositor has drawn it, which a locked compositor does after the unlock
  ([decisions](docs/decisions.md#the-card-asks-for-the-keyboard-only-once-the-compositor-has-presented-it)).
  The keyring prompt and the pinentry do the same from the start.

## [0.4.2] - 2026-12-04

### Added

- **A polkit authentication agent**, `alpheus-polkit`: a resident on the system bus (one thread, no
  wake-up at rest, about 230 KB of anonymous memory) and `alpheus-polkit-prompt`, a layer-shell card
  drawn in the theme over a dimmed screen, started per request. It speaks polkit's helper protocol
  (socket or setuid), handles several identities and any PAM conversation. The packages install
  `alpheus-polkit.service` and never enable it. [Page](docs/features/polkit.md).

- **`alpheus-lock`, a lock screen.** A separate program that locks through `ext-session-lock-v1`,
  covers every output in the theme's colour with the time, the date and a password field, and
  checks PAM in a child forked before any thread. On the X230t's headless harness, back to back
  with hyprlock: 5.3 MB of PSS against 112.6 MB, 13.7 ms of CPU to lock against 204.5 ms, 808 ms
  to lock against 2 213 ms, 0 wake-ups idle, 260 KB per extra output. Not wired into anything yet.
  [Page](docs/features/lock.md), [audit](docs/history/superpowers/audits/2026-12-03-lock-screen.md).

### Changed

- **The wallpaper is drawn by the daemon; no setter is started any more.** With `[wallpaper] dir`
  set, every output gets a background layer surface showing `color` (new key, `#rrggbb`, default
  `#000000`) at once and the image once decoded, covering the output (cropped, centred). The image
  is decoded once on a short-lived thread, one frame per output size is painted and freed, and
  nothing is kept after: no resident thread, timer or wake-up. Only `png`, `jpg` and `jpeg` are
  listed (WebP, BMP and GIF are not: a remembered name of those is not drawn, one line says so, the
  name is kept). An image over 16384 x 16384 pixels or 64 MB decoded, or a progressive JPEG whose
  coefficients pass 32 MB (counted with the file's chroma subsampling: 3840 x 2160 passes in 4:2:0,
  not in 4:4:4), is refused and the previous
  wallpaper or the colour stays. `set` and `restart` are accepted and ignored for one release, one
  log line each naming the key (at each start and each launcher open), then refused: remove them,
  and the line of your session that starts swaybg (or wbg, swww: in sway an `output * bg ...` line
  or `exec swaybg`, in Hyprland `exec-once = swaybg ...`, in Mango an autostart line), or two
  background layers stack. Cost, release, 3 runs: anonymous memory at
  rest +72…+96 KB over the same session without `[wallpaper]` with a 4K PNG drawn (bound 512 KB),
  +240…+356 KB after ten 4K JPEG sets (`jpeg-decoder` starts a short thread per component; bound
  512 KB), twenty sets +80 KB (bound 128 KB); the peak while setting a 4K PNG about 31.5 to 32 MB,
  a 4K JPEG about 13.5 MB; 0 wake-ups at rest; `alpheus-demon` +315,872 bytes (not stripped). Against
  `main` with swaybg, the whole stack is 3.1 to 3.6 MB of PSS lower on the X230t and the P16;
  setting a 4K JPEG on the X230t costs 110 ms of CPU against swaybg's 87 ms, a PNG 170 against
  190 ms.
  [Page](docs/features/wallpaper.md),
  [configuration](docs/configuration.md#wallpaper),
  [decision](docs/decisions.md#the-daemon-draws-the-wallpaper-itself).

## [0.4.1] - 2026-12-03

### Changed

- **`powerline` and `underline` are repaired.** `powerline` is full-height blocks in two alternating
  tones joined by arrows pointing to the centre, drawn whole (it painted every block grey, turned its
  arrows round mid-bar and clipped their tips); `underline` has no `·` separators and no grey fills,
  and underlines each group in its hue with a faint glow. [Page](docs/features/themes.md#bar-styles).
- **`translucent` is now `ghost`.** The old name still reads. `ghost` is one band with an accent
  outline and a veil at half of `opacity`, 6 px down and in from the edges like `floating`, with no
  per-group blocks: a `translucent` bar moves and loses its blocks. The Theme tab writes `ghost`.
  [Decision](docs/decisions.md#the-bars-23-named-styles-are-fixed-combinations-of-internal-parts).
- The network tools the control center opens (`nmtui`, `nmtui-edit`) use the terminal's own colors instead of
  newt's default palette; a `NEWT_COLORS` or `NEWT_COLORS_FILE` of your own wins ([control
  center](docs/features/control-center.md#network)).

### Added

- **Eighteen more bar styles**, 23 in all: `powerline-round`, `floating` variants (`ghost`,
  `gradient`, `stripe`, `halo`, `fade`, `raised`, `capsules`, `rails`, `wells`, `chips`, `dots`,
  `brackets`, `dividers`) and the split shapes `float-islands`, `wings`, `tab` and `notch` (the clock
  in a centred tab). `style` in `theme.toml` takes any of them, live, and a style nobody picks
  costs nothing: 0 wake-ups at rest under each, +0…+314 KB at start over `flat`
  ([measurements](docs/measurements.md)). [Page](docs/features/themes.md#bar-styles).
- **The Theme tab lists the styles by family** (Plain, Band, Split), a line each, with a preview built
  from the style's parts.
- **A `.deb` and an `.rpm` with each release**, next to the tarball: the package manager pulls the
  libraries the programs link, the tools of optional modules are only suggested, and CI installs
  each package on clean Debian 13, Ubuntu 24.04 and Fedora 42 before publishing.
  [Install](docs/install.md#download-a-release).

## [0.4.0] - 2026-12-01

- The control center's diagnostics spell the compositor `niri`, as the daemon's log does.

### Changed

- **Two families of menus.** Short gestures stay drawn natively in the daemon, in one look: the
  launcher takes the command panel's layout (framed field, tab strip, two-line rows, detail card,
  key capsules) and one box size for every mode; `launcher.toml`'s `rows` now caps the results listed. Deep
  tools run in one terminal window the daemon manages (app id `alpheus`, `foot` supported).
  [Page](docs/features/control-center.md),
  [decisions](docs/decisions.md#deep-tools-run-in-one-terminal-window-the-daemon-manages).
- **The control center is a terminal program only.** `alpheus` started without a terminal asks the
  daemon for the managed window (and opens the terminal itself when no daemon runs). A second press of
  Super+A brings the window to the front or closes it; a tab asked while it is open switches it. Child
  tools (mixer, `nmtui`, Bluetooth, unit actions) run inside the window and come back to the tab.
- The defaults of the quick panel's `Wi-Fi More…`, `VPN More…` and `Mixer…` rows and of `[actions]
  open_tab` now open the managed window (`open_tab` is `[]`); a value you set is still run as given
  and `[]` hides a quick row. The Tools menu loses `tab.sound`, `tab.network` and `tab.bluetooth`
  (one entry per setting is left).

### Added

- `alpheus-launch --center [TAB] [--preset SLUG | --tool NAME]` and the `center` verb; `[commands]
  connections` (the Network tab's "Edit connections" button, default `nmtui-edit`).
- `alpheus --managed <token>` (the daemon's own window; not typed by hand).

### Removed

- `alpheus-surface`, the control center's layer-shell box, its package output and its release file;
  the control center's picture in the docs. Point key bindings at `alpheus` or `alpheus-launch
  --center`, and set `launcher.toml`'s `terminal` to `foot` (not `footclient`); the floating rule for
  the app id `alpheus` is yours to add (`docs/compositors.md`).

## [0.3.0] - 2026-11-29

### 2026-11

#### Added

- **The control center without a terminal** (28): started from a key binding, a launcher entry or the
  bar (`alpheus --tab sound`), `alpheus` opens as a centred layer-shell box with the bar's font and the
  theme's colours, the same eight tabs, keys and clicks as the terminal version; from a terminal it
  still runs there (`--terminal` forces it). One box at a time: a second start closes it or switches its
  tab. `Esc` on Home or a click outside closes. A tool that needs a terminal (the mixer, `nmtui`, a
  unit's restart) opens in the launcher's terminal and survives the box. Two programs: `alpheus` links no
  Wayland and execs `alpheus-surface`. Cost: the terminal version +72 KB PSS at start; the box about 9 MB
  PSS while open, about 137 wake-ups in 5 s over every thread (one turn per 100 ms), nothing resident.
  The bar's `open_tab` default is now
  `alpheus --tab {tab}` (no terminal). Moving the compositor binds to `alpheus` is yours to do.
  [Page](docs/features/control-center.md),
  [decisions](docs/history/decisions-superseded.md#the-control-center-paints-its-ratatui-buffer-on-a-layer-surface-through-the-shared-painter).

## [0.2.0] - 2026-11-28

### 2026-11

#### Added

- **A wallpaper picker** (27): off unless `[wallpaper]` names a folder and your setter's command
  (swaybg, wbg, `swww img`). **Wallpaper** in the Tools menu lists the folder's images by name
  (png, jpg, jpeg, webp, bmp, gif; at most 2,000; no thumbnails, no image decoded) and starts the
  setter with the one chosen as a child of the daemon: the new setter starts first and the old one
  is ended by its handle only once the new one runs, so the screen never flashes empty and a
  setter alpheus did not start is never touched. `then` runs a command after a set that worked
  (matugen, so the bar's colours follow). The last choice is remembered and applied again when
  the daemon starts; `alpheus-launch --wallpaper next` applies the next image, for a cron line or
  a systemd timer of your own (no timer in the daemon). Cost: nothing while off or idle (0…+4 KB
  anonymous at start); a setter running is one pidfd source, 0 wake-ups at rest; 50 `next` keep
  +0 KB. A folder on a hung network mount blocks the bar while it is read.
  [Page](docs/features/wallpaper.md),
  [configuration](docs/configuration.md#wallpaper),
  [decisions](docs/history/decisions-superseded.md#the-wallpaper-setter-is-alpheuss-child-replaced-new-first-and-ended-only-by-its-handle-it-dies-with-the-daemon-which-re-applies-the-last-choice-at-start).
- **A keybinding cheatsheet** (27): Tools › Keybindings, or `alpheus-launch --binds`, lists the
  compositor's own bindings, read once from its config when the level opens (Mango's `config.conf`
  and its `source=` files, Sway's config and its `include`s; `[tools] binds_files` names other
  files): each binding's combo in a capsule, its description (the comment beside or above it, else
  its function in words, `Run firefox`, `Go to desktop 2`), its command dim under it, and a card
  with the whole command. A comment line `# ── Name ──` (or a Sway `mode`) makes a group with its
  own tab; typing filters at once. A binding is shown, never run. Hidden on Hyprland and niri.
  Bounded: 8 files, 512 KiB, 1,000 bindings. Cost against main: +128 KiB in the stripped binary
  (with the power menu's entry below), about +56 KB PSS before either is used; open, the 100-bind
  test level costs +256…+272 KB of anonymous memory, freed with it; nothing is read or held while
  it is closed; 0 wake-ups at rest.
  [Page](docs/features/tools-menu.md#keybindings),
  [configuration](docs/configuration.md#tools-toolscategory-toolsentry).
- **Rows of your own, digits and a countdown in the power menu** (27): `[[power.entry]]` adds up to
  8 rows after Lock, Log out, Reboot and Power off (a name, an icon, a command, `confirm` to ask
  first, its own `countdown`); `[power] builtins = false` hides the fixed ones. A row that names a
  sleep, `dpms`, niri's `power-off-monitors` or `wlopm` makes `bar.toml` invalid. The digits 1 to 9
  pick and activate a row (the top row's keys by position, so AZERTY needs no Shift; a typed ASCII
  letter is never read as one). `[power] countdown` counts a few seconds after a confirming
  activation, `⏻ Power off in 5 s · Esc`, before the row runs; any key but Enter and Space cancels
  it. Cost against main: the open menu +10…+26 KB more with two rows of your own; closed and cycled
  within the test's bounds; a countdown wakes the loop about twice a second only while it runs, 0
  wake-ups at rest.
  [Page](docs/features/power.md),
  [configuration](docs/configuration.md#power),
  [decisions](docs/decisions.md#the-power-menus-countdown-lives-and-dies-with-the-menu).
- **Resources: a named network interface, up to four disks, GPU usage** (27): `[resources]
  net_interface` names the interface `net` follows instead of the default route's;
  `disk_mounts` lists up to four paths whose filesystems `disk` measures (the bar shows the
  fullest, the popup one block per path), read every `disk_interval` seconds (15 by default),
  and a path on a network filesystem or an automount is never read and shows `—`, so a server
  that went away cannot block the bar; `gpu_metric` shows the GPU's usage from sysfs (amdgpu's
  busy share and VRAM, an estimate from idle residency on Intel, NVIDIA proprietary shows `—`)
  or its temperature, read only while the card is awake and at most once per its autosuspend
  delay and a second, so the bar never keeps it from sleeping. Cost: within noise at start and
  over ~60 passes with every key; the history ring stays under 4 KiB (3,376 B); nothing is read
  for an item left out.
  [Page](docs/features/resources.md),
  [configuration](docs/configuration.md#resources),
  [decisions](docs/decisions.md#a-gpus-usage-is-read-without-keeping-it-awake).
- **Keyboard layout module** (27): the opt-in `keyboard` module shows `󰌌 us`, the layout the
  compositor reports (Mango's monitor snapshot, Sway's inputs), and the bind mode in the accent
  when it is not `default`; `[keyboard] short` and `show_mode`. Display only: no lock keys, nothing
  read from the keyboard itself. Under Sway, one read-only `GET_INPUTS` per session and the `input`
  and `mode` events, only when the layout is wanted; without it the Sway source sends what it sent
  before. Module on: +4 KB of anonymous memory, 0 wake-ups at rest.
  [Page](docs/features/keyboard.md),
  [configuration](docs/configuration.md#keyboard),
  [decisions](docs/decisions.md#the-keyboard-layout-comes-from-the-compositors-own-state-never-from-the-keyboard).
- **More OSD kinds** (27): `[osd] kinds` picks the pills, each once: the default `volume`, `mic`,
  `brightness`, and the opt-in `bluetooth` (adapter power), `dnd` (the bell's do-not-disturb),
  `profile` (the power profile), `layout` (the keyboard layout's full name) and `track` (a new
  title while the player plays). Each kind starts only the source it reads, and a hook fed by that
  source fires and is not reported as never firing. The pills never log a name, a layout or a
  title. The branch with the keyboard module, against 51ced748: +44 KiB stripped, at start
  +40…+48 KB (`everything`) and +172 KB (`bar only`), all the binary's file pages; 0 wake-ups at
  rest under Sway and Mango.
  [Page](docs/features/osd.md#what-it-does),
  [configuration](docs/configuration.md#osd),
  [decisions](docs/decisions.md#an-osd-kind-is-opt-in-and-brings-the-source-it-reads).
- **Keyboard backlight and airplane mode in quick settings** (27): a keyboard backlight slider right
  under the brightness, over the LED's own levels (← → one level, a step of `step` % above 10
  levels, Space or Enter cycle, 0 allowed), set with `brightnessctl --class=leds`; an airplane mode
  switch at the top of the radios that blocks
  Wi-Fi, Bluetooth and WWAN in one `rfkill` command and unblocks all three to leave. Both are read
  from sysfs when the panel opens (airplane mode again 300 ms after any radio command) and hold
  nothing while it is closed: no fd, thread or timer. New keys: `[quick] kbd_backlight`,
  `kbd_backlight_dir`, `airplane`, `rfkill_dir`. Cost against main: +24 KiB in the stripped binary,
  nothing measurable at start; the first open of the panel keeps +58…+72 KB more than main's, rows
  shown or not (the binary's code pages: the open path spans 16 more of them); both rows shown,
  +28…+34 KB PSS while the panel is open (+0…+8 KB anonymous), within noise once closed; 0
  wake-ups at rest.
  [Page](docs/features/quick-settings.md#what-it-does),
  [configuration](docs/configuration.md#quick),
  [decisions](docs/decisions.md#airplane-mode-blocks-wi-fi-bluetooth-and-wwan-through-rfkill-and-leaving-it-unblocks-all-three).

- **Bar bindings and module tooltips** (27): `[bindings.<module>]` in `bar.toml` gives any button
  of a module (`left`, `middle`, `right`, `wheel_up`, `wheel_down`) a command run as written, with
  `{tab}` and `{output}` replaced, or a verb: `none`, `popup`, `quick`, `open_tab`, `launcher`,
  `dnd`, `mute`; a button left out keeps its default, and the window, and the clock without its
  calendar, get a zone that does only what is bound. A best-effort list of sleep commands is
  refused (suspend, hibernate, hybrid sleep, `systemctl sleep`, `rtcwake`, `zzz`), and a refused
  binding's message names the key, never the command.
  Resting the pointer half a second on the clock, volume, network, Bluetooth, battery, resources,
  window, notifications or `failed` module shows one line saying what its glyphs mean, on the
  tray's own hover timer and popup; a tooltip tells nothing the bar does not draw (no SSID, device
  label or window class). New top-level key `tooltips` (`false` turns every tooltip off, the
  tray's included; `[tray] tooltips` is its old spelling). Cost against main: +60 KiB in the
  stripped binary; at start and in the steady state within noise, nothing grew; the first tooltip
  +248 KB once, +16 KB while one shows; 0 wake-ups at rest.
  [Page](docs/features/bar.md#using-it),
  [configuration](docs/configuration.md#bindingsmodule),
  [decisions](docs/decisions.md#a-user-binding-replaces-a-modules-default-for-that-button-only-a-verb-runs-no-new-command),
  [tooltips](docs/decisions.md#a-tooltip-spells-out-only-what-the-bar-draws-no-ssid-device-label-or-window-class).

#### Changed

- **A `gpu_sensor` naming a card also picks its usage** (27): with `gpu_metric = "auto"`, a
  `[resources] gpu_sensor` naming a driver (`amdgpu`, `i915`, `xe`) now also picks that card for
  the GPU's usage, a hybrid laptop's discrete GPU included, where it used to choose the hwmon only.
  The card is read only while awake and at most once per its autosuspend delay and a second, so it
  is never kept from falling asleep.
  [Page](docs/features/resources.md),
  [configuration](docs/configuration.md#resources),
  [decisions](docs/decisions.md#a-gpus-usage-is-read-without-keeping-it-awake).
- **The Tools menu opens on a command panel** (27): `alpheus-launch --tools` (Super+X) shows a search
  field, tabs (All, with Pinned, Recent and every category as a section, then each category), each tool
  on two lines with what it does, a detail card with its actions and keys, and a letter that runs a
  tool in one key. A letter acts only on a tool whose capsule is drawn on
  screen (a tool scrolled out of the pane starts the search with its letter); `/` or Space
  start the search; Mod+Space never shows the panel nor has live letters. The search groups its
  results by category and shows fixed choices as chips; no chip is picked until ←/→, a click or the
  query picks one. New keys: `[tools] panel` (`false` keeps the category list) and `keys`, an entry's
  `key` and `description`. Cost against main, the same cycle on both sides: open +2.0…+2.2 MB PSS (main +1.1…+1.2), of which +1.8 MB is the larger box's pools (main +0.9); +0.25 MB at rest before any open; anonymous memory levels off over 60 cycles; 0 wake-ups at rest. [Page](docs/features/tools-menu.md#the-command-panel),
  [configuration](docs/configuration.md#tools-toolscategory-toolsentry).
- **Resident budget: 15 MB at rest** (27) instead of 120 MB; the memory suite holds the steady state to it.
  [Decision](docs/decisions.md#everything-alpheus-keeps-resident-fits-in-15-mb-at-rest).

## [0.1.0] - 2026-11-25

The first public release of alpheus, a light Wayland desktop shell written in Rust: a layer-shell
bar daemon with a launcher, notifications, an on-screen display and quick settings, and a terminal
control center, for Hyprland, Sway, niri and Mango. Every feature that is not enabled costs nothing.
It ships as the source, x86_64 Linux binaries built by CI and a Nix flake; everything below was
delivered before it, by the month it was merged.

### 2026-11

#### Added

- **Native captures** (25): `alpheus-launch --capture full|area|area-save|pick|annotate|ocr|record|record-area|stop`
  and a Captures category in the Tools menu: a screenshot of the focused output or of an area dragged
  over a live dim, copied through `copy` or saved to `[captures] dir`; a colour picker with a zoom lens
  over the frozen output; an area handed to an annotation editor (satty) or a text recognizer
  (tesseract), whose result alpheus copies; a recording of the output or an area through
  `[captures] record` (wf-recorder), stopped with SIGINT. The clipboard is touched only on success, a
  cancel is silent, and nothing stays resident after a capture. [Page](docs/features/captures.md),
  [configuration](docs/configuration.md#captures).
- **Privacy glyph while alpheus records** (25): the privacy module's screen glyph shows `alpheus`
  while its own recorder runs, which no other source sees on Sway or Mango. [Page](docs/features/privacy.md).
- **Kill list** (25): `alpheus-launch --kill`, or Tools › System › Kill a process, lists your
  own processes, by memory at open and by CPU 300 ms later; Enter asks one to quit, Ctrl+Enter then
  Enter kills it. The compositor, alpheus and the session's ancestors are never offered, and a
  reused pid is never signalled. [Page](docs/features/tools-menu.md#kill-a-process).
- **Scheduled shutdown** (25): Tools › System › Schedule shutdown or `alpheus-launch --timer shutdown
  <duration>` powers off through `[quick] poweroff`, beside any timer (`⏻ 1h20 · 󰔛 25m`), always after
  a one-minute warning that a click cancels, even when the end is noticed late;
  `--timer shutdown-cancel` cancels it. Nothing powers off while a screen locker runs: once the
  session is unlocked the warning is given fresh, a whole minute. A power off that cannot start or
  ends with an error shows a critical `Shutdown failed` notice. [Page](docs/features/timer.md#the-scheduled-shutdown).
- **Typed text in the Tools menu** (25): a `[[tools.entry]]` with `ask` asks for a text and passes it
  as the one whole argument `{text}`, never through a shell, never logged nor kept in the history.
  [Page](docs/features/tools-menu.md), [configuration](docs/configuration.md#tools-toolscategory-toolsentry).
- **Diagnostics tools** (25): a Diagnostics category in the Tools menu with ten nmap scans (a target
  typed in the box, except the subnet sweep), USB events, a USB reset (`[tools.builtin] usb_reset`)
  and the Diag tab's eight journal presets, opened by the control center's new `--preset <slug>`;
  the scans, USB events and USB reset run in the held terminal, and a preset opens the control
  center in `terminal`. [Page](docs/features/tools-menu.md#the-diagnostics-tools), [control
  center](docs/features/control-center.md).
- **Tools menu** (22): `alpheus-launch --tools` opens one launcher-style box of categories and
  entries to do something to the session, with your own entries from `launcher.toml`. [Page](docs/features/tools-menu.md).
- **Diagnostics** (22): a Diag tab in the control center (failed units, crash list, journal, a
  redacted bug report) and a `failed` bar module showing `󰀦 N` when systemd has failed units.
  [Page](docs/features/failed.md), [control center](docs/features/control-center.md).
- **Shield mode** (22): a public-network mode you switch from the bar or the quick panel, with
  blocked USB devices listed and allowed one by one; alpheus runs your commands, no root work.
  Nothing exists until configured. [Page](docs/features/shield.md).
- **Clipboard history** (22): a text history through data-control, opened by `alpheus-launch
  --clipboard` or the `"` prefix; off unless enabled. [Page](docs/features/clipboard.md).
- **Quick notes** (16): one pad of plain text on `alpheus-launch --notes`. [Page](docs/features/notes.md).
- **Timer** (16): a countdown, Pomodoro and stopwatch chip in the bar with a popup and an
  `alpheus-launch --timer` verb. [Page](docs/features/timer.md).
- **Resources popup** (16): a click on the resources module shows each figure with a graph of its
  last 60 samples; the right click now runs `[actions] resources`. [Page](docs/features/resources.md).
- **Event hooks** (16): `[hooks]` runs a command of your own when the theme mode, network, VPN,
  battery, privacy and other states change. [Page](docs/features/hooks.md).
- **VPN in the quick panel** (16): a VPN row and detail to bring a profile up or down; alpheus never
  handles a VPN secret. [Page](docs/features/quick-settings.md).
- **Small features** (15): a launcher calculator, timed do-not-disturb, notification rules, battery
  alerts, more resources items (`net`, `disk`, `gpu`) and a do-not-disturb duration detail in the quick
  panel. [Quick settings](docs/features/quick-settings.md), [notifications](docs/features/notifications.md),
  [launcher](docs/features/launcher.md), [resources](docs/features/resources.md).
- **Launcher 2** (15): `?` web search, `:` emoji and `$` shell-line prefixes, and an
  `alpheus-launch --windows` switcher. [Page](docs/features/launcher.md).
- **UI refresh** (15): six more theme presets (15 in all), a rail and a Home dashboard in the control
  center, and a calmer bar with an icon and a figure per module. [Themes](docs/features/themes.md),
  [control center](docs/features/control-center.md).
- **Displays through the output protocol** (3): the Displays tab and screen profiles are driven by
  the daemon's `zwlr_output_manager_v1` support, with a 15 s trial and profiles on hotplug, under
  every compositor that has the protocol. [Page](docs/features/displays.md).

#### Changed

- **glibc's mmap threshold pinned** (25): the daemon sets `M_MMAP_THRESHOLD` to 128 KiB at start, so a
  large block (a capture's frame) is unmapped when freed instead of staying in an arena; the launcher
  keeps 56 to 148 KB less after closing, and a user's `GLIBC_TUNABLES` threshold is overridden.
  [Decision](docs/decisions.md#large-blocks-are-always-mapped-on-their-own).
- **smithay-client-toolkit 0.21** (24): the Wayland toolkit moves from 0.20; memory, binary size and
  wake-ups are unchanged. [Measurements](docs/measurements.md).
- **cosmic-text 0.19** (24): the bar's text library moves from 0.12 to 0.19, so the
  `rustybuzz` "unmaintained" advisory leaves the tree (`ttf-parser`'s stays, through `fontdb`); the
  daemon starts about 0.6 MB lighter and its binary grows by 280 KiB. [Measurements](docs/measurements.md).
- **Failed units, instant icon** (24): `[failed] subscribe` now defaults to `true`, so a failed unit
  shows at once; the cost lands on systemd and dbus-daemon, a signal per unit change. Set it to
  `false` to read the count on triggers only. [Page](docs/features/failed.md).
- **Control center session actions** (24): the Power tab's Lock, Log out, Reboot and Power off run
  `[quick]`'s commands from `bar.toml` (the bar's own, neutral defaults), no longer `hyprlock` and
  `wm-set exit`; an empty command hides the button. [Page](docs/features/control-center.md).
- **Open-source cleanup** (22-23): the daemon's code is organised in one folder per feature, a house
  standard ([docs/STYLE.md](docs/STYLE.md)) governs code comments and tests, and the documentation
  was rewritten: a page per feature, a tour, an architecture overview, the settled
  [decisions](docs/decisions.md), the configuration reference and the [measurements](docs/measurements.md).
  Behaviour is unchanged.
- The right click on the resources module runs `[actions] resources`; the left click opens the popup.
- **Log lines are fixed words** (24): a failed start of a command logs the entry's word and the error's
  kind (`not found`, `permission denied`, `io`), never the program, the argv or the OS message; the
  quick panel, the power menu, the resources popup and the module clicks follow it, as do the lock,
  the theme and Shield watches, the launcher's socket, the buffers, the media popup and player
  lines (no track, artist or player name) and the source threads. A source
  thread that panics logs `source down: panic` and no payload. A guardrail reads the whole daemon for
  it ([decisions](docs/decisions.md), "Logs carry fixed words and numbers only").

#### Fixed

- **System-bus signals addressed to the bar are dropped** (25): a signal with a destination reaches
  a client whatever its match rules say, and the bus's default policy lets any local user send one,
  so another user could forge a Bluetooth removal or a wake and make the bar re-read every
  service. Only a broadcast, which a sender-filtered rule matched, is heard now, as on the session
  bus. [Decision](docs/decisions.md#a-system-bus-signal-is-heard-only-when-it-is-a-broadcast).
- **A Bluetooth removal is confirmed** (25): the quick panel reads a device again when BlueZ says it
  left, and drops it only when it is really gone, so a forged or stray signal no longer hides a
  device or ends a pairing. [Decision](docs/decisions.md#a-bluetooth-removal-is-confirmed-by-a-read).

### 2026-10

#### Added

- **Quick settings, Bluetooth** (23): a Bluetooth row and detail to power the adapter, connect, pair
  (with passkey) and forget devices, and a headset profile switch. [Page](docs/features/quick-settings.md).
- **Privacy indicators** (20): `󰍬`, `󰄀` and `󰍹` when the microphone, a camera or the screen is
  captured, with the apps in a popup; a camera held outside PipeWire is seen too. The two parts cost
  −80 to +116 KB and −236 to +100 KB at start over the build before each. [Page](docs/features/privacy.md).
- **Quick settings, Wi-Fi** (13): a Wi-Fi row and a detail listing networks, connecting to saved, open
  and new WPA-personal ones. [Page](docs/features/quick-settings.md).
- **Mango and Sway backends** (13): the bar follows workspaces, the window title and the launcher's
  window list under Mango and Sway as under Hyprland and niri. [Compositors](docs/compositors.md).
- **Power button** (13): a `⏻` at the right end of the bar opens a Lock, Log out, Reboot and Power off
  menu; reboot and power off ask first. [Page](docs/features/power.md).
- **Quick settings** (11): a panel under the volume, network or Bluetooth module (or
  `alpheus-launch --quick`) with volume, brightness, microphone, do-not-disturb, power profile, keep
  awake, night light and session buttons. [Page](docs/features/quick-settings.md).
- **Launcher command sources** (10): `[[sources]]` in `launcher.toml` adds entries from your own
  commands to Mod+Space, and `alpheus-launch --dmenu --visible N` limits a menu's first rows.
  [Page](docs/features/launcher.md).
- **Notifications** (9): alpheus's own notification server with bubbles, a bell, a history panel and
  do-not-disturb. Linking it in cost +122 to +248 KB at start. [Page](docs/features/notifications.md).
- **On-screen display** (9): a pill that shows a volume, microphone or brightness change for 1.3 s.
  Linking it in cost −28 to +172 KB at start (within noise). [Page](docs/features/osd.md).
- **Media** (9): what is playing in the bar, and a popup to control the player. Linking it in cost
  −52 to +32 KB at start (within noise). [Page](docs/features/media.md).
- **Bar shapes** (8): `islands`, `powerline`, `floating`, `underline` and `translucent` styles next to
  `flat`. [Page](docs/features/themes.md).
- **Themes, colours** (7): 9 presets in dark and light, the wallpaper's colours, `theme.toml`, hot
  reload and module colours. [Page](docs/features/themes.md).
- **System tray and calendar** (7): status icons of running applications with their menus, and a
  month calendar under the clock. [Tray](docs/features/tray.md), [calendar](docs/features/calendar.md).
- **Launcher** (5): a centred box for apps, windows and `$PATH` commands, with frecency ranking, and
  `alpheus-launch` with a dmenu mode. [Page](docs/features/launcher.md).
- **Sound, network, Bluetooth, battery and resources modules** (5): the bar's system modules, fed by
  one `pw-dump` child, one read-only D-Bus connection and `/proc` and `/sys`. [Page](docs/features/bar.md).
- **The bar** (4): a layer-shell bar with workspaces, window title and clock on every output, under
  Hyprland and niri. Startup measured at about 12 MB PSS and no wake-up at rest. [Page](docs/features/bar.md).
- **Control center** (3): the terminal program (`alpheus`) with tabs for sound, network, Bluetooth,
  power, displays and more. [Page](docs/features/control-center.md).
