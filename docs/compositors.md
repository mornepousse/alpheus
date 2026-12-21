# Compositors and external commands

alpheus never writes to a compositor's socket. It only **reads** each
compositor's own socket for state, and every action that must reach a
compositor (switching a workspace, focusing a window, logging out) goes through
an external command that you provide. One exception: the daemon changes the
screens' layout itself through the Wayland protocol `zwlr_output_configuration_v1`
(`features/displays/wlr.rs`; the Displays tab and screen profiles, below), never output
power management, never `dpms`. This page lists what each compositor gives
the bar, and exactly which commands alpheus runs and what it expects of them.

## Detection

The daemon and the TUI look at four environment variables, in this order; the
first one that is set and non-empty decides (an unusable value gives no
compositor rather than falling through to the next):

1. `SWAYSOCK` (Sway, i3 IPC)
2. `HYPRLAND_INSTANCE_SIGNATURE` (Hyprland, with `XDG_RUNTIME_DIR`)
3. `MANGO_INSTANCE_SIGNATURE` (Mango; the variable holds the socket's absolute path)
4. `NIRI_SOCKET` (niri)

The daemon logs the result once at start (`compositor: Sway ($SWAYSOCK)`). With
none of them, it logs `no compositor detected` and the bar shows "–" where the
workspaces would be.

## Support matrix

Legend: yes = implemented and covered by tests; partial = see the note;
no = not available; "unverified" = reasoned from the code, never run (for the
Displays row: the protocol code is shared, but only Sway's was run, headless).

| Feature | Hyprland | niri | Sway | Mango | Other layer-shell |
|---|---|---|---|---|---|
| Workspaces in the bar | yes: socket events | yes: event stream | yes: i3 IPC (workspace and window events; the `input` and `mode` events too with the `keyboard` module) | yes: one workspace per (output, tag); empty inactive tags hidden | no: the bar shows "–" |
| Switching workspace (click, wheel) | via `[workspaces] command` (the shipped `alpheus-wm workspace` by default; Hyprland, niri and Mango paths unverified on a real session) | same | same | same | n/a |
| Window title | yes | yes | yes | yes (the active output's client) | no |
| Keyboard layout and mode | no (retired) | no (retired) | yes: `GET_INPUTS` once per session (the first keyboard with a layout name), then the `input` and `mode` events, which carry the new layout or mode; no mode before the first `mode` event; read only with the `keyboard` module | yes: the monitors snapshot (`keyboardlayout`, `keymode`), the active monitor's; read only with the `keyboard` module | no |
| Launcher's windows list and focus | yes: `address:0x…` selectors | yes: `id:N` | yes: `id:<con_id>` | yes: `id:<client id>` | no: the list is empty |
| Order of that list | previous window first, focused last | same | same (Sway's own focus order) | same (a focus history the daemon keeps) | n/a |
| Screen-capture privacy indicator | yes: PipeWire, plus the compositor's `screencast` events | yes: PipeWire, plus niri's cast events | partial: PipeWire only; a recorder that does not go through PipeWire (wf-recorder) is not seen | partial: PipeWire only, same limit | partial, unverified: PipeWire only |
| Displays tab (TUI) and profiles on hotplug | implemented, unverified: through `zwlr_output_manager_v1`, in the daemon | implemented, unverified: same | yes: same, tested against a headless Sway | implemented, unverified: same | unverified: works if the compositor implements `zwlr_output_manager_v1`; otherwise the tab says "the compositor has no output management" |
| Keybindings cheatsheet (Tools › System) | no: the entry hides | no: the entry hides | yes: reads `~/.config/sway/config` (else `/etc/sway/config`) and its `include`s | yes: reads `~/.config/mango/config.conf` and its `source=` files | no: the entry hides |
| Primary selection (data-control), for `--read selection` | implemented, unverified: `ext-data-control-v1` | implemented, unverified: same | implemented, unverified: ext v1 where the compositor has it, else the wlr protocol at version 2 | implemented, unverified: same | unverified: the clipboard only when the compositor has neither protocol (the primary selection is not read) |
| Typing the dictated text (virtual keyboard, `wtype`) | unverified (virtual-keyboard, `wtype`) | unverified: same | unverified: same (the headless suite uses a stub typer, never `wtype`) | unverified: same | GNOME and KDE: no virtual keyboard, so the text is copied and the pill says `copied, paste it` |
| Night light (gamma) | implemented, unverified: the protocol is `wlr-gamma-control-unstable-v1`; not run here | implemented, unverified: same | partial: run only against the harness's headless Sway, whose outputs refuse gamma (the control fails and the row reads `in use`); not yet tried on a real output | implemented, unverified: not tried yet | unverified: works if the compositor serves the protocol; otherwise the night light row is hidden and nothing is bound |
| No sleep in full screen | `hl.window_rule({ match = { class = ".*" }, idle_inhibit = "fullscreen" })` | none: only the client's own idle inhibitor (video players and browsers ask for it) | `for_window [all] inhibit_idle fullscreen` | `idle_inhibit_when_fullscreen=1` | the compositor's own option, if any |
| Keyboard-grab caveat | On every Hyprland version the bar stays non-exclusive while a menu grabs (Hyprland hands the grab the keyboard itself). The `alpheus-launch --quick` panel has no grab and makes the bar exclusive; on Hyprland before 0.56.2 (hyprwm/Hyprland#15729) a click inside it may then close it | none known | a grabbing popup gets no keyboard unless the bar surface is exclusive: alpheus makes it exclusive during a grab | unverified | unverified |

Notes.

- Mango and Sway are the daily compositors: alpheus is used and tested on them for real (recorded
  Mango captures, a headless Sway, the daemon's memory and wake-up tests under both). Hyprland and
  niri are supported and tested against fakes (`FakeHyprland`) and recorded event streams, not on
  real sessions: expect a first real run to find a rough edge there. The Displays row is the
  other way round: Sway is the one compositor its tests run against.
- A configuration the Displays tab or a profile applied lasts until the
  compositor reloads its own: Sway keeps it until `swaymsg reload`, niri and
  Hyprland lose it on a config reload. The daemon re-applies a matching profile
  only when the screens change, not on a compositor reload.
- The night light is alpheus's own (`[auto] night_light`, [Automatic behaviours](features/auto.md)); "no sleep in full
  screen" is the compositor's job, not alpheus's: the row gives the compositor's own option, and the
  page above says why. Checked against each compositor's own documentation or source on 2026-12-15.
- On any compositor the bar also needs layer-shell, and its menus need
  xdg-shell popups. The notification bubbles, the OSD and the launcher are
  layer-shell surfaces on the Overlay layer (above a fullscreen window).
- "Other layer-shell compositor" (river, labwc, …) has not been run by the
  author. The clock, resources, sound, network, Bluetooth, battery, tray,
  media, notifications, OSD, launcher (apps and commands, not windows),
  privacy and quick panel do not depend on the compositor; what is missing
  is the workspace and window information.
- The Keybindings cheatsheet reads the compositor's config files, the way
  the compositor does, and never asks the compositor (no `swaymsg`, no
  `mmsg`): what it lists is the config on disk, which a binding added at
  run time does not change. On Hyprland and niri the entry hides.
- Mango and Sway tree depth is bounded: a reply nested past 90 JSON levels is
  treated as unreadable rather than parsed.

## External commands

Commands alpheus runs that **you must provide** (or replace). "Configurable"
means a key in a config file; the others are hard-wired today.

Every command is run without a shell, as a plain argument vector. The TUI
kills a tool call after 2 seconds, except the Power tab's `[quick]` session commands, which it
starts detached like the daemon does; the daemon starts its commands detached
(clicks, the launcher, `[quick]`), so they are not timed, except the launcher's
`list` sources (1 s). A missing program is reported in the UI ("<tool> not found" in the tab, or
a log line) and nothing else breaks.

### `alpheus-wm`

A single script is the one place where compositor-specific writes live (the
screens' layout aside: the daemon sets it through the output protocol, below).
alpheus ships it: `alpheus-wm`, a POSIX shell script installed beside the programs (the
packages, the tarball and the Nix `alpheus-launch` package carry it), and the default of both
configurable commands below. It picks the compositor like the daemon does (the first of
`SWAYSOCK`, `HYPRLAND_INSTANCE_SIGNATURE`, `MANGO_INSTANCE_SIGNATURE`, `NIRI_SOCKET` set) and hands the
reference to `swaymsg`, `hyprctl` (the classic dispatcher form, then the Lua one), `niri msg` or `mmsg`,
after checking its shape. Only the Sway path is run against a real compositor (a headless Sway).
The Mango path (`focusmon`, `focusid client,N`) is exercised against fakes only; the Hyprland and
niri ones are written from those compositors' documentation. Those three are **unverified on a
real session**: tell us if one fails.

`cargo install` and `cargo build` do not install the script: copy
`crates/alpheus-launch/alpheus-wm` onto your `PATH`, or set `[workspaces] command` and the
launcher's `focus` yourself. The packages, the tarball and the Nix package carry it.
The table below is the contract of any replacement: point the commands at your own tool when you
want something else.

| Call | Who runs it | Configurable | What it must do |
|---|---|---|---|
| `alpheus-wm workspace <ref> <output>` | the bar, on a click or wheel on a workspace | yes: `[workspaces] command` in `bar.toml`, with `{workspace}` and `{output}` | switch `<output>` to the workspace `<ref>` |
| `alpheus-wm focus-window <selector>` | the launcher, when a window is chosen | yes: `focus` in `launcher.toml`, with `{window}` (required) | focus that window |

`<ref>` and `<selector>` are opaque strings that the daemon takes from the
compositor you run, so a replacement only has to hand them back to it:

| Compositor | workspace `<ref>` | window `<selector>` |
|---|---|---|
| Hyprland | the workspace id (`3`), or `name:<name>` for a named one (negative id) | `address:0x<hex address>` |
| niri | the workspace's index on its output | `id:<window id>` |
| Sway | the workspace number (`3`), or `name:<name>` when it has none | `id:<con id>` |
| Mango | the tag index | `id:<client id>` |

`<output>` is the compositor's own output name (`eDP-1`, `HDMI-A-1`).

### The Displays tab needs no command

The tab and the screen profiles do not call `alpheus-wm`: the daemon binds
`zwlr_output_manager_v1` (versions 1 to 4) and the TUI asks it over the
launcher's socket (`outputs`, `outputs-try`, `outputs-keep`, `outputs-revert`).
The daemon holds the 15 s trial, so a TUI that dies cannot leave a bad layout,
and applies the `displays.toml` profile that matches the connected screens when
they change (`[displays] auto`, on by default; the `displays` module must be in
`modules`). A DisplayLink screen is recognized from
`/sys/class/drm/card*-<name>/device/device/driver` ending in `evdi`
(`[displays] drm_dir`), and is kept at 120 Hz or below. A compositor without
the protocol gets the message "the compositor has no output management" and
nothing else breaks. At most 3 profiles are applied automatically per set of screens per minute (a dock reconnecting in a loop must not modeset forever); a profile held back is applied when that minute ends, if the screens are still the same. When the daemon stops during a trial it sends back the layout from before. Known limits: a daemon that crashes loses the trial (the trial layout stays), and a try still waiting for the compositor's answer at shutdown may keep its layout (the restore can be cancelled by it).

### Captures and layer animations

`alpheus-launch --capture` asks for one frame through `zwlr_screencopy_manager_v1` (Sway, Hyprland,
Mango and niri offer it; without it the verbs exit 2 and the Captures entries are hidden). Every
capture waits for one round trip with the compositor before the frame is asked, so a surface that
has just been destroyed (the area selector, the Tools menu the verb came from) is gone from the
scene. A compositor that fades layer surfaces out, as Hyprland does by default, may still be
drawing the fade when the frame is taken, so a screenshot can hold the closing selector's dim or the
launcher's box half transparent. Turn the animation off for the namespaces alpheus uses:

- `alpheus-selector`: the area selector;
- `alpheus-launcher`: the launcher and the Tools menu, and `alpheus-launcher-scrim` behind them.

On Hyprland, a `noanim` layer rule for each (`layerrule = noanim, alpheus-selector`; newer releases
write it `layerrule = no_anim on, match:namespace alpheus-selector`: use the form your version
accepts). Mango's layer close animation has not been checked: if a capture shows a fade, give the
same namespaces no animation there. Sway draws no such animation, and the headless test of the
dim passes on it.

### The control center's window

`alpheus-launch --center` opens the control center in one terminal window with the app id `alpheus`
(`docs/features/control-center.md`). The window is a normal toplevel: give it a floating rule.

Use `foot`. With `footclient`, or any terminal alpheus does not know (the table is `foot`, `kitty` and
`alacritty`), each press opens a new window and there is no toggle: the process the daemon starts is
not the one that owns the window (`footclient` hands the window to the foot server and, with
`--no-wait`, exits at once), so the daemon cannot tell which window is its own, and it never closes or
focuses a window it did not start. `footclient` does accept `--app-id`, which is not the point.

- Sway: `for_window [app_id="alpheus"] floating enable, resize set 900 600, move position center`
- Mango: `windowrule=isfloating:1,width:900,height:600,appid:alpheus` (unverified: the rule syntax changes
  between Mango releases, check the one you run).

The daemon focuses the window through the `focus` command of `launcher.toml` (`alpheus-wm focus-window
{window}` by default), so a compositor `alpheus-wm` supports needs nothing more.

### Other commands

| Command | Who runs it | Configurable | Expects |
|---|---|---|---|
| `alpheus --tab <tab>` (`sound`, `network`, `bluetooth`, `home`, `diagnostics`) | the bar, on a click on volume, network, Bluetooth or battery; the Tools menu | yes: `[actions] open_tab`, `{tab}` replaced | empty by default: the click asks the daemon's managed window on that tab (`alpheus-launch --center <tab>`), nothing is run. Set `open_tab` only to use another opener (for example `["foot", "--app-id", "alpheus-tui", "-e", "alpheus", "--tab", "{tab}"]`), run as given. With no TTY, `alpheus` itself asks the same window; bind `alpheus` or `alpheus-launch --center` to a key to toggle it |
| `foot -e btop` | the bar, right click on the resources module, and the popup's `Monitor…` row | yes: `[actions] resources` | any terminal command |
| `foot` / `foot --hold` | the launcher, for terminal apps (`terminal`, `terminal_hold`) | yes: `launcher.toml` | a terminal that accepts a command after its arguments |
| `systemd-run --user --scope --quiet --collect -- <command>` | the launcher, to start apps | no (falls back to a detached spawn when `systemd-run` is not installed) | systemd with a user manager |
| `loginctl lock-session`, `systemctl reboot`, `systemctl poweroff` | the quick panel and the ⏻ menu | yes: `[quick] lock`, `reboot`, `poweroff` (empty hides the entry); `logout` is empty by default | any command; reboot and power off ask for confirmation first |
| `[quick]` `lock`, `logout`, `reboot`, `poweroff` | the TUI's Power tab, the same commands as the bar's | yes: `bar.toml`; empty hides the button | any command; started detached, like the bar's |
| `systemctl suspend` | the TUI's Power tab | no | systemd |
| `[quick]` `keep_awake` (`toggle`, `state`) | the TUI's "Keep awake" | yes: `[quick] keep_awake` in `bar.toml` | the same toggle command and state as the quick panel's |
| `wpctl`, `nmcli`, `bluetoothctl`, `brightnessctl`, `powerprofilesctl` | the TUI's tabs | no | the stock tools |
| `wiremix`, `nmtui`, `bluetui` | the TUI, to open a full tool | yes: `[commands] mixer`, `network`, `bluetooth` in `config.toml` | an interactive terminal program |
| `wiremix` in the managed window | the quick panel's "Mixer…" | yes: `[quick] mixer` (run as given) | the default opens the managed window on the mixer |
| `nmtui` in the managed window | the quick panel's Wi-Fi "More…" | yes: `[quick] wifi_more` (run as given) | the default opens the managed window on the network tool |
| `xdg-open <login URL>` | the notification bubble `Wi-Fi login needed` and the Wi-Fi detail's `Log in…` row, on a click | yes: `[network] portal` (`[]` turns it off) | any command that takes the URL as its last argument |
| `powerprofilesctl`, `brightnessctl` | `[auto] power_saver`, once on battery at the threshold | no | power-profiles-daemon (the profile) and a backlight (the dimming); each half is skipped without its tool |
| `wtype -` | the launcher's `Shift+Enter` on a `:` symbol | yes: `launcher.toml` `type` (`[]` copies instead) | the virtual-keyboard protocol (Mango, Sway) |
| `gdbus`, then `open` | the launcher's Open folder on a file row | no | a file manager that answers `org.freedesktop.FileManager1.ShowItems`; else the folder is opened with `launcher.toml`'s `open` |
| your TTS, player, STT, recorder and typer | `--read` and `--dictate` | yes: `[voice] tts`, `player`, `stt`, `record`, `type` | programs of your own; nothing runs while `[voice]` is absent |
| `alpheus-wifi-qr` | the Wi-Fi detail (`s`, `share`) and the Tools menu | no | the program beside the daemon, and NetworkManager's `nmcli` to read the profile |
| `[[sources]]` `list` / `run` | the launcher's command sources | yes: `launcher.toml` | `list` prints one entry per line within 1 s; `run` receives the chosen line as `{line}` |
