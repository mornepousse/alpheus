# The network's extras: the captive portal and the Wi-Fi QR code

Two small things around the network module. A **captive portal** (the login page a hotel or café
Wi-Fi puts in front of the internet) is told to you once, and opened only when you click.
`alpheus-wifi-qr` shows the **QR code** of the Wi-Fi network you are connected to, so a phone can join
it with its camera; it is not resident: it runs when asked, draws one card and exits. This page says
what they do, how to use them, how they are built, which rules the tests enforce on them and what they
cost. It describes the code as it is today.

The module itself is described with [the bar](bar.md). A VPN that is up is counted by the `vpn`
module of the default list, in the moving zone, so that the network's width never changes; a
`modules` list without `vpn` keeps the badge on the network module.

## The captive portal

### What it does

- NetworkManager's `Connectivity` 2 (portal) is the signal, read with the rest of the network module's
  state; 3 (limited) keeps `limited connectivity`, and 0, 1 and 4 say nothing.
- **With alpheus's own notification server**, one bubble per portal: `Wi-Fi login needed` (`Network
  login needed` when the primary link is not a Wi-Fi), body `Click to open the login page`. A click on
  it (or Enter in the panel) runs the opener; there is no drawn button, as the scheduled shutdown's
  `Cancel`. It closes by itself when the state reaches full connectivity. The server must hold its name:
  the key never starts it, and do-not-disturb and rules apply as for any bubble.
- **Once per episode.** The edge into portal gives one bubble; going back and forth between portal and
  limited, or NetworkManager's re-check every 300 s, does not repeat it. The episode ends when
  NetworkManager reports full connectivity, the network goes offline or NetworkManager leaves the bus.
  A daemon started inside a portal sees an edge and gives one bubble.
- **Without the server, or without the bubble**, the tooltip of the network module reads `login needed`
  in place of `limited connectivity` (the glyph stays the `!`), and the Wi-Fi detail gains a `Log in…`
  row above `More…` while in portal state: Enter or a click runs the opener, as the bubble does.
- **From the control center.** The Network tab's `Log in…` row sends `portal login` on the daemon's socket:
  the opener runs exactly as the bubble's click runs it, only in portal state (`no login page` otherwise,
  and nothing runs). The page's address never crosses the socket.
- **Checking again.** Opening the Wi-Fi detail while in portal or limited state runs `nmcli networking
  connectivity check` once, so a user back from the login page sees the state clear. Never on a timer,
  never on the click that opens the page.
- **Nothing opens without the click.** No automatic browser, no key to enable one.
- **The URL** is NetworkManager's `ConnectivityCheckUri` when it starts with `http://`, is ASCII without
  space or control character and is at most 512 bytes; else `http://nmcheck.gnome.org/check_network_status.txt`.
  Never `https://`: a portal cannot answer TLS for another host, and the plain request is what gets
  redirected to the login page.

### Configuration

```toml
[network]
portal = ["xdg-open"]    # the opener's argv, the URL appended as the last argument; [] = no bubble, no Log in… row
```

`["firefox", "--new-window"]` works too. A blank program or an argument holding a NUL refuses the file, with
the line. `[]` leaves the tooltip's `login needed` alone: it only names the state the `!` shows.
The key is in [configuration.md](../configuration.md#network).

### On NixOS: the check URI

NixOS's NetworkManager module sets no `[connectivity] uri`, so `Connectivity` stays 0 and no portal is
ever reported: the feature is silent, and alpheus shows no hint. To get portal detection:

```nix
networking.networkmanager.settings.connectivity = {
  uri = "http://nmcheck.gnome.org/check_network_status.txt";  # its body is NM's default response
  interval = 300;                                              # seconds, NM's default
};
```

Each check tells the host the machine's public address every 5 minutes and on each new connection;
Fedora's `http://fedoraproject.org/static/hotspot.txt` (with `response = "OK"`) works the same. Which
host, if any, is your choice.

### How the portal is built

- **The read** is nothing new: `crates/shell/alpheus-sources-dbus/src/nm/network.rs` already reads the root's properties with one
  `GetAll`, and `Connectivity` is among the watched ones. `NetState::Online` carries a `Reach` (`Full`,
  `Limited`, `Portal { uri }`); the URI is copied from the same answer and only in portal state.
- **`features/portal/`**: `mod.rs` the pure machine (the state in, a bubble, a close or nothing out;
  armed, the episode's bubble id), `config.rs` the `[network]` table, `app.rs` the wiring over the
  notification server and the executor. The click reaches it the way the scheduled shutdown's does.
- **The open** is a spawn of the configured argv plus the URL through the executor; the log line is
  `portal: open` or `portal: open could not start (<word>)`.

### What the portal's tests enforce

- One bubble per episode, none on 3, 0 or 1, none without the server, the bubble closed at 4; the
  episode resets only on raw 4, offline or NetworkManager leaving the bus.
- Nothing spawns on the edge: only the click, the `Log in…` row or Enter spawns the argv plus the URL.
- `[]` gives neither bubble nor row; the `Log in…` row shows only in portal state; the detail's check
  runs only in portal or limited state.
- A log line of the portal or of the share tag names no SSID, URL or argv
  (`crates/shell/alpheus-daemon/tests/guardrails_network.rs`).

### What the portal costs

No new source, thread, timer or wake-up: it rides the `Connectivity` value the network module already
reads. A few bytes of state, and a URI copied only while a portal is reported. Measured with the Wi-Fi
QR card in [measurements.md](../measurements.md#network-extras-2026-12-15).

## The Wi-Fi QR code

### What it does

- Reads the active Wi-Fi connection through `nmcli`, then its profile, and only if the network may
  be shared, its password (NetworkManager stores it; the program asks for nothing else).
- Draws a card over a screen dimmed to black at 40 %, in the theme's font: the code (black modules
  on a white tile with its four-module quiet zone, whatever the theme), the network's name and its
  password in clear, under the title `Wi-Fi QR code`.
- Closes on Esc, Enter, `q`, a click, and by itself after 2 minutes.
- Says why when there is no code, in the card: `Not connected to a Wi-Fi network`, `Enterprise
  networks cannot be shared by QR code`, `Enhanced Open networks cannot be shared by QR code`, `The
  password is not stored here: no QR code is possible` (a password NetworkManager does not keep),
  `This network's name cannot be put in a QR code`, `WEP passphrases cannot be shared by QR code`
  (NetworkManager derives the key from a passphrase, so the stored text is not the key),
  `Could not read the Wi-Fi state` (the active connection or the profile could not be read),
  `Could not read the password`, `Could not run nmcli` (nmcli cannot be started). An open network
  shows its code with `Open network, no password`.

### Use

```sh
alpheus-wifi-qr                  # the active Wi-Fi connection
alpheus-wifi-qr --uuid <uuid>    # a stored connection (its uuid, as nmcli lists it)
```

Anything else on the command line exits with status 2. The exit status is 0 when the card closed,
2 when no card could be shown.

### Where it is started from

- The Wi-Fi detail of the quick panel: the connected network's row carries a `share` tag; `s` on that
  row, or a click on the tag, opens the card (Enter already disconnects that row). The tag shows only
  when the program is installed: on the `$PATH`, else beside the daemon (a `stat` per folder when the
  panel opens; the control center looks the same way when it starts).
- The Tools menu: `Wi-Fi QR code` in the Quick settings category, no default letter, shown when the
  program is installed. It shares the active Wi-Fi; with none, the card says `Not connected to a Wi-Fi
  network`.

Both close their box or panel first.

### Does NetworkManager ask polkit for the password?

Read from the sources, not tried: the password of a profile that every user shares is a secret of a
`settings.modify.system` operation. NetworkManager's policy file gives that action `auth_admin_keep` to
an active local session, so with the stock policy an administrator's password is asked; but NixOS's
NetworkManager module adds a rule that answers `YES` to every `org.freedesktop.NetworkManager.*` action
for members of the `networkmanager` group (`nixos/modules/services/networking/networkmanager.nix`,
`polkitConf`). A user in that group reads the secret with no prompt; one outside it is prompted, and
alpheus's polkit agent (or any) shows the request. A profile restricted to the user is `settings.modify.own`,
`yes` for an active session. Either way the program only waits for `nmcli`, and says `Could not read the
password` when it is refused. Whether it holds on your machines is the one thing only a real trial tells.

### Configuration

None: it runs only on request, costs nothing otherwise, and its program absent hides its two entry points.

### How it is built

- **`nm`** runs `nmcli` through the executor, three steps in order: the active connections
  (`-g UUID,TYPE`), the profile (`-g` of seven fields: the name, hidden flag, key management, the two
  flag fields, the WEP key index and the WEP key type), then the password (`-s -g` of the one
  field), never as an argument and never before the profile was accepted. nmcli's terse output escapes `:` and `\` with a backslash and nothing
  else; a field is printed only when its setting exists, so an open network gives two lines.
- **`payload`** is the pure half: which networks may be shared, and the `WIFI:` string a phone
  reads (`\ " : ; ,` escaped in the name and the password).
- **`code`** encodes the payload with `qrcodegen`, error correction Medium, no boosting; the mask
  is the encoder's own choice (the standard leaves it free), everything else is pinned against
  `qrencode`'s matrix by a test.
- **`app`** is the card's driver over `alpheus-card`: the picture body, the close timer (the
  program's only timer, armed at program start) and the one-card lock shared with the other
  prompts.
- **The password** lives in a `Secret` (locked buffer, wiped on drop); the buffer `nmcli`'s answer
  came in is wiped as soon as its bytes are in it. The process sets `PR_SET_DUMPABLE` 0 and
  `RLIMIT_CORE` 0 first. Only the `Secret`s are on pages of their own and `mlock`ed (one to three
  per card): the password also passes through the executor's capture `Vec` (a plain, unlocked heap
  buffer, wiped after use) and `qrcodegen`'s own buffers, both unavoidable for drawing the code.
  `qrcodegen` keeps its own unwiped copy of the payload while it encodes:
  the process is undumpable and ends when the card closes.

### Rules it keeps

Enforced by `crates/guard/alpheus-guard-tests/tests/guardrails_wifi_qr.rs`,
`crates/guard/alpheus-guard-tests/tests/boundaries.rs` and `crates/shell/alpheus-arch/tests/it/boundaries.rs`:

- `harden` runs before the arguments are read and before anything is captured.
- A log line is a fixed word: never the network's name, the password or an argument.
- Nothing that holds the network's name or the password derives `Debug`, and no format hole prints
  them.
- The capture buffer of the password is wiped on every path.
- The card's turn is asked once the network was read; the close timer is armed once.
- `qrcodegen` is in this program's tree alone; the program carries no bus, no daemon, no ratatui.

### What it costs

Nothing while it does not run: no resident process, no timer, no thread. While the card is up it
is one calloop loop with the Wayland connection and the close timer.
