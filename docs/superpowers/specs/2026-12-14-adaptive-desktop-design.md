# The desktop adapts: five built-in automatic behaviours — design

Date: 2026-12-14. Status: validated by the owner on 2026-12-14; amended the same day (see "Amendments" at the end). Source: the second round of
`docs/superpowers/notes/2026-12-06-feature-leads.md`, five leads ticked **wanted** under "the desktop
adapts by itself". Choices the owner did not state are marked **(my call)**.

## Intent

alpheus already sees what these behaviours need: the battery and the power profile (UPower,
power-profiles-daemon), the network (NetworkManager), Bluetooth (BlueZ), the sinks (pw-dump), the
players (MPRIS) and the compositor. Today a user who wants the desktop to react writes a script on
an event hook (`docs/features/hooks.md`). The owner wants a desktop that does the right thing by
itself, with no script: the "modern" comfort of macOS, KDE or GNOME, on a potato machine.

alpheus is public: each behaviour is opt-in, a key in `bar.toml`; a key left out costs nothing (no
code path, no watch, no timer, no wake-up).

## Goals

Five behaviours, each switched on by its own key in a new `[auto]` table of `bar.toml`:

1. **Automatic night light.** The screen warms at sunset and cools at sunrise.
2. **Automatic power saving.** On battery under a threshold, the power-saver profile and a lower
   brightness; both restored on mains.
3. **No sleep in full screen.** While the focused window is full screen, the screen neither blanks
   nor locks on idle.
4. **Automatic Shield.** An untrusted Wi-Fi turns Shield on; a trusted network turns it off.
5. **Smart audio.** A Bluetooth headset that leaves pauses the player; if it comes back soon, the
   player resumes.

## Non-goals

- A general rule engine (`when … do …`). Event hooks already give "event → your command".
- Phone continuity, captive portal, Wi-Fi QR, voice, launcher work: other leads, other specs.
- Replacing the idle daemon (hypridle, swayidle). alpheus only holds the screen awake.
- Moving the default sink to an arriving headset: WirePlumber does it already (see Smart audio).

## Anti-goals

- A behaviour that fights the user: anything alpheus turned on by hand is never undone by alpheus,
  and alpheus never re-does what the user just undid (rules below, per behaviour).
- A cost when off, or a busy daemon when on: one wake-up per real transition, never polling.
- A private value in a log line (an SSID, a device name, a player): `AGENTS.md`'s rule holds.

## Approaches

- **A. Five built-in behaviours, one switch each (picked by the owner).** Dedicated code per
  behaviour, on sources the daemon already runs. Opinionated defaults, each tested on its own.
- **B. A rule engine** (`[[rule]] when = "battery < 20" do = "…"`). Flexible, but a small language
  to maintain, document and validate, a duplicate of the hooks, and the work handed back to the user.
- **C. Hook recipes in the docs, no code.** Free, but not automatic, and night light and resume need
  state a hook does not carry (sun times, which player alpheus paused).

## Configuration

```toml
[auto]
night_light   = { latitude = 48.85, longitude = 2.35, temperature = 4000 }
# or, without coordinates: night_light = { from = "21:00", to = "07:00" }; night_light = {} = these defaults
power_saver   = 20                     # percent, 5 to 50; on battery at or under it
shield        = { trusted_wifi = ["Home", "Office"] }
headset_pause = true
```

Each key is absent by default. Shapes **(my calls)**: `night_light` is an inline table whose keys
are all optional (`latitude` and `longitude` together or neither, `from` and `to` as `HH:MM`,
`temperature` in kelvin from 1000 to 6500); `power_saver` is an integer from 5 to 50, nothing else;
`shield.trusted_wifi` may be empty (every Wi-Fi is then untrusted); `headset_pause` is a boolean, `false`
meaning the same as absent. A key with a wrong value is an error naming the key only, like the
other tables (`docs/configuration.md`). Every key and default goes in `docs/configuration.md`.

## 1. Automatic night light

**Behaviour (owner's choice: sun, else fixed hours).**

- With `latitude` and `longitude`: sunset and sunrise are computed offline for the day (a standard
  solar-position formula, no network, no dependency). Without them: fixed hours, `from = "21:00"`,
  `to = "07:00"` by default, both keys settable.
- The change is gradual: from 6500 K to `temperature` (default 4000 K) over 30 minutes ending at
  sunset, and back over 30 minutes starting at sunrise. **(my call:** KDE and GNOME ramp; a jump
  is jarring**)**. Polar days and nights (no sunset, no sunrise) stay at day and night temperature
  respectively.
- **Wake-ups:** one per ramp step while ramping (at most one a minute, 30 steps), then one timer to
  the next transition. Nothing else.
- **The quick settings row.** When `[auto] night_light` is set, the existing night light row drives
  the native light: its switch forces it on or off **until the next transition** (sunset or sunrise),
  then automatic again **(my call:** the "until tomorrow" of GNOME and macOS**)**. A switch during a
  ramp stops the ramp at once and holds the chosen end. The row's state is alpheus's own gamma
  state (no command, no `state` read); it reads `auto`, `on until 07:12`, `off until 21:04` or
  `in use` (another gamma client holds an output) **(my call)**. The `[quick]
  night_light` command row stays for users without `[auto] night_light`; setting both is an error
  naming the two keys **(my call)**.
- **How the colour changes (my call, to verify by the builder):** natively through
  `wlr-gamma-control-unstable-v1`, one gamma ramp per output, kept on output hotplug. No external
  tool. If the compositor does not offer the protocol, the feature is off and the row hidden; the
  daemon logs a fixed line. To check first: Mango and Sway both offer it, and the daemon is the
  only gamma client (a second one, such as hyprsunset or wlsunset left running, is refused by the
  compositor: the row then reads `in use` and alpheus does nothing).

## 2. Automatic power saving

**Behaviour (owner's choice: under a threshold).**

- Trigger: the battery discharging **and** at or under `power_saver` percent. Act once, on the edge;
  it re-arms only after the battery has been on mains, so a level wavering around the threshold
  never fires twice in one discharge **(my call)**.
- Action: the power profile goes to `power-saver` (`powerprofilesctl set`, as the quick settings
  row does), and the brightness goes down by one step of the brightness row **(my call:** one step,
  never below the row's minimum**)**. A bubble says so, through alpheus's own notification server
  while it serves.
- Restore: on mains (charging, full or pending), the profile and the brightness alpheus saved come
  back, **unless** the user changed one of them in between: a value changed by hand is left as it is
  **(the "never fight the user" rule)**. "By hand" means any change of that value that alpheus did
  not make: alpheus knows the value it set and the moment it set it, and the first change it sees
  afterwards that is not the echo of its own action marks the value as the user's **(my call)**.
  A profile already `power-saver` at the edge is the user's: it is neither saved nor restored.
- Without power-profiles-daemon, only the brightness part runs; without a backlight, only the
  profile part; without a battery, the key is accepted and does nothing.
- No new source: the battery and profile watches already exist for the bar and the quick settings.

## 3. No sleep in full screen

**Behaviour (owner's choice: the focused window is full screen).** Firefox and mpv already inhibit
idle while a video plays; this covers games, Chromium, webviews and presentations.

- While the focused window is full screen, alpheus holds an idle inhibition; it releases it as soon
  as the window leaves full screen, loses focus or closes.
- **How alpheus learns full screen (to settle by the builder):** the daemon does not track it today.
  Candidates: `wlr-foreign-toplevel-management-unstable-v1` (a `fullscreen` state per toplevel,
  generic across wlroots compositors) or each compositor's IPC (Sway's `fullscreen_mode`, Mango's
  IPC). Prefer the generic protocol if Mango offers it.
- **How alpheus inhibits (to settle by the builder):** it must work with hypridle on Mango and
  swayidle on Sway. Candidates: a Wayland `zwp_idle_inhibitor_v1` on a daemon surface (risk: many
  compositors honour it only while the surface is visible, and a full-screen window covers the
  bar), or the `org.freedesktop.ScreenSaver` inhibit on the session bus (hypridle honours it by
  default). The builder checks which one holds under a covering full-screen window on both
  compositors before writing code.
- The privacy and keep-awake rows are not changed. Optional: the bar's keep-awake state could show
  "held by full screen"; left out of this spec.

## 4. Automatic Shield

**Behaviour (owner's choice: a trusted list).** Needs `[shield]` configured; `[auto] shield` without
it is an error naming the key.

- Connected to a Wi-Fi whose SSID is not in `trusted_wifi`: Shield turns on (the configured `on`
  command), with a bubble. **(owner's choice)** When that command asks for a password (the owner's
  runs through `pkexec`), the prompt opens at once, once per connection; a cancelled or refused
  prompt, or a failed command, is not retried before the next new connection. "alpheus turned it
  on" becomes true when the flag appears after alpheus's own command, never at its start
  **(my call)**.
- Connected to a trusted Wi-Fi, or to Ethernet: Shield turns off, **only if alpheus turned it on**.
  Shield turned on by hand (quick settings, verb, terminal) is never turned off by alpheus.
- Turned off by hand while on an untrusted Wi-Fi: alpheus does not turn it on again for that
  connection; the next new connection is judged afresh.
- Offline, or a VPN coming and going: no change **(my call:** a VPN does not make a café Wi-Fi
  trusted for USB or the firewall**)**.
- The SSID never reaches a log line or a hook variable; the comparison is exact, case-sensitive.

## 5. Smart audio

**Behaviour (owner's choice: pause, then resume).**

- A Bluetooth headset that was the default sink disconnects while a player plays: alpheus pauses
  every player in the `Playing` state (MPRIS `Pause`), before the sound falls back to the speakers
  as far as timing allows **(my call:** MPRIS does not say which sink a player uses; pausing all
  that play is what phones do**)**. The headset is recognised by its Bluetooth address (from the
  sink's properties or BlueZ), held in memory only, never logged.
- The same headset reconnects within 10 minutes and becomes the default sink again: alpheus resumes
  those players (`Play`), **only if** it is still paused where alpheus left it (the user did not play,
  stop or change it in between) **(my call:** the 10 minutes**)**.
- Switching the default sink to the arriving headset is WirePlumber's job; alpheus does not set it.
- **Timing (to check by the builder):** the sink can vanish before BlueZ reports the disconnect.
  The pause must follow whichever signal comes first: the default sink going away is the faster
  one, from the sound thread's pw-dump model.

## Construction

- A new feature directory, `crates/alpheus-daemon/src/features/auto/`, one module per behaviour,
  on the layout and rules of `docs/ARCHITECTURE.md`. `App` gains one field, the feature's object.
- Each behaviour is a small state machine fed by the existing `Mail` messages (battery, profile,
  network, Bluetooth, sinks, players, compositor), with its actions as argument lists through the
  executor, so tests use `FakeExecutor`. Gamma and the full-screen source are the only new Wayland
  pieces.
- The "alpheus did it" memory (saved profile and brightness, Shield set by alpheus, player paused by
  alpheus) lives in memory only; a daemon restart forgets it and never acts on old state.
- Hooks stay: each automatic action that changes a state fires the existing event as any other path
  would (`power_profile`, `shield`, …).

## Tests the builder must write

- Each behaviour off: no watch, no timer, no thread (the ratchets and the memory suite).
- Night light: the sun times against reference values for a few places and dates, polar cases, the
  ramp steps, the override until the next transition, the "gamma in use" case.
- Power saving: the edge (no repeat while staying under the threshold), the restore, the hand-change
  that blocks restore, each missing service.
- Shield: untrusted on, trusted off only if alpheus set it, the hand-off that is not re-done, VPN and
  offline unchanged, no SSID in a log line (`tests/guardrails.rs`).
- Smart audio: pause on the first of the two signals, resume within the window only, no resume after
  a hand change, no resume after 10 minutes.
- Full screen: hold and release on enter, leave, focus change and close.

## Cost

The night light ramp (at most 60 bounded wake-ups a day) is a transition, not polling. A gamma
ramp is three tables of the output's gamma size (a few KB per output). Measured before merge.

Measured as `docs/measurements.md` says, against `main`, daemon and nothing else: the five keys off
(must equal main), then all on. Expected: a few KB, no new thread, wake-ups only on transitions and
during the night light ramps.

## Left to the builder

- No test touches the owner's session: Mango's protocol support is checked by reading its source or
  its protocol list, the behaviour on Sway by the headless harness; the real trial on Mango is the
  owner's, at the end, as for the other features.
- The two Wayland questions above (gamma, full screen and the inhibition path), checked on Mango and
  Sway before code; a protocol missing on one compositor hides the behaviour there, and the feature
  page says so in `docs/compositors.md`'s table.
- The sun formula (NOAA's simplified one is enough at minute precision).
- The ordering of the plan's batches: power saving and Shield first (no new source), smart audio,
  then night light and full screen (new Wayland pieces).

## Amendments (2026-12-14, owner's choices while planning)

- **No sleep in full screen is documentation only.** Mango already has `idle_inhibit_when_fullscreen=1`
  (off by default) and Sway has `for_window [all] inhibit_idle fullscreen`. Mango also ignores a hidden
  surface's inhibitor by default (`idle_inhibit_ignore_visible=0`), and swayidle does not serve
  `org.freedesktop.ScreenSaver`, so neither inhibition path would hold. There is no
  `awake_in_fullscreen` key: the feature page and `docs/compositors.md` give each compositor's option.
- **Shield with an Ethernet and a Wi-Fi up at once: the Wi-Fi decides.** An untrusted Wi-Fi that is
  activated turns Shield on even with a cable plugged in; Ethernet alone counts as trusted.
- Checked while planning: Mango (wlroots 0.20) creates `wlr_gamma_control_manager_v1`, so the native
  gamma path holds there and on Sway.
