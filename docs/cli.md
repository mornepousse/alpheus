# Command lines

alpheus ships three programs. This page lists every option and exit code, as
read from their parsers.

## `alpheus` (the control center)

```
alpheus [--terminal] [--tab <name>] [--page <page>] [--preset <slug> | --tool <name>]
alpheus [--tab=<name>]
alpheus --tab diagnostics --preset <slug>
alpheus --tool network
```

Opens the control center on the Home tab unless told otherwise. **Which version runs** depends on
the terminal, never on the environment: when standard input and standard output are both a TTY
**and** the process has a controlling terminal (`/dev/tty` opens: a terminal, or an SSH session,
whatever `WAYLAND_DISPLAY` says), the control center runs in it; otherwise (started from a
compositor binding) it asks the daemon for its **managed window** (the `center` request, see
`alpheus-launch --center`) and exits 0 once the daemon answered. The second condition matters for a
compositor started from a VT: its bound children inherit the VT as standard input and output but,
on the compositors that run binds in a new session (sway, Mango, Hyprland), have no controlling
terminal. `--terminal` forces the control center to run here without a TTY.

Without a daemon (no socket, or one that does not know the verb) `alpheus` replaces itself (`exec`)
by the terminal of `launcher.toml`'s `terminal` running `alpheus --terminal` with the same options,
so the control center still opens; a daemon that did not answer in time is not retried (it may have
opened the window): `alpheus: the daemon did not open the control center` on standard error and
exit code 1.

`--tool <mixer|network|bluetooth|connections>` runs that tool in the window at once, on its tab; it cannot go
with `--preset`. `--managed <token>` is internal: the daemon passes the token of the window it
started, and only a process started with it serves the window's control socket. Without a terminal
(no TTY and no `--terminal`) it is refused: `alpheus: --managed needs a terminal`, exit code 1.

`<name>` is one of `home`, `sound`, `network`, `bluetooth`, `power`,
`displays`, `appearance`, `diagnostics`, `settings` (`theme` is accepted for `appearance`,
`diag` for `diagnostics`, `prefs` and `preferences` for `settings`; case is ignored). The tabs are also reached with
`1` to `9` once open. `--page <bar|launcher|notifications|automations>` (only with `--tab settings`; `--tab settings/<page>` is the same) opens the Settings tab on that page; an unknown page is refused (exit 2). `--preset <slug>` (`errors`, `usb`, `suspend`, `oom`, `thermal`, `network`,
`live`, `service`; only with `--tab diagnostics`) opens the Diagnostics tab on that journal view, as the
Tools menu's Diagnostics entries do.

There is no `--help`; the usage appears in the error text.

### The settings verbs

The control center talks to the daemon's socket (`$XDG_RUNTIME_DIR/alpheus-launcher.sock`) with
line-based verbs, none of them reachable from `alpheus-launch`: `settings` (every settable key with its
origin, value and the file's masked value), `settings check <key> <len>` and `settings set <key> <len>`
(the value follows as one line of TOML; `check` says whether it passes and whether the daemon would
restart), `settings reset <key>`, `settings reset-page <page>`, `settings check-reset <key>`, `settings check-reset-page <page>`, `settings apps` (the apps of the
notification history, newest first, at most 32) and `settings toml <page>` (a page's saved lines).
An older daemon refuses them and the control center says it is older than itself. See
[features/settings.md](features/settings.md).

| Exit code | Meaning |
|---|---|
| 0 | ended with `q`, or stopped cleanly by SIGTERM/SIGHUP |
| 1 | a terminal I/O error, the daemon that did not open the window, or `--managed` without a terminal |
| 128 + signal | a stop signal the loop did not honour within 0.3 s (e.g. a closed terminal) |
| 2 | an unknown option, a missing `--tab`, `--preset`, `--tool` or `--managed` value, an unknown tab, preset or tool name, a bad token, a preset without `--tab diagnostics`, or `--tool` with `--preset` (message on standard error) |

Configuration: `~/.config/alpheus/config.toml`, see the
[configuration reference](configuration.md).

## `alpheus-demon` (the bar and everything resident)

```
alpheus-demon
```

Takes **no arguments** (any argument is ignored). Start it once per session
from the compositor's autostart or a systemd user unit; it needs a Wayland
session with layer-shell (`WAYLAND_DISPLAY` set).

- **One instance.** It takes an exclusive `flock` on
  `$XDG_RUNTIME_DIR/alpheus-demon.lock`, held as long as it lives; a second
  daemon logs `alpheus-demon is already running (pid N)` and exits 1. The
  kernel drops the lock if the daemon dies, so nothing stale is left.
- **Socket.** The launcher's socket is
  `$XDG_RUNTIME_DIR/alpheus-launcher.sock` (mode 0600, and the daemon refuses any peer whose uid is not its own), which
  `alpheus-launch` talks to. The control center speaks it too, with verbs `alpheus-launch` does not
  offer: `battery`, `battery full|keep`, `night-light`, `night-light auto|on|off`, `shield devices`,
  `shield allow <id>` and `portal login`. The replies are `battery`, `night-light`
  and `shield-devices`, each `<kind> <len>` then the body (8 KiB at most). `night-light` answers
  `off`, or `auto`, `on-until HH:MM` or `off-until HH:MM` then `in-use yes|no`, from memory and the clock;
  `night-light auto|on|off` answers done, or an error while there is no light or it is in use. A daemon older than the
  control center refuses them as unknown, and the control center says so. `shield devices` answers the
  state or the first 32 blocked devices; `shield allow <id>` runs the picker's allow for an id of the
  last listing, else `no such blocked device` (see [shield.md](features/shield.md)).
- **Signals.** SIGTERM, SIGHUP and SIGINT stop it: the loop ends normally
  (a waiting `--dmenu` gets "cancelled"), and if it does not finish within a
  grace period (1 second; 3 seconds while alpheus records, so the recorder gets SIGINT and up to
  2 s to finish its file) the process exits with 128 + the signal number.
- **Logs.** One line per event on standard error, prefixed `alpheus-demon:`
  (under systemd: `journalctl --user -u <your unit>`). Configuration
  warnings and the detected compositor are logged at start.
- **Configuration** is read once at start for `bar.toml`; "Reload the bar" in
  the Tools menu (or a restart of the daemon) applies it. Theme files reload live and `launcher.toml` is read at each
  open (see the [configuration reference](configuration.md)).
- **Exit code.** 0 after a clean stop, and also when the compositor ends
  the session (broken pipe or connection reset on the Wayland socket); 1
  when it cannot start (already running, no Wayland session, unusable fonts
  or signals) or when its event loop fails for any other reason, so that a
  supervisor knows to relaunch it; 128 + signal number when a stop signal
  is not honoured within the grace period.

## `alpheus-launch` (scripting bridge to the daemon)

```
alpheus-launch [--toggle | --close
               | --dmenu [-p|--prompt TEXT] [--index] [--password] [--visible N] [--columns]
               | --dnd on|off|toggle [--for DURATION | --until HH:MM]
               | --clear-notifications
               | --failed-refresh
               | --osd brightness
               | --osd show [--icon GLYPH] (--level 0..100 | --label TEXT [--word WORD])
               | --custom ID (--text TEXT | --icon GLYPH | --clear) [--hue NAME] [--tooltip TEXT] [--ttl SECS]
               | --bar toggle|show|hide
               | --quick [sound|wifi|bluetooth|vpn|shield|dnd|battery]
               | --popup <module>
               | --center [TAB] [--preset SLUG | --tool NAME]
               | --calc | --windows | --notes | --notes-append TEXT|- [--tag TAG]
               | --timer start DURATION|pomodoro|stopwatch|pause|resume|toggle|stop|skip|popup
               | --timer shutdown DURATION | --timer shutdown-cancel
               | --shield on|off|toggle|status|allow
               | --capture full|area|area-save|pick|annotate|ocr|record|record-area|stop
               | --clipboard | --clipboard-clear
               | --tools | --binds
               | --kill
               | --power
               | --wallpaper next
               | -h|--help]
```

It sends one request to `$XDG_RUNTIME_DIR/alpheus-launcher.sock` and waits
for the answer: no Wayland, no fonts. Exactly one verb is allowed; with none,
`--toggle` is assumed. `--prompt` and `--visible` may be given once.

| Verb | Effect |
|---|---|
| `--toggle` (default) | open the launcher, or close it if it is open |
| `--close` | close the launcher |
| `--dmenu` | read lines on standard input, show them in the launcher, print the chosen one on standard output (a `fuzzel --dmenu` replacement) |
| `--dnd on\|off\|toggle` | set the notifications module's do-not-disturb, kept across restarts in `$XDG_STATE_HOME/alpheus/dnd`; `--dnd on --for 30m` (`2h`, `1h30m`; 1 minute to 24 hours) or `--dnd on --until 22:30` (local time, tomorrow if already past) ends it by itself: one timer, armed only while it runs, and a restarted daemon keeps the end or turns it off if it passed; `off` and `toggle` cancel it; an older daemon exits 3. An alpheus older than this feature reads any state file as plain on, so a rollback keeps do-not-disturb on (untimed) until you toggle it |
| `--clear-notifications` | empty the notification history |
| `--failed-refresh` | read the failed-unit counts again now (the system manager's through the D-Bus thread, the user manager's on the loop), whatever `[failed] subscribe` says; the control center sends it itself after a unit action and when the Diagnostics tab shows |
| `--osd brightness` | show the laptop backlight's level in the OSD (read once, never changed) |
| `--osd show` | show a script's own [pill in the OSD](features/osd.md#a-scripts-pill), in one of two forms: `--icon X --level 0..100` (a bar and a percentage) or `--icon X --label TEXT [--word WORD]` (a label and a word on the right). `--icon` is optional, one character; `--label` is non-empty, at most 128 bytes; `--word` at most 32 bytes (`off`, in any case, dims the icon); no control character in any of them. `--level` with `--label` or `--word` is bad usage, as is one of these four options without `--osd show` or given twice; each also takes `--name=value`. Shown whatever `[osd] kinds` lists; nothing shows without the `osd` module (exit 0); an older daemon exits 3 |
| `--custom ID` | update or clear a declared `[[custom]]` slot of the opt-in `custom` [bar module](features/bar.md#the-modules-described-here): `--text TEXT` (1 to 64 bytes) and/or `--icon GLYPH` (one printable character), with optional `--hue blue\|cyan\|green\|yellow\|orange\|purple\|error\|muted`, `--tooltip TEXT` (at most 256 bytes) and `--ttl SECS` (1 to 86400), or `--clear` alone. Each value option also accepts `--name=value`; no control character is allowed. Exits 0 when applied or when `custom` is not in `modules`; exits 2 when `custom` is enabled and `ID` is not declared in `[[custom]]`; an older daemon exits 3 |
| `--bar toggle\|show\|hide` | hide or show every bar surface on demand: hiding destroys the bar layer surfaces (releasing their exclusive zones, any open bar popup, any hover tooltip timer and the oversized SHM pool) while keeping the daemon, its sources, the launcher, notifications, OSD and notepad running; showing places the bar back on every connected output (including hot-plugged ones) with live state; idempotent when already in that state; exit 0, or 3 on an older daemon |
| `--quick [sound\|wifi\|bluetooth\|vpn\|shield\|dnd\|battery]` | open or close the quick settings panel on the focused output; the word opens it on its section (`sound`: the Volume row; `wifi`, `vpn`, `bluetooth`, `shield`, `dnd`: that detail, open at once; `battery`: the Battery row; a word whose row is not shown opens the first row; exit 0 also without the `quick` module); a `--quick` less than 250 ms after the one that opened the panel is ignored |
| `--center [TAB] [--preset SLUG \| --tool NAME]` | ask the daemon for the control center's managed terminal window: started, focused or closed by the daemon, on `TAB` (a word of `a-z`, `0-9` and `-`, 1 to 24 bytes; the wire is `center[ <tab>[ preset=<slug>\| tool=<name>]]`). `--preset` (a Diagnostics preset) and `--tool` (a tool to run) each take one such word, go only with `--center` and a tab, and not together; `alpheus` checks their meaning. Exit 3 when the daemon is not running or too old to know `center` |
| `--popup <module>` | open a bar module's popup from a key, as its left click does on the focused output (your `[bindings]` left button first, else the module's popup, else its control center tab); the words are `media`, `privacy`, `shield`, `volume`, `network`, `bluetooth`, `battery`, `resources`, `notifications`, `timer`, `clock` and `power`; the keyboard is taken without a grab; exit 2 with `the <module> module is not on the bar` when the module is not in `modules` or has no cell on that bar; a `--popup` less than 250 ms after the one that opened the popup is ignored |
| `--calc` | open the launcher in calculator mode: closed, it opens; open, in whatever mode (apps box or script menu), it closes, as `--toggle` does; a `--calc` less than 250 ms after the one that opened it is ignored |
| `--windows` | open the window switcher with the previous window selected; a second `--windows` while it is open steps to the next window; it replaces any other open launcher and cancels a waiting `--dmenu` (a password prompt included); only a `--windows` within 250 ms of the switcher's own open is ignored |
| `--notes` | open or close the quick notepad ([notes](features/notes.md)); a `--notes` less than 250 ms after the one that opened it is ignored |
| `--notes-append TEXT\|- [--tag TAG]` | append `TEXT` (or UTF-8 standard input when `-`, up to 4 KiB; optional `--tag TAG` appends `#TAG`) to the active notepad tab without opening it ([notes](features/notes.md)) |
| `--timer start <duration>\|pomodoro\|stopwatch\|pause\|resume\|toggle\|stop\|skip\|popup` | drive the focus timer: a duration is `90s`, `25m`, `1h30m` or a bare number of minutes, 1 second to 24 hours; `pause`... `skip` act on whatever runs (nothing to act on is no error); `popup` opens or closes the popup under the chip, the keyboard taken without a grab (a second within 250 ms of its own open is ignored); exit 2 without the `timer` module |
| `--timer shutdown <duration>\|shutdown-cancel` | schedule a power off that long from now (the same forms, 1 second to 24 hours), alongside any timer and replacing the shutdown pending, or cancel it: a minute before the end a critical notice says so, and a click on it cancels; at the end `[quick] poweroff` runs. An end noticed late (a laptop that woke up, a restarted bar) still warns first and powers off a minute later at the earliest ([the focus timer](features/timer.md#the-scheduled-shutdown)). Exit 2 without the `timer` module or, for `shutdown`, with `[quick] poweroff` empty; nothing to cancel is not an error |
| `--shield on\|off\|toggle\|status\|allow` | drive [Shield mode](features/shield.md); exit 2 when `[shield]` is not set, the state cannot be read, a command is already running, or `allow` is asked with the mode off or nothing to run |
| `--capture full\|area\|area-save` | take a screenshot: `full` copies the focused output, `area` lets you drag an area (release or Enter confirms; Esc, a right click or a click without a drag cancels, silently) and copies it, `area-save` saves it as `%Y%m%d-%H%M%S.png` in `[captures] dir`. The copy goes through `launcher.toml`'s `copy` (PNG on its standard input; the default `wl-copy` is given `--type image/png`). One notice per capture; a failure is critical and leaves the clipboard untouched. A copy counts only when the copy command exits 0 within 5 s. A verb sent while a capture runs is ignored. Exit 2 when the compositor has no screencopy |
| `--capture pick` | the colour picker: the focused output is frozen under a zoom lens; a left click or Enter copies the pixel's colour as text (`#RRGGBB`, or `[captures] pick_format`) through `launcher.toml`'s `copy`, run as written, and one notice gives the value; Esc or a right click cancels, silently. Exit 2 when the compositor has no screencopy |
| `--capture annotate\|ocr` | drag an area (as `area`), then hand its PNG to `[captures] annotate` or `ocr`: alpheus copies the image the annotation tool wrote back, or the text the recognizer printed, through `launcher.toml`'s `copy`, and says so. A tool closed with nothing is a silent cancel; a tool that fails is critical; neither touches the clipboard. One capture at a time: while the tool is open, other captures are ignored. Exit 2 when the tool is `[]` or the compositor has no screencopy |
| `--capture record\|record-area` | start `[captures] record` on the focused output, or on a dragged area, into `screenrecord-%Y%m%d-%H%M%S.mp4` in the videos folder; the privacy screen glyph shows while it records. One recording at a time (a second is ignored); screenshots may be taken meanwhile. Exit 2 when the tool is `[]` or the compositor has no screencopy |
| `--capture stop` | end the recording: SIGINT to the recorder alpheus started, and once it finished its file a notice `Recording saved: <file name>` (a failure is critical). Exit 2 when nothing records |
| `--capture select` | debug: run the area selector alone, nothing is captured; a second call cancels it |
| `--clipboard` | open or close the [clipboard history](features/clipboard.md) in the launcher's box; any other open launcher is replaced; a `--clipboard` less than 250 ms after the one that opened it is ignored |
| `--clipboard-clear` | forget every unpinned entry without touching the current clipboard; exit 2 when `[clipboard] enabled` is not set or the compositor offers no data-control protocol |
| `--tools` | open the Tools menu (categories, a flat search, built-in entries and `[[tools.entry]]` from `launcher.toml`), or close it; any other open launcher is replaced. A second `--tools` less than 250 ms after the one that opened it is ignored |
| `--binds` | open the compositor's key bindings alone (Tools › System › Keybindings, read from its config files, on Mango, Sway, Hyprland and niri), or close them, also when the Keybindings level was reached from the panel; any other open launcher is replaced, the Tools menu at another level included. Esc, or ← on an empty query, closes the box: there is no panel beneath. A second `--binds` less than 250 ms after the one that opened it is ignored; exit 2 with `no key bindings source for this compositor` on an undetected compositor |
| `--kill` | open the kill list (your own processes, sorted by memory at open and by CPU 300 ms later), or close it; any other open launcher is replaced. Enter asks the process to quit, Ctrl+Enter then Enter kills it. A second `--kill` less than 250 ms after the one that opened it is ignored |
| `--power` | open the ⏻ menu (lock, log out, reboot, power off, and `[[power.entry]]` rows) under the bar's right end on the focused output, or close it; works without the `power` module, exit 2 with `no power menu row is set …` when the menu has no row (no `[quick]` session command shown and no `[[power.entry]]`) |
| `--wallpaper next` | apply the next image of `[wallpaper] dir` ([the wallpaper picker](features/wallpaper.md)): `launcher.toml` is read again, the folder listed by name, and the image after the last one applied (remembered, or in memory with `remember = false`; the first when none, or when it is gone) drawn, then `then` runs. For an external timer (below). Exit 2 when `[wallpaper]` is off, the folder cannot be read or holds no image |
| `-h`, `--help` | print the usage and exit 0 |

A rotation is an external timer calling `--wallpaper next`: the daemon keeps none of its own. A
cron line, every 30 minutes (cron needs the session's `XDG_RUNTIME_DIR` to find the socket, here
the one of the user of id 1000, and the full path that `command -v alpheus-launch` prints):

```
*/30 * * * * XDG_RUNTIME_DIR=/run/user/1000 /path/to/alpheus-launch --wallpaper next
```

Or a systemd user timer, `~/.config/systemd/user/wallpaper-next.service` and `.timer` (the same
full path: a unit does not search your shell's `PATH`; the user manager sets `XDG_RUNTIME_DIR`):

```ini
# wallpaper-next.service
[Unit]
Description=Next wallpaper

[Service]
Type=oneshot
ExecStart=/path/to/alpheus-launch --wallpaper next
```

```ini
# wallpaper-next.timer
[Unit]
Description=Next wallpaper every 30 minutes

[Timer]
OnUnitActiveSec=30min
OnActiveSec=30min

[Install]
WantedBy=timers.target
```

then `systemctl --user enable --now wallpaper-next.timer`. While the daemon is not running the
verb exits 3 and nothing changes.

`--dmenu` options:

| Option | Effect |
|---|---|
| `-p`, `--prompt TEXT` | text shown before the input (also `--prompt=TEXT`) |
| `--index` | print the chosen line's position (from 0, counting empty lines as fuzzel does) instead of its text; `-1`, exit 0, for typed text matching no line, as fuzzel. Not with `--password` |
| `--password` | draw one `•` per typed character, show no list (standard input is read and ignored); the text is printed as typed, never logged nor kept in the history, and wiped from memory on close. Not with `--index` or `--visible` |
| `--visible N` | with an empty query, list only the first N non-empty lines; typing searches every line (a script's home menu: its categories first, every entry by typing). Not with `--password` |
| `--columns` | read each line as `title<TAB>description`, drawn under the title and in a card; the whole line is printed. Not in fuzzel. Not with `--password` |
| `--placeholder TEXT`, `--width N`, `--lines N` | accepted for fuzzel's sake (also as `--name=value`), checked, then ignored |

`--dmenu` waits for the person with no timeout of its own; every other verb
gives up after 2 seconds without an answer. Standard input is capped (lines
and bytes; over the cap is an error before any connection).

| Exit code | Meaning |
|---|---|
| 0 | done, or a line was chosen (`--osd`: also when there is nothing to show or the `osd` module is off; `--quick`: also without the `quick` module; `--failed-refresh`: also without the `failed` module, where nothing is read) |
| 1 | the dmenu was cancelled (Esc) |
| 2 | an error: another menu is open, bad usage, no answer, input too large, the bar restarting mid-request, the notifications module not in `bar.toml` (for `--dnd`, `--clear-notifications`) |
| 3 | `alpheus-demon` is not running (no socket), or is older than the verb or option used (it answers a verb or a word of one as unknown, or a dmenu flag it lacks: `--index`, `--password`, `--visible`, `--columns`): restart it after an upgrade (a script then falls back to another menu with the same options). The only code on which a caller should fall back to another menu |

Messages go to standard error, prefixed `alpheus-launch:`. The 250 ms rule on
`--quick`, `--popup`, `--calc`, `--windows`, `--notes`, `--timer popup`, `--clipboard`, `--tools`, `--binds`,
`--kill` and `--power` exists so that a compositor that re-fires a press bind does not close
what it just opened.

Examples:

```sh
printf 'one\ntwo\nthree\n' | alpheus-launch --dmenu -p 'Pick' || echo "cancelled or not running"
alpheus-launch --dnd toggle
alpheus-launch --quick wifi
alpheus-launch --tools; [ $? -eq 3 ] && my-menu   # fall back to a menu script only when the daemon is too old or not running
```

## `alpheus-wifi-qr` (the Wi-Fi QR card)

```
alpheus-wifi-qr [--uuid <uuid>]
```

Shows the QR code of a Wi-Fi network on a card, with its name and password, and exits: no daemon, no
socket, nothing resident. Without an argument it is the active Wi-Fi connection; `--uuid` a stored
connection, by the uuid `nmcli` lists it under (a malformed uuid is refused). The card closes on Esc,
Enter, `q`, a click, and after 2 minutes. Exit 0 when the card closed, 2 when no card could be shown
(a bad command line included). The daemon starts it from the Wi-Fi detail (`s`, or a click on `share`)
and from the Tools menu; it can be run by hand too. See [the network's extras](features/network.md).
