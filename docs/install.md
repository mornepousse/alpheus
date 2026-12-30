# Installing alpheus

alpheus is three programs built from one Cargo workspace:

| Program | Role |
|---|---|
| `alpheus` | the control center, a terminal program; without a terminal it asks the daemon to open it in its managed terminal window |
| `alpheus-demon` | the resident daemon: bar, launcher, notifications, OSD, quick settings |
| `alpheus-launch` | a tiny client that talks to the daemon (open the launcher, dmenu mode, do-not-disturb, quick panel) |

You need `alpheus-demon` for anything graphical, `alpheus-launch` to bind
keys to it, and `alpheus` for the control center. Command lines are in
[cli.md](cli.md), compositor specifics in [compositors.md](compositors.md).

## Download a release

Each release at <https://github.com/mornepousse/alpheus/releases> carries, for
x86_64 Linux (built by CI on Ubuntu 24.04), a `.deb`, an `.rpm`, a tarball and a
`SHA256SUMS` file.

On Debian or Ubuntu, and on Fedora or another rpm distribution, the package
manager pulls the libraries the programs link and recommends DejaVu Sans Mono, the
fallback font; the Nerd Font of the icons is in no distribution's archive, install it
yourself (see [Runtime requirements](#runtime-requirements)). The tools of optional modules
(foot, PipeWire's tools, NetworkManager, BlueZ, power-profiles-daemon,
brightnessctl, upower, polkitd) are only suggested, so install the ones your modules use (see
[Runtime requirements](#runtime-requirements)):

```sh
v=0.4.13
base=https://github.com/mornepousse/alpheus/releases/download/v$v
curl -fLO "$base/SHA256SUMS"
curl -fLO "$base/alpheus_${v}_amd64.deb"     # or: curl -fLO "$base/alpheus-$v-1.x86_64.rpm"
sha256sum -c --ignore-missing SHA256SUMS
sudo apt install "./alpheus_${v}_amd64.deb"  # or: sudo dnf install "./alpheus-$v-1.x86_64.rpm"
```

Elsewhere, the tarball:

```sh
v=0.4.13
base=https://github.com/mornepousse/alpheus/releases/download/v$v
curl -fLO "$base/alpheus-$v-x86_64-linux.tar.gz"
curl -fLO "$base/SHA256SUMS"
sha256sum -c --ignore-missing SHA256SUMS     # must print: alpheus-0.4.13-x86_64-linux.tar.gz: OK
tar -xzf "alpheus-$v-x86_64-linux.tar.gz"
install -Dm755 -t ~/.local/bin "alpheus-$v-x86_64-linux"/alpheus "alpheus-$v-x86_64-linux"/alpheus-demon "alpheus-$v-x86_64-linux"/alpheus-launch
```

The tarball also holds `LICENSE`, `NOTICE`, `README.md` and an `INSTALL` note. The
binaries link libdbus-1 and libxkbcommon dynamically and need a Nerd Font (see
[Without Nix](#without-nix) and [Runtime requirements](#runtime-requirements)); they
are built against Ubuntu 24.04's glibc and need glibc 2.39 or newer (Debian 13,
Ubuntu 24.04, Fedora 40 and later): on an older distribution, such as Debian 12, the
packages refuse to install and the tarball's programs do not start, so build from source
or use Nix.

## Build

### With Nix

The flake has one package per program, plus the default (the TUI):

```sh
nix build .#alpheus          # the TUI
nix build .#alpheus-demon    # the daemon (carries its fonts and links libdbus and libxkbcommon)
nix build .#alpheus-launch   # the client
nix develop                  # dev shell: cargo, rustfmt, clippy, sway for the tests
```

Without cloning, the flake runs or builds a program straight from GitHub (each
package names its main program):

```sh
nix build github:mornepousse/alpheus#alpheus-demon     # ./result/bin/alpheus-demon
nix run github:mornepousse/alpheus#alpheus             # the control center
nix run github:mornepousse/alpheus#alpheus-launch -- --help
```

The daemon package sets `ALPHEUS_POLICES` at build time to a folder holding
JetBrainsMono Nerd Font Mono and DejaVu Sans Mono (the fallback for glyphs the
first one lacks), so no font needs installing on Nix.

As an input of your own flake (the repository is the flake; there is no
NixOS or home-manager module, you wire the packages yourself):

```nix
{
  inputs.alpheus = {
    url = "github:mornepousse/alpheus";    # or "git+file:///path/to/alpheus"
    inputs.nixpkgs.follows = "nixpkgs";    # the daemon then maps the same libdbus as the rest of your session
  };

  # ... in a NixOS module, or home.packages for home-manager:
  environment.systemPackages = with inputs.alpheus.packages.${pkgs.system}; [
    alpheus alpheus-demon alpheus-launch
  ];
}
```

Whatever is not committed in a `git+file://` checkout is not seen by the build.

### Without Nix

```sh
cargo build --release          # all three programs, in target/release/
```

Build-time requirements:

- Rust 1.95 or newer (edition 2024; the `rust-version` in the workspace `Cargo.toml`, which CI builds with on every push).
- `pkg-config`.
- The development files of **libdbus-1** (the system-bus connection goes
  through the `dbus` crate, which links libdbus) and **libxkbcommon** (the
  launcher's keyboard; SCTK's `xkbcommon` feature), and of **PAM** (linked by
  `alpheus-lock`, which the workspace builds).

On Debian or Ubuntu that is `pkg-config libdbus-1-dev libxkbcommon-dev libpam0g-dev`; on
Fedora `pkgconf-pkg-config dbus-devel libxkbcommon-devel pam-devel`; on Arch
`pkgconf dbus libxkbcommon pam`. (Package names are given from memory of those
distributions, not tested here.) The TUI alone (`cargo build --release -p alpheus`)
needs none of these.

Put the three binaries on your `PATH` (for example `~/.local/bin`).
Fonts: the daemon looks in `$ALPHEUS_POLICES` (a folder of font files; the run-time
variable wins over the build-time one), otherwise in the system's fonts. Install
a **Nerd Font** (the default is "JetBrainsMono Nerd Font Mono"; change
it in `bar.toml`'s `[font]`): the bar's icons, the tray and the power button
are Nerd Font glyphs.

## Runtime requirements

The daemon needs a Wayland compositor that supports the layer-shell protocol,
and a session bus. Every module degrades on its own when its tool or service is
missing (the module stays hidden or dim; nothing crashes), so install only
what you use.

| Used by | What it needs |
|---|---|
| Sound (bar module, volume OSD, quick panel, privacy indicators) | PipeWire with WirePlumber: `pw-dump` (a long-running `pw-dump -m -N -R` child) to read, `wpctl` to act |
| Network (bar, quick Wi-Fi) | NetworkManager on the system D-Bus to read; `nmcli` to act (Wi-Fi radio, connect, disconnect) |
| Bluetooth (bar, quick panel) | BlueZ on the system D-Bus (the daemon talks to it directly); `rfkill` to unblock a blocked radio |
| Airplane mode (quick panel) | the radios' switches in `/sys/class/rfkill` to read; `rfkill` (util-linux) to block or unblock the Wi-Fi, Bluetooth and WWAN radios |
| Battery | UPower on the system D-Bus |
| Power profile (quick panel) | `power-profiles-daemon` on the system bus to read; `powerprofilesctl` to set |
| Brightness (OSD, quick panel) | a backlight in `/sys/class/backlight`; `brightnessctl` to change it from the quick panel (the OSD only reads sysfs) |
| Resources | `/proc` and `/sys` only |
| Tray | the session bus: the daemon owns `org.kde.StatusNotifierWatcher` |
| Notifications | the session bus: the daemon owns `org.freedesktop.Notifications`, queued behind any other server (mako, dunst) already running; stop that one first if you want alpheus to take over |
| Media | a player exposing MPRIS on the session bus (alpheus talks MPRIS itself; **`playerctl` is not used**) |
| Launcher | `systemd-run --user` (used to start applications in a scope; a detached spawn is the fallback); a terminal for terminal apps (`foot` by default, `terminal` in `launcher.toml`) |
| Quick panel, power menu and control center Power tab actions | the commands of `[quick]` in `bar.toml`: `alpheus-lock`, `systemctl reboot` and `systemctl poweroff` by default; log out is empty by default |
| Control center (`alpheus`) | the tools of its tabs: `wpctl`, `nmcli`, `bluetoothctl`, `brightnessctl`, `powerprofilesctl`, `systemctl`; `wiremix`, `nmtui` and `bluetui` are opened by default for deeper changes (set `[commands]` in `config.toml`) |
| Workspace switching, focusing a window from the launcher | an external `wm-set` command, see [compositors.md](compositors.md#external-commands) |
| Displays tab, screen profiles on hotplug | nothing external: a compositor that implements `zwlr_output_manager_v1` (the daemon speaks it itself) and the `displays` module |

Not used: `playerctl`, `pactl`, any compositor client such as `hyprctl` or
`swaymsg` (the daemon reads each compositor's socket itself and never writes
to it).

## Starting the daemon

`alpheus-demon` takes no arguments; start it once per session. A second copy
exits with a message. It needs `WAYLAND_DISPLAY` and the variable that
identifies your compositor (`HYPRLAND_INSTANCE_SIGNATURE`, `NIRI_SOCKET`,
`SWAYSOCK` or `MANGO_INSTANCE_SIGNATURE`), so the easiest way is the
compositor's own autostart (below). Without any of those variables the bar
still runs but shows "–" in place of workspaces.

Under systemd, a user unit must import the session environment first. A
minimal sketch (the unit name is yours to choose; this is a generic example, not
shipped):

```ini
# ~/.config/systemd/user/alpheus-demon.service
[Unit]
Description=alpheus bar daemon
PartOf=graphical-session.target
After=graphical-session.target

[Service]
ExecStart=%h/.local/bin/alpheus-demon
Restart=on-failure

[Install]
WantedBy=graphical-session.target
```

For `WAYLAND_DISPLAY` and the compositor's socket variable to reach the unit, the
compositor must run `systemctl --user import-environment WAYLAND_DISPLAY
HYPRLAND_INSTANCE_SIGNATURE ...` (or `dbus-update-activation-environment
--systemd --all`) at startup. The daemon exits 1 on a failure of its event
loop, which `Restart=on-failure` relaunches; a compositor ending the session
exits 0. After editing `bar.toml`, run "Reload the bar" from the Tools menu (or restart the daemon):
with `[tools] reload` unset, the daemon starts itself again in place, same pid, so neither systemd nor the compositor sees it
end (theme files reload live).

## Compositor wiring

Autostart `alpheus-demon` and bind its surfaces to keys: alpheus sets no bind itself, and a surface
with no key is only reachable the long way (typing `/` in the launcher, the control center). The
blocks below bind every surface; keep the ones you want and change the keys to taste. They may
collide with your compositor's own binds (a stock Sway config uses Mod+Space, Mod+S and Mod+A for
focus and layout): check yours before keeping them.

| Key | Opens |
| --- | --- |
| Mod+Space | the launcher (`--toggle`) |
| Mod+X | the Tools menu (`--tools`): every action of the shell, searchable |
| Mod+S | the quick settings panel (`--quick`) |
| Mod+A | the control center (`alpheus`, or `alpheus-launch --center`: the daemon opens it in its own terminal window, app id `alpheus`, which you float with a rule) |
| Mod+N | the notepad (`--notes`) |
| Mod+Shift+V | the clipboard history (`--clipboard`; turn it on first in the control center, Settings › Automations) |
| Mod+Escape | the lock screen (`alpheus-lock`) |
| Alt+Tab | the window switcher (`--windows`) |
| Print, Shift+Print | a screenshot of the screen, of an area (`--capture full`, `--capture area`) |
| the brightness keys | `brightnessctl`, then the OSD's pill (`--osd brightness`) |

The quick panel and the ⏻ menu show a Log out button only once you give it a command, since none
fits every compositor. Under systemd-logind this one ends your graphical session on any of them,
whether the daemon runs from the compositor or as a systemd user unit (`auto`, not `self`: a unit is in
no session):

```toml
# bar.toml
[quick]
logout = ["loginctl", "terminate-session", "auto"]
```

Mango and Sway are the compositors alpheus is used and tested
on for real; Hyprland and niri are supported and tested against fakes and recorded event streams, not
on a real session. These snippets are examples to adapt; the key names are
yours. Window-rule syntax changes between compositor versions, so check your
own version's manual for the floating rule.

`alpheus-launch` exits 3 when the daemon is not running, which lets a bind fall
back to another launcher: `alpheus-launch --toggle; [ $? -eq 3 ] && fuzzel`
(inside `sh -c '...'` for compositors that do not run a shell). Do not use `||`:
exit 2 (busy, no answer, protocol error) would open the other launcher too.

### Mango

Mango's configuration syntax follows mangowc's `config.conf` conventions (alpheus
only reads its socket):

```
exec-once=alpheus-demon
bind=SUPER,space,spawn,alpheus-launch --toggle
bind=SUPER,x,spawn,alpheus-launch --tools
bind=SUPER,s,spawn,alpheus-launch --quick
bind=SUPER,a,spawn,alpheus
bind=SUPER,n,spawn,alpheus-launch --notes
bind=SUPER+SHIFT,v,spawn,alpheus-launch --clipboard
bind=SUPER,Escape,spawn,alpheus-lock
bind=ALT,Tab,spawn,alpheus-launch --windows
bind=NONE,Print,spawn,alpheus-launch --capture full
bind=SHIFT,Print,spawn,alpheus-launch --capture area
bind=NONE,XF86MonBrightnessUp,spawn_shell,brightnessctl set 5%+ && alpheus-launch --osd brightness
bind=NONE,XF86MonBrightnessDown,spawn_shell,brightnessctl set 5%- && alpheus-launch --osd brightness
windowrule=isfloating:1,appid:alpheus
```

### Sway

```
exec alpheus-demon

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
bindsym XF86MonBrightnessUp exec 'brightnessctl set 5%+ && alpheus-launch --osd brightness'
bindsym XF86MonBrightnessDown exec 'brightnessctl set 5%- && alpheus-launch --osd brightness'
for_window [app_id="alpheus"] floating enable, resize set 1000 700
```

### Hyprland

```ini
exec-once = alpheus-demon

bind = SUPER, space, exec, alpheus-launch --toggle
bind = SUPER, X, exec, alpheus-launch --tools
bind = SUPER, S, exec, alpheus-launch --quick
bind = SUPER, A, exec, alpheus
bind = SUPER, N, exec, alpheus-launch --notes
bind = SUPER SHIFT, V, exec, alpheus-launch --clipboard
bind = SUPER, Escape, exec, alpheus-lock
bind = ALT, Tab, exec, alpheus-launch --windows
bind = , Print, exec, alpheus-launch --capture full
bind = SHIFT, Print, exec, alpheus-launch --capture area
bind = , XF86MonBrightnessUp, exec, brightnessctl set 5%+ && alpheus-launch --osd brightness
bind = , XF86MonBrightnessDown, exec, brightnessctl set 5%- && alpheus-launch --osd brightness
windowrule = float on, size 1000 700, center on, match:class alpheus
```

(The `windowrule` line uses the 0.5x syntax; older Hyprland versions write
`windowrulev2 = float, class:alpheus`.) Hyprland re-fires a held press
bind; the daemon ignores a second `--quick` or `--toggle` arriving within 250 ms.

### niri

```kdl
spawn-at-startup "alpheus-demon"

binds {
    Mod+Space { spawn "alpheus-launch" "--toggle"; }
    Mod+X { spawn "alpheus-launch" "--tools"; }
    Mod+S { spawn "alpheus-launch" "--quick"; }
    Mod+A { spawn "alpheus"; }
    Mod+N { spawn "alpheus-launch" "--notes"; }
    Mod+Shift+V { spawn "alpheus-launch" "--clipboard"; }
    Mod+Escape { spawn "alpheus-lock"; }
    Alt+Tab { spawn "alpheus-launch" "--windows"; }
    Print { spawn "alpheus-launch" "--capture" "full"; }
    Shift+Print { spawn "alpheus-launch" "--capture" "area"; }
    XF86MonBrightnessUp { spawn "sh" "-c" "brightnessctl set 5%+ && alpheus-launch --osd brightness"; }
    XF86MonBrightnessDown { spawn "sh" "-c" "brightnessctl set 5%- && alpheus-launch --osd brightness"; }
}

window-rule {
    match app-id="alpheus"
    open-floating true
}
```

### Any other layer-shell compositor

The bar, launcher, notifications, OSD and quick panel only need layer-shell and
xdg-shell popups. Autostart the daemon and bind keys as above. Workspaces and
the window title are empty there (see [compositors.md](compositors.md)).

## Checking that it works

```sh
alpheus-demon            # in a terminal of the session: the log goes to standard error
alpheus-launch --toggle  # opens the launcher; exit code 3 means the daemon is not running
alpheus                  # the control center; 1 to 9 switch tabs, q quits
```

The first log lines name the detected compositor (`compositor: Sway ($SWAYSOCK)`)
and warn about any invalid configuration file.

The polkit authentication agent (`alpheus-polkit`, off until its unit is enabled) is described in [features/polkit.md](features/polkit.md).

## The keyring prompt and the pinentry

Optional. `alpheus-keyring-prompt` and `alpheus-pinentry` replace gcr's `gcr-prompter` and
`pinentry-gnome3` ([features/keyring-prompt.md](features/keyring-prompt.md)). They are built with
the workspace; the release `.deb`, `.rpm` and tarball do not carry them yet.

1. **Install the two D-Bus service files** where your session bus finds them
   (`/usr/share/dbus-1/services/` or `~/.local/share/dbus-1/services/`):
   `org.gnome.keyring.SystemPrompter.service` and `org.gnome.keyring.PrivatePrompter.service`, from
   `crates/guard/alpheus-keyring-prompt/*.service.in` with `@bindir@` replaced by the directory of
   `alpheus-keyring-prompt`. The Nix package installs them.
2. **Make sure gcr's two prompter service files lose.** gcr 3 installs files for the same two
   names, `org.gnome.keyring.SystemPrompter.service` and `org.gnome.keyring.PrivatePrompter.service`.
   When a name has files in several service directories, the bus takes the first directory it
   searches (`dbus-daemon(1)`, `<servicedir>`): the session bus searches
   `~/.local/share/dbus-1/services/` before each `$XDG_DATA_DIRS` entry such as
   `/usr/share/dbus-1/services/`, so a user-level install of step 1 overrides gcr's files. A system
   install puts its files next to gcr's under the same file names: there, remove or divert gcr's two
   files (the rest of gcr and `gcr-prompter` can stay; nothing else uses them). On NixOS each
   package of `services.dbus.packages` is its own directory, listed in `/etc/dbus-1/session.conf`
   in the order the modules build the list: rather than count on that order, strip gcr's two files
   with an overlay (the gnome-keyring module adds gcr to the list).
3. **Set the pinentry** in `~/.gnupg/gpg-agent.conf` and restart the agent
   (`gpgconf --kill gpg-agent`):

   ```
   pinentry-program /path/to/alpheus-pinentry
   ```

The bus starts the keyring prompt with its own activation environment, which needs
`WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR`: have the compositor's startup run
`dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_RUNTIME_DIR` before anything
asks for a password. Without them the prompt finds no compositor and answers "no". gpg-agent hands
its own environment to the pinentry, so a stale `WAYLAND_DISPLAY` there cancels at once.
