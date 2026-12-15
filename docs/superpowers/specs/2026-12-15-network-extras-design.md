# Network extras: the Wi-Fi QR code and the captive portal — design

Date: 2026-12-15. Status: draft for the owner's review. Source: two leads of
`docs/superpowers/notes/2026-12-06-feature-leads.md` ("Wi-Fi QR code", "Captive portal") and the
prior-art notes `.superpowers/sdd/network-extras/prior-art.md`. Choices the owner did not state are
marked **(my call)**.

## Intent

Two small comforts every desktop of the "modern" kind has, and alpheus lacks. A guest or a phone
joins the Wi-Fi by scanning a code instead of typing a 20-character password. A hotel or station
Wi-Fi that wants a login page says so, instead of a bar showing `!` and a browser that hangs.

alpheus already holds most of what they need: the Wi-Fi detail of the quick panel knows the
connected network and its profile's uuid, the network module already reads NetworkManager's
`Connectivity` (2 and 3 both become `limited` today, `sources/dbus/network.rs`), and alpheus has its
own notification server and its own card (`alpheus-card`). Neither feature may cost anything while
it is not used.

## Goals

1. **Wi-Fi QR code.** A `Share` action on the connected network in the quick panel's Wi-Fi detail,
   and a `Wi-Fi QR code` entry in the Tools menu. Both open a card: the QR code, the network's name
   and its password in clear under it. Nothing is read or shown before that request.
2. **Captive portal.** When NetworkManager reports a portal, one bubble, `Wi-Fi login needed`, whose
   `Open` opens the login page in the browser. Once per connection episode; nothing opens without
   the click.

## Non-goals

- Wi-Fi Easy Connect (DPP), WPA3's own QR, or reading a QR to join a network.
- A sandboxed login window (GNOME's WebKit helper, Apple's assistant): a web engine is not light.
- Starting connectivity checks: alpheus reads the state NetworkManager has; it never turns checking
  on and never sets a check URL.
- A hook event for the portal, the QR in the control center (half blocks, as nmcli does), a copy of
  the password to the clipboard: later, if asked **(my call)**.

## Anti-goals

- A secret in a log line, an argument list, a `Debug`, the daemon's memory, or anything kept after
  the card closes.
- A browser window the user did not ask for (it would come over a game or a call).
- A loosened guardrail. Two guardrails decide the QR code's shape (below); neither moves.
- A wake-up, thread, timer or new source at rest for either feature.

## 1. Wi-Fi QR code

### Behaviour

- **Where (owner's choice).** In the Wi-Fi detail, the connected network's row gains a `share` tag;
  `s` on that row, or a click on the tag, opens the card **(my call:** Enter already disconnects that
  row, and letters are free in the list; the field that takes letters only exists on a new network**)**.
  In the Tools menu, `Wi-Fi QR code` in the Quick settings category, no default letter **(my call)**,
  shown whenever the card's program is installed; it shares the active Wi-Fi, and the card says
  `Not connected to a Wi-Fi network` when there is none **(my call:** the bar's state knows only the
  primary link, so it cannot tell a Wi-Fi under an Ethernet; a row that hides on a guess is worse**)**.
  Both close their box or panel first.
- **The card (owner's choice: password in clear).** Title `Wi-Fi QR code`, the code, then
  `Network  <ssid>` and `Password  <password>`; a password longer than a row wraps onto a second
  row, never cut **(my call)**. An open network reads `Open network, no password`. Esc, Enter, `q`,
  a click or the compositor closing it ends the card. **The card closes by itself after 2 minutes
  (owner's choice, 2026-12-15)**, so the password does not stay on screen.
- **The code.** Black modules on white whatever the theme, a quiet zone of 4 modules, an integer
  number of pixels per module (no smoothing, no fractional scale): `floor(room / (size + 8))`, at
  least 3 physical pixels; the card widens for the code when its text width is too narrow **(my
  call)**. Error correction Medium **(my call:** a ~100-byte payload stays at version 5 to 8, and
  Medium survives a screen's glare**)**.
- **What cannot be shared** gives the card a message and no code, never a code with an empty or
  wrong password (gnome-control-center issues 2555 and 2908):
  - Enterprise (`wpa-eap`, `wpa-eap-suite-b-192`, and `ieee8021x`, 802.1X with dynamic WEP **(my
    call)**): `Enterprise networks cannot be shared by QR code`.
  - Enhanced Open (`owe`): `Enhanced Open networks cannot be shared by QR code` (NetworkManager
    writes `nopass`, and a phone would then join an open network that does not exist).
  - `psk-flags` (or `wep-key-flags`) with bit 1 (agent-owned) or 2 (not saved):
    `The password is not stored here: no QR code is possible`. The secret is then never asked for.
  - An SSID that is not UTF-8 or holds a control character: `This network's name cannot be put in
    a QR code` **(my call)**.
  - nmcli refused, timed out or answered an empty secret for a secured network: `Could not read
    the password`.
  - nmcli could not be started: `Could not run nmcli`.

### The payload (prior art: NetworkManager's `nmc_wifi_qr_uri_new`, copied)

`WIFI:` then `S:<ssid>;`, `T:<type>;` when there is one, `P:<secret>;` when there is one, `H:true;`
for a hidden network, then a final `;`. In every value `\`, `"`, `:`, `;` and `,` are escaped with
a backslash. Types, as NetworkManager maps `key-mgmt`:

| `key-mgmt` | `T:` | secret |
| --- | --- | --- |
| no security setting | `nopass` | none |
| `none` | `WEP` | `wep-key0` to `wep-key3`, the one `wep-tx-keyidx` names |
| `wpa-psk`, `sae`, `wpa-none` | `WPA` | `psk` |
| `owe`, `wpa-eap*`, `ieee8021x`, anything else | refused (above) | never read |

`T:WPA` covers WPA2, WPA3 and transition mode (phones negotiate SAE). A hex-looking SSID is not
quoted **(my call:** NetworkManager does not, phones read it, and the payload stays NM's**)**.

### Construction

**Why a program of its own (my call).** The daemon cannot read the secret without moving a
guardrail: `GetSecrets` is on the forbidden list of `d_bus_is_confined_to_sources_and_read_only`
(rule 4, the system bus is read-only), and `.capture(` is allowed only to the launcher's scan thread
and Shield's worker (`only_the_runners_capture_and_never_through_a_shell`). So the card is a
short-lived program, `alpheus-wifi-qr`, in a new crate `crates/alpheus-wifi-qr`, over `alpheus-card`,
like the polkit prompt. It gains more than it costs:

- the secret never enters the resident daemon; it lives in a process that is hardened first
  (`harden`: not dumpable, no core) and that ends when the card closes, which drops everything;
- the encoder is linked into that program only: the daemon's binary and PSS do not grow;
- the daemon only `spawn`s an argument list, as it does for any panel action.

**The program.** `alpheus-wifi-qr [--uuid <uuid>]`. Without `--uuid`, the active Wi-Fi profile.
In order:

1. `harden()`, before reading anything.
2. Without `--uuid`: `nmcli -g UUID,TYPE connection show --active`, the first `802-11-wireless` line.
   A uuid is checked as the daemon checks it (`valid_uuid`).
3. `nmcli -g 802-11-wireless.ssid,802-11-wireless.hidden,802-11-wireless-security.key-mgmt,802-11-wireless-security.psk-flags,802-11-wireless-security.wep-key-flags,802-11-wireless-security.wep-tx-keyidx connection show uuid <uuid>`
   (six lines for a secured profile, so the read's cap is six lines): no secret; decides the type or the refusal.
4. Only for a type that has one: `nmcli -s -g 802-11-wireless-security.psk connection show uuid <uuid>`
   (`wep-key0` to `wep-key3` for WEP, by `wep-tx-keyidx`, 0 to 3), with a bound of one line and 128 bytes. The bytes go straight into
   `alpheus_card::secret::Secret`; the capture buffer is wiped in place (volatile writes) at once.
   Through nmcli, not D-Bus **(my call:** nmcli is how alpheus acts on NetworkManager, a test fakes
   it with `FakeExecutor`, and no second system-bus client appears**)**. If NetworkManager asks
   polkit, `alpheus-polkit` prompts; the deadline is 60 s for that reason **(my call)**.
5. Only then `ask_turn` (`alpheus-card`'s one card on screen): the polkit card must be able to show
   during step 4. The payload is built in a wiped buffer, encoded, and the buffer wiped.
6. The card. On close, exit.

The secret is never an argument (the uuid is the only one), never logged, never `Debug`. Log lines
are fixed words (`wifi-qr: shown`, `wifi-qr: refused`, `wifi-qr: no secret`, `wifi-qr: nmcli failed`).

**`alpheus-card` gains a picture.** A third `Body`, a square grid of booleans drawn by `draw.rs` as
filled rectangles on a white tile, at the integer scale above. No text in it, no theme colour.

**The daemon.** The program is found beside the daemon's executable, as `alpheus-polkit` finds its
prompt (`prompt_path`); one `stat` when the Wi-Fi detail or the Tools menu opens, none at rest
**(my call)**. Absent: no `share` tag, no Tools entry. The Share action is a new exact shape in
`every_quick_command_stays_on_the_allowlist` (`<dir>/alpheus-wifi-qr --uuid <uuid>`), the Tools
entry a `BuiltinAction::WifiQr` that spawns `<dir>/alpheus-wifi-qr`. Packaging: the `alpheus-demon`
package builds both crates (`crates = [ "alpheus-daemon" "alpheus-wifi-qr" ]`), as `alpheus-polkit`
ships its prompt.

**The tidy first.** The Wi-Fi list is real work here, so the first batch moves it, alone, to
`features/wifi/` (`quick/wifi.rs` is 993 lines, over the ceiling: the move splits it, the size
entry only goes down); then the `share` tag lands in its own file there.

### The encoder: the `qrcodegen` crate, not a vendored copy (my call)

`qrcodegen` 1.8 (Nayuki, MIT like alpheus, `#![forbid(unsafe_code)]`, no dependency, no feature,
one 1,300-line file, a frozen standard), as a dependency of `alpheus-wifi-qr` only. Vendoring the
same file would give the same binary but break two rules: a 1,300-line production file is over the
800-line ceiling (`size_ceiling.rs` takes no new entry), and the workspace lints and `STYLE.md`
would apply to code we did not write; we would also own Reed-Solomon and mask scoring, the
bug-prone part. `qrcode` pulls `image` by default and is four times the size; `fast_qr` is nine
times. The written reason goes in the pull request and in `docs/decisions.md`.

**Measured before merge** (`docs/measurements.md`): `alpheus-wifi-qr`'s release size with the
encoder and with a stub in its place (the encoder's own cost, expected a few tens of KB); the card's
PSS while shown (headless, as `keyring_memory.rs` does); the daemon's size and PSS against `main`
(expected equal, a few hundred bytes of code apart); nothing of the card left after it closes.

## 2. Captive portal

### Behaviour

- **The signal.** NetworkManager's `Connectivity` 2 (portal) only. 3 (limited) keeps today's
  `limited connectivity`; 0, 1 and 4 say nothing.
- **The bubble (owner's choice).** `Wi-Fi login needed` (`Network login needed` when the primary link
  is not a Wi-Fi **(my call)**), body `Click to open the login page`. Alpheus's bubbles draw no
  buttons: `Open` is the bubble's `default` action, run by a click on it or Enter in the panel, as the
  scheduled shutdown's `Cancel` is **(my call:** drawn action buttons would change every app's
  bubbles; a question below**)**. Normal urgency, timeout 0 (the server gives it `timeout_max`), tag
  `portal` **(my call)**. Closed by alpheus when the state reaches full connectivity.
- **Once per episode (owner's choice).** The edge into 2 gives one bubble. The episode ends, and
  the next edge into 2 may give another, when the state reaches 4 (owner's choice) or the network
  goes offline or NetworkManager leaves the bus **(my call)**. 2 → 3 → 2 does not repeat it, nor NM's
  re-check every 300 s. A daemon started inside a portal sees an edge (one bubble) **(my call)**.
- **Nothing opens without the click.** No automatic browser, no key to enable one.
- **The URL (my call).** `ConnectivityCheckUri` when it starts with `http://`, is ASCII without space
  or control, and is at most 512 bytes; otherwise `http://nmcheck.gnome.org/check_network_status.txt`.
  Never `https://`: a portal cannot answer TLS for another host, and the plain request is what gets
  redirected to the login page. In practice the fixed URL is a fallback only: NetworkManager reports a
  portal only when a check URI is set.
- **The opener.** `[network] portal`, default `["xdg-open"]`, the URL appended as the last argument
  (a configured browser works too: `["firefox", "--new-window"]`).
- **Only with alpheus's server (owner's choice, as `[auto]`).** The bubble is given only while
  alpheus's notification server holds the name; the key does not start the server. Do-not-disturb
  and rules apply as for any bubble.
- **The fallback (my call), with or without the server.** The network module's tooltip reads
  `login needed` in place of `limited connectivity`; the glyph stays the `!` of today. The Wi-Fi
  detail gains a `Log in…` row above `More…` while in portal state; Enter or a click runs the opener,
  like the bubble. A click on the network module already opens that detail, so the page is two
  clicks away even without bubbles.
- **Checking again (my call).** NetworkManager's own check is the source. alpheus asks for one only
  on a user action: opening the Wi-Fi detail while in portal or limited state spawns
  `nmcli networking connectivity check` once (the detail already runs `nmcli device wifi rescan`),
  so a user back from the login page sees the state clear. Never on a timer, never on the click
  (the login is not done yet then).

### Construction

- **The read: nothing new.** `network.rs` already reads the root's properties with one `GetAll`, and
  `Connectivity` is among the signal's watched properties. `NetState::Online`'s `limited: bool`
  becomes `reach: Reach` with `Full`, `Limited` and `Portal { uri: Option<Box<str>> }`; the URI is
  copied out of the same `GetAll` answer, and only in portal state **(my call)**. Hooks, segment and
  tooltip follow the new field.
- **The feature.** `features/portal/`: `mod.rs` the pure machine (state in, `Bubble`, `Close` or
  nothing out; armed, the episode's bubble id), `config.rs` the `[network]` table, `app.rs` the
  wiring, one `App` field typed `crate::features::portal::Portal` (`APP_FIELDS` + 1, as a new feature
  may). The click on a bubble reaches it the way `shutdown_notice_clicked` is reached from
  `notify_activate`; a method that must sit on `App` frees another (ratchet).
- **The open.** `spawn` of the configured argv plus the URL through the executor; the log line is
  `portal: open` or `portal: open could not start (<word>)`, never the URL, the SSID or the argv.
- **NixOS.** Its NetworkManager module sets no `[connectivity] uri`: `Connectivity` stays 0 and no
  portal is ever reported. The feature page says so, with the setting; alpheus shows no hint
  **(my call:** a nag at every start would be noise; the docs are where a user looks**)**.

### Note for the owner (nixos-config, not edited)

To get portal detection on the three machines, in the NixOS configuration:

```nix
networking.networkmanager.settings.connectivity = {
  uri = "http://nmcheck.gnome.org/check_network_status.txt";  # its body is NM's default response
  interval = 300;                                              # seconds, NM's default
};
```

Each check tells the host (here GNOME's) the machine's public address every 5 minutes and on every
new connection; Fedora's `http://fedoraproject.org/static/hotspot.txt` (with `response = "OK"`)
works the same. Which host, if any, is the owner's choice.

## Configuration

```toml
[network]
portal = ["xdg-open"]    # opens the login page, the URL appended; [] = no bubble and no Log in… row
```

**(my call)** A new `[network]` table rather than `[auto]` or `[notifications]`: `[auto]`'s rule is
"every key absent and off by default", and this one is on by default because it costs nothing; the
key is about the network, not the server. `[]` turns the bubble and the `Log in…` row off; the
tooltip's `login needed` stays (it only names the state the `!` already shows). A wrong value (blank
program, NUL) is an error naming the key, like `[quick] wifi_more`.

The QR code has no key **(my call):** it runs only on request, costs nothing otherwise, and its
program absent hides it.

## Tests the builder must write

- **Payload.** The escaping of each of `\ " : ; ,` in an SSID and a password; the `key-mgmt` table
  above (`sae` → `WPA`, no security → `nopass`, `H:true` only when hidden); each refusal; a secured
  network with an empty secret yields a message, never a code. Anonymised SSIDs only.
- **The program, with `FakeExecutor`.** The exact nmcli lines in order; no `-s` line for a refused
  network or for flags 1 or 2; the secret never in an argument list; the turn asked only after the
  secret was read; `--uuid` refused unless `valid_uuid`.
- **Drawing.** The quiet zone is white on every side, every module the same integer size, black and
  white under a dark theme. The encoder checked against a fixture matrix made once with `qrencode`
  for a fake payload **(my call:** no decoder dev-dependency**)**.
- **Guardrails** (`tests/guardrails_wifi_qr.rs`, like `guardrails_keyring.rs`): `harden` first in
  `main`; no format argument in a log line; no `Debug` on what holds the secret; the capture buffer
  wiped; the daemon's `d_bus_is_confined_to_sources_and_read_only` and capture guardrails untouched.
- **Daemon side.** The `share` tag only on the connected row and only with the program present; its
  shape on the quick allowlist; the Tools entry hidden without the program.
- **Portal reading (`FakeBus`).** 2 → `Portal` with the URI, 3 → `Limited`, 0, 1, 4 → `Full`; an
  `https://` or malformed URI → the fixed one.
- **Portal machine.** One bubble per episode; 2 → 3 → 2 no repeat; reset at 4, offline, absent; no
  bubble on 3, 0, 1; none when the server does not hold the name; the click spawns the argv plus the
  URL, nothing spawns on the edge; `[]` gives neither bubble nor row; the bubble closed at 4; the
  `Log in…` row only in portal state; the detail's connectivity check only in portal or limited state.
- **Logs** (`guardrails.rs`, the feature's own entry): `features/portal/` and the Wi-Fi share file
  name no SSID, URL or argv.
- **At rest.** No new entry in `nothing_resident_while_the_launcher_is_closed`; the memory suite with
  no portal and no card equals `main`.

## Cost

- **Portal:** no new source, thread, timer or wake-up: it rides the `Connectivity` value the network
  module already reads. A few bytes of state; a URI copied only while a portal is reported.
- **QR code:** nothing in the daemon but a `stat` when the Wi-Fi detail or the Tools menu opens and a
  `spawn` on request. The card process exists only while shown; its size and PSS are measured above.

## Docs to update

- A new `docs/features/network.md` **(my call:** one page for both, the network's extras**)**: what,
  use, the refusals, the NixOS paragraph, the rules its tests enforce, cost; linked from
  `docs/features/README.md`, `bar.md` (the tooltip), `quick-settings.md` (`share`, `Log in…`, the
  check on opening) and `tools-menu.md` (the entry).
- `docs/configuration.md`: `[network] portal`. `docs/cli.md`: `alpheus-wifi-qr [--uuid]`.
- `docs/decisions.md`: "The Wi-Fi QR code is a program of its own", "The QR encoder is a crate,
  not a copy", "A portal opens only on a click, over http".
- `docs/ARCHITECTURE.md` (crates, the features table, the Wi-Fi move), `AGENTS.md`'s crate list,
  `docs/measurements.md`, `CHANGELOG.md`, `flake.nix` (the package's crates).
- `sources/dbus/wifi.rs`'s header ("Secrets are never asked for") stays true and gains a pointer to
  the card.

## Left to the builder

- nmcli's `-g` output: `:` and `\` escaped when several fields are asked; unescaped and tested with
  fixtures, an SSID holding `:` included.
- Whether reading a system profile's secret prompts through polkit on the owner's machines (NixOS's
  rules let an active local user read them): checked by reading the rules, never by a real nmcli in a
  test; the real trial is the owner's.
- A bubble due while the server does not yet hold its name (a daemon started in a portal): given
  when the server takes the name within the same episode if the timer's deferral path (`SERVER_GRACE`)
  offers a hook, otherwise dropped for good as `[auto]` does.
- The card's layout at scale 1 and 2 on Sway (headless harness), the scale floor, the widening.
- Batches: the Wi-Fi move first (alone), then the portal (no new crate, no new source), then the
  card crate and `alpheus-card`'s picture, then the daemon's two entry points and packaging.

## Answered by the owner (2026-12-15)

1. **`Open` is the bubble's click**, as the scheduled shutdown's `Cancel`; no drawn buttons.
2. **The QR card closes after 2 minutes**, and on Esc, Enter, `q` or a click.

## Settled after the builder check (my call)

- The portal episode resets only on NetworkManager's raw connectivity 4 (full), going offline, or
  NetworkManager leaving the bus; states 0 and 1 do not reset it. The machine's input carries the
  raw state, not only `Reach`.
