# Clean Architecture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. In this repository, batches: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (AGENTS.md, "Token economy"). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give alpheus a folder-per-feature layout with ratchets that keep the rest from getting worse, and move the battery there as the model.

**Architecture:** Ratchet tests and the guides come first. Then the battery moves file by file into `crates/alpheus-daemon/src/features/battery/`, whose private submodules are reached only through `mod.rs`. What the pilot teaches corrects the guides last.

**Tech Stack:** Rust; source-reading tests in the manner of `tests/size_ceiling.rs`. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-11-clean-architecture-design.md`. Read it before any task: the layout, the writing rules and the battery's table are there and are not repeated here.

**Branch:** `clean-architecture`, worktree `.worktrees/clean-architecture`.

## Global Constraints

- No change of behaviour, `bar.toml` key, log line, text or drawing. No new dependency, thread, timer or wake-up.
- **A move is its own commit.** It holds only `git mv` (or cut and paste), paths, imports, visibility, and the guardrail, doc and comment paths that follow. A change of code is another commit, before or after.
- A test keeps its function name. An assertion is never edited in a move. No `.snap` file changes.
- A guardrail keeps its strictness: a moved file is named in every list that named it, and in the prefix scans it left. `DBUS_FILES` names files one by one.
- Submodules of a feature are private (`mod x;`); `mod.rs` re-exports, `pub` only where an integration test or a `pub` signature needs it, else `pub(crate)`.
- After each move, `grep -rn '<old path or module>' crates docs *.md` (leaving out `docs/superpowers/` and `docs/history/`) finds nothing: comments, `docs/tour.md`, `docs/features/`, `docs/decisions.md` sources and `docs/ARCHITECTURE.md` follow in the same commit.
- A file that moves takes the short header of the new `STYLE.md`, in the commit after its move; a fact only its old header held goes to the feature page or `decisions.md`.
- Every new or moved guard is seen failing under the mutation its task names, then restored.
- Each task ends with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test -q --workspace`, all through `nix develop -c`, green, then its commits.

## Review Focus

1. **A file that leaves `sources/dbus/` escapes the scans by prefix** (`no_acting_systemd1_method_in_the_daemon`, `d_bus_is_confined_to_sources_and_read_only`): it must still be scanned. Task 5.
2. **A guard that skips a missing file in silence** (`the_charge_limit_logs_fixed_words` has `else { continue }`): a moved file must fail it, not empty it. Task 8.
3. **The battery re-read fails just after a refused call:** the one-shot flag must still be cleared in what is published. Task 8.
4. **The server starts serving after a low reading:** the alert held back must still be given once. Task 12.
5. **The battery feature off** (module absent, no `warn`, no `charge_limit`): no alert, no tap, nothing made. Task 12.

## File Structure

```
crates/alpheus-daemon/
  src/features/mod.rs                    the list of features
  src/features/battery/
    mod.rs                               Charge, Battery, PeripheralKind, Peripheral, ChargeLimit, PowerState; the re-exports
    bus.rs                               from sources/dbus/upower.rs
    charge.rs, charge/tests.rs, charge/session_tests.rs       from sources/dbus/charge.rs and its folder
    charge/act.rs, charge/act/tests.rs                        from sources/dbus/charge_act.rs and its folder
    config.rs                            BatteryVisibility, BatteryConfig, its check
    alert.rs                             from notify/battery_alert.rs
    chip.rs, chip/tests.rs               from segments.rs and tooltips.rs
    panel.rs, panel/tests.rs             from quick/battery.rs and its folder
    app.rs, app/tests.rs                 BatteryApp, and App's two battery methods
  tests/ratchets.rs                      the four ratchets
  tests/ratchets/long_functions.rs       the list of functions over 60 lines
```

Left in place, on purpose: `ChargeTap` (`sources/dbus/tap.rs`, the taps' shared machinery), `Msg::Battery` and `Bar.battery`, `Quick::open_battery`, the `battery_*` hooks, `sources/dbus/signal.rs`, `sources/dbus/fake.rs`.

---

- [x] **Lot 1: the ratchets and the guides** (Tasks 1 to 4)

### Task 1: The ratchets on `App` and on the daemon's root

**Files:**
- Create: `crates/alpheus-daemon/tests/ratchets.rs`

**Interfaces:**
- Consumes: `support/files.rs` (`files_under`), `support/code.rs` (`production_code_without_comments`).
- Produces: tests `app_gets_no_new_field`, `app_gets_no_new_method`, `the_daemon_s_root_gets_no_new_file`; constants `APP_FIELDS: usize = 75`, `APP_METHODS: usize = 532`, `ROOT_FILES: usize = 39`; pure helpers `app_fields(code: &str) -> usize` and `app_methods(code: &str) -> usize`.

The count must **equal** its constant: higher fails with "put it on the feature's object", lower fails with "lower the constant to N". Counting goes by rustfmt's indentation:
- a field is a line of `pub struct App {` (in `src/wayland.rs`) at four spaces, `[visibility] name: type`; it does not count when its type contains `crate::features::` (so a feature's field is written with that full path);
- a method is a `fn` at four spaces inside a block opened by `impl App {` or `impl <path>::App {`. Trait impls (`impl X for App`) do not count.

- [ ] **Step 1: Write the helpers' tests**

```rust
#[test]
fn a_feature_s_object_is_not_counted() {
    let code = "pub struct App {\n    pub(crate) a: u8,\n    pub(crate) battery: crate::features::battery::BatteryApp,\n    b: Option<u8>,\n}\nstruct Other {\n    c: u8,\n}\n";
    assert_eq!(app_fields(code), 2);
}

#[test]
fn only_app_s_own_methods_are_counted() {
    let code = "impl App {\n    pub(crate) fn a(&self) {\n        fn inner() {}\n    }\n    async fn b() {}\n}\nimpl crate::wayland::App {\n    fn c() {}\n}\nimpl Drop for App {\n    fn drop(&mut self) {}\n}\nimpl Apple {\n    fn d() {}\n}\n";
    assert_eq!(app_methods(code), 3);
}
```

- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-daemon --test ratchets` — fails to compile (no helper).
- [ ] **Step 3: Write the helpers and the three tests.** If the test's own count differs from a constant above, the count decides: set the constant to it.
- [ ] **Step 4: Run again** — PASS. Mutations, each red then restored: a field added to `App`; a method added to the `impl App` of `power/app.rs`; an empty `src/x.rs`; each constant raised by one.
- [ ] **Step 5: Commit** `test(ratchets): App and the daemon's root cannot grow`

### Task 2: The ratchet on long functions

**Files:**
- Modify: `crates/alpheus-daemon/tests/ratchets.rs`, `crates/alpheus-daemon/tests/support/code.rs` (`blanked` becomes `pub`)
- Create: `crates/alpheus-daemon/tests/ratchets/long_functions.rs`

**Interfaces:**
- Produces: `const CEILING: usize = 60`, `const SLACK: usize = 10`; `LONG: &[(&str, &str, usize)]` (workspace path, function name, lines) and `TABLES: &[(&str, &str, usize, &str)]` (the same, and the reason: a body that is one `match` or one array whose arms are data); helper `function_lengths(text: &str) -> Vec<(String, usize)>`; tests `no_function_is_longer_than_its_ceiling`, `the_long_function_lists_hold_no_stale_entry`.

Rules:
- Scanned: `crates/*/src/**/*.rs`, minus test files: named `tests.rs`, under a `tests/` folder, or declared by a `#[cfg(test)] mod name;` (that file and the folder of its name). Within a file, `production_code` drops the test items.
- Length: lines from the one holding `fn name` to its closing brace, both included, comments included. Braces are matched in `blanked` text. A `;` inside `()` or `[]` does not end a signature; a bodiless `fn` (a trait's) and an `fn(...)` pointer type are not functions. A nested function counts for itself and in its parent.
- Two functions of one name in one file: their lengths and their entries are compared sorted, longest with longest; one with no entry left has the ceiling of 60.
- Stale: an entry whose function is gone, is at most 60 lines, or is more than `SLACK` lines under its figure.

- [ ] **Step 1: Write the helper's tests**

```rust
#[test]
fn a_function_is_measured_from_its_name_to_its_closing_brace() {
    let text = "/// doc\npub fn a(x: [u8; 4]) -> u8 {\n    // a } in a comment\n    let s = \"}\";\n    0\n}\ntrait T {\n    fn none(&self);\n}\nfn b(f: fn(u8) -> u8) {}\n";
    assert_eq!(function_lengths(text), [("a".to_string(), 5), ("b".to_string(), 1)]);
}

#[test]
fn a_test_item_is_not_measured_and_a_nested_function_counts_twice() {
    let text = "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\nfn outer() {\n    fn inner() {\n    }\n}\n";
    assert_eq!(function_lengths(text), [("outer".to_string(), 4), ("inner".to_string(), 2)]);
}
```

- [ ] **Step 2: Run** the ratchets target — fails to compile.
- [ ] **Step 3: Write the helper and the two tests, empty lists;** run, and fill `LONG` and `TABLES` from the failure's list (about 105 entries).
- [ ] **Step 4: Run** — PASS. Mutations, red then restored: one `LONG` figure lowered by one; one raised by 11; an entry removed; a 61-line function added to `power/mod.rs`.
- [ ] **Step 5: Commit** `test(ratchets): a function over 60 lines is listed and only shrinks`

### Task 3: The layout in the guides

**Files:**
- Modify: `docs/ARCHITECTURE.md`, `docs/decisions.md`, `CONTRIBUTING.md`, `AGENTS.md`, `docs/adding-a-module.md`

- [ ] **Step 1: `docs/ARCHITECTURE.md`.** Under "The daemon's codemap", a first section "The target layout": the spec's tree, "Inside a feature", "Who may call whom", "`App` only hands out" and "When code is tidied", in the guide's voice. Then "Where each feature stands": a table `Feature | Where it is | Moved`, one row per page of `docs/features/` that has code in the daemon, plus the battery (`no` everywhere for now). In "Tests", a line on `tests/ratchets.rs`.
- [ ] **Step 2: `docs/decisions.md`**, two entries in the file's shape, dated 2026-12-11: "The daemon's code is a folder per feature" (why: one place to look; why not layers of crates; a feature can become a crate later; Source: `app_gets_no_new_field`, `app_gets_no_new_method`, `the_daemon_s_root_gets_no_new_file`) and "Code is tidied when real work touches it" (why not one big move; the ratchets hold the rest; Source: `no_function_is_longer_than_its_ceiling`).
- [ ] **Step 3: `CONTRIBUTING.md` and `AGENTS.md`.** CONTRIBUTING, under "The rules": a bullet "When code is tidied" (the spec's three rows; a move and a change are never in one commit) and one "Ratchets" (the four figures only go down), both pointing to ARCHITECTURE. AGENTS: one line in "The code" and one in "Rules for agents" pointing there.
- [ ] **Step 4: `docs/adding-a-module.md`.** At the top: a new module is born in `src/features/<name>/`; a small table gives, for each of the timer's files the recipe walks through, its name in a new feature (`timer/mod.rs` → `mod.rs`, `timer/popup.rs` → `panel.rs`, `segments.rs` → `chip.rs`, `config/timer.rs` → `config.rs`, `timer/app.rs` → `app.rs`, `timer/tests.rs` → `tests.rs`). The checklist names `tests/ratchets.rs`.
- [ ] **Step 5: Run** `nix develop -c cargo test -q -p alpheus-common --test durability` — PASS. **Commit** `docs: a folder per feature, and when code is tidied`

### Task 4: `docs/STYLE.md`, rewritten

**Files:**
- Modify: `docs/STYLE.md`, `CONTRIBUTING.md` (the "Style" bullet and "What a comment and a doc may say", where they contradict it), `crates/alpheus-daemon/tests/support/code.rs` (the comment naming "docs/STYLE.md, rule 1")

- [ ] **Step 1: Rewrite it,** shorter than today's 289 lines. It holds the spec's seven "changed or added" rules with their figures, and the "kept" ones; each with a real before and after from alpheus (today's pairs may stay; rule 6 takes the spec's `quick/app.rs` header). Gone: the "Draft" line, section 4, "every non-obvious line says why", the four-part header. Kept as is: comments never narrate history or cite a work file; a test cited elsewhere is not renamed; section 8's entry shape; and the warning that word-list guardrails read comments too (rule 6's place; `code.rs`'s comment names its new rule).
- [ ] **Step 2: Say what is checked:** rule 2 by `tests/ratchets.rs`, rule 5's ceilings by `tests/size_ceiling.rs`, the rest in review; existing comments follow when their function is touched.
- [ ] **Step 3: Run** the durability test — PASS. **Commit** `docs(style): shorter rules, and comments that say why only`

---

- [x] **Lot 2: the battery's model, bus and charge limit** (Tasks 5 to 8)

### Task 5: The folder and its model

**Files:**
- Create: `src/features/mod.rs`, `src/features/battery/mod.rs` (under `crates/alpheus-daemon/`, as every `src/` and `tests/` path below)
- Modify: `src/lib.rs` (`pub mod features;`), `src/system.rs`, `tests/guardrails.rs`, every user of the moved types

**Interfaces:**
- Produces: `crate::features::battery::{Battery, Charge, ChargeLimit, Peripheral, PeripheralKind, PowerState}`, all `pub`, unchanged.

- [ ] **Step 1: Widen the guards first** (commit of its own, `test(guardrails): features/ is under the D-Bus and thread rules`). In `no_acting_systemd1_method_in_the_daemon` and `d_bus_is_confined_to_sources_and_read_only`, the prefix test becomes `name.starts_with("sources/dbus/") || name.starts_with("features/")`. `the_tray_spawns_no_thread`'s folder loop gains `"features/battery"`, as soon as the folder exists (the next step's commit).
- [ ] **Step 2: Move** the six types and their doc comments from `system.rs` to `features/battery/mod.rs`; `system.rs` keeps no re-export, every import names the new path. `"features/battery/mod.rs"` joins `NO_THREAD_NOR_COMMAND`.
- [ ] **Step 3: Run** the workspace's tests — PASS. Mutation: the word `"ResetFailed"` in a string of `features/battery/mod.rs` turns `no_acting_systemd1_method_in_the_daemon` red; restored.
- [ ] **Step 4: Commit** `refactor(battery): its model moves to features/battery`

### Task 6: `config.rs`

**Files:**
- Create: `src/features/battery/config.rs`
- Modify: `src/config.rs`, `src/config/resources.rs`, `src/features/battery/mod.rs`

**Interfaces:**
- Produces: `crate::features::battery::{BatteryConfig, BatteryVisibility}` (`pub`); `BatteryConfig::checked(self, modules: &[ModuleId]) -> Result<BatteryConfig, String>`.

- [ ] **Step 1: Move** the two types out of `config/resources.rs` (its `//!` line drops `[battery]`); imports follow. Commit `refactor(battery): its configuration moves to features/battery`.
- [ ] **Step 2: Extract `checked`** from the block of `src/config.rs` that starts `let mut battery = b.battery;`: the same three steps in the same order (the `charge_limit` refusal, the `warn` refusal, sort and dedup), called at the same place, so a file with two errors still reports the same one. The tests `battery_charge_limit_is_optional_and_needs_the_battery_module`, `battery_refused_with_reason` and `battery_warn_defaults_dedups_and_sorts` pass untouched.
- [ ] **Step 3: Commit** `refactor(battery): its section checks itself`

### Task 7: `bus.rs`

**Files:**
- Move: `src/sources/dbus/upower.rs` → `src/features/battery/bus.rs`
- Modify: `src/sources/dbus/{mod,session,dbusrs_bus,fake,tests}.rs`, `src/sources/dbus/charge*`, `src/features/battery/mod.rs`, `tests/guardrails.rs`

**Interfaces:**
- Produces, re-exported by `mod.rs` under the same names: `read`, `read_limitable`, `activate_if_absent`, `Limitable`, and the constants other files use (`PATH` as `UPOWER_PATH`, `DISPLAY_DEVICE`, `DEVICE` as `UPOWER_DEVICE`).
- Consumes: `crate::sources::dbus::{Bus, UPOWER, optional, props::Props}`.

- [ ] **Step 1: Move and re-path.** The inline tests go along. `"features/battery/bus.rs"` joins `NO_THREAD_NOR_COMMAND`.
- [ ] **Step 2: Run** the tests, then `nix develop -c cargo test -q -p alpheus-daemon --test dbus_private_bus -- --include-ignored` — PASS. Mutation: `"\"Set\""` in a string of `bus.rs` turns `d_bus_is_confined_to_sources_and_read_only` red; restored.
- [ ] **Step 3: Commit** `refactor(battery): the UPower reader moves to features/battery`

### Task 8: `charge.rs`

**Files:**
- Modify, then move: `src/sources/dbus/charge.rs`, `charge/`, `charge_act.rs`, `charge_act/` → `src/features/battery/charge.rs`, `charge/{tests,session_tests,act}.rs`, `charge/act/tests.rs`
- Modify: `src/sources/dbus/{mod,session,fake}.rs`, `src/startup.rs`, `tests/guardrails.rs`, `tests/guardrails_charge.rs`, `tests/charge_private_bus.rs`

**Interfaces:**
- `Charging::turn(&mut self, bus, s, log_state)` changes the session's state and reads the bus for it: a feature may not (spec, "Who may call whom"). It becomes:
  - `Charging::take_answer(&mut self) -> bool`: takes the answer of a call in flight, logs a refusal; true when there was one, so the caller reads the battery again;
  - `Charging::turn(&mut self, l: Option<&Limitable>, on_mains: Option<bool>) -> bool`: the rest (owner, ask, reading, send); the one-shot flag for the caller to stamp.
- `charged` (`session.rs`) keeps its signature and does, in this order: `take_answer`; when true, `read(bus, Domain::Battery, s, log_state)` with its result kept; `turn`; stamp `s.charge_one_shot`; return the kept result.
- Produces, re-exported: `Keeper`, `Charging`, `tap_for`, `ChargeAct`, `DbusChargeAct` (the last two `pub`, for `tests/charge_private_bus.rs`).

- [ ] **Step 1: Pin the failed re-read** in `charge/session_tests.rs`, before any change: `a_failed_reread_after_a_refused_full_charge_still_clears_the_one_shot`. Start with the limit on and on mains, `ask_full`, then an answer that is refused in a step that also puts `upower::DISPLAY_DEVICE` in `bus.failing`. Assert on the last publication: `assert!(s.battery.is_none() && !s.charge_one_shot)`. It passes on today's code; mutation: stamping before `answered` turns it red.
- [ ] **Step 2: Split `turn`** as above. The existing `session_tests` pass untouched. Commit `refactor(charge): the session reads the bus and keeps its own state`.
- [ ] **Step 3: Move the files.** Tests that reach the session import it as `crate::sources::dbus::session` (already `pub`).
- [ ] **Step 4: The guards follow.** `DBUS_FILES`: `sources/dbus/charge_act.rs` → `features/battery/charge/act.rs`. `guardrails_charge.rs`: every path; in `the_charge_limit_logs_fixed_words` the `let … else { continue }` becomes `file(name)`, which panics on a missing file. `features/battery/charge.rs` and `charge/act.rs` join `NO_THREAD_NOR_COMMAND`; `charge/session_tests.rs` is excluded there as test code, with that reason.
- [ ] **Step 5: Run** the tests and `--test charge_private_bus -- --include-ignored` — PASS. Mutations, red then restored: `panic!("x")` in `charge.rs`; `"EnableChargeThreshold"` in `bus.rs`; a wrong name in the fixed-words list.
- [ ] **Step 6: Commit** `refactor(battery): the charge limit moves to features/battery`

---

- [x] **Lot 3: the battery on screen, and its object** (Tasks 9 to 12)

### Task 9: `alert.rs`

**Files:**
- Move: `src/notify/battery_alert.rs` → `src/features/battery/alert.rs`
- Modify: `src/notify/{mod,app}.rs`, `src/wayland.rs`, `tests/guardrails.rs`

**Interfaces:**
- Produces, re-exported `pub(crate)`: `Alert`, `BatteryAlerts`, `alerts_wanted`, and `incoming` as `alert_notification`.

- [ ] **Step 1: Move;** the inline tests go along. In `guardrails.rs`, the path follows in `the_notification_rules_log_nothing`, `NO_THREAD_NOR_COMMAND`, the no-panic list of the notification server and `on_bar_message_feeds_the_battery_alerts`. Those that use `listed("notify", …)` keep the file as a further entry: `listed` refuses only missing ones.
- [ ] **Step 2: Run** — PASS. Mutations, red then restored: `.unwrap()` in `alert.rs`; `crate::log::write("x")` in `alert.rs`.
- [ ] **Step 3: Commit** `refactor(battery): the low-battery alerts move to features/battery`

### Task 10: `chip.rs`

**Files:**
- Create: `src/features/battery/chip.rs`, `src/features/battery/chip/tests.rs`
- Modify: `src/segments.rs`, `src/segments/tests.rs`, `src/tooltips.rs`, `src/tooltips/tests.rs`, `src/modules.rs`, `src/quick/battery.rs`, `tests/guardrails.rs`

**Interfaces:**
- Produces: `chip(feed: &Feed<PowerState>, config: &BatteryConfig, mc: ModuleColors) -> Option<Segment>` (was `segments::battery`), `tooltip(bar: &Bar) -> Option<String>` (was `tooltips::battery`), `charge_style(percent: u8, normal: Style) -> Style` (the Bluetooth segment uses it), `BATTERY_FULL` — all re-exported `pub(crate)`. Private: `LOW`, `CRITICAL`, `charge_state`, `battery_icon`, `peripheral_icon`, `shown`, the glyph tables, `DEVICE`, `kind`.
- Consumes: `segments::{module_segment, down, icon_style, text_style, KEYBOARD}` and `tooltips::{JOIN, unavailable}`, made `pub(crate)`.

- [ ] **Step 1: Move the code,** then the tests that are the battery's alone into `chip/tests.rs`, names kept: from `segments/tests.rs`, `battery_icon_follows_level_and_charge`, `battery_colours_charging_normal_low`, `a_charging_battery_is_green_under_icons_and_full`, `a_coarse_peripheral_is_hidden_unless_low_or_critical`, `peripheral_icon_other_is_a_generic_device_not_the_laptop_battery`, `peripherals_after_the_battery_hidden_without_anything_to_show`, `the_visibility_settings_always_low_never`, `battery_low_is_warn_and_critical_is_error`; from `tooltips/tests.rs`, `the_battery_tooltip_names_kinds_never_devices`. A test shared with other modules stays and calls the new path.
- [ ] **Step 2: The tooltip guard follows.** `tooltips_name_no_private_field` reads `chip.rs` too: the private-word list, the panic list and the log list on the whole production code; the `panicking_index` check on the bodies of `tooltip` and `kind` only (`battery_icon` indexes its eleven glyphs by a clamped percentage, and was never under that check). `chip.rs` joins `NO_THREAD_NOR_COMMAND`.
- [ ] **Step 3: Run** — PASS, no `.snap` changed. Mutations, red then restored: `format!("{}", p.name)` bound to a local called `app_name` in `tooltip`; `parts[0]` in `tooltip`.
- [ ] **Step 4: Commit** `refactor(battery): its chip and tooltip move to features/battery`

### Task 11: `panel.rs`

**Files:**
- Move: `src/quick/battery.rs` → `src/features/battery/panel.rs`, `src/quick/battery/tests.rs` → `src/features/battery/panel/tests.rs`
- Modify: `src/quick/{mod,rows}.rs`, `tests/guardrails.rs`, `tests/guardrails_charge.rs`

**Interfaces:**
- Produces, re-exported `pub(crate)`: `BatteryDetail`, `shows` as `row_shows`, `draw_row`. `row_text`, `button` and `pressed` stay private to `panel.rs`.
- Consumes: `crate::quick::{Line, Live, Quick, QuickAction, text_row}`.

- [ ] **Step 1: Move.** In `guardrails.rs` the path follows in `NO_THREAD_NOR_COMMAND`, `QUICK_MODEL_FILES` and `the_quick_panel_has_no_panicking_path`; in `guardrails_charge.rs`, in the fixed-words list. The table of `nothing_resident_while_the_launcher_is_closed` covers it unchanged.
- [ ] **Step 2: Run** — PASS. Mutations, red then restored: `.unwrap()` in `panel.rs`; `std::fs::write` in `panel.rs`.
- [ ] **Step 3: Commit** `refactor(battery): its quick settings row moves to features/battery`

### Task 12: `app.rs`, the battery's object

**Files:**
- Create: `src/features/battery/app.rs`, `src/features/battery/app/tests.rs`
- Modify: `src/wayland.rs`, `src/startup.rs`, `src/notify/app.rs`, `src/quick/app.rs`, `src/quick/app/tests.rs`, `src/quick/mod.rs` (a comment), `tests/guardrails.rs`, `tests/ratchets.rs`, `docs/tour.md`

**Interfaces:**
- Produces, in `app.rs`, re-exported `pub(crate)`:

```rust
pub(crate) struct BatteryApp {
    /// Only with the battery and notifications modules and a threshold in `[battery] warn`.
    alerts: Option<BatteryAlerts>,
    /// Shared with the D-Bus thread. Only with `[battery] charge_limit = true` and the quick panel.
    charge_tap: Option<Arc<ChargeTap>>,
}
impl BatteryApp {
    pub(crate) fn new(config: &BarConfig) -> BatteryApp;                 // the alerts; no tap
    pub(crate) fn make_tap(&mut self, key: Option<bool>, quick: bool);   // `tap_for`
    pub(crate) fn tap(&self) -> Option<Arc<ChargeTap>>;
    /// A reading (None: the last one again). `serving`: someone can show an alert.
    pub(crate) fn alert(&mut self, reading: Option<Option<Battery>>, serving: bool) -> Option<Alert>;
    /// Whether the ask was passed on (false: no tap).
    pub(crate) fn ask_charge_limit(&self, full: bool) -> bool;
}
```

- The field `pub(crate) battery: crate::features::battery::BatteryApp` of `App` replaces `App::battery_alerts` and `QuickApp::charge_tap`.
- `App::battery_feed(&mut self, m: &Msg)` and `App::battery_deliver(&mut self, reading: Option<Option<Battery>>)` keep their names and stay on `App`, in an `impl App` of `app.rs`: they need the bar's link, the tray and the bubbles. `battery_deliver` asks `self.battery.alert(reading, serving)` and, given an alert, does what it does today (`notify_act`, then the same log line). Its callers do not change.

- [ ] **Step 1: Move the two methods** to `app.rs`, unchanged but for `battery_deliver`'s visibility (`pub(crate)`). Guards: `on_bar_message_feeds_the_battery_alerts` reads all of `features/battery/app.rs` for panics instead of one body of `notify/app.rs`; `app.rs` joins `NO_THREAD_NOR_COMMAND` and the notification server's no-panic list. Mutation: `.unwrap()` in `battery_deliver`. Commit `refactor(battery): its wiring moves to features/battery`.
- [ ] **Step 2: Write the object's tests** in `app/tests.rs`

```rust
#[test]
fn an_alert_held_back_is_given_once_when_the_server_starts() {
    let mut b = BatteryApp::new(&config_with(&[ModuleId::Battery, ModuleId::Notifications]));
    let low = Some(Battery { percent: 8, charge: Charge::Discharging });
    assert_eq!(b.alert(Some(low), false), None, "nobody can show it");
    assert_eq!(b.alert(None, true).map(|a| (a.threshold, a.percent)), Some((10, 8)));
    assert_eq!(b.alert(None, true), None, "once");
}

#[test]
fn a_battery_that_is_off_makes_and_asks_nothing() {
    let mut b = BatteryApp::new(&config_with(&[ModuleId::Clock]));
    let low = Some(Battery { percent: 1, charge: Charge::Discharging });
    assert_eq!(b.alert(Some(low), true), None);
    b.make_tap(None, true);
    assert!(b.tap().is_none() && !b.ask_charge_limit(true), "no key");
    b.make_tap(Some(true), false);
    assert!(b.tap().is_none(), "no quick panel");
}
```

  `config_with(modules)` is the default `BarConfig` with those modules. `the_charge_limit_helper_passes_the_ask_to_the_tap_once_and_does_nothing_without_one` moves here, through `make_tap(Some(true), true)` and `ask_charge_limit`.
- [ ] **Step 3: Run** — fails to compile. **Write `BatteryApp`** and rewire `wayland.rs`, `startup.rs` (the tap is still made before the D-Bus thread starts), `quick/app.rs` (its log line stays there); the free function `ask_charge_limit` goes.
- [ ] **Step 4: Run** — PASS, then `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored battery_low_at_start_alerts_once_for_the_lowest_threshold` — PASS; afterwards `pgrep` finds nothing left of it. Mutations, red then restored: `alert` ignoring `serving`; `make_tap` ignoring `quick`; `battery_feed` called after `on_message`.
- [ ] **Step 5: Lower the ratchet:** `APP_FIELDS` to 74, and whatever else the ratchets say fell. **Commit** `refactor(battery): one object holds the alerts and the tap`

---

- [x] **Lot 4: the cost, and what the pilot taught** (Tasks 13 and 14)

### Task 13: The memory, before and after

Given to an agent of its own with nothing else to do, 45 minutes at most. Build and measure on the build machine; first look, read-only, for who holds `/tmp/alpheus-memory.lock` and for leftover processes, and report rather than kill.

- [x] **Step 1: Two release builds,** each in its own worktree and target directory: the base (the commit before Task 5) and the tip.
- [x] **Step 2: Three pairings, alternated,** under `flock -o /tmp/alpheus-memory.lock`, `nice -n 19`, `--test-threads=1`: `startup_pss_per_source`, `startup_tray::pss_under_budget_and_stable`, `quick::quick_pss_idle_open_and_closed` (full paths from `-- --list`).
- [x] **Step 3: Judge.** Anonymous memory decides; a step of file pages alone is the binary's layout and is reported as such. A rise past the spread of the base's own runs stops the plan: report it to the owner. Otherwise write one row under "Latest delivery" of `docs/measurements.md` (the figures, the stripped sizes of `alpheus-demon`, the method) and remove the remote worktrees. **Commit** `docs(measurements): the battery's move costs nothing` (or what was found)

### Task 14: The guides, corrected by the pilot

**Files:**
- Modify: `docs/ARCHITECTURE.md`, `docs/STYLE.md`, `docs/decisions.md`, `docs/adding-a-module.md`, `docs/tour.md`

- [x] **Step 1: The table:** the battery's row reads `src/features/battery/`, moved. `docs/tour.md`, which follows a battery change, is read against the code end to end.
- [x] **Step 2: Write the lessons into the rules.** At least these, already known: tests sit in the folder of the file they test (`chip/tests.rs`), so that they reach its private items; a feature's field in `App` is written with its full `crate::features::` path, which is how the ratchet knows it; a method that needs the link, the tray or the bubbles stays on `App`, in the feature's `app.rs`; a file that leaves a folder scanned by prefix joins the scan by name; a shared tap stays in `sources/`. Plus any rule the pilot broke or bent: correct it, with its reason.
- [x] **Step 3: Check the success test of the spec:** list the files of `features/battery/` beside the questions "where is the alert's threshold, the chip's colour, the panel's button, the UPower read, the key's check?"; each is answered by a file name alone. What still answers elsewhere is reported to the owner.
- [x] **Step 4: Run** the three checks, and `nice -n 19 nix flake check`. **Commit** `docs: the layout, as the battery's move settled it`

Then the whole-branch review, in its own session; the owner merges. After the merge, the owner's `.claude/agents/` are brought up to date with the new rules.

Lot 4 notes (2026-12-14): memory flat (anon −4…+4 KB, base spread 4 KB; stripped daemon 8,967,096 both sides). Left for the whole-branch review: `Alert` and `BatteryApp::alert` are `pub(crate)` though only the folder uses them (ARCHITECTURE says `pub(super)`); `features/battery/charge/tests.rs` has no `//!` line; a few long lines in `docs/ARCHITECTURE.md` ("Moving and changing") and `docs/tour.md`; empty untracked folders `src/sources/dbus/charge/` and `charge_act/` in the worktree.
