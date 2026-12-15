# The Wi-Fi QR code

`alpheus-wifi-qr`: a small program that shows the QR code of the Wi-Fi network you are connected
to, so a phone can join it with its camera. It is not resident: it runs when asked, draws one card
and exits. This page says what it does, how to use it, how it is built, which rules the tests
enforce on it and what it costs. It describes the code as it is today.

## What it does

- Reads the active Wi-Fi connection through `nmcli`, then its profile, and only if the network may
  be shared, its password (NetworkManager stores it; the program asks for nothing else).
- Draws a card over a screen dimmed to black at 40 %, in the theme's font: the code (black modules
  on a white tile with its four-module quiet zone, whatever the theme), the network's name and its
  password in clear, under the title `Wi-Fi QR code`.
- Closes on Esc, Enter, `q`, a click, and by itself after 2 minutes.
- Says why when there is no code, in the card: `Not connected to a Wi-Fi network`, `Enterprise
  networks cannot be shared by QR code`, `Enhanced Open networks cannot be shared by QR code`, `The
  password is not stored here: no QR code is possible` (a password NetworkManager does not keep),
  `This network's name cannot be put in a QR code`, `Could not read the password`,
  `Could not run nmcli` (nmcli cannot be started). An open network
  shows its code with `Open network, no password`.

## Use

```sh
alpheus-wifi-qr                  # the active Wi-Fi connection
alpheus-wifi-qr --uuid <uuid>    # a stored connection (its uuid, as nmcli lists it)
```

Anything else on the command line exits with status 2. The exit status is 0 when the card closed,
2 when no card could be shown.

## Configuration

None.

## How it is built

- **`nm`** runs `nmcli` through the executor, three steps in order: the active connections
  (`-g UUID,TYPE`), the profile (`-g` of the name, hidden flag, key management and the two flag
  fields), then the password (`-s -g` of the one field), never as an argument and never before
  the profile was accepted. nmcli's terse output escapes `:` and `\` with a backslash and nothing
  else; a field is printed only when its setting exists, so an open network gives two lines.
- **`payload`** is the pure half: which networks may be shared, and the `WIFI:` string a phone
  reads (`\ " : ; ,` escaped in the name and the password).
- **`code`** encodes the payload with `qrcodegen`, error correction Medium, no boosting; the mask
  is the encoder's own choice (the standard leaves it free), everything else is pinned against
  `qrencode`'s matrix by a test.
- **`app`** is the card's driver over `alpheus-card`: the picture body, the close timer (the
  program's only timer, armed when the card shows) and the one-card lock shared with the other
  prompts.
- **The password** lives in a `Secret` (locked buffer, wiped on drop); the buffer `nmcli`'s answer
  came in is wiped as soon as its bytes are in it. The process sets `PR_SET_DUMPABLE` 0 and
  `RLIMIT_CORE` 0 first. `qrcodegen` keeps its own unwiped copy of the payload while it encodes:
  the process is undumpable and ends when the card closes.

## Rules it keeps

Enforced by `crates/alpheus-daemon/tests/guardrails_wifi_qr.rs` and
`crates/alpheus-common/tests/boundaries.rs`:

- `harden` runs before the arguments are read and before anything is captured.
- A log line is a fixed word: never the network's name, the password or an argument.
- Nothing that holds the network's name or the password derives `Debug`, and no format hole prints
  them.
- The capture buffer of the password is wiped on every path.
- The card's turn is asked once the network was read; the close timer is armed once.
- `qrcodegen` is in this program's tree alone; the program carries no bus, no daemon, no ratatui.

## What it costs

Nothing while it does not run: no resident process, no timer, no thread. While the card is up it
is one calloop loop with the Wayland connection and the close timer.
