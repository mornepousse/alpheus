# Charge limit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. In this repository, batches: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (AGENTS.md, "Token economy"). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep UPower's battery charge limit on (or off) from `[battery] charge_limit`, show it with the battery's health in a quick settings row, and offer a one-shot "charge to 100 % until unplugged".

**Architecture:** The D-Bus thread's existing UPower read keeps the real batteries' threshold properties and the line power's `Online` instead of skipping them (no new call, no new signal). A pure `Keeper` on the D-Bus thread decides when to call `EnableChargeThreshold` (start rule, unplug rule, the panel's asks); the call goes out on a short-lived acting connection (`charge_act.rs`) whose socket is polled beside the bus, so the thread never blocks on polkit. The panel asks through a `ChargeTap` (the `UnitsTap` pattern); the one-shot flag is published with the battery state.

**Tech Stack:** Rust, `dbus` crate (libdbus channel, as `bt_act.rs`), calloop/smithay daemon, the quick panel's grid drawing.

**Spec:** `docs/superpowers/specs/2026-12-07-charge-limit-design.md` (validated 2026-12-07). Read it before any task: the row texts, the rules and the decisions are there.

## Global Constraints

- Acts only through UPower: no root helper, no udev rule, no write under `/sys`.
- With `charge_limit` unset, `EnableChargeThreshold` is never sent, on any path (start, unplug, panel).
- Without the key: no new connection, thread, timer, poll or wake-up; the acting connection is not even registered with the bus's poll.
- No timer anywhere: the limit comes back only on an off-mains reading or at a (re)start of the D-Bus session / a new UPower owner.
- The read connection stays read-only (`sources/dbus/mod.rs`); `upower_device_ignored` and its test `upower_raw_battery_and_line_power_signals_are_dropped_display_device_carries_them` are not touched.
- Every call: auto-start off, to UPower's unique name (the one the read connection got from `GetNameOwner`), interface `org.freedesktop.UPower.Device`, member `EnableChargeThreshold`, one `b` argument.
- Log lines are fixed words: `battery: charge limit refused` (the one the spec fixes); any other new line names no path, battery, model or vendor.
- Row texts (exact): `Limited to 80 %` (end threshold) / `Limited` / `Charging to 100 %` / `No limit`; detail lines `Health` `87 %  (277 cycles)`, `Limit` `75 – 80 %` (en dash, spaces), buttons `Charge to 100 % until unplugged` / `Keep the limit`.
- Config error (exact): `battery.charge_limit needs "battery" in modules`.
- Everything in English; one logical change per commit; never loosen an existing guardrail (adding the new file to `DBUS_FILES` with its own pinning guardrail is an extension, as `bt_act.rs` was).

## Review Focus

1. **Several line power devices** (a laptop with `line_power_AC` and USB-C `line_power_ucsi_*`): on mains is *any* `Online = true`; one offline port must not count as unplugged. Test in Task 1.
2. **UPower restarting while the one-shot is on or a call is in flight**: a new owner drops the call in flight and the flag, and the start rule runs again (decision 5). Test in Task 4.
3. **A refused call never loops**: the start rule fires once per owner, a refused `false` clears the flag, nothing is retried on the next reading. Test in Task 4 (and Task 6 end to end).
4. **The panel asking twice quickly / asking while a call is in flight**: the second ask is dropped, never queued; the row follows the published state. Test in Task 4.
5. **The detail open when the row disappears** (UPower gone, the battery no longer supported): the detail closes, as the do-not-disturb detail does. Test in Task 8.

---

## File Structure

- `crates/alpheus-daemon/src/system.rs` — `ChargeLimit`, `PowerState.limit`, `PowerState.on_mains` (UI-facing model).
- `crates/alpheus-daemon/src/sources/dbus/upower.rs` — keeps the real batteries' and the line power's properties; `Limitable` (thread-side: owner and paths).
- `crates/alpheus-daemon/src/config/resources.rs`, `src/config.rs` — the key, its check, the bar.toml header line.
- `crates/alpheus-daemon/src/sources/dbus/tap.rs` — `ChargeTap`.
- Create `crates/alpheus-daemon/src/sources/dbus/charge.rs` — `Keeper` (pure) and `turn` (the session's one hook).
- Create `crates/alpheus-daemon/src/sources/dbus/charge_act.rs` — the acting connection (the only file that sends `EnableChargeThreshold`), with `charge_act/tests.rs`.
- `crates/alpheus-daemon/src/sources/dbus/{mod.rs,session.rs,dbusrs_bus.rs,fake.rs,tests.rs}` — wiring.
- Create `crates/alpheus-daemon/src/quick/battery.rs` — the row's text and the detail (`dnd.rs` is the pattern), with `quick/battery/tests.rs`.
- `crates/alpheus-daemon/src/quick/{mod.rs,rows.rs,keys.rs,draw.rs,app.rs}`, `src/startup.rs`, `src/wayland.rs` — wiring.
- `crates/alpheus-daemon/tests/guardrails.rs` — the new file's pins.
- Docs: `docs/features/quick-settings.md`, `docs/configuration.md`, `docs/decisions.md`, `CHANGELOG.md`, `docs/measurements.md`.

---

- [x] Lot 1: the reading (model, UPower read, key, tap) — Tasks 1 to 3

### Task 1: The battery model keeps the limit, the health and the mains

**Files:**
- Modify: `crates/alpheus-daemon/src/system.rs:178-215`
- Modify: `crates/alpheus-daemon/src/sources/dbus/upower.rs:105-131` and its tests
- Modify: `crates/alpheus-daemon/src/sources/dbus/fake.rs` (a second battery, a second line power)
- Modify: every `PowerState { laptop, peripherals }` literal (tests: `sources/dbus/tests.rs` `workstation_battery`, `state.rs`, quick tests) — the workstation fixture now reads a limit.

**Interfaces:**
- Produces (system.rs):
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
  pub struct ChargeLimit {
      /// Every present battery UPower can limit has `ChargeThresholdEnabled`.
      pub limited: bool,
      /// The first limitable battery's thresholds (path order); None: unknown.
      pub start: Option<u8>,
      pub end: Option<u8>,
      /// Its `Capacity`, rounded; None when 0 or absent.
      pub health: Option<u8>,
      /// Its `ChargeCycles`; None when negative or absent.
      pub cycles: Option<u32>,
      /// The one-shot full charge is on: set by the D-Bus thread's keeper only (`messages`), never by a read.
      pub one_shot: bool,
  }
  // PowerState gains (Default stays derived):
  pub limit: Option<ChargeLimit>,   // None: no present battery with ChargeThresholdSupported = true
  pub on_mains: Option<bool>,       // any line power Online; None: no line power device
  ```
- Produces (upower.rs):
  ```rust
  /// What the keeper needs beside the published state (never published, never logged).
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct Limitable { pub owner: String, pub batteries: Vec<(String, bool)> } // (object path, ChargeThresholdEnabled), path order
  pub fn read_limitable(bus: &mut dyn Bus) -> io::Result<(PowerState, Option<Limitable>)>;
  pub fn read(bus: &mut dyn Bus) -> io::Result<PowerState>; // = read_limitable(..).map(|r| r.0)
  ```

- [ ] **Step 1: Write the failing tests** (in `upower.rs`'s `tests`)

```rust
#[test]
fn the_workstation_battery_reads_its_limit_health_and_mains() {
    let mut bus = FakeBus::workstation(); // BAT0: supported, not enabled, 75/80, Capacity 81.9, 243 cycles; AC online
    let (state, l) = read_limitable(&mut bus).unwrap();
    assert_eq!(state.limit, Some(ChargeLimit { limited: false, start: Some(75), end: Some(80), health: Some(82), cycles: Some(243), one_shot: false }));
    assert_eq!(state.on_mains, Some(true));
    let l = l.unwrap();
    assert_eq!(l.batteries, [(BAT0.to_string(), false)]);
    assert!(l.owner.starts_with(':'));
}

#[test]
fn no_limit_when_unsupported_or_absent_and_no_extra_call() // ChargeThresholdSupported false, then removed: limit None, Limitable None;
// and the calls list equals the one before this change (GetNameOwner, GetAll display, EnumerateDevices, one GetAll per device).

#[test]
fn thresholds_health_and_cycles_edges() // start 0 -> None; end 0 or > 100 -> None; Capacity 0 -> health None;
// ChargeCycles -1 -> cycles None; ChargeCycles absent -> None.

#[test]
fn limited_only_when_every_limitable_battery_is() // second battery (FakeBus::with_second_battery): (true, false) -> limited false;
// (true, true) -> true; batteries listed in path order; thresholds from the first.

#[test]
fn on_mains_is_any_line_power_online() // AC Online false + FakeBus::with_second_line_power(online true) -> Some(true);
// both false -> Some(false); no line power device -> None.

#[test]
fn a_pending_state_on_mains_is_still_on_mains() // display State 5 then 6 with AC Online true -> on_mains Some(true).
```

- [ ] **Step 2: Run them to see them fail**

Run: `nix develop -c cargo test -q -p alpheus-daemon upower:: 2>&1 | tail -20`
Expected: FAIL (no `read_limitable`, no `ChargeLimit`).

- [ ] **Step 3: Implement** in `read_limitable`: in the existing device loop, before the `continue` that skips them, take `Online` from `Type == LINE_POWER` devices and, from `Type == BATTERY` with `IsPresent != false` and `ChargeThresholdSupported == Some(true)`, the path and `ChargeThresholdEnabled` (absent: false); the first such battery gives start/end/health/cycles. Paths are sorted before taking the first. `FakeBus::with_second_battery()` (a copy of the BAT0 props at `.../battery_BAT1`, listed by `EnumerateDevices`) and `with_second_line_power(online: bool)`.

- [ ] **Step 4: Fix the literals** that build `PowerState` in tests (`..Default::default()` or the new expected values) and run: `nix develop -c cargo test -q -p alpheus-daemon 2>&1 | tail -5` — Expected: all pass.

- [ ] **Step 5: Prove the tests bite**: make `on_mains` read `all` instead of `any`, and `limited` read the first battery only; each must fail a test; revert.

- [ ] **Step 6: Commit** `feat(battery): read UPower's charge limit, the battery's health and the mains`.

### Task 2: The `[battery] charge_limit` key

**Files:**
- Modify: `crates/alpheus-daemon/src/config/resources.rs:108-124` (`BatteryConfig`)
- Modify: `crates/alpheus-daemon/src/config.rs` (the `[battery]` header line near line 41; the check near line 658)
- Test: `crates/alpheus-daemon/src/config/tests.rs`

**Interfaces:**
- Produces: `BatteryConfig.charge_limit: Option<bool>` (serde: absent → None; default None).

- [ ] **Step 1: Failing tests**: `charge_limit` absent → `None`; `true`/`false` → `Some(..)`; `modules = ["clock"]` with `[battery] charge_limit = true` → `Err("battery.charge_limit needs \"battery\" in modules")` (same for `false`); with `"battery"` and without `"quick"` → Ok (decision 6). Follow the `osd.kinds` `"dnd"` case at `config/tests.rs:1170`.
- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-daemon config:: 2>&1 | tail` — FAIL.
- [ ] **Step 3: Implement** the field, the check beside the `battery.warn` one, and the header line: `charge_limit = ...   # unset: never touch UPower's charge limit; true: turn it on at start (and the one-shot full charge in the quick panel); false: turn it off; read at start (needs "battery")`. If a test checks the header against `docs/configuration.md`, add the key there too in this commit.
- [ ] **Step 4: Run** the config tests — PASS. Mutation: drop the module check → the error test fails; revert.
- [ ] **Step 5: Commit** `feat(config): add [battery] charge_limit`.

### Task 3: `ChargeTap`, the panel's word to the D-Bus thread

**Files:**
- Modify: `crates/alpheus-daemon/src/sources/dbus/tap.rs` (beside `UnitsTap`, same socket-pair pattern)
- Modify: `crates/alpheus-daemon/src/sources/dbus/mod.rs` (`pub use tap::ChargeTap;`)

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Default)]
  pub struct ChargeTap { /* Mutex<(bool, u64)>: the last ask and the asks so far; Option<(UnixStream, UnixStream)> */ }
  impl ChargeTap {
      pub fn new() -> io::Result<ChargeTap>;
      /// The panel asks for the one-shot full charge (`true`) or for the limit back (`false`): kept, counted, the thread woken.
      pub fn ask(&self, full: bool);
      /// The last ask when one came since `seen` (which catches up), else None.
      pub fn asked_since(&self, seen: &mut u64) -> Option<bool>;
      pub fn asks(&self) -> u64;
  }
  impl Wake for ChargeTap
  ```

- [ ] **Step 1: Failing tests** (tap.rs tests or `sources/dbus/tests.rs`): `ask(true)` then `asked_since(&mut 0)` → `Some(true)` and `seen == 1`; a second `asked_since` → None; `ask(true); ask(false)` → `Some(false)` once; the wake fd is readable after `ask` and not before (poll with timeout 0); `ChargeTap::default()` has no fd and `ask` still counts.
- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS; mutation: write the byte only when the value changes → the `ask(true); ask(true)` count test must fail (each ask is a press); revert.
- [ ] **Step 5: Commit** `feat(dbus): add the charge limit's tap`.

---

- [x] Lot 2: the D-Bus thread (keeper, acting connection, session) — Tasks 4 to 6

### Task 4: `Keeper`, the rules in one pure type

**Files:**
- Create: `crates/alpheus-daemon/src/sources/dbus/charge.rs` (module doc with `Never:` and `See:` as `bt_act.rs`), tests in `charge/tests.rs`
- Modify: `crates/alpheus-daemon/src/sources/dbus/mod.rs` (`pub mod charge;`)

**Interfaces:**
- Consumes: `Limitable` (Task 1), `PowerState.on_mains`, `ChargeLimit.limited`.
- Produces:
  ```rust
  pub struct Keeper { /* key, one_shot, owner, settled, in_flight: Option<bool> */ }
  impl Keeper {
      pub fn new(key: Option<bool>) -> Keeper;
      /// UPower's owner as last read (None: gone). True when it changed: the call in flight is dropped,
      /// the one-shot forgotten and the start rule armed again.
      pub fn owner(&mut self, owner: Option<&str>) -> bool;
      /// After a battery read: the value to send to every limitable battery now, if any.
      pub fn reading(&mut self, l: Option<&Limitable>, on_mains: Option<bool>) -> Option<bool>;
      /// The panel's ask (`ChargeTap`): `true` the one-shot, `false` the limit back.
      pub fn asked(&mut self, full: bool, l: Option<&Limitable>, on_mains: Option<bool>) -> Option<bool>;
      /// The answer to the call in flight (`ok`: every battery answered without error).
      pub fn answered(&mut self, ok: bool);
      pub fn one_shot(&self) -> bool;
      pub fn in_flight(&self) -> bool;
  }
  ```
- Rules (from the spec; returning `Some(v)` also sets `in_flight = Some(v)`; while in flight, `reading` and `asked` return None and an ask is dropped):
  - key None: never `Some`.
  - Start rule: key `Some(k)`, not yet settled for this owner, at least one limitable battery → settled; `Some(k)` if any battery's enabled ≠ k.
  - Unplug rule: one-shot on and `on_mains == Some(false)` → one-shot off, `Some(true)`.
  - One-shot already undone by someone else: one-shot on, nothing in flight, every battery enabled → one-shot off, no call.
  - `asked(true)`: key `Some(true)`, one-shot off, every battery enabled, `on_mains == Some(true)` → one-shot on, `Some(false)`. `asked(false)`: one-shot on → off, `Some(true)`. Otherwise None.
  - `answered(false)` after a `false` call: one-shot off. Never a retry.

- [ ] **Step 1: Failing tests** (names are the spec's rules):
  - `unset_never_sends_whatever_happens`: key None; readings limit off/on, on/off mains, `asked(true)`, `asked(false)`, a new owner → every result None.
  - `true_at_start_with_the_limit_off_sends_true_once`: first reading → `Some(true)`; `answered(true)`; same reading again → None.
  - `true_at_start_with_the_limit_on_sends_nothing`; `false_at_start_with_the_limit_on_sends_false`.
  - `two_batteries_one_off_is_not_limited`: `[(BAT0,true),(BAT1,false)]` with key true → `Some(true)`.
  - `the_button_then_an_unplug_then_a_second_unplug`: `asked(true)` on mains → `Some(false)`; answered; reading on mains → None; reading `on_mains Some(false)` → `Some(true)`; answered; another off-mains reading → None.
  - `pending_on_mains_is_not_an_unplug`: one-shot on, readings with `on_mains Some(true)` (the display state is not an input) → None; `on_mains None` → None.
  - `no_button_on_battery`: `asked(true)` with `on_mains Some(false)` → None, one-shot off.
  - `keep_the_limit_undoes_at_once`: one-shot on → `asked(false)` → `Some(true)`, one-shot off.
  - `a_refused_full_charge_clears_the_flag_and_is_not_retried`: `asked(true)`, `answered(false)` → one-shot off; next readings → None.
  - `a_refused_start_rule_is_not_retried` (Review Focus 3).
  - `an_ask_in_flight_is_dropped` (Review Focus 4): `asked(true)` then `asked(true)` / `asked(false)` before the answer → None.
  - `a_new_owner_drops_the_flag_and_starts_again` (Review Focus 2): one-shot on, `owner(Some(":1.99"))` → true, one-shot off, `in_flight()` false; next reading with the limit off → `Some(true)`.
  - `a_restart_with_the_limit_off_sends_true`: a fresh `Keeper::new(Some(true))` on a limit-off reading → `Some(true)` (the "left off forever" guard).
- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-daemon charge:: 2>&1 | tail` — FAIL.
- [ ] **Step 3: Implement** `Keeper`. No `unwrap`/`expect`/`panic!`.
- [ ] **Step 4: Run** — PASS. Mutations: drop the `in_flight` gate; make the start rule re-arm on every reading; count `on_mains None` as unplugged — each fails a test; revert.
- [ ] **Step 5: Commit** `feat(dbus): decide when the charge limit is turned on or off`.

### Task 5: The acting connection, `charge_act.rs`

**Files:**
- Create: `crates/alpheus-daemon/src/sources/dbus/charge_act.rs`, `charge_act/tests.rs`
- Modify: `crates/alpheus-daemon/src/sources/dbus/mod.rs` (`pub mod charge_act;`)
- Modify: `crates/alpheus-daemon/tests/guardrails.rs` (`DBUS_FILES` gains `"sources/dbus/charge_act.rs"`; new guardrails below)

**Interfaces:**
- Produces:
  ```rust
  /// What the session asks of the acting connection (the fake in `fake.rs` records it).
  pub trait ChargeAct {
      /// Opens the connection if closed and posts one `EnableChargeThreshold(enable)` per path, to `owner`.
      /// Err: the connection or a message could not be made (the keeper is told `answered(false)`).
      fn send(&mut self, owner: &str, paths: &[String], enable: bool) -> io::Result<()>;
      /// Reads without waiting: Some(outcome) once every call is answered (Err: the first error, as a fixed word),
      /// and the connection is then closed. None: still waiting, or nothing in flight.
      fn answer(&mut self) -> Option<io::Result<()>>;
      /// Drops any call in flight and closes the connection (a new UPower owner, the session ending).
      fn close(&mut self);
  }
  pub struct DbusChargeAct { /* Mutex<Option<(Channel, Vec<u32> /*serials*/, Option<io::Error>)>> */ }
  impl DbusChargeAct { pub fn new() -> DbusChargeAct /* no connection */ }
  impl ChargeAct for Arc<DbusChargeAct> // the session acts through one clone, the bus polls the other (interior Mutex, both on the D-Bus thread)
  impl Wake for DbusChargeAct          // wake_fd: the channel's watch fd while a call is in flight, else None; drain: nothing
  /// The one message this file builds (pure, tested).
  pub fn message(owner: &str, path: &str, enable: bool) -> Option<Message>;
  ```
- Built as `bt_act.rs`: `Channel::get_private(BusType::System)` (blocking connect, as BlueZ's), `set_watch_enabled(true)`, every message built in `message` only (`Message::new_method_call(owner, path, "org.freedesktop.UPower.Device", "EnableChargeThreshold")`, `.append1(enable)`, `set_auto_start(false)`), sent with one `.send(`, replies matched by serial, never `send_with_reply_and_block`. If the `dbus` crate exposes allow-interactive-authorization on a message, set it in `message` (the polkit agent's card then shows on a stricter policy); if not, note it in the module doc and move on.

- [ ] **Step 1: Failing tests** (`charge_act/tests.rs`, no bus): `message_shape` — destination is the owner, path, interface, member `EnableChargeThreshold`, signature `b`, the bool argument, `get_auto_start() == false`; an invalid path → None; `DbusChargeAct::new()` has `wake_fd() == None` and `answer() == None`.
- [ ] **Step 2: Failing guardrails** in `tests/guardrails.rs`:
  - `the_charge_limit_connection_sends_only_enable_charge_threshold`: in `charge_act.rs`'s code without comments, exactly 1 `Message::new_method_call(`, 1 `.send(`, 1 `set_auto_start(false)`, 1 `"EnableChargeThreshold"`; none of `send_with_reply_and_block`, `RequestName`, `request_name`, `Crossroads`, `new_signal(`, `method_return(`, `.error(`, `"SetChargeThreshold"`, `"Set"`.
  - `enable_charge_threshold_is_sent_from_charge_act_alone`: the string `EnableChargeThreshold` appears in no other production file.
  - `the_charge_limit_d_bus_files_have_no_panicking_path`: `charge.rs`, `charge_act.rs` (pattern of `the_bluetooth_d_bus_files_have_no_panicking_path`).
  - `the_charge_limit_logs_fixed_words`: every `log(` line of `charge.rs`, `charge_act.rs`, `session.rs`'s charge lines and `quick/battery.rs` has no `{` (a fixed word; the file list grows in Task 8).
- [ ] **Step 3: Run** `nix develop -c cargo test -q -p alpheus-daemon charge_act 2>&1 | tail` and `--test guardrails charge` — FAIL.
- [ ] **Step 4: Implement** `charge_act.rs` (module doc: what it is, `Never:` pointing at the guardrails above, `See:` the spec's decision entry added in Task 9).
- [ ] **Step 5: Run** — PASS, and the whole `--test guardrails` stays green. Mutation: a second `new_method_call` in the file → the guardrail fails; revert.
- [ ] **Step 6: Commit** `feat(dbus): add the charge limit's acting connection`.

### Task 6: The session runs the keeper

**Files:**
- Modify: `crates/alpheus-daemon/src/sources/dbus/mod.rs` (`SystemState`, `start`), `session.rs` (`read`, `session`, `messages`), `dbusrs_bus.rs` (`waking`), `fake.rs` (`FakeChargeAct`), `tests.rs`
- Modify: `crates/alpheus-daemon/src/sources/dbus/charge.rs` (`turn`)
- Modify: `crates/alpheus-daemon/src/startup.rs:855-885`, `src/wayland.rs:529,716` (`charge_tap` beside `units_tap`)

**Interfaces:**
- Consumes: Tasks 1, 3, 4, 5.
- Produces:
  ```rust
  // SystemState gains (thread-side; `messages` merges the flag into Msg::Battery's ChargeLimit.one_shot):
  pub charge: Option<upower::Limitable>,
  pub charge_one_shot: bool,
  // charge.rs: the session's one hook, called after a battery read and on every poke.
  pub struct Charging<'a> { pub keeper: Keeper, pub act: &'a mut dyn ChargeAct, pub tap: &'a ChargeTap, pub seen: u64 }
  impl Charging<'_> {
      /// Takes an answer (logs `battery: charge limit refused` on Err, then re-reads the battery domain once),
      /// then the tap's ask, then the keeper's reading; sends at most one call; stamps `s.charge_one_shot`.
      pub fn turn(&mut self, bus: &mut dyn Bus, s: &mut SystemState, log_state: &mut DomainLog) -> io::Result<()>;
  }
  // session(..) gains `charge: Option<&mut Charging>` (None: no Battery domain, or nothing to keep);
  // start(..) gains `charge_limit: Option<bool>, charge_tap: Option<Arc<ChargeTap>>`.
  // DbusRsBus gains `pub fn waking_later(self, w: Arc<impl Wake + 'static>) -> DbusRsBus`: registered even with no fd yet.
  ```
- Where `turn` runs: after the first publish (after `activate_if_absent`) then publish again; in the poke branch; in the wake branch; in the domain branch when `d == Domain::Battery`. Each time before that branch's `publish_if_changed`. The keeper's `owner()` is told the reading's owner first, and on `true` the act is `close`d.
- `start`: with `charge_limit` None, no `DbusChargeAct` is made and nothing is registered with `waking`; `Charging` still runs with `Keeper::new(None)` and a no-op act only if that keeps the code simpler — either way no wake source is added. With `Some(_)`: one `Arc<DbusChargeAct>` per `start`, registered with `waking_later`, and the tap (or a default one) with `waking`.
- `startup.rs`: `ChargeTap::new()` only when `charge_limit == Some(true)` and the quick panel is enabled (the only one who asks); log on failure as the units tap does (`battery: no charge tap ({word})` is allowed: an error word, no path).

- [ ] **Step 1: Failing session tests** (`sources/dbus/tests.rs`, `FakeBus::workstation()` + `FakeChargeAct` recording `(owner, paths, enable)` and returning queued answers; pokes injected as for the taps):
  - `unset_sends_nothing_on_any_path`: key None, tap asks `true` and `false`, AC goes offline, UPower's owner changes → no send recorded.
  - `true_at_start_sends_true_once_then_rereads`: one send `(owner, [BAT0], true)` after the first publish; an `Ok` answer poke → one more battery `GetAll` set; the next published `PowerState.limit.limited` follows the fake's props (set them to enabled before the answer).
  - `the_button_then_unplug_end_to_end`: limit on, AC online, tap `ask(true)` + poke → send `false`; answer Ok; published `one_shot == true`; AC `Online false` + a display `State` signal → send `true`; answer; a second unplug signal → nothing; published `one_shot == false`.
  - `two_limitable_batteries_both_get_each_call` (`with_second_battery`).
  - `a_refused_call_logs_a_fixed_word_and_shows_the_real_state`: answer `Err` → log contains `battery: charge limit refused`, published state unchanged from UPower's props, no second send.
  - `an_unplug_while_asleep_restores_on_resume`: one-shot on, AC `Online false` set, then a `PrepareForSleep(false)` wake → send `true`.
  - `a_new_upower_owner_reasserts`: `NameOwnerChanged` for UPower with the limit off → a new send `true` to the new owner.
  - The existing BAT0 / line-power signal-drop test is run unchanged and stays green.
- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-daemon sources::dbus 2>&1 | tail` — FAIL.
- [ ] **Step 3: Implement** the wiring; `messages` sets `limit.one_shot` from `charge_one_shot`.
- [ ] **Step 4: Run** the workspace tests, clippy (`-D warnings`) and `--test guardrails` — PASS. Mutations: skip `turn` in the domain branch → the unplug test fails; skip the re-read after an answer → the reread test fails; revert.
- [ ] **Step 5: Commit** `feat(dbus): keep the charge limit from the D-Bus thread`.

---

- [x] Lot 3: the panel, the docs, the cost — Tasks 7 to 9

### Task 7: The Battery row

**Files:**
- Create: `crates/alpheus-daemon/src/quick/battery.rs` (module doc as `dnd.rs`: pure, no file, no thread, no panic), `quick/battery/tests.rs`
- Modify: `crates/alpheus-daemon/src/quick/mod.rs` (`Live`, `live`), `quick/rows.rs` (`Row::Battery` right after `Row::Profile`, `ROWS` 17 entries), `quick/draw.rs`, quick tests building `Live`

**Interfaces:**
- Produces:
  ```rust
  // Live gains:
  pub battery: Option<&'a PowerState>,   // the bar's feed when Ready
  pub charge_limit: Option<bool>,        // [battery] charge_limit
  // battery.rs:
  pub fn row_text(l: &ChargeLimit) -> String;   // the state column of the spec's table
  pub fn shows(live: &Live) -> bool;            // a present laptop battery and `limit` Some
  ```
- Row: name `"battery"` (the "quick shown (rows: …)" log), group 1, glyph `segments::BATTERY_FULL`, label `Battery`, right `"{row_text} ›"` as `draw_profile`. Enter, → and a left click open the detail (Task 8; in this task they do nothing yet).

- [ ] **Step 1: Failing tests**: `row_text` → `Limited to 80 %` (limited, end 80), `Limited` (limited, end None), `Charging to 100 %` (one_shot, whatever `limited`), `No limit`; the row is absent with `limit` None, with no laptop battery, and with the feed not Ready; present otherwise, right under `Profile` in `shown()`; `ROWS[i].row as usize == i` still holds.
- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-daemon quick:: 2>&1 | tail` — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS; mutation: `row_text` checks `limited` before `one_shot` → a test fails; revert.
- [ ] **Step 5: Commit** `feat(quick): show the battery's charge limit in a row`.

### Task 8: The detail and its button

**Files:**
- Modify: `crates/alpheus-daemon/src/quick/battery.rs` (`BatteryDetail`), `quick/rows.rs` (`Line` variants), `quick/mod.rs` (`Quick.battery`, `QuickAction::ChargeLimit(bool)`, the close-when-absent check next to the dnd one at line ~624), `quick/keys.rs`, `quick/draw.rs`, `quick/app.rs`, `src/wayland.rs` (the app reaches `charge_tap`: moved here from Task 6, which passes the tap made by `charge::tap_for` straight to `dbus::start` without storing it; `startup.rs` and `wayland.rs` sit at their size ceilings, so offset the lines this adds)
- Modify: `crates/alpheus-daemon/tests/guardrails.rs` (`quick/battery.rs` in the log and panic lists that cover the quick panel's files, if they list files by name)

**Interfaces:**
- Produces:
  ```rust
  // rows.rs Line gains: BatteryHeader, BatteryHealth, BatteryLimit, BatteryButton
  #[derive(Debug, Clone, PartialEq, Eq, Default)]
  pub struct BatteryDetail { pub open: bool }
  impl BatteryDetail {
      pub fn open(&mut self);
      pub fn lines(&self, live: &Live) -> Vec<Line>;   // header, separator, then the lines that show
      pub fn key(&mut self, live: &Live, k: Key) -> QuickAction;
      pub fn press(&mut self, live: &Live, line: Line, b: Button) -> QuickAction;
      pub fn draw(&self, g: &mut Grid, live: &Live, line: Line);
  }
  pub fn button(live: &Live) -> Option<&'static str>;  // the label, or None when absent
  // QuickAction::ChargeLimit(bool): true asks the one-shot, false the limit back; App sends it to ChargeTap::ask.
  ```
- The detail follows the panel's existing details (`‹ Battery` header replaces the list, Esc and ← go back), not a box under the row: it is how every other `›` row opens.
- Lines: `Health` / `82 %  (243 cycles)` (no `(…)` when `cycles` None; line absent when `health` None); `Limit` / `75 – 80 %`, `80 %` when only the end, absent when neither; the button line (selected, the only selectable line) when `button()` is Some.
- `button()`: `Keep the limit` when `one_shot`; `Charge to 100 % until unplugged` when `charge_limit == Some(true)`, `limited`, `on_mains == Some(true)`; else None.
- Enter or a left click on the button: `QuickAction::ChargeLimit(!one_shot)`; the detail stays open (the row and the button follow the published state). App: `charge_tap.ask(full)`, log `quick: charge limit asked` (fixed words). No tap (key not `true`): nothing.

- [ ] **Step 1: Failing tests**: the three line shapes and their absences (spec's mockup values); `button` absent with the key None or `false`, absent off mains, absent with the limit off and no one-shot, `Keep the limit` during the one-shot; Enter on the button returns `ChargeLimit(true)` then, with `one_shot` true in `Live`, `ChargeLimit(false)`; with the key unset no key or click in the row or the detail returns `ChargeLimit(_)` (spec rule "every path through the row"); Esc closes; the detail closes when the row stops showing (Review Focus 5); the app test: a `ChargeLimit(true)` action reaches a tap's `asks()` once, and does nothing without a tap.
- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** the workspace tests, clippy, guardrails — PASS; mutation: drop the `on_mains` condition from `button` → a test fails; revert.
- [ ] **Step 5: Commit** `feat(quick): open the battery detail with its one-shot full charge`.

### Task 9: Docs and cost

**Files:**
- Modify: `docs/features/quick-settings.md` (the row, the detail, the rules the tests enforce, the cost), `docs/configuration.md` (the key; if not already done in Task 2), `docs/decisions.md` (entry "The charge limit goes through UPower, and alpheus reasserts it at start": the ten decisions of the spec, the detail convention, the non-blocking acting connection and why), `CHANGELOG.md` (Unreleased), `docs/measurements.md` (the figures)
- Module docs of `charge.rs` and `charge_act.rs` point at the decision entry.

- [ ] **Step 1: Write the docs** (English, `docs/STYLE.md`).
- [ ] **Step 2: Measure** per `docs/measurements.md` ("Method"): daemon PSS at start against `main` built in its own target directory, back to back, `battery` shown without the key, then with `charge_limit = true`. The memory suite's harness has no UPower: say so in the figures, and expect the with-key run to differ only by the registered (idle) poll entry. Heavy runs at `nice -n 19`, on pc-simu if the owner's notes say so. Expected: without the key, a delta within noise.
- [ ] **Step 3: Full verification**: `nix develop -c cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `--test guardrails`; `pgrep` shows nothing left of the tests.
- [ ] **Step 4: Commit** `docs(battery): document the charge limit` (and the measurements in their own commit if the figures need a note).

---

## Left for the owner (not code)

- The `bar.toml` of each machine (`[battery] charge_limit = true`) is the owner's; write it as a note, never edit it.
- A real check on a laptop: limit on at start, the button, an unplug, a suspend with an unplug while asleep.
