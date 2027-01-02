# The bar

One line per screen, with the modules you choose. This page says what it does, how to use it, how to
configure it, how it is built, which rules the tests enforce on it, and what it costs. It describes
the code as it is today. Most modules have a page of their own, linked below; the ones that do not
are described here.

## What it does

In the default `calm` style, the bar is a line of monospace characters on the theme's bar colour,
with no separator and no block, the active workspace underlined (see [Themes](themes.md) and
[Bar styles](themes.md#bar-styles)). Its spacing tells three parts apart:

- **the left:** the launcher, the workspaces and the window title, which takes the free space;
- **the moving zone:** what comes and goes (the tray, media, the timer, privacy, custom slots,
  failed units, peripheral batteries, Bluetooth, the VPN count, Shield);
- **the fixed block,** at the right edge: resources, network, volume, the laptop's battery,
  notifications, quick settings and power.

Two blank cells separate the modules of one part, three the parts. The clock is centred, and goes
back to its place in the order when the screen is too narrow for that. A module that appears in the
moving zone shortens the title and moves nothing to its right. With the default `modules` list the
fixed block never moves. A list of your own without `vpn` keeps the VPN badge in `network`, which
then grows with several VPNs (or a VPN beside the `!` mark); one without `peripherals` keeps the
devices' batteries in `battery`, which grows with them.

The values of the fixed block keep one width, under **every** style: percentages and temperature on
three digits, memory on four characters, the notification count on two cells (blank at 0), and the
network keeps the two cells of its `!` mark. The blanks follow the value, so a short one stays next
to its icon. A count above 99 reads `99+` and takes one cell more.

There is one bar per screen, and screens
plugged and unplugged are tracked live. `alpheus-launch --bar toggle|show|hide` hides or shows the
bar on every output on demand: hiding destroys the bar layer surfaces (releasing their exclusive
zones, closing any bar-anchored popup, cancelling any pending hover tooltip and shrinking the SHM
pool back to its floor) while leaving overlays such as the launcher, notification bubbles, OSD and
quick notepad working, and showing places fresh bar surfaces back on every connected output with
up-to-date state (`bar: hidden`, `bar: shown`). The bar, and the popups, panels and overlays that
hang from it:

![The alpheus bar in its default `calm` style, sample data, real font, catppuccin dark (zoomed ×2)](../images/style-calm.png)

![The tray with fictional apps, one icon's menu and the calendar (sample data, real font, default theme (catppuccin, dark), zoomed ×2; the two popups composed in one image)](../images/bar-tray.png)

![The media module and its popup, fictional players and track (sample data, real font, default theme (catppuccin, dark), zoomed ×2)](../images/bar-media.png)

![Notification bubbles, top centre, one critical (fictional notifications, real font, default theme (catppuccin, dark), zoomed ×2)](../images/notifications-bubbles.png)

![The notifications panel under the bell: the player, the history, do-not-disturb (fictional data, real font, default theme (catppuccin, dark), zoomed ×2)](../images/notifications-panel.png)

![The OSD: volume, microphone muted, brightness (fictional levels, real font, default theme (catppuccin, dark))](../images/osd.png)

![The quick settings panel: volume and output, brightness, microphone, do-not-disturb, power profile, keep-awake, night light, session buttons (fictional data, real font, default theme (catppuccin, dark), zoomed ×2)](../images/quick.png)

![The quick settings' Wi-Fi detail: the connected network, saved ones, one connecting (`…`), signal and lock marks, More… (fictional networks, real font, default theme (catppuccin, dark), zoomed ×2)](../images/quick-wifi.png)

### The modules

The default `modules` list, left to right: `launcher`, `workspaces`, `window`, `clock`, `tray`,
`media`, `timer`, `privacy`, `failed`, `peripherals`, `bluetooth`, `vpn`, `shield`, `resources`,
`network`, `volume`, `battery`, `notifications`, `osd`, `quick`, `displays`, `power` (`keyboard`
and `custom` are opt-in). A list of your own keeps your order. A module that is not in `modules` runs
nothing: its source is never started. Its code is still linked in, a one-time cost of the binary
([measurements](../measurements.md)).

| Module | What it draws | Its page |
| --- | --- | --- |
| `launcher` | an icon that opens the launcher | [the launcher](launcher.md) |
| `workspaces` | one dot per window, the active workspace on `accent_container` | below |
| `window` | the active window's app icon and title | below |
| `keyboard` | `󰌌 us`, and the bind mode when not `default`; not in the default list | [the keyboard module](keyboard.md) |
| `media` | `▶ Title` while a player plays, `⏸ Title` paused, nothing when nothing plays | [media](media.md) |
| `privacy` | one glyph per capture: microphone, camera, screen | [privacy indicators](privacy.md) |
| `shield` | `󰒘`, green, only while Shield mode is on | [Shield mode](shield.md) |
| `failed` | `󰀦 N` when systemd has failed units, nothing at 0 | [failed units](failed.md) |
| `volume` | an icon and the percentage | below |
| `network` | the link icon (and the VPN count when `vpn` is not listed) | below |
| `vpn` | the VPN count, only while a VPN is up | below |
| `bluetooth` | the connected device and its battery | below |
| `battery` | the laptop's battery (and its peripherals' when `peripherals` is not listed) | below |
| `peripherals` | the batteries of a mouse, headset, controller and the like | below |
| `quick` | `[quick] glyph` (`U+F062E`, Nerd Font "tune", by default), the quick panel's own button; `""` draws none | [quick settings](quick-settings.md) |
| `resources` | CPU, memory and temperature, each an icon and a figure | [the resources popup](resources.md) |
| `tray` | one glyph per application that registers a status icon | [the system tray](tray.md) |
| `notifications` | a bell with the unread count | [notifications](notifications.md) |
| `osd` | nothing in the bar: a pill at the bottom of the focused output | [the OSD](osd.md) |
| `quick` | nothing in the bar: the quick settings panel under a module | [quick settings](quick-settings.md) |
| `displays` | nothing in the bar: it reads the screens and applies the display profiles | [displays](displays.md) |
| `custom` | push-driven slots (`[[custom]]` + `alpheus-launch --custom <id>`); not in the default list | below |
| `timer` | the focus timer's chip, a dim `󰔛` at rest | [the focus timer](timer.md) |
| `clock` | the date and the time | below, and [the calendar](calendar.md) |
| `power` | `⏻` at the bar's end, and its menu | [the power menu](power.md) |

### The modules described here

- **The launcher button.** An icon, the first module of the default list. A left click opens or
  closes the launcher, a right click opens the Tools menu, both inside the daemon, so nothing is
  run; its tooltip reads `Launcher · right: Tools menu`.
- **Workspaces.** One dot per window in each workspace (`[workspaces] dots = false` hides the window
  dots while keeping the workspace numbers and the `!` urgent mark), an empty workspace dimmed, the
  active one on `accent_container` (or a 2 px accent underline under `calm`, `underline`, `scrim` and `veil`),
  an urgent one in `urgent`. Beyond four windows the dots are summarized with a
  `+`, and a workspace name longer than 12 cells is cut. A left click goes to that workspace, and the wheel
  moves to the next or the previous one; both go through the `[workspaces] command`, never a write to
  the compositor.
- **The active window.** The application's icon and the window's title. The module is elastic: it
  takes the free space, so the modules on its right stay right-aligned. With no active window it
  draws nothing at all (no empty `· ·`), and the free space stays where the module sits in the
  configured order. The title is dropped when fewer than 8 cells are left for it.
- **Volume.** An icon by the level (low below 34 %, medium below 67 %, high above) and the
  percentage; muted, the crossed speaker and `—` in the percentage's four cells, both dim, so that
  muting moves nothing. `[volume] compact = true` draws the glyph alone (no percentage and no
  `—`). The wheel changes the level by
  5 %, never above 100 %. With the `quick` module a left click opens the quick panel on its Volume
  row; without it, the control center's Sound tab. A right click opens the Sound tab, a middle click
  mutes, with or without `quick`.
- **Network.** The link icon (one Wi-Fi glyph, the wired one, or a VPN-only link's), a dim glyph when
  the link is offline, and `!` in the error colour when connectivity is limited. Without `vpn` in
  `modules`, a VPN that is up adds its glyph here, with the count from two VPNs on. A left click opens the quick panel on the Wi-Fi
  detail at once (its list reads `…` until NetworkManager's state arrives), a right click (or the
  left one without `quick`) the control center's Network tab.
- **VPN (`vpn`).** The VPN glyph in the accent, with the count from two VPNs on; nothing with no VPN
  up. Listed, it takes the badge out of `network`. With `quick`, a left click opens the quick panel
  on the Wi-Fi detail, as the network module does.
- **Bluetooth.** The connected device, cut to fit, with its battery when the device reports one and
  `+N` when more than one is connected; the plain glyph, dim, with nothing connected, and nothing at
  all with no adapter or the adapter powered off. `[bluetooth] compact = true` draws only the
  connected glyph (adding the battery percentage only below 25 %). A left click opens the quick panel on the Bluetooth
  detail, a right click (or the left one without `quick`) the control center's Bluetooth tab.
- **Battery and peripherals.** An icon and the percentage for the laptop's battery (`battery`) and
  for each peripheral that reports one (`peripherals`, under the `[battery] peripherals` and
  `coarse` rules). A list without `peripherals` draws them in `battery`, as before; `peripherals`
  alone starts the same source. A percentage is
  in `warn` below 20 % and `error` below 10 %, both fixed; the separate `[battery] warn` list sends
  the low-battery notifications (see [notifications](notifications.md)). With `quick`, a left click
  opens the quick panel on its Battery row; without it, the control center's Power tab. A right
  click opens the Power tab. The tooltip adds the laptop's power rate and time left, from the
  `EnergyRate`, `TimeToEmpty` and `TimeToFull` that UPower's `GetAll` of its display device already
  answers: no extra call. A rate of 0.05 W or less and a time under a minute are left out, and so
  is what UPower does not give.
- **The clock.** The date, muted, then the time in bold accent (`[clock] date` and `format`, both
  strftime). By default (`[clock] center = true`) the clock is centred on the bar on any style when
  space permits, trimming the window title before it. A left click opens the month's calendar under it.
- **Custom slots (`custom`).** Opt-in, push-only slots declared under `[[custom]]` in `bar.toml`
  (at most 8) and updated by external scripts with `alpheus-launch --custom <id> …` (never polled by
  the daemon: zero threads and zero wake-ups at rest). Active slots draw in `bar.toml` order,
  separated by two spaces, with an optional theme hue (`blue`, `cyan`, `green`, `yellow`, `orange`,
  `purple`, `error`, `muted`), hover tooltip, per-slot click commands (`left`, `middle`, `right`,
  `wheel_up`, `wheel_down`), and optional `ttl` expiry (one deadline timer armed only while a timed
  slot is active). An empty or cleared slot draws nothing and takes no separator. Logs stay fixed
  words (`custom: updated`, `custom: cleared`, `custom: expired`): pushed text, tooltips and unknown
  ids are never logged.

A module that is waiting for its first reading draws nothing; a source that is down shows its icon
and then `–`.

### On a narrow screen

Modules disappear in a fixed order until the bar fits: the resources, custom slots, the tray, the
peripheral batteries, media, the window
title, the keyboard layout, then Bluetooth, the VPN count, the network, the volume, the battery, the quick button, the launcher button, the timer chip, the
failed-units count, the Shield glyph, the privacy indicators, and last the power button. The
workspaces, the clock and the notification bell always stay.

The `calm` style keeps its fixed block whole as long as it can: everything else that may go leaves
first, in the order above, then the block's own modules, the resources first.

## Using it

**Clicks.** One rule for every module; the left click is the module's popup where it has one, else
its tab, the right click is its tab, and your own `[bindings]` win over all of it.

| Module | Left | Right | Middle |
|---|---|---|---|
| `quick` | the whole quick panel, first row selected | the control center, as it opens | nothing |
| volume | the panel on the Volume row (with `quick`); else the Sound tab | Sound tab | **mute**, with or without `quick` |
| network | the panel on the Wi-Fi detail (with `quick`); else the Network tab | Network tab | nothing |
| Bluetooth | the panel on the Bluetooth detail (with `quick`); else the Bluetooth tab | Bluetooth tab | nothing |
| vpn | the panel on the Wi-Fi detail (with `quick`); else nothing | nothing | nothing |
| Shield | the panel on the Shield detail (with `quick`); else the Network tab | Network tab | nothing |
| battery, peripherals | the panel on the Battery row (with `quick`); else the Power tab | Power tab | nothing |
| failed | Diagnostics tab | Diagnostics tab | nothing |
| resources | its popup | `[actions] resources` (btop) | nothing |
| media, privacy, timer, clock, bell, power | their popup | nothing | play/pause, the microphone's mute, the timer's pause, do-not-disturb |

The right click never mutes (it used to without `quick`: mute is on the middle button now).
"Tab" is the managed window, or `[actions] open_tab` when set (`{tab}` is `home` for the `quick`
button's right click). The wheel changes the volume on the volume module, the track on media, and
the workspace on the workspaces. Each module's page has its own table.

**Your own bindings.** `[bindings.<module>]` in `bar.toml` changes what one button of one module
does: `left`, `middle`, `right`, `wheel_up` and `wheel_down`, each either an argument list run as
written (`{tab}`, the module's control center tab, and `{output}`, the bar's connector, replaced in
it) or a verb: `none` (the button does nothing), `popup` (the module's own popup), `quick` (the
quick panel), `open_tab` (`[actions] open_tab` with the module's tab), `launcher`, `dnd` and `mute`
(the default output's mute). A button left out keeps the behaviour above. The window, and the clock
with `[clock] calendar = false`, have no click of their own: a binding gives them a zone that does
only what is bound. The workspaces and the tray take no binding. A wheel bound to `popup`, `quick`
or `launcher` toggles it once per notch: a second notch closes what the first opened. A bound
command runs as written. alpheus refuses a best-effort list of sleep commands: an argv naming
`suspend`, `hibernate`, `hybrid-sleep`, `rtcwake` or `zzz` as a whole word, in any case
(`HybridSleep` included), or `systemctl sleep` and `loginctl sleep`, an option between them
included; `systemd-inhibit`'s `--what`, `--who` and `--why` are not read, so a keep-awake
`systemd-inhibit --what=handle-suspend-key …` is accepted. The list is no sandbox: what any other
command does, a script of the user's own included, is the user's choice.

**Tooltips.** Resting the pointer half a second on a module shows one line saying what its glyphs
mean, on the tray's own hover timer and popup; the line goes when the pointer leaves. `tooltips =
false` at the top of `bar.toml` turns every tooltip off, the tray's included. The line ends with
what the module's right click, middle click and wheel do, in the words of the click table above
and following your `[bindings]` (`right: your command`, `none` leaves the button out):
`Volume 40 % · right: Sound tab · middle: mute · wheel: volume`. The left click, the module's own
action, is not named.

| Module | Its tooltip |
|---|---|
| clock | The full date: `Friday 27 November 2026` |
| volume | `Volume 40 %`, or `Volume muted (40 %)` |
| network | The link's kind (`Wi-Fi`, `Ethernet`, `VPN`), how many VPNs (without the `vpn` module), `limited connectivity` or, behind a captive portal, `login needed` (see [the network's extras](network.md)); `Offline` |
| vpn | `1 VPN`, `2 VPNs` |
| Bluetooth | The first device's whole name, its battery, how many more; `Bluetooth on, nothing connected` |
| battery | `Battery 82 %, discharging, 12.4 W, 3h 20m` (the power rate and the time to empty, or to full while charging), then each peripheral the bar draws by its kind (`Mouse 40 %`) |
| resources | Each figure of `[resources] show` spelled out (`CPU 12 %`, `Memory 6.1 GiB`, …) |
| window | The focused window's whole title |
| `failed` | `3 failed units (system 2, user 1)` |
| notifications | The unread count, exact, and `do not disturb` |
| media | `Playing` or `Paused`, never the track |
| privacy | `Capture in progress` while a glyph shows, never which app |
| Shield | `Shield mode on` |
| timer | `Focus timer`, then `running`, `paused`, `done` or `power off soon`: never the time, which would freeze beside the chip |

A feed that is down reads `<Module> unavailable`. Launcher, workspaces and power have none (the
workspaces' wheel switches workspace, which the moving dot shows). A tooltip tells only what the bar already draws: never a network's
name (the bar never draws the SSID, so the tooltip does not either), a sink's or source's label, a
peripheral's own name or a window's program. The window title and the Bluetooth name are drawn cut
on the bar, so their tooltip shows them whole (cleaned of control characters, 256 characters at
most).

**From a script or a key bind.** `alpheus-launch` drives the launcher, the notepad, the clipboard
history, the Tools menu, do-not-disturb, the notification history, the OSD, the quick panel, the
focus timer, Shield mode, the window switcher, the calculator, the power menu and the failed-units
refresh. Every verb, option and exit code is in [`docs/cli.md`](../cli.md). alpheus sets no key bind
itself.

**Known limits.**

- Right-to-left titles (Arabic, Hebrew) are drawn in logical order, not reordered.
- A shown tooltip is a snapshot: its text is taken when it shows and is never refreshed (the volume
  changed under it reads the old level until the next hover). It closes when its module's cells
  move or go (a wider volume figure, a new window title).
- On Hyprland (any version; hyprwm/Hyprland#15729, fixed upstream in 0.56.2) the bar's keyboard
  interactivity stays `None` while a menu or the calendar holds a grab, which is detected from its
  `hyprland_*` globals. Everywhere else the bar goes `Exclusive` for the grab, because sway and niri
  give a grabbing popup no keyboard otherwise, while Hyprland hands it the keyboard itself and,
  before 0.56.2, an `Exclusive` layer surface swallowed its own popups' clicks, so each click inside
  a menu read as a click outside and closed it. The calendar, the power menu, the media popup and
  the resources popup point back here.

## Configuration

`modules`, `height`, `[font]`, `[clock]` and `[resources]` `show` and `disk_mounts` are also settable from the control center (Settings › Bar): the height and the font are applied in place on every output, the clock formats at the next tick, and a change of `modules` or `resources.show` that starts or stops a source restarts the daemon after a confirmation. A hand edit of `bar.toml` still needs a restart. See [settings.md](settings.md).

`bar.toml` in alpheus's configuration directory, read once at start, so a change takes effect when
`alpheus-demon` restarts. Every key is in [`docs/configuration.md`](../configuration.md), which
lists every key and its default from `config.rs`: `modules` decides which modules exist and in which
order, and each module has its own table there ([`[clock]`](../configuration.md#clock),
[`[workspaces]`](../configuration.md#workspaces), [`[battery]`](../configuration.md#battery),
[`[resources]`](../configuration.md#resources), and so on). An unknown module name, like any other
invalid key, makes the whole file fall back to its defaults with one warning in the log.

```toml
# ~/.config/alpheus/bar.toml
modules = ["launcher", "workspaces", "window", "volume", "clock"]

[bindings.volume]
right = ["pavucontrol"]          # run as written, never through a shell
wheel_up = "none"                # a verb: none, popup, quick, open_tab, launcher, dnd, mute

[bindings.clock]
middle = ["foot", "-e", "calcurse"]
```

A binding's errors (an empty list, a blank program, a sleep word, a verb whose popup, tab or module
is missing) give the line, never the command, and make the file fall back to its defaults like any other.

### When a file is wrong

An invalid `bar.toml` is said once on screen, not only in the log: when alpheus's own notification
server first holds the name, one bubble says `bar.toml ignored, defaults in use` with the first
error and its line (`unknown field `modles`, line 4`), without the list of every valid key, then
`Fix it, then Reload the bar (Tools)`. A `[voice]` section left from the removed voice feature is
the one error that keeps the file: the bubble's title is then `bar.toml: a section is ignored`, its
body `the voice feature was removed: delete the [voice] section, line N`. A quoted
value is shown as `"…"`, in the bubble and the log alike. Under another notification server (mako,
dunst) only the log has it.

A configured font (`[font] family`) that is not installed is said the same way, once at start:
`Font not found, icons may be blank`, with the family's name, then
`Install it, then Reload the bar (Tools)`. Another monospace font is used meanwhile. A missing
fallback font is only logged.

A click whose command could not start (a `[bindings]` command, `actions.resources`, a workspace
command, `wpctl` for the volume) is said in one bubble, `Could not start the command of this click`,
with the module, the button and the reason (`resources · right click: not found`), never the
command. It is said once per module and button: the same click failing again says nothing until it
has started once.

A control center whose terminal (`terminal` in `launcher.toml`, `foot` by default) is not found is
said in one bubble, `Control center: no terminal to open it in`, `foot not found`: the program's
file name, never its directories. It is said once until a terminal has started, and under another
notification server only the log has it.

The colours and the bar's shape are in `theme.toml` ([Themes](themes.md)), and the launcher's own
settings in `launcher.toml` ([the launcher](launcher.md)).

## How it is built

The daemon is one event loop (calloop) on one thread. Sources on threads of their own feed one `Mail`
channel; the state is applied, then the grid is derived, then the painter draws. The map of the
modules and the walk through one event are in [`docs/ARCHITECTURE.md`](../ARCHITECTURE.md) and
[`docs/tour.md`](../tour.md); the files that carry the bar itself are:

- `wayland/app/mod.rs`: one layer-shell surface per screen (the `Top` layer, anchored at the top, with an
  exclusive zone), tracked live, and a pointer for the clicks and the wheel. Nothing else is asked of
  the compositor, and a screen is redrawn only when its grid changes.
- `state.rs`: the bar's pure state — what the sources have said, and nothing else.
- `state/modules/table.rs`: every per-module fact, one row per module (its block, its hue, the control center tab
  of its click, its segment function, its popup, and the sources it needs).
- `layout/segments/`: the segments of the system modules, each returning nothing when it has nothing to
  show. The whole segment is one click zone, except the tray's, which has one per icon.
- `layout/bar.rs`: from the state to a screen's grid — the segments laid out left to right in the
  configured order, the elastic window module, the narrow-screen removal order, and the blocks of the
  block styles. A segment with no click zone of its own (the window, the clock without the calendar)
  gets a `Passive` one when a button of its module is bound, or when the module has a tooltip and
  `tooltips` is on (`wants_zone`).
- `input/actions/`: a click or a wheel turn turned into what it does (`button.rs` and `wheel.rs` beside it name
  the buttons and count the notches). `bound` (`bound.rs`) reads the button's
  binding first; `wayland/app/mod.rs`'s `click` runs its argv through the executor, toggles its popup under
  the zone, toggles the launcher (the launcher button's press rule) or do-not-disturb, or does
  nothing, and only an unbound button goes on to the defaults (`command`, `ModulePopup::of`). The clicks the
  daemon answers itself, with no command, are `direct.rs`; what a click at a position reaches is `click.rs`, and
  `run.rs` starts a command.
- `shell/popup/mod.rs`: the bar's popups, each an `xdg_popup` attached to the bar's own layer surface and placed
  under the cells it hangs from, drawn as rows of cells into a pool of its own. One at a time, and
  everything is dropped whole on close.
- `startup/run/mod.rs`: assembling the daemon — the signals, the single-instance lock, the settings, the
  fonts, Wayland, the loop, and only the sources the modules need.

**What the bar reads, and what it writes.**

- **The compositor is only read**: Hyprland's and niri's event streams, Sway's i3 IPC, Mango's watch
  sockets. Switching workspace goes through the configurable command, and the only other writes are
  an output configuration ([displays](displays.md)) and the clipboard's own selection for a re-copy
  ([clipboard](clipboard.md)); alpheus never touches output power management.
- **Sound** comes from one `pw-dump` child, the only command the daemon keeps running. When it
  exits or is missing, the module shows `–` and it is started again after 1 s, then twice as long
  each time, up to 5 minutes (30 s for the other sources): with no PipeWire at all, that is 12
  attempts an hour. A PipeWire that appears late can therefore take up to 5 minutes to show.
- **Network, battery and Bluetooth** come from D-Bus, read-only, and no service is ever
  D-Bus-activated, with one exception: when the battery is wanted and UPower has no owner — it is
  activated on demand on some systems, NixOS among them — the daemon asks the bus for UPower once per
  session start, so the battery shows without another client starting it first. The quick panel's
  Bluetooth calls go through a second system-bus connection, open only while its detail is open or a
  call is in flight ([quick settings](quick-settings.md)).
- **The resources** come from `/proc` and `/sys`, at the tick of their own timer.
- **The tray** talks to the session bus (StatusNotifierItem, dbusmenu): one connection on the bar's
  own loop, with no thread. The media module speaks MPRIS on that same connection, or on one of its
  own when the tray is off, shared with the light/dark portal; the notification server and the
  failed-units user count ride it too. A closed session link is never reconnected.
- **The theme** is watched with one inotify instance ([Themes](themes.md)).

## Rules it keeps

These are enforced by tests, so a change that breaks one fails the build.

- `the_daemon_only_reads_from_the_compositor` (`tests/guardrails.rs`): the only writes to the
  compositor are the workspace command and the output configurations, built in `features/displays/wlr.rs` and
  sent only from `features/displays/app.rs`, plus the clipboard's own selection for a re-copy
  ([clipboard](clipboard.md)). `compositor_requests_are_read_only`,
  `mango_writes_only_its_request_lines`, `sway_writes_only_its_messages` and
  `compositor_sockets_opened_only_in_sources` pin each backend's requests, and
  `output_power_management_never_appears` keeps `dpms` and output power management out of alpheus
  altogether.
- `every_click_on_a_full_bar_stays_on_the_allowlist` and `every_click_only_runs_the_workspace_command`:
  every zone of a bar where every module is shown, every button, with the quick panel and without it,
  runs only a command of the allowlist, and each of those commands is reached by the test. They pin
  the defaults only: a user's binding runs what the user wrote.
- `every_user_binding_runs_as_written`: every button of every bindable module bound to an argv runs
  exactly that program and those arguments, `{tab}` and `{output}` replaced, through the executor:
  never `sh`, never `-c`, never `dpms`. `bindings_refuse_the_sleep_words` (`crates/shell/alpheus-config/src/commands/tests/button_bindings.rs`): an
  argv holding `suspend`, `hibernate`, `hybrid-sleep`, `rtcwake` or `zzz` as a whole word (a
  capital after a lowercase letter starts a word: `HybridSleep`), or `systemctl` or `loginctl` then
  `sleep` (an option's value skipped), is an error naming only the key; `systemd-inhibit
  --what=handle-suspend-key …` is accepted. `empty_bindings_change_no_click_byte_for_byte`: empty
  `[bindings.<module>]` tables change no zone, command or popup. The headless
  `a_bound_left_click_never_shows_the_calendar`: a bound button that has a default runs the binding
  alone.
- `tooltips_name_no_private_field` (`tests/guardrails.rs`): `input/tooltips.rs` and `layout/battery.rs` read no SSID, sink or
  source label, notification field or app id, logs nothing and cannot panic.
  `a_module_with_no_tooltip_arms_nothing` and `tooltips_false_arms_no_timer_anywhere`
  (`crates/shell/alpheus-daemon/src/features/tray/hover/mod.rs`): the hover timer arms only over a tray icon or a module with a tooltip,
  never with `tooltips = false`; `a_module_tooltip_is_never_gone_with_a_tray_item`: a tray change
  never closes a module's tooltip. The headless `a_module_tooltip_fires_once_then_the_loop_sleeps`:
  one tooltip, then no wake-up while the pointer rests.
- `a_passive_zone_takes_no_click_of_its_own`: a zone added for a binding gives its module no
  command, popup, launcher, do-not-disturb, timer or media action of its own.
- `d_bus_is_confined_to_sources_and_read_only`: the `dbus` crate appears in seven files only (`DBUS_FILES`) — the system
  bus's, Bluetooth's acting connection, the charge limit's in `crates/shell/alpheus-sources-dbus/src/battery/charge/act/mod.rs`, and the session-bus plumbing — and the reading sources can call no
  method that changes anything; `the_bluetooth_connection_acts_only_through_act_method` pins the one
  connection that does act, and `the_portal_is_read_through_exactly_two_members` and
  `tray_d_bus_is_confined_and_allowlisted` the portal's and the tray's calls.
- `the_only_system_executor_is_wrapped_in_non_blocking`: `Executor::run` blocks for up to 2 s, so it
  is never reachable from the daemon, whose loop would freeze every bar.
- `the_only_stream_is_pw_dump_monitor`: the daemon keeps exactly one command running, `pw-dump`,
  started only by the sound source.
- `nothing_resident_while_the_launcher_is_closed`: every place that can start a thread, arm a timer,
  watch a descriptor or bind a keyboard is in one table with the reason it does not run at rest; a
  new one fails the test until it is added and justified.
- `the_tray_spawns_no_thread`: the files on its list start no thread, process or command.
- `the_daemon_paints_with_roles_never_the_legacy_palette`: the daemon paints with the 16 theme roles
  only.
- clippy denies `eprintln!` in the daemon's production code, as it panics on a closed standard
  error; every line goes through its own log writer.
- `the_panic_hook_is_installed_before_anything_else`: the hook names the thread and the place, never
  the panic's message.
- The headless suite (`tests/headless_session.rs` and `tests/headless_session/`) runs the real daemon against a disposable Sway
  and fake tools for each module's behaviour, and `tests/memory.rs` with its modules in `tests/memory/` holds the budgets below.
- The reasons are in [decisions.md](../decisions.md): "A source that is down is not a state", "A
  closed session bus is never reconnected", "UPower is the one service the daemon may start" and
  "alpheus never handles sleep or the screens' power".

## What it costs

Measured in release on the headless harness, back to back with the version before it (the full
tables and the method are in [measurements](../measurements.md); the tests that measure are named
here).

- **At start** (all modules and the launcher, 3 outputs): ≈ 8.0 MB (`startup_pss_per_source`,
  8,144–8,246 KB over 3 runs), and ≈ 8.4–8.5 MB with the tray and 10 fake items, the launcher module
  off (`startup_pss_with_the_tray_under_15_mb`).
- **Under load:** ≈ 9.6–9.7 MB after 8,300 events and 5 plug cycles, stable, with 6 threads (D-Bus
  through libdbus accounts for one; the launcher and the tray add none).
- **Per style at start** (all modules, 3 outputs): `flat` ≈ 8.0 MB, the others −76…+116 KB over it
  (`startup_pss_per_style`).
- **At rest:** 0 wake-ups, the theme watch included. The bar's only timers are the clock's and the
  resources' (every 2 s, and only while the resources module is shown); every feature has its own
  `at_rest_no_wakeups_*` test, and each popup, panel and overlay is bounded by its own PSS test.
- **Tooltips:** nothing at rest (the hover timer is armed only while the pointer rests on a zone
  with a tooltip, and fires once). The first tooltip shown costs ≈ 250 KB once (its glyphs and
  popup pool), one shown ≈ 16 KB more; 20 show-and-close cycles keep +0…+4 KB of anonymous memory
  (`module_tooltips_free_everything_on_close`), and the loop sleeps after one
  (`at_rest_no_wakeups_after_a_module_tooltip`).
- **Bindings and tooltips together** (the whole delivery against the version before it, `[bindings]`
  absent and `tooltips` on): +60 KiB in the stripped binary, and at start and in the steady state
  within noise (`everything` 10,133–10,137 KB against 10,205–10,209, steady 11,957–11,984 against
  12,093–12,101; `startup_pss_per_source`, `pss_under_budget_and_stable`). Without a binding the
  bar holds an empty map; the window, and a clock without its calendar, get one more zone in their
  grid when bound or when they have a tooltip.
