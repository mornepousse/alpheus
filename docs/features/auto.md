# Automatic behaviours

Opt-in behaviours of the desktop, each switched on by its own key of the `[auto]` table of
`bar.toml`. This page says what each one does, how to configure it, the rules it keeps and what it
costs. It describes the code as it is today; power saving, Shield, smart audio and the night light are written.

## What it does

A key that is left out costs nothing: no source, no watch, no timer, no wake-up, no D-Bus read. Each
behaviour is a small state machine that is fed by messages the daemon already receives and answers
with orders; the daemon carries the orders out through the executor and the notification server.

What alpheus did is kept in memory only: a restart forgets it. What you did by hand is never undone,
and what you undid is never redone.

### Power saving

With `power_saver = 20`, once the battery is discharging and at or under 20 %, alpheus:

- sets the `power-saver` profile (`powerprofilesctl set power-saver`), and
- lowers the backlight by one step of the quick panel's brightness row (`[quick] step`), never below
  the row's minimum (`brightnessctl`, on the device `[osd] backlight` names, else the first one),
- tells you in a bubble ("Power saving", "Battery at 20 %: power saver on, screen dimmed"), only
  while alpheus's own notification server already serves (the `notifications` module): the key
  does not start it, and without it the bubble is dropped and never retried.

It acts once, on the edge: a level that wavers around the threshold never fires twice in one
discharge. It arms again only after the battery was charging, full or pending charge.

When the charger comes, the profile and the brightness alpheus changed go back, unless you changed
them in between:

- The profile goes back only if the active one is still `power-saver` and no other profile was seen
  since alpheus's own change was echoed by the daemon. A `power-saver` that was already on at the edge
  is yours: it is neither saved nor restored.
- The brightness goes back only if the level read now is the one alpheus set, give or take one step
  of the device's own scale (a screen with a maximum of 10 reads back in tens).
- Each is judged on its own: moving the screen by hand does not stop the profile coming back.

Without power-profiles-daemon only the brightness part runs; without a backlight only the profile
part; without a battery the key does nothing. A charge that cannot be read (`Unknown`) neither fires
nor re-arms, except when a line power device is online: then it counts as mains, so the battery
re-arms and the restore runs. With the mains absent or offline it does nothing.

### Shield

With `shield = { trusted_wifi = ["Home", "Office"] }` and a configured `[shield]`
([Shield mode](shield.md)):

- On a Wi-Fi whose name is not in `trusted_wifi`, alpheus switches Shield on, with Shield's own
  command (`[shield] on`) and its own notice and hook: there is no bubble of its own. When that
  command asks for a password (a `pkexec`), the prompt opens at once, once per connection.
- On a trusted Wi-Fi or on Ethernet alone, it switches Shield off, only if alpheus switched it on.
  "Alpheus switched it on" becomes true when the flag appears after alpheus's own command, never at
  its start. A Shield you turned on yourself is never turned off.
- A Shield you turned off while on an untrusted Wi-Fi stays off on that connection; a new connection
  (NetworkManager makes one at each activation) is judged afresh. So is a Shield you found already
  on: if you turn it off there, alpheus does not turn it on again.
- A command that failed, or whose password prompt you cancelled, is not tried again on that
  connection.
- Offline, or a VPN alone, changes nothing: a VPN does not make a café Wi-Fi trusted.
- With a cable and a Wi-Fi up at once, the Wi-Fi decides.
- Names are compared exactly, upper and lower case included. `trusted_wifi = []` makes every Wi-Fi
  untrusted. A Wi-Fi whose name cannot be read (its access point went away between two reads) gives no verdict: nothing is decided, and the next network change judges again.
- While Shield's state is unknown nothing is ordered; it is judged as soon as the flag is read.
- A switch that meets another Shield command still running is judged again when that command ends.
- A failed `off` order is not retried: a cancelled password prompt is never asked twice for it.
- A restart forgets what alpheus did: a Shield that alpheus switched on is, after the daemon restarts,
  no longer known as alpheus's, so it stays on until you switch it off.

The name never leaves the D-Bus thread: it is compared there and dropped, so no log line, hook
variable, message or command line can carry it.

### Smart audio

`headset_pause = true`. A Bluetooth headset that was the default output disconnects while players play:
every player in the `Playing` state that can pause gets an MPRIS `Pause`. If the same headset is the
default again within 10 minutes, each player that is still paused where alpheus left it gets a `Play`.

- The headset is known by its Bluetooth address, read from the default sink's PipeWire node
  (`bluez_output.AA_BB_CC_DD_EE_FF.…`). It is kept in memory only and never logged.
- It pauses only when the headset is really gone. Switching the default to another output by hand
  while the headset is still connected pauses nothing. PipeWire can report a disconnect as the default
  naming no node, or as one batch that removes the headset's node and moves the default together; the
  sound state carries the Bluetooth output that batch removed (`SoundState::departed`) so that both are
  told from a switch by hand. BlueZ is not read: the sink's change is the faster signal, and the
  Bluetooth state carries no address. This is a technical choice.
- MPRIS does not say which output a player uses, so every player that plays is paused, as a phone does.
- A player is resumed only if nobody touched it: its status and its title changed once in total, the
  echo of alpheus's own pause. A player the user played, stopped or skipped in between is left alone,
  and so is one that went away or that cannot pause.
- Past 10 minutes, with another headset, or with the sound source down, nothing is resumed and the
  memory is cleared. There is no timer: the window is checked when a headset comes back. A headset that
  goes and returns through another Bluetooth headset resumes too, if it is the default again in time.
- A wired output going away, or a headset that leaves with nothing playing, orders nothing.
- A headset that switches profile (A2DP to HFP and back, a call) can give a short pause and then a
  resume: the output leaves for a moment and returns inside the window.
- Making the arriving headset the default is WirePlumber's job; alpheus does not set it.
- It does not start the notification server and gives no bubble.

### Night light

`[auto] night_light = { ... }` warms the screen through `wlr-gamma-control-unstable-v1`, by the sun
(`latitude`, `longitude`) or by the clock (`from`, `to`, which must differ: a config with `from == to` is refused, naming
the key; a night under an hour is allowed), at `temperature` kelvin, in 30-minute ramps.
The row of the quick panel and the Tools entry switch it by hand (`auto`, `on until 07:12`, `off until
07:12`): a switch holds until the next transition. The control center's Displays tab drives the same
light by the socket (`night-light`, `night-light auto|on|off`): a choice goes through the same rule as
the toggle (a choice equal to the schedule is no hold, `auto` clears one), is refused while the light
is in use, and is answered from memory.

- By day (6500 K) no gamma control is held, so the compositor's own ramp is back.
- An output that refuses its control (DisplayLink, a virtual output, a second gamma client holding it)
  is skipped: the other outputs keep following the light and the toggle works. The row reads `in use`
  (dim) only when every control asked for has failed, and the toggle then does nothing.
- No timer of its own: the clock's tick (a minute, or a second with a seconds clock; it runs whenever
  the daemon does) applies what the schedule gives now, so a laptop asleep across a dusk is caught up
  at the first tick. A minute is read once.
- Without the key nothing is bound; without the compositor's gamma global the row is hidden.

## Configuration

The night light, the power saver threshold, the headset pause and the trusted Wi-Fi list are also settable from the control center (Settings › Automations). The night light's machine is created, replaced or dropped at once (the gamma manager bound or released; switching to a place seeds it at 0.00, 0.00 until edited); the others restart the daemon, after a confirmation, when they start or stop a source, and the trusted Wi-Fi list always does. See [settings.md](settings.md).

See [`[auto]`](../configuration.md#auto). `power_saver` is an integer from 5 to 50; `shield` needs
`[shield]` and its `trusted_wifi` may be empty; `headset_pause` is a boolean.

## How it is built

`crates/shell/alpheus-daemon/src/features/auto/`: `config.rs` (the table), `power.rs`, `shield.rs` and `headset/mod.rs` (the
pure machines), `night.rs` (the schedule), `gamma/mod.rs` (the only file that speaks the gamma protocol), `app.rs` (the glue: `AutoApp`, and `App::auto_feed` and `App::auto_run`). The machine never reads a
clock or a file: the glue judges a battery reading together with the profile of the same publish (the battery message is
kept until the profile message that follows it), and reads the backlight only when that can matter:
at the edge, or while a dimmed screen waits for the mains.

Shield's uplink is read on the D-Bus thread (`crates/shell/alpheus-sources-dbus/src/nm/uplink/mod.rs`), with the network domain and
only when `[auto] shield` is set: the first activated Wi-Fi connection (else Ethernet), the number
that ends its active connection's path, and whether its SSID is in the list. `Msg::Uplink` carries
that and nothing else, last in a publish, and the bar ignores it. The glue gives the machine Shield's
state with each uplink; a Shield order runs `shield_switch`, and `features/shield/app/mod.rs` tells the machine
each flag edge, each failed switch and each command that ended (`tell_auto`).

## Rules it keeps

- A log line is a fixed word (`auto: profile`, `auto: brightness`, with `could not start (<word>)`
  when the command did not start): never a percentage, a device or a command line
  (`auto_logs_carry_no_private_value`).
- The executor is the only way a command runs.
- Never fight the user (above); `power::tests` and `shield::tests` pin each case.
- No SSID reaches a log line, a hook or a message (`shield_tells_the_automatic_machine_and_names_no_ssid`,
  `no_ssid_is_ever_held_or_shown`).

## What it costs

Without `power_saver`: nothing. With it: the battery and power-profile reads the quick panel and the
bar already use, a read of the backlight's two files only at the edge and at the restore, and no timer. It does not start the notification server.

With `shield`: on each network change of the D-Bus thread, one more read of the active connections
and of the one access point (a few `GetAll`), no timer, no thread, no new connection. The uplink
shares the network domain's read: an error in it blanks the network module until the next read, as
any other error of that service does.

With `headset_pause`: the sound source (already the volume module's) and the media consumer
(`Needs::MEDIA`, MPRIS on the session bus, as without the media module); a
sound message reads the players only when the default's Bluetooth address moved, and compares one node name otherwise, no timer, no thread. A pause or a play
is one D-Bus message sent without a reply. A headset that switches between A2DP and HFP can pause
and then resume the player (the output leaves and returns inside the window), two messages and no more.

With `night_light`: the gamma manager and one control per output, held only while the screen is warm
(a table of a few kilobytes in a memfd per output and per ramp step), the clock's tick that already
runs, no timer, no thread.

## No sleep in full screen

Keeping the screen awake while a window is full screen is the compositor's job, not alpheus's: it
knows which window is full screen and whether it is visible, and it already tells the idle daemon
(`hypridle`, `swayidle`) through the idle-inhibit protocol. alpheus has no key for it and adds no
watch for it (`awake_in_fullscreen` is refused as an unknown key). Set it in the compositor's own
configuration:

- Mango: `idle_inhibit_when_fullscreen=1` in `config.conf`.
- Sway: `for_window [all] inhibit_idle fullscreen` (`sway(5)`: the window rule `inhibit_idle`, which
  holds while the view is full screen and visible).
- Hyprland: the window rule property `idle_inhibit` with the mode `"fullscreen"`, for example
  `hl.window_rule({ match = { class = ".*" }, idle_inhibit = "fullscreen" })` (Hyprland's window
  rules page; the older rule syntax of your version may spell it differently).
- niri: no option. niri keeps the screen awake only for what a client asks through the idle-inhibit
  protocol (video players and browsers do while they play).
