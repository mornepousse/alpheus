# alpheus

> *Alpheus*: the pistol shrimp, tiny and the fastest in the ocean.

A **lightweight, terminal-spirited** Wayland desktop shell, written in Rust: a bar,
a launcher, notifications, an on-screen display, quick settings and a terminal control
center, what DankMaterialShell or Noctalia bring, **without their weight**. Aimed at
modest hardware with modern features, and light first: it keeps nothing resident that it
does not need and wakes up for nothing at rest. Mouse and keyboard everywhere.

![The alpheus bar, sample data, real font, default theme (catppuccin, dark) (zoomed ×2, split in two halves)](docs/images/bar.png)

![The quick settings panel: volume and output, brightness, microphone, do-not-disturb, power profile, keep-awake, night light, session buttons (fictional data, real font, default theme (catppuccin, dark), zoomed ×2)](docs/images/quick.png)

![The control center (a terminal program, run in the managed window), Home dashboard at 87×26, catppuccin dark, sample data](docs/images/control-center-home.png)

## Status

A personal project, used daily by its author, who keeps adding to it; expect rough edges outside
that setup. It is used and tested on Mango and Sway; Hyprland and niri are supported and tested
against fakes and recordings ([what each compositor gives the bar](docs/compositors.md)).
Each release carries a `.deb`, an `.rpm` and a tarball for x86_64 Linux; it also builds with Nix
or Cargo ([install](docs/install.md)). A workspace click and the launcher's window focus run
`alpheus-wm`, a script alpheus ships for Sway, Hyprland, niri and Mango; it is configurable
(as are the other commands of the bar and the launcher), and a missing command fails visibly and
breaks nothing else ([the contract](docs/compositors.md#alpheus-wm)).

What it leaves to other tools: idle, sleep and screen power-off (hypridle, swayidle…) and file
choosers. The lock screen is `alpheus-lock`. alpheus never touches sleep
or screen power-off. On some outputs (DisplayLink in particular), a misplaced
power-off can freeze the machine.

## Memory

What a desktop shell keeps resident, measured as PSS on release builds
([how, and the tests that produce each figure](docs/measurements.md#method)). The rows are
copied from [`docs/measurements.md`](docs/measurements.md#memory), which has the rest,
component by component.

| Shell | Toolkit | Resident memory | What it covers |
|---|---|---:|---|
| **alpheus** | Rust, no toolkit | **≈ 12 MB** | bar, notifications, OSD, launcher, sound source: the release memory suite's daemon, 10.5 MB at start, 11.3 to 11.9 MB at steady state (test harness, re-measured 2026-11-26) |
| waybar + mako + swayosd | GTK / C | ≈ 53 MB ([see the note](docs/measurements.md#alpheus-component-by-component)) | bar, notifications, OSD |
| HyprPanel | GJS | ≈ 151 MB | bar, notifications, OSD (Hyprland only) |
| Wayle | Rust, GTK4 | ≈ 168 MB | bar, panels |
| ashell + swaync | Rust, iced | ≈ 194 MB | bar, notifications |
| Noctalia 4.7 | Quickshell (QML) | ≈ 517 MB | full shell (v5, a native C++ rewrite released in September 2026, not measured yet) |
| DankMaterialShell (trimmed) | Quickshell (QML) | ≈ 512 MB | full shell, sound/visualizer/weather/temperatures off |
| DankMaterialShell | Quickshell (QML) | ≈ 537 MB | full shell |
| Caelestia | Quickshell (QML) | ≈ 730 MB | full shell |

| Component | Memory | Notes |
|---|---:|---|
| Bar daemon, all modules + launcher, 3 outputs — at start | ≈ 8.0 MB | headless sway test, `tests/memory.rs`, recorded D-Bus services on a private bus; libdbus shared with the session; tray unused: `startup_pss_per_source` ("everything", 3 runs: 8,144–8,246 KB); ≈ 8.4–8.5 MB with the tray and 10 fake items (`startup_pss_with_the_tray_under_15_mb`, 3 runs: 8,614–8,701 KB, without the launcher module) |
| Bar daemon — after 8,300 events and 5 plug cycles | ≈ 9.6–9.7 MB | stable, 0 wake-ups at rest, the theme watch adds no wake-up, 6 threads (D-Bus through dbus-rs/libdbus: one thread; the launcher and the tray add none) |

alpheus against DankMaterialShell, Noctalia, ashell and the waybar stack, feature by
feature: [`docs/comparison.md`](docs/comparison.md).

## What is in the box

Three programs from one Cargo workspace: `alpheus-demon` (the resident daemon), `alpheus-launch`
(a tiny client that talks to it from a key bind or a script) and `alpheus` (the control center, a
terminal program the daemon runs in its own managed terminal window). A few small programs are
started per use and leave nothing resident: the lock screen, the Wi-Fi QR card and the password
cards below.

- [**The bar**](docs/features/bar.md): workspaces, window title, media, sound, network, Bluetooth, battery,
  resources, tray, clock, one bar per screen; with the [tray](docs/features/tray.md),
  [calendar](docs/features/calendar.md), [media](docs/features/media.md),
  [resources](docs/features/resources.md), [timer](docs/features/timer.md),
  [privacy indicators](docs/features/privacy.md), [failed units](docs/features/failed.md)
  and the [⏻ menu](docs/features/power.md).
- [**The launcher**](docs/features/launcher.md): apps, windows, commands, recent files (`~`, with actions,
  a preview and an opt-in query history), a calculator, a symbol picker (`:`: emoji, Unicode and Nerd
  Font glyphs, in English and French), web search, a window switcher, your own command sources, and a
  `--dmenu` mode for scripts.
- [**The Tools menu**](docs/features/tools-menu.md): one box for "do something to my session", with a
  kill list, a scheduled shutdown and diagnostics tools.
- [**Captures**](docs/features/captures.md): screenshots of the screen or an area, a colour picker,
  annotation, OCR and screen recording through external tools.
- [**Notifications**](docs/features/notifications.md): alpheus's own server, bubbles, a bell, a history panel.
- [**The OSD**](docs/features/osd.md): a pill for volume, microphone and brightness.
- [**Quick settings**](docs/features/quick-settings.md): volume, brightness, Wi-Fi, Bluetooth, VPN,
  do-not-disturb, power profile, session buttons.
- [**The control center**](docs/features/control-center.md): ten tabs from Sound to Settings, in a terminal (the daemon's managed window); [Settings](docs/features/settings.md) changes the everyday settings without touching your files.
- [**Displays**](docs/features/displays.md): screen layouts and profiles, with a "keep these settings?" trial.
- [**Themes and bar styles**](docs/features/themes.md): fifteen presets or your wallpaper, light and dark, 23 bar styles.
- [**Shield mode**](docs/features/shield.md): a public-network security mode, shown and switched by alpheus.
- [**The wallpaper**](docs/features/wallpaper.md): drawn by the daemon on every output (off unless `[wallpaper] dir` is set), picked by name, no setter to run.
- [**Automatic behaviours**](docs/features/auto.md): each off until its own `[auto]` key is set: power saving
  on a low battery, Shield on an untrusted Wi-Fi, pausing the players when a Bluetooth headset goes, and a
  night light through the compositor's gamma.
- [**Voice**](docs/features/voice.md): read the selection aloud, with a pill to pause and change the speed,
  and dictate at the cursor, with engines of your own; off unless `[voice]` is set.
- [**The Wi-Fi QR code and the captive portal**](docs/features/network.md): `alpheus-wifi-qr` shows the
  connected network's QR code for a phone to scan; a notification opens the login page of a captive portal.
- [**The lock screen**](docs/features/lock.md): `alpheus-lock`, on `ext-session-lock-v1`, checked by PAM; nothing
  resident while unlocked.
- [**Event hooks**](docs/features/hooks.md): a command of your own when something changes.
- [**The polkit agent**](docs/features/polkit.md): a resident of under 1.2 MB and a card drawn in the theme, off until you enable its unit.
- [**The keyring prompt and the pinentry**](docs/features/keyring-prompt.md): the password and PIN cards of gnome-keyring and gpg-agent, drawn in the theme, started per prompt, nothing resident.
- [Clipboard history](docs/features/clipboard.md) (off unless enabled) and a [quick notepad](docs/features/notes.md) of up to nine tabs.

Every key of every configuration file is in [`docs/configuration.md`](docs/configuration.md); the command
lines are in [`docs/cli.md`](docs/cli.md).

## Install

Download the x86_64 Linux `.deb`, `.rpm` or tarball of a [release](https://github.com/mornepousse/alpheus/releases)
(with its `SHA256SUMS`: `sha256sum -c --ignore-missing SHA256SUMS`), or use Nix, or build from source:

```sh
nix run github:mornepousse/alpheus#alpheus-demon       # straight from GitHub, no clone
nix build .#alpheus-demon .#alpheus-launch .#alpheus   # or: cargo build --release
alpheus-demon                                          # from your compositor's startup
alpheus-launch --toggle                                # bind this to a key
alpheus --tab sound                                    # the control center, on a tab
```

Build and runtime dependencies, a flake input, and key binds for Mango, Sway, Hyprland and niri:
[`docs/install.md`](docs/install.md). Everything is optional, under `$XDG_CONFIG_HOME/alpheus/`
(`~/.config/alpheus/` by default).

## The polkit agent

`alpheus-polkit` is an authentication agent for polkit: a resident of about 1 MB (one thread, no
wake-up at rest) and `alpheus-polkit-prompt`, which draws the card and exits.
The packages install its unit and never enable it, because polkit accepts one agent per session:
stop the one you run now, then enable this one.

```sh
systemctl --user disable --now <your current agent's unit>
systemctl --user enable --now alpheus-polkit.service
```

An old agent that your compositor's autostart launches is removed from that autostart, not with
`systemctl`. The unit needs the compositor's `WAYLAND_DISPLAY` in the user manager and
`graphical-session.target` reached: have the compositor's startup run
`systemctl --user import-environment WAYLAND_DISPLAY` (or
`dbus-update-activation-environment --systemd WAYLAND_DISPLAY`) before it starts that target.
Without it the resident never starts, or it exits 3 ("not here") and is not restarted.

[The feature page](docs/features/polkit.md) has the rest.

## The keyring prompt and the pinentry

`alpheus-keyring-prompt` answers gcr's prompter interface on the session bus, so gnome-keyring,
oo7 and any gcr client ask for a password on an alpheus card; `alpheus-pinentry` is a pinentry for
gpg-agent. Both draw the polkit card, are started per prompt (the bus starts the first, gpg-agent
the second), and leave nothing resident: the keyring prompt exits 5 seconds after its last prompt.
They replace `gcr-prompter` and `pinentry-gnome3`, which means taking gcr's two prompter service
files away so the bus starts alpheus's, and setting `pinentry-program` in `gpg-agent.conf`:

```
pinentry-program /path/to/alpheus-pinentry
```

[`docs/install.md`](docs/install.md#the-keyring-prompt-and-the-pinentry) has the steps and
[the feature page](docs/features/keyring-prompt.md) the rest, with its cost.

## Configure

Four small TOML files you write, all optional, no message when one is missing: `bar.toml` (the
daemon: modules, font, per-module keys, hooks), `launcher.toml`, `theme.toml` (colours, mode, bar
style) and `config.toml` (the control center); a fifth, `displays.toml`, is written by the control
center's Displays tab. The daemon reads `bar.toml` once at start and picks up a new `theme.toml`
by itself.
A taste, a whole `theme.toml`:

```toml
# ~/.config/alpheus/theme.toml — every key optional
theme = "catppuccin"   # a preset, or "wallpaper"
mode  = "auto"         # "auto" (follow the desktop), "dark", "light"
module_colors = "icons" # "none", "icons" (default), "full", "pills"
style   = "flat"        # one of 23: "underline", "powerline", "floating", "capsules", "notch"...
opacity = 0.8           # ghost only
```

Every key, its default and its bounds: [`docs/configuration.md`](docs/configuration.md).

Recipes by use case are on the [wiki](https://github.com/mornepousse/alpheus/wiki); `docs/configuration.md` stays the reference.

### Bar styles

The bar has 23 styles, from the plain line of `flat` (the default) to floating bands and bars cut in
pieces: a selection below, all of them in [`docs/features/themes.md`](docs/features/themes.md#bar-styles).
A style nobody picks costs nothing, and none wakes the bar at rest.

![flat](docs/images/style-flat.png)
![floating](docs/images/style-floating.png)
![powerline](docs/images/style-powerline.png)
![capsules](docs/images/style-capsules.png)
![float-islands](docs/images/style-float-islands.png)
![notch](docs/images/style-notch.png)

*`flat`, `floating`, `powerline`, `capsules`, `float-islands` and `notch` on catppuccin (dark), over a
fictional wallpaper (sample data, real font).*

## Keys

alpheus binds no global key itself: your compositor runs `alpheus-launch`, a small client that sends the
daemon one verb. For example, in Sway (`config`):

```
bindsym $mod+space exec alpheus-launch --toggle
bindsym $mod+x exec alpheus-launch --tools
bindsym $mod+s exec alpheus-launch --quick
bindsym $mod+a exec alpheus
bindsym $mod+n exec alpheus-launch --notes
bindsym $mod+Shift+v exec alpheus-launch --clipboard
bindsym $mod+Escape exec alpheus-lock
bindsym Mod1+Tab exec alpheus-launch --windows
bindsym Print exec alpheus-launch --capture full
bindsym Shift+Print exec alpheus-launch --capture area
for_window [app_id="alpheus"] floating enable, resize set 1000 700
```

`alpheus-launch` exits 3 when the daemon is not running, which lets a bind fall back to another
menu. Other verbs open the Tools menu, the window switcher, the calculator, the notepad or the clipboard
history, set do-not-disturb, drive the timer, read the selection aloud (`--read selection`) or
dictate (`--dictate`); `--dmenu` makes it a menu for your scripts. They are all
in [`docs/cli.md`](docs/cli.md), and a bind for every surface, for Mango, Sway, Hyprland and niri, in [`docs/install.md`](docs/install.md#compositor-wiring).

## How this is built

alpheus is written with substantial help from an AI coding assistant (Claude Code), directed by its maintainer, who sets the scope, the guardrails and the budgets, decides what merges and runs it every day. Every change goes through tests written first and shown to fail without the change, guardrail tests, release memory and wake-up budgets, and automated reviews. See [CONTRIBUTING](CONTRIBUTING.md).

## Principles

- **Lightness first.** An unused option costs nothing; no heavy dependency
  "for config". Budgets are checked by tests (memory and idle wakeups of
  the bar, measured on a headless sway).
- **Never `dpms`** nor sleep handling: turning off a screen on a
  DisplayLink output can freeze the machine.
- **No direct writes to the compositor**: only configurable commands, with
  three exceptions, each in one file: the daemon sets the screens' layout through
  `zwlr_output_configuration_v1` (`features/displays/wlr/mod.rs`), the clipboard history
  sets its own selection (`features/clipboard/control.rs`), and the night light sets the
  gamma ramps (`features/auto/gamma/mod.rs`); never output power
  management, never `dpms`.
- **Tests without a graphical session**: every command goes through an
  injectable executor, no test acts on the session.

## Documentation

- [`docs/install.md`](docs/install.md): build, dependencies, starting the daemon, key binds.
- [`docs/configuration.md`](docs/configuration.md): every key of every file, its default and bounds.
- [`docs/cli.md`](docs/cli.md): the command lines of `alpheus`, `alpheus-demon` and `alpheus-launch`.
- [`docs/compositors.md`](docs/compositors.md): what each compositor gives the bar, and the external commands alpheus expects.
- [`docs/features/`](docs/features/README.md): one page per feature.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), [`docs/GLOSSARY.md`](docs/GLOSSARY.md), [`docs/tour.md`](docs/tour.md)
  (one change followed through the code) and [`docs/adding-a-module.md`](docs/adding-a-module.md): how it is built.
- [`docs/measurements.md`](docs/measurements.md) and [`docs/comparison.md`](docs/comparison.md): what it costs, and how it compares.
- [`docs/decisions.md`](docs/decisions.md), [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`SECURITY.md`](SECURITY.md):
  why it is the way it is, how to contribute, what it can do to your session.
- [`CHANGELOG.md`](CHANGELOG.md): what each delivery brought, newest first.
- [`docs/SCOPE.md`](docs/SCOPE.md): the original scope (historical).

## License

[MIT](LICENSE) © 2026 Mae PUGIN. The launcher's emoji and symbol tables are Unicode data under the
Unicode License v3: see [NOTICE](NOTICE).
