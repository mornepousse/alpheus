# The desktop adapts: automatic behaviours — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy").

**Goal:** Four opt-in behaviours under a new `[auto]` table of `bar.toml`: automatic power saving, automatic Shield, smart audio (pause and resume on a Bluetooth headset), and automatic night light through native gamma. Each key costs nothing when it is left out.

**Architecture:** A new feature, `crates/alpheus-daemon/src/features/auto/`, with one pure state machine per behaviour. Each machine is fed by `Mail` messages the daemon already receives, and answers with *orders*. The glue (`app.rs`) carries the orders out through the executor, Shield's switch, MPRIS and the notification server. Two pieces are new: a reading of the Wi-Fi uplink on the D-Bus thread (only with `[auto] shield`), and the gamma protocol (`wlr-gamma-control-unstable-v1`, only with `[auto] night_light`), confined to one file. `App` gains one field, `auto: crate::features::auto::AutoApp`.

**Tech Stack:** Rust; smithay-client-toolkit 0.21 (`reexports::protocols_wlr::gamma_control`), calloop (`DeadlineTimer`), dbus-rs on the D-Bus thread through the `Bus` trait, `FakeExecutor`, `FakeBus`. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-14-adaptive-desktop-design.md` (amended 2026-12-14: the full-screen behaviour is documentation only; with an Ethernet and a Wi-Fi up at once, the Wi-Fi decides).

## Global Constraints

- Each `[auto]` key is absent by default. A key that is absent means no code path, no watch, no timer, no wake-up, no D-Bus read, no Wayland global bound.
- `power_saver`: an integer from 5 to 50. The behaviour acts when the battery is discharging and at or under that value.
- `night_light`: an inline table whose keys are all optional. `latitude` and `longitude` go together or not at all. `from` and `to` are `HH:MM`, with defaults `"21:00"` and `"07:00"`. `temperature` is in kelvin, from 1000 to 6500, default 4000. Day is 6500 K. A ramp lasts 30 minutes, ends at sunset and starts at sunrise, with at most one step a minute.
- `shield = { trusted_wifi = [...] }`: the list may be empty. SSIDs are compared exactly and case-sensitively. `[auto] shield` without a configured `[shield]` is an error.
- `headset_pause`: a boolean; `false` is the same as leaving it out. The resume window is 10 minutes.
- `awake_in_fullscreen` is not a key: it was dropped from the spec, so it falls under `deny_unknown_fields`.
- `[auto] night_light` together with `[quick] night_light` is an error naming both keys.
- A wrong value is an error naming the key only (`docs/configuration.md`).
- A log line is a fixed word. It never carries an SSID, a device name or address, a player, or a percentage of anything but the battery.
- What alpheus did lives in memory only. A restart forgets it.
- Never fight the user: what the user did by hand is never undone, and what the user undid is never redone (rules per behaviour below).
- `App`: one new field (above). New `impl App` methods are capped by `tests/ratchets.rs` (`APP_METHODS`). This plan adds two, `auto_feed` and `auto_run`, and each is paid for by first moving an App method that touches at most two objects onto its own object. A move is its own commit.
- No function over 60 lines (`tests/ratchets.rs`). Every new timer goes in `nothing_resident_while_the_launcher_is_closed`, with its reason.
- The executor is the only way a command runs. Tests use `FakeExecutor`. No test touches the owner's session.

## Review Focus

1. **A laptop asleep across sunset or sunrise.** The monotonic deadline fires late after a resume. The light must catch up at the clock's next minute tick, never stay wrong until the next transition (Task 13, `a_late_deadline_is_caught_up_by_the_minute_tick`).
2. **The day the clocks change (DST).** Sun times convert to local time with that date's offset. On a DST day the next transition is still one hour off at most, never a day (Task 11, `next_change_on_a_dst_day_uses_that_days_offset`).
3. **A screen plugged in at night.** The new output gets the current ramp at once, not at the next ramp step (Task 12, `a_new_output_gets_the_ramp_in_force`).
4. **A battery reading without a known charge** (`Charge::Unknown`, `on_mains: None`). It neither fires nor re-arms (Task 3, `an_unknown_charge_neither_fires_nor_rearms`).
5. **Shield's `on` command cancelled at the password prompt.** No retry on that connection; a new connection is judged afresh (Task 6, `a_failed_or_cancelled_switch_is_not_retried_on_that_connection`).

---

## Lot overview

- [x] Lot 1 : `[auto]` config, the feature's skeleton, automatic power saving (Tasks 1-4)
- [x] Lot 2 : automatic Shield (Tasks 5-7)
- [ ] Lot 3 : smart audio (Tasks 8-10)
- [ ] Lot 4 : night light, the model and the gamma protocol (Tasks 11-12)
- [ ] Lot 5 : night light, the wiring and the row; docs, measurements (Tasks 13-15)

The order follows the spec: no new source first, then smart audio, then the new Wayland piece.

## File map

| File | Holds |
|---|---|
| `features/auto/mod.rs` | the feature's entry: re-exports, `Order`, doc header |
| `features/auto/config.rs` | `AutoConfig`, `NightLightConfig`, `ShieldAuto`, `AutoConfig::checked`, `AutoConfig::needs` |
| `features/auto/power.rs` | `PowerSaver`: pure machine of automatic power saving |
| `features/auto/shield.rs` | `AutoShield`: pure machine of automatic Shield |
| `features/auto/headset.rs` | `HeadsetPause`, `bt_address`: pure machine of smart audio |
| `features/auto/night.rs` | `NightLight`: the schedule, the ramp, the override, the row's text (pure) |
| `features/auto/night/sun.rs` | `sun_times`: NOAA sunrise and sunset, pure |
| `features/auto/night/ramp.rs` | `whitepoint`, `fill_ramp`: kelvin to gamma tables, pure |
| `features/auto/gamma.rs` | the only file naming `zwlr_gamma_control`: binding, per-output controls, memfd, `failed` |
| `features/auto/app.rs` | `AutoApp` and the wiring: `auto_feed`, `auto_run`, the night timer |
| `features/auto/**/tests.rs` | each file's tests, beside it (`docs/ARCHITECTURE.md`, "Inside a feature") |
| `sources/dbus/uplink.rs` | `Uplink` reading on the D-Bus thread, the trusted comparison done there |
| `docs/features/auto.md` | the feature's page |

The daemon's root gets no new file.

---

## Lot 1: `[auto]` config, skeleton, power saving

### Task 1: The `[auto]` table

**Files:**
- Create: `crates/alpheus-daemon/src/features/auto/mod.rs`, `features/auto/config.rs`, `features/auto/config/tests.rs`
- Modify: `crates/alpheus-daemon/src/features/mod.rs` (`pub mod auto;`), `crates/alpheus-daemon/src/config.rs` (`raw!` gains `auto: AutoConfig = Default::default()`; `BarConfig` gains `pub auto: AutoConfig`; checked in `from_text` after `check_shield`), `docs/configuration.md` (the `[auto]` section, every key and default), the `//!` key list at the top of `config.rs`

**Interfaces:**
- Produces:
  - `pub struct AutoConfig { pub night_light: Option<NightLightConfig>, pub power_saver: Option<u8>, pub shield: Option<ShieldAuto>, pub headset_pause: bool }` (serde, `deny_unknown_fields`, `Default` = all off)
  - `pub struct NightLightConfig { pub place: Place, pub temperature: u16 }`, `pub enum Place { Sun { latitude: f64, longitude: f64 }, Hours { from: u16, to: u16 } }` (`from` and `to` in minutes of the day). The raw serde shape is a private struct of `Option`s turned into this by `checked`.
  - `pub struct ShieldAuto { pub trusted_wifi: Vec<String> }`
  - `impl AutoConfig { pub fn checked(self, shield: &ShieldConfig, quick: &QuickConfig) -> Result<AutoConfig, String>; pub fn needs(&self) -> Needs }`
  - `needs`: `power_saver` → `BATTERY | POWER_PROFILE | NOTIFICATIONS`; `shield` → `NETWORK`; `headset_pause` → `SOUND | MEDIA`; `night_light` → nothing (Wayland only).

- [ ] **Step 1: Write the failing tests** in `features/auto/config/tests.rs`:
  - `absent_table_is_all_off`: `BarConfig::from_text("")` → `auto == AutoConfig::default()`, and `needs() == Needs::NONE`.
  - `full_table_parses`: the spec's example block without `awake_in_fullscreen` → `Place::Sun { latitude: 48.85, longitude: 2.35 }`, temperature 4000, `power_saver == Some(20)`, trusted `["Home", "Office"]`, `headset_pause`.
  - `empty_night_light_takes_the_defaults`: `night_light = {}` → `Place::Hours { from: 21*60, to: 7*60 }`, 4000.
  - `errors_name_the_key`: each line below gives exactly this error:
    - `power_saver = 4` → `"auto.power_saver: 5 to 50"`
    - `power_saver = 51` → same
    - `night_light = { temperature = 900 }` → `"auto.night_light.temperature: 1000 to 6500"`
    - `night_light = { latitude = 48.0 }` → `"auto.night_light: latitude and longitude go together"`
    - `night_light = { latitude = 91.0, longitude = 0.0 }` → `"auto.night_light.latitude: -90 to 90"`
    - `night_light = { latitude = 0.0, longitude = 181.0 }` → `"auto.night_light.longitude: -180 to 180"`
    - `night_light = { from = "25:00" }` → `"auto.night_light.from: HH:MM"`
    - `night_light = { latitude = 1.0, longitude = 1.0, from = "20:00" }` → `"auto.night_light: latitude and longitude, or from and to, not both"`
    - `shield = { trusted_wifi = [] }` with no `[shield]` → `"auto.shield needs [shield]"`
    - `night_light = {}` with `[quick] night_light = { toggle = ["x"] }` → `"auto.night_light and quick.night_light: set one"`
    - `awake_in_fullscreen = true` → an unknown-field error naming `awake_in_fullscreen`
  - `headset_pause_false_is_off`: `headset_pause = false` → `needs() == Needs::NONE`.
  - `needs_follow_the_keys`: one assertion per key, with the values listed in Interfaces.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon auto::config | tail` → FAIL (module missing).
- [ ] **Step 3:** Implement `features/auto/config.rs` and hook it into `config.rs`. In `Plan::of` (`startup.rs`), `want` becomes `wanted_for(needs_of(&config.modules, &config.osd).or(config.auto.needs()))`.
- [ ] **Step 4:** Add `startup` test `auto_keys_add_their_sources`: `[auto] power_saver = 20` with `modules = ["clock"]` → `Wanted.dbus` contains `Domain::Battery` and `Domain::Power`; no `[auto]` → it does not. Run `cargo test -q -p alpheus-daemon auto` → PASS.
- [ ] **Step 5:** Write the `[auto]` section in `docs/configuration.md`. Commit `feat(auto): the [auto] table of bar.toml, checked`.

### Task 2: The feature's object and its two App methods

**Files:**
- Create: `features/auto/app.rs`
- Modify: `crates/alpheus-daemon/src/wayland.rs` (field `pub(crate) auto: crate::features::auto::AutoApp`, built in `App::new` from `&bar.config`), `startup.rs` (`on_bar_message` calls `self.auto_feed(&m)` right after `self.battery_feed(&m)`), `tests/ratchets.rs` (`APP_METHODS` unchanged in the end)

**Interfaces:**
- Produces:
  - `pub enum Order { Run { argv: Vec<String>, what: &'static str }, Notify { summary: String, body: String }, Shield(bool), Player { unique: String, control: crate::media::Control } }` in `features/auto/mod.rs`. `what` is a fixed word, so it can be logged.
  - `pub(crate) struct AutoApp { power: Option<PowerSaver>, shield: Option<AutoShield>, headset: Option<HeadsetPause>, night: Option<NightApp> }` (each `None` when its key is absent; `NightApp` comes in Task 13)
  - `impl AutoApp { pub(crate) fn new(config: &BarConfig) -> AutoApp; pub(crate) fn feed(&mut self, m: &Msg, ctx: &Ctx) -> Vec<Order> }`. `Ctx` is a small borrowed view built by `auto_feed` from what the machines read (backlight level, Shield state, players, `Instant::now()`). The machines never read a clock or a file.
  - `impl App { pub(crate) fn auto_feed(&mut self, m: &Msg); pub(crate) fn auto_run(&mut self, orders: Vec<Order>) }`. `auto_run` carries out each order: `Run` through `quick::app::spawn_logged(exec, None, argv, what)`, `Notify` through `notify_act` (only while `notifications().is_some_and(|n| n.held())`, otherwise dropped), `Shield` through `shield_switch`, `Player` through `mpris_do`.

- [ ] **Step 1:** Free two App methods first, in their own commit `refactor(<scope>): move <method> onto <object>`: pick two `impl App` methods that touch at most two objects and move each onto its object. Lower `APP_METHODS` by 2 and run `cargo test -q -p alpheus-daemon --test ratchets` → PASS.
- [ ] **Step 2: Write the failing tests** (`features/auto/app/tests.rs`):
  - `nothing_configured_holds_nothing`: `AutoApp::new(&BarConfig::default())` has every machine `None`, and `feed` returns no order for any `Msg` of a list covering every variant.
  - Ratchet: `APP_METHODS` back at its old value once `auto_feed` and `auto_run` exist.
- [ ] **Step 3:** Implement. `auto_feed` builds `Ctx`, calls `self.auto.feed`, and passes the orders to `self.auto_run`. It returns at once when every machine is `None`.
- [ ] **Step 4:** `cargo test -q -p alpheus-daemon --test ratchets` and `cargo test -q -p alpheus-daemon auto` → PASS.
- [ ] **Step 5:** Commit `feat(auto): the feature's object, fed from the bar's messages`.

### Task 3: Power saving, the model

**Files:**
- Create: `features/auto/power.rs`, `features/auto/power/tests.rs`

**Interfaces:**
- Consumes: `features::battery::{Battery, Charge}`, `system::{Profile, ProfileState}`, `quick::BRIGHTNESS_MIN`
- Produces:
  - `pub struct PowerSaver` with `pub fn new(threshold: u8, step: u8) -> PowerSaver`
  - `pub fn battery(&mut self, b: Option<Battery>, profile: &ProfileState, brightness: Option<(String, u8)>) -> PowerActs`
  - `pub fn profile(&mut self, active: Option<Profile>)`
  - `pub struct PowerActs { pub profile: Option<Profile>, pub brightness: Option<(String, u8)>, pub saving: Option<u8> }`. `saving` is the battery percent to put in the bubble, set on the edge only.
- Rules:
  - The machine is armed at start.
  - Edge: armed, `Charge::Discharging` and `percent <= threshold`. Then it disarms.
  - On the edge, the profile: if the active profile is `power-saver` or unknown, nothing is saved or set. Otherwise the active profile is saved and `PowerSaver` is ordered; this needs `offered` to contain `PowerSaver`.
  - On the edge, the brightness: with `Some((device, level))` and `level > BRIGHTNESS_MIN`, the order is `level.saturating_sub(step).max(BRIGHTNESS_MIN)`, and `(old, set)` is saved.
  - Re-arm on `Charging | Full | PendingCharge`. On that same reading, restore:
    - the saved profile, if the active one is still `power-saver` and no other profile was seen since the echo;
    - the saved brightness, if the level read now equals the level set.
    - Then the saved values are cleared.
  - `Charge::Unknown` or `None` neither fires nor re-arms.
  - `profile(active)`: after alpheus ordered `power-saver`, the first reading of `power-saver` is the echo. Any reading of another profile afterwards marks the profile as the user's, and it is not restored.

- [ ] **Step 1: Write the failing tests** (threshold 20, step 5, profiles offered: all three):
  - `fires_once_on_the_edge`: discharging 21 → no act; 20 → `profile == Some(PowerSaver)`, brightness `("intel_backlight", 55)` from 60, `saving == Some(20)`; then 19, 18, 21, 19 still discharging → no act each time.
  - `restores_on_mains`: after the edge and the echo `profile(Some(PowerSaver))`, `Charging` with level 55 → `profile == Some(Balanced)`, brightness `55 → 60`.
  - `a_hand_change_blocks_its_restore_only`: echo, then `profile(Some(Performance))`, then `Full` with level 55 → no profile act, brightness restored. Mirror case: level 70 at mains → profile restored, no brightness act.
  - `a_power_saver_already_on_is_the_users`: active `PowerSaver` at the edge → no profile act, nothing restored at mains.
  - `rearms_only_after_mains`: edge, `Charging`, discharging 20 → fires again.
  - `an_unknown_charge_neither_fires_nor_rearms` (Review Focus 4): `Charge::Unknown` at 10 → nothing; after an edge, `Unknown` then discharging 15 → nothing.
  - `missing_services`: an empty `ProfileState` → brightness only; `brightness: None` → profile only; `b: None` (no battery) → never anything.
  - `never_below_the_minimum`: level 3, step 5 → `1`; level 1 → no brightness act.
- [ ] **Step 2:** Run `cargo test -q -p alpheus-daemon auto::power` → FAIL.
- [ ] **Step 3:** Implement `features/auto/power.rs`.
- [ ] **Step 4:** Run the same command → PASS. Mutate the re-arm condition (re-arm on `Discharging`) and check that `fires_once_on_the_edge` fails, then restore the code.
- [ ] **Step 5:** Commit `feat(auto): automatic power saving, the model`.

### Task 4: Power saving, wired

**Files:**
- Modify: `features/auto/app.rs`, `features/auto/app/tests.rs`, `tests/guardrails.rs` (a guardrail `auto_logs_carry_no_private_value` that pins every file of `features/auto/` and `sources/dbus/uplink.rs`, in the style of the other feature guardrails), `docs/features/auto.md` (create: what, configuration, the "never fight the user" rules, cost; the section on power saving)

**Interfaces:**
- Consumes: Task 2's `Order`, Task 3's `PowerSaver`; `backlight::named_level(&config.osd.backlight_dir, &config.osd.backlight)`, read once at each `Msg::Battery`, and only while a power machine exists.
- Produces:
  - `PowerActs` turned into orders:
    - `Run { argv: ["powerprofilesctl", "set", <name>], what: "auto: profile" }`
    - `Run { argv: ["brightnessctl", "--class=backlight", "--device=<dev>", "set", "<n>%"], what: "auto: brightness" }`
    - `Notify { summary: "Power saving", body: "Battery at {p} %: power saver on" }`; the body ends `", screen dimmed"` when the brightness moved.
  - `Msg::Profile(Some(p))` feeds `PowerSaver::profile(p.active)`.

- [ ] **Step 1: Write the failing tests** (glue level, `FakeExecutor`, a temporary `backlight_dir` holding `brightness` 60 and `max_brightness` 100):
  - `the_edge_runs_the_two_commands_and_one_bubble`: feeding `Msg::Battery` and `Msg::Profile` gives exactly the two command lines above, in that order, and one `Notify`.
  - `the_mains_restore_runs_the_saved_values`.
  - `no_bubble_without_the_server`: `Notify` is dropped while the name is not held, and nothing is retried.
  - Guardrail `auto_logs_carry_no_private_value`: every `log(` line in the pinned files is a fixed word with no `{` argument other than a battery percent.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon auto` and `--test guardrails` → PASS. Check that the `power_profile` hook fires on the echo through the existing `hooks_msg` path: no code is added for it, and the reviewer verifies it by reading `hooks_msg`.
- [ ] **Step 5:** Commit `feat(auto): automatic power saving, wired`.

---

## Lot 2: automatic Shield

### Task 5: The uplink, read on the D-Bus thread

**Files:**
- Create: `crates/alpheus-daemon/src/sources/dbus/uplink.rs` (tests inline or in `uplink/tests.rs`)
- Modify: `sources/dbus/mod.rs` (the network domain also reads the uplink when a trusted list was given; the list travels in an options struct passed to `sources::dbus::start`, next to `UnitsOptions`), `state.rs` (`Msg::Uplink(Uplink)`; `Bar::apply` ignores it and does not redraw), `startup.rs` (passes `config.auto.shield` trusted list)

**Interfaces:**
- Produces:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Uplink { Offline, Ethernet { id: u32 }, Wifi { id: u32, trusted: bool } }`. `id` is the number at the end of the active connection's object path (`…/ActiveConnection/<n>`). NetworkManager makes a new one at each activation, so a new `id` is a new connection.
  - `pub fn read(bus: &mut dyn Bus, trusted: &[String]) -> io::Result<Uplink>`
- Rules:
  - Among the `ActiveConnections` in state activated (2), the first `802-11-wireless` one wins. It is the Wi-Fi decides rule, chosen by the owner on 2026-12-14. Its `SpecificObject` (an AccessPoint) gives `Ssid` as bytes. `trusted` is true when the bytes equal one listed name's UTF-8 bytes exactly.
  - Otherwise the first activated `802-3-ethernet` gives `Ethernet`. Otherwise `Offline`: VPN-only, other kinds, or nothing.
  - NetworkManager absent → `Offline`.
  - The SSID never leaves `read`: it is compared and dropped, never stored, never sent.

- [ ] **Step 1: Write the failing tests** with `FakeBus` and anonymised SSIDs (`"Maison-Test"`, `"Cafe-Libre"`):
  - `trusted_wifi_is_trusted`, `untrusted_wifi_is_not`, `the_case_matters` (`"maison-test"` is not trusted).
  - `wifi_wins_over_ethernet`: both activated → `Wifi`.
  - `ethernet_alone`, `vpn_only_is_offline`, `no_networkmanager_is_offline`.
  - `the_id_is_the_active_connection_number`: path `/org/freedesktop/NetworkManager/ActiveConnection/42` → `id == 42`.
  - `no_trusted_list_no_read`: without `[auto] shield`, the D-Bus thread sends no `Msg::Uplink` (domain-level test in `sources/dbus/tests.rs`).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** `cargo test -q -p alpheus-daemon uplink` and `--test guardrails` → PASS. The guardrail pinning D-Bus files must not change: `uplink.rs` names no `dbus` item, only `Bus`.
- [ ] **Step 5:** Commit `feat(auto): the Wi-Fi uplink, judged trusted on the D-Bus thread`.

### Task 6: Automatic Shield, the model

**Files:**
- Create: `features/auto/shield.rs`, `features/auto/shield/tests.rs`

**Interfaces:**
- Consumes: Task 5's `Uplink`; `shield::Edge`
- Produces:
  - `pub struct AutoShield` with `pub fn new() -> AutoShield`
  - `pub fn uplink(&mut self, u: Uplink, shield: Option<bool>) -> Option<bool>`: the order, `Some(true)` for on and `Some(false)` for off.
  - `pub fn shield_state(&mut self, shield: Option<bool>) -> Option<bool>`: re-judges the last uplink when Shield's state becomes known.
  - `pub fn edge(&mut self, on: bool)`: a flag edge, whoever caused it.
  - `pub fn refused(&mut self)`: `shield_switch` returned an error, or the attempt failed.
- Rules:
  - A `Wifi { trusted: false }` with an `id` not yet attempted, while Shield is off: order on, and mark the `id` as attempted.
  - "Ours" becomes true only when an `edge(true)` follows alpheus's own order. Shield already on → nothing, and it is not ours.
  - `Wifi { trusted: true }` or `Ethernet`: order off only if ours and on. Then ours becomes false.
  - `edge(false)` clears "ours". The attempted `id` stays, so a hand-off is never redone on that connection.
  - `Offline` → nothing. The last uplink is kept.
  - Shield state unknown (`None`) → no order. `shield_state` re-judges once it is known.

- [ ] **Step 1: Write the failing tests:**
  - `untrusted_turns_on_once`.
  - `trusted_turns_off_only_ours`.
  - `on_by_hand_is_never_turned_off`.
  - `off_by_hand_is_not_redone_on_that_connection`: after `edge(false)`, the same `id` again gives no order.
  - `a_new_connection_is_judged_afresh`.
  - `a_failed_or_cancelled_switch_is_not_retried_on_that_connection` (Review Focus 5): `refused()`, then the same `id` gives nothing, and a new `id` gives `Some(true)`.
  - `ours_only_after_the_flag`: order on, then `Ethernet` before any edge → no off order.
  - `offline_and_vpn_change_nothing`.
  - `unknown_state_waits_then_judges`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate: drop the attempted-`id` check and see `off_by_hand_is_not_redone_on_that_connection` fail.
- [ ] **Step 5:** Commit `feat(auto): automatic Shield, the model`.

### Task 7: Automatic Shield, wired

**Files:**
- Modify: `features/auto/app.rs` (+ tests), `shield/app.rs` (`shield_readable` passes each edge to `self.auto`; a `shield_switch` error passes `refused()`), `docs/features/auto.md` (the Shield section), `docs/features/shield.md` (a paragraph pointing to it)

**Interfaces:**
- Consumes: Task 6. `Order::Shield(on)` runs `shield_switch(on)`; an `Err` calls `AutoShield::refused()`. A `ShieldMail` reporting a failed switch also calls `refused()`.
- Shield's own notice is the spec's "bubble": no new notice is added. The `shield` hook fires through `hooks_shield` on the edge, as on any other path.

- [ ] **Step 1: Write the failing tests** (glue, `FakeExecutor`, temporary flag file):
  - `an_untrusted_uplink_runs_the_on_command`: the configured `on` argv runs once.
  - `a_trusted_uplink_after_ours_runs_off`.
  - `no_ssid_reaches_a_log_or_a_hook`: run the scenario while capturing the log. No line contains `"Cafe-Libre"`, and the hook environment holds no SSID. Extend the Task 4 guardrail to scan `shield/app.rs`'s new lines.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon auto shield` and `--test guardrails` → PASS.
- [ ] **Step 5:** Commit `feat(auto): automatic Shield, wired`.

---

## Lot 3: smart audio

### Task 8: Pause and Play to one named player, and a touch count

**Files:**
- Modify: `media/mod.rs` (`Control` gains `Pause` and `Play`; `Player::can`: `Pause` needs `caps.pause`, `Play` needs `caps.play`; `Player` gains `pub touched: u32`, incremented by `Players::apply` when `Status` changes or the track's title changes), `session_bus/mpris.rs` (`pub fn control_player(&mut self, out: &mut impl Outbox, unique: &str, c: Control)`, sent only when the player exists and can do it), the codec that names the member (`"Pause"`, `"Play"`), `media/tests.rs`, `session_bus/mpris/tests.rs`

- [ ] **Step 1: Write the failing tests:**
  - `pause_goes_to_the_named_player_only`: `Call::PlayerControl { dest: ":1.7", member: Control::Pause }`, and nothing for an unknown name.
  - `a_player_that_cannot_pause_gets_nothing`.
  - `touched_counts_status_and_title_changes`: Playing→Paused gives +1; a new title gives +1; the same title sent again gives +0; a position change gives +0.
  - Codec test: the member strings `"Pause"` and `"Play"`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon media mpris` → PASS; the existing popup tests still pass.
- [ ] **Step 5:** Commit `feat(media): pause or play one named player, and count its changes`.

### Task 9: Smart audio, the model

**Files:**
- Create: `features/auto/headset.rs`, `features/auto/headset/tests.rs`

**Interfaces:**
- Consumes: `system::SoundState` (`sink_name`), `media::{Players, Status}`
- Produces:
  - `pub fn bt_address(node: &str) -> Option<[u8; 6]>`: parses `bluez_output.AA_BB_CC_DD_EE_FF.<anything>`, hex case-insensitive. Anything else gives `None`.
  - `pub struct HeadsetPause` with `pub fn new() -> HeadsetPause`
  - `pub fn sound(&mut self, s: Option<&SoundState>, players: &Players, now: Instant) -> Vec<(String, Control)>`
- Rules:
  - The machine remembers the last default sink's address, if that sink is Bluetooth.
  - When the default sink moves from a Bluetooth address to anything else (`sink_name` None, or another node), it pauses every `Playing` player. This is a pause on the first of the two PipeWire signals, node gone or default switched; the second finds nothing playing. For each player it records `(unique, touched)`, the address and `now`.
  - The default sink becomes the same address again within `RESUME_WINDOW = 10 min`: `Play` each recorded player still present, `Paused`, with `touched <= recorded + 1` (the +1 is the echo of alpheus's pause). Then the memory is cleared.
  - Past the window, a different address, or the source down: the memory is cleared, and nothing is resumed.
  - No timer: the window is checked when the headset comes back.
  - BlueZ is not used. The sink's change from PipeWire is the faster signal, and `BtState` carries no address by rule. This is a technical choice; the feature page records it.

- [ ] **Step 1: Write the failing tests** (anonymised address `00_11_22_33_44_55`):
  - `bt_address_parses_only_bluez_outputs`.
  - `leaving_pauses_every_playing_player`: two playing and one paused → two `Pause` orders.
  - `the_second_signal_pauses_nothing_more`: `sink_name` None, then another node → one round of orders only.
  - `back_within_the_window_resumes`: at +9 min 59 s → `Play` for both.
  - `no_resume_after_ten_minutes`: at +10 min 1 s → nothing.
  - `no_resume_after_a_hand_change`: `touched` at +3 → nothing for that player; the other one resumes.
  - `another_headset_resumes_nothing`.
  - `a_wired_sink_is_never_watched`: a non-Bluetooth default going away → nothing.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate `<= recorded + 1` to `<=` with no bound and see `no_resume_after_a_hand_change` fail.
- [ ] **Step 5:** Commit `feat(auto): smart audio, the model`.

### Task 10: Smart audio, wired

**Files:**
- Modify: `features/auto/app.rs` (+ tests), `docs/features/auto.md` (the smart-audio section), `docs/features/media.md` (one line pointing to it)

**Interfaces:**
- Consumes: Tasks 8 and 9. `Ctx` lends the players through `mpris_do` (read only). `Order::Player { unique, control }` → `mpris_do(|m, out| m.control_player(out, &unique, control))`.
- Note: `Needs::MEDIA` from Task 1 makes MPRIS run even without the media module, on the tray's connection or the bar's link, as `Wanted.media` already does.

- [ ] **Step 1: Write the failing test** `a_headset_leaving_sends_pause_to_each_playing_player`: glue level, with fake session-bus players as in `session_bus/mpris/tests.rs`, fed `Msg::Sound` with a `bluez_output` default, then `sink_name: None`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon auto` → PASS. The guardrail of Task 4 covers `headset.rs`: no address or player name in a log line.
- [ ] **Step 5:** Commit `feat(auto): smart audio, wired`.

---

## Lot 4: night light, model and protocol

### Task 11: Sun times, the schedule and the ramp

**Files:**
- Create: `features/auto/night.rs`, `features/auto/night/sun.rs`, `features/auto/night/ramp.rs`, `features/auto/night/tests.rs` (the files' own tests beside them)
- Modify: `clock.rs` (`pub fn utc_offset_minutes(secs: i64) -> i32`, from `tm_gmtoff` of `localtime_r`)

**Interfaces:**
- Produces:
  - `sun.rs`: `pub enum Sun { Times { rise: i32, set: i32 }, MidnightSun, PolarNight }` and `pub fn sun_times(latitude: f64, longitude: f64, year: i32, month: u8, day: u8) -> Sun`. `rise` and `set` are minutes from 00:00 UTC of that date and may be negative or ≥ 1440. The formula is NOAA's general solar position (fractional-year series), zenith 90.833°.
  - `ramp.rs`: `pub fn whitepoint(kelvin: u16) -> [f64; 3]` and `pub fn fill_ramp(size: u32, kelvin: u16) -> Vec<u16>`. `fill_ramp` returns `3 * size` values, red table then green then blue, with `value[i] = round(i / (size - 1) * 65535 * channel)`.
    - `whitepoint`: Tanner Helland's approximation, normalised by its own value at 6500 K so that 6500 gives exactly `[1.0, 1.0, 1.0]`. With `t = kelvin / 100`:
      - red: `t <= 66` → 255, else `329.698727446 * (t - 60)^-0.1332047592`
      - green: `t <= 66` → `99.4708025861 * ln t - 161.1195681661`, else `288.1221695283 * (t - 60)^-0.0755148492`
      - blue: `t >= 66` → 255; `t <= 19` → 0; else `138.5177312231 * ln(t - 10) - 305.0447927307`
      - Each channel is clamped to 0..=255 before the normalisation.
  - `night.rs`:
    - `pub struct Window { pub dusk: Option<u16>, pub dawn: Option<u16> }`, in local minutes of the day. `None, None` with a flag tells polar night (`Window::night()`) from midnight sun (`Window::day()`). `pub fn window(place: &Place, date: (i32, u8, u8), offset_minutes: i32) -> Window`.
    - `pub fn kelvin_at(minute: u16, w: &Window, night: u16) -> u16`: 6500 by day and `night` by night. On the way down it is linear over the 30 minutes ending at `dusk`; on the way up, linear over the 30 minutes starting at `dawn`. It moves in whole-minute steps.
    - `pub fn next_change(minute: u16, w: &Window) -> Option<u16>`: the next minute at which `kelvin_at` changes. It is the next minute while a ramp runs, else the next ramp's start. `None` means nothing more today; the glue then waits for the next local midnight.

- [ ] **Step 1: Write the failing tests.** The reference values come from NOAA's calculator, tolerance ±3 minutes, in UTC minutes:
  - Paris (48.85, 2.35): 2026-06-21 rise 03:46 (226), set 19:57 (1197); 2026-12-21 rise 07:41 (461), set 15:56 (956); 2026-03-20 rise 05:56 (356), set 18:02 (1082).
  - Sydney (-33.87, 151.21) 2026-12-21: rise 18:41 of the day before (−79), set 09:05 (545).
  - Tromsø (69.65, 18.96): 2026-06-21 `MidnightSun`, 2026-12-21 `PolarNight`.
  - Quito (-0.18, -78.47) 2026-09-23: rise 11:03 (663), set 23:10 (1390).
  - `whitepoint(6500) == [1.0, 1.0, 1.0]`; `whitepoint(4000)` ≈ `[1.0, 0.81, 0.66]` ±0.01; `whitepoint(1000)` has blue 0.
  - `fill_ramp(256, 6500)` is the identity ramp, with entry 255 of each table at 65535.
  - `kelvin_at` with dusk 1260 and dawn 420, night 4000:
    - 1229 → 6500; 1230 → 6500 (the first step comes at 1231); 1245 → 5250 ±50; 1260 → 4000; 0 → 4000
    - 420 → 4000; 435 → 5250 ±50; 450 → 6500
    - polar night → 4000 all day; midnight sun → 6500 all day
  - `next_change` with the same values: 600 → 1231; 1240 → 1241; 1261 → 421; 451 → 1231.
  - `next_change_on_a_dst_day_uses_that_days_offset` (Review Focus 2): Paris 2026-03-29 with offset +120 → dusk at local 20:16 ±3, not 19:16.
  - `fixed_hours_are_the_window`: `Place::Hours { from: 1260, to: 420 }` → `Window { dusk: Some(1260), dawn: Some(420) }` whatever the date.
- [ ] **Step 2:** Run `cargo test -q -p alpheus-daemon auto::night` → FAIL.
- [ ] **Step 3:** Implement the three files and `clock::utc_offset_minutes`.
- [ ] **Step 4:** Run → PASS. Mutate the zenith to 90.0 and see the Paris values move out of tolerance; restore it.
- [ ] **Step 5:** Commit `feat(auto): night light schedule, sun times and gamma ramps`.

### Task 12: The override, the row's text, and the gamma protocol file

**Files:**
- Modify: `features/auto/night.rs` (+ tests)
- Create: `features/auto/gamma.rs` (+ `gamma/tests.rs` for the pure parts)
- Modify: `tests/guardrails.rs` (`gamma_only_in_gamma_rs`: the tokens `zwlr_gamma_control` and `ZwlrGammaControl` appear in `features/auto/gamma.rs` only, and are seen there; the doc comment of `the_daemon_only_reads_from_the_compositor` names this fourth write), `docs/decisions.md` (new entry "Night light writes gamma, from one file": the owner's spec of 2026-12-14; gamma is the only colour path that needs no external tool; it is confined like the output configuration and the clipboard; at day no control is held), `docs/ARCHITECTURE.md` rule 2 (the third exception, gamma, in `features/auto/gamma.rs`)

**Interfaces:**
- Produces in `night.rs`:
  - `pub struct NightLight` with:
    - `pub fn new(cfg: NightLightConfig) -> NightLight`
    - `pub fn at(&mut self, now: LocalMinute) -> u16`: the kelvin in force. It clears an override whose end has passed.
    - `pub fn toggle(&mut self, now: LocalMinute)`
    - `pub fn row(&self, now: LocalMinute, in_use: bool) -> NightRow`
    - `pub fn next_change(&self, now: LocalMinute) -> Option<LocalMinute>`
  - `LocalMinute { date: (i32, u8, u8), minute: u16, offset: i32 }`
  - `pub enum NightRow { Auto, OnUntil(u16), OffUntil(u16), InUse }`. Its `Display` gives exactly `auto`, `on until HH:MM`, `off until HH:MM`, `in use`.
  - `toggle` rules:
    - The effective state is "on" when the kelvin in force is below 6500.
    - A toggle forces the opposite until the next transition (the next dusk or dawn end, whichever comes first), and stops a running ramp at once at the chosen end.
    - If the opposite equals what the schedule gives from now on, the override is cleared (back to `Auto`).
- Produces in `gamma.rs`:
  - `pub(crate) struct Gamma`, bound from the `GlobalList` only when `[auto] night_light` is set. Without the global, `Gamma::bind` returns `None` and logs `"night light: the compositor offers no gamma control"`.
  - `pub(crate) fn output_added(&mut self, output: &WlOutput, qh)` and `output_removed`.
  - `pub(crate) fn apply(&mut self, kelvin: u16, qh)`. At 6500 it destroys every control, which restores the compositor's own ramp. Otherwise it gets a control per output if missing, and on each `gamma_size` it writes `fill_ramp(size, kelvin)` to a memfd (`libc::memfd_create(c"alpheus-gamma", MFD_CLOEXEC)`), passes it to `set_gamma` and closes it.
  - `pub(crate) fn in_use(&self) -> bool`: true after a `failed` event, until the next `apply(6500)`.
  - `Dispatch` impls for `App` live in this file.

- [ ] **Step 1: Write the failing tests:**
  - `toggle_at_night_holds_off_until_dawn`: 23:00 → `OffUntil(dawn end)`; at dawn end → `Auto`.
  - `toggle_by_day_holds_on_until_dusk`.
  - `toggle_during_a_ramp_stops_it_at_the_chosen_end`: during the evening ramp, a toggle → kelvin 6500 at once.
  - `toggle_twice_is_auto`.
  - `row_text`: the four `Display` strings.
  - `a_new_output_gets_the_ramp_in_force` (Review Focus 3): pure part of `gamma.rs`. `Gamma`'s bookkeeping, tested without Wayland through a `Controls` model, asks for a control for an output added while the kelvin in force is 4000, and for none at 6500.
  - Guardrail `gamma_only_in_gamma_rs`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. Bind the gamma global next to the output manager's binding, only when configured. **Step 4:** Run `cargo test -q -p alpheus-daemon auto` and `--test guardrails` → PASS.
- [ ] **Step 5:** Two commits: `feat(auto): night light override and the row's text`, then `feat(auto): native gamma, from one file`.

---

## Lot 5: night light wired, docs, measurements

### Task 13: Night light, wired

**Files:**
- Modify:
  - `features/auto/app.rs`: `NightApp { light: NightLight, gamma: Option<Gamma>, timer: DeadlineTimer }`, with `fn night_due(app: &mut App, now: Instant)` as the timer's callback, a free function.
  - `startup.rs`: the clock's minute tick calls `self.auto.night_check(...)` next to `dnd_check_clock`; no new App method.
  - The output hotplug handlers in `wayland.rs`: they call `gamma.output_added` and `output_removed`.
  - `tests/guardrails.rs`: the night timer enters `nothing_resident_while_the_launcher_is_closed` with its reason, "only with `[auto] night_light`; armed to the next ramp step or transition".
- Tests: `features/auto/app/tests.rs`.

**Interfaces:**
- Consumes: Tasks 11 and 12; `clock::LocalTime::from_epoch` and `clock::utc_offset_minutes`.
- Produces: `AutoApp::night_check(&mut self, now_epoch: i64, handle, qh)`. It computes the kelvin, applies it when it changed, and syncs the deadline to `next_change`. When `next_change` gives `None`, the deadline is the next local midnight.
- Produces: `AutoApp::night_toggle(&mut self, now_epoch: i64, handle, qh)`: `NightLight::toggle`, then `night_check`. `AutoApp::night_row(&self, now_epoch: i64) -> Option<NightRow>`: `None` without the gamma global.

- [ ] **Step 1: Write the failing tests:**
  - `a_late_deadline_is_caught_up_by_the_minute_tick` (Review Focus 1): with the night timer's deadline missed (a resume at 22:00 after a sleep from 18:00), the first `night_check` applies 4000.
  - `the_ramp_arms_one_deadline_per_minute_and_none_at_day_rest`: at 12:00 the deadline is the ramp's start; during the ramp it is the next minute; nothing else is armed.
  - `night_light_off_binds_no_gamma_and_arms_no_timer`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon auto` and `--test guardrails` → PASS. Then the headless suite on Sway (`cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored`, `nice -n 19`). Add `night_light_sets_a_gamma_ramp_on_sway` there: `[auto] night_light = { from = "00:00", to = "23:59" }`; the daemon's log shows no gamma refusal, and the harness's sway accepts `set_gamma`.
- [ ] **Step 5:** Commit `feat(auto): night light, wired to the clock and the outputs`.

### Task 14: The quick row and the Tools entry drive the native light

**Files:**
- Modify:
  - `quick/rows.rs`: the night-light row is `present` when `[quick] night_light.toggle` is set or `Live.night` is `Some`. With `Live.night`, it draws `NightRow`'s text in the value place used by the profile row.
  - `quick/mod.rs`: `Live` gains `pub night: Option<NightRow>`; `QuickAction` gains `NightLight`.
  - `quick/keys.rs`: Space or Enter on the row gives `QuickAction::NightLight` when `live.night` is `Some`.
  - `quick/app.rs`: `quick_action` handles `QuickAction::NightLight` by calling `self.auto.night_toggle(...)`, then `quick_refresh`; no new App method.
  - `launcher/tools/catalog.rs` and `launcher/tools/app.rs`: the `night_light` Tools entry exists when either the command toggle or `[auto] night_light` is set, and with the latter it calls the same `night_toggle`.
  - Tests: `quick/tests.rs`, `launcher/tools/app/tests.rs`.
- Hidden: without the gamma global, the row and the Tools entry are absent (`Live.night == None`).

- [ ] **Step 1: Write the failing tests:**
  - `the_native_row_shows_its_state_text`: a snapshot of the row with `NightRow::OffUntil(7*60 + 12)` reading `off until 07:12`.
  - `space_on_the_native_row_toggles_it`: gives `QuickAction::NightLight`, and runs no command.
  - `the_command_row_is_unchanged_without_auto`: the existing tests, untouched, still pass.
  - `in_use_row_does_nothing_on_space`: the row reads `in use`, and Space gives `Nothing`.
  - `the_tools_entry_follows_the_native_light`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon quick launcher::tools auto`. Accept the new snapshots only after reading them → PASS.
- [ ] **Step 5:** Commit `feat(auto): the night light row and Tools entry drive the native light`.

### Task 15: Docs, the full-screen note, measurements

**Files:**
- Modify:
  - `docs/features/auto.md`: complete. It covers the night light, the gamma path, `in use`, and a "No sleep in full screen" section saying this is the compositor's job, with Mango's `idle_inhibit_when_fullscreen=1` and Sway's `for_window [all] inhibit_idle fullscreen`.
  - `docs/features/README.md`: lists the page.
  - `docs/compositors.md`: table rows "Night light (gamma)" (Mango yes, Sway yes, Hyprland and niri as their protocol lists say, otherwise "no: the row is hidden") and "No sleep in full screen" (each compositor's own option).
  - `docs/configuration.md`: checked against `config.rs`.
  - `CHANGELOG.md` (Unreleased).
  - `docs/measurements.md`: the measurement below.
- Note for the owner, not a change: Mango's config line `idle_inhibit_when_fullscreen=1` belongs in `nixos-config`, and the owner makes that change.

- [ ] **Step 1:** Add the memory-suite test `auto_off_costs_nothing` in `tests/memory/`: the daemon with an `[auto]`-less `bar.toml` has the same thread count and no extra timer as the baseline test.
- [ ] **Step 2:** Measure as `docs/measurements.md` says, against `main` built in its own target directory: the daemon with the keys off (must equal `main`), then all four on. Measurements run on pc-simu (memory: `pc-simu-compilation`, `anticiper-mesures-pc-simu`). Record the PSS and the wake-ups during an hour of no ramp.
- [ ] **Step 3:** Run the full set: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items` → all green.
- [ ] **Step 4:** Commit `docs(auto): the feature page, the compositor table and the measurements`.
