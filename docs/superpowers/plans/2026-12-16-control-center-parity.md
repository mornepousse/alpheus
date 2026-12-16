# The control center reaches what the bar's panels offer, and a Voice page — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot (3 to 5 tasks), one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy"); each lot's measurement task goes to one small measurement agent with a budget (memory `anticiper-mesures-pc-simu`).

**Goal:** Every row of the quick panel has a place in the control center (`alpheus`, Super+A), with the same meaning, hiding rule and command, and a ninth tab, **Voice**, keeps a reading speed and a voice chosen among `[voice] voices` in `$XDG_STATE_HOME/alpheus/voice`, plays a sample and opens the lexicon in the editor; nothing new is resident or wakes in the daemon.

**Architecture:** Two paths only, as the spec says. The **tool path**: new `alpheus-common/src/backends/*` readers and actions over the `Executor` (`wpctl set-mute`, sysfs reads plus `brightnessctl --class=leds`, `rfkill`, `nmcli` Wi-Fi and VPN, `bluetoothctl` paired devices, the `[quick] night_light` toggle). The **daemon path**: new `launcher_ipc` verbs (`battery`, `night-light`, `shield devices`, `shield allow <id>`, `voice-settings`, `voice-set`, `read sample`, `portal login`), each body coded by a bounded `alpheus-common/src/wire/<feature>.rs`, a `Daemon*` client and a fake per feature in `backends/`. Lot 0 lays every verb, body, client and move down, the daemon answering `not yet`; the six lots then fill in one daemon feature and one or two center tabs each, in parallel worktrees. The daemon gains no `App` field and no `App` method: each new verb is a free function `fn(app: &mut App, &Request) -> Reply` in the feature's `app.rs` (the `voice::request` precedent).

**Tech Stack:** Rust 2024; ratatui (`TestBackend` snapshots); `alpheus-common::exec` (`FakeExecutor`); `crate::state_file` (daemon); `alpheus_common::temp_path::TempPath` in tests; the headless harness of `crates/alpheus-daemon/tests/common` with a temporary `XDG_RUNTIME_DIR` and `XDG_STATE_HOME`. No new dependency, thread, timer or poll.

**Spec:** `docs/superpowers/specs/2026-12-16-control-center-parity-design.md`. Its section "Answered by the owner (2026-12-16)" overrides every earlier open question: layout A (Voice is tab 9, always listed), voice listing A (`voices = [{ name, value }]`, `{voice}`, `--print-voices` helpers), the pill's speed is saved once at the reading's end, a `[voice] sample` key with an English default, native Wi-Fi and Bluetooth lists with `nmtui`/`bluetui` kept, the six glanceable pop-ups stay in the bar.

**Branches:** the plan's branch `feat/control-center-parity` from `main` after `docs/voice-settings` is merged, in `.worktrees/control-center-parity`. Lot 0 runs there, alone, and is merged into it first. Each later lot runs in its own worktree `.worktrees/ccp-<lot>` on `feat/ccp-<lot>` cut from the plan's branch after Lot 0, and is merged back in the order **V, P, S, N, H, D** (N strictly after S). The later merge rebases; the shared files and how to resolve them are in "Shared files" below.

## Global Constraints

From the spec, verbatim:

- A Voice page in the control center: default speed kept across readings and daemon restarts; the voice chosen among those the engine offers; a fixed sample read with the chosen settings; the pronunciation file opened in the editor.
- `bar.toml` stays read-only: what the page chooses lives in a small state file of alpheus's own that overrides the configuration.
- Every row of the quick panel has a place in the control center, with the same meaning, the same hiding rule (a row whose tool, hardware or configuration is missing is not shown) and, where the panel runs a command, the same command.
- Nothing new is resident in the daemon, nothing new wakes, and a feature that is off costs nothing, in the daemon and in the control center (which reads only the visible tab, as today).
- A second copy of the quick panel's logic: a reader or an argv builder the two sides need is moved to `alpheus-common` (a move is its own commit), as `SessionCommands` already is. *(anti-goal)*
- A thread, timer or poll added to the daemon for the control center. *(anti-goal)*
- A log line carrying a voice name, a voice argument, a device name or id, an SSID or a profile name. *(anti-goal)*
- A loosened guardrail. *(anti-goal)*
- **With the daemon not running**, a daemon-path section shows `the alpheus daemon is not running` (`backends::displays::NOT_RUNNING`), as Displays does; the tool-path rows work.
- All answered from memory or with the command the panel already runs; an older daemon refuses each as an unknown request, which the client shows as "the alpheus daemon is older than the control center" (the exit-3 rule of `alpheus-launch`). Bodies are line-based, each field bounded, decoded in `alpheus-common` beside `displays::wire`.
- Rules for A (checked in `VoiceConfig::checked`, each error naming its key only): `voices` at most 32 entries; `name` 1 to 48 bytes, no control character, unique; `value` 1 to 4,096 bytes, no NUL; `{voice}` at most once in `tts`, never in `player`; `voices` set without `{voice}` in `tts`, or `{voice}` without `voices`, is an error. With no `voices`, the Voice row is not shown and the engine runs as written.
- The state file `$XDG_STATE_HOME/alpheus/voice` (`speed=150`, `voice=Développeuse`): written by the daemon only, through `state_file::write_private`, on `voice-set`, and only when the value differs from the one held; `voice-set reset` removes it (`remove_private`). Read by the daemon only, once at start, through `read_private` (256 bytes at most), **and only when `[voice] tts` is set**. An unknown line, a line without `=`, a speed outside 50..=300 or not a multiple of 5, or invalid UTF-8 leaves that value unset; a refused file (`NotOurs`) is ignored and logged once with a fixed word. The voice is kept by **name**.
- **Precedence.** Speed: the state's, else `[voice] speed`. Voice: the state's name when `voices` has an entry of that name, else the first entry of `voices`. A fixed speed (`SpeedAt::Nowhere`) ignores both speeds.
- **A saved voice the configuration no longer offers**: the first voice is used, the state is **kept**, the daemon logs `voice: saved voice not offered` once, and the page says `(saved voice not offered)`. A choice in the page overwrites it.
- The values (`value`) never cross the socket: the page shows names only. [...] they are never logged on either side.
- The page reads `voice-settings` when it is shown and after each change, never on a period (`TabSpec.refresh: None`).
- Answered by the owner (2026-12-16): 1. extend the existing tabs; Voice is tab 9 (key `9`), always listed, showing "off" when `[voice] tts` is unset. No "System" tab. 2. approach A, `[voice] voices = [{ name, value }]` and a `{voice}` placeholder in `tts`, with the `--print-voices` helpers in `contrib/`. 3. a speed changed with the pill becomes the saved speed, written once when the reading ends. 4. a `[voice] sample` key (English default); native Wi-Fi and Bluetooth lists in the control center, `nmtui` and `bluetui` kept behind `More…` and `Pair a device`. The calendar, media, notification history, privacy, resources and timer pop-ups stay in the bar.

The plan's own:

- **Never a real session tool.** `wpctl`, `nmcli`, `bluetoothctl`, `rfkill`, `brightnessctl`, `usbguard`, a TTS engine, a player, an editor: `FakeExecutor` (assert the exact argv) or stub scripts in the test's temporary folder; never the owner's daemon, session, `bar.toml` or nixos-config. The center's `ALLOWED` list (`crates/alpheus-center/tests/guardrails.rs`) gains `rfkill` only, with its two exact lines asserted, as the spec's own command; every other new command uses a program already listed, and its exact line is asserted in its task.
- **Ratchets.** `App` (daemon): no new field, no new method (`APP_FIELDS`, `APP_METHODS` unchanged). No function over 60 lines; no production file over 800 lines unless listed, and a listed entry only goes down (`crates/alpheus-daemon/tests/size_ceiling.rs`, which also covers `alpheus-center` and `alpheus-common`). Lot 0 makes room at `app/mod.rs` (1148 of 1154), `app/worker.rs` (758), `app/run.rs` (797); Lot D at `app/displays.rs` (1034 of 1034).
- **A move is its own task step and commit** and changes nothing else; a moved file is named in every guardrail list that named it, in the same commit (`CONTRIBUTING.md`, "A move keeps the guardrails").
- **Fixtures are anonymised**: SSIDs `cafe-guest`, `home-5g`; VPN `work-vpn`; devices `Example Mouse`, MAC `00:11:22:33:44:55`, USB `1234:abcd`; voices `Alpha`, `Beta`, values `voices/alpha.wav`.
- **Every log line is a fixed word.** New ones: `voice: saved voice not offered`, `voice: state not ours`, `voice: state not saved ({kind:?})`, `voice: state not removed ({kind:?})`. No name, value, path, SSID, MAC, USB id or profile name in any log, on either side.
- **Tests first**, run red for the right reason, then mutated once (the mutation is named in the step), red, restored (`CONTRIBUTING.md`).
- Every commit ends with the two trailers, as separate lines after a blank line:
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
  `Claude-Session: https://claude.ai/code/session_01CeSMKfiqsLPmD3wrStEErL`
- Never on `main`, never `flake.lock`; stage by name, read `git diff --cached` before each commit.

## Review Focus

Five failure modes the spec does not cover, each pinned by a test in the task that owns it:

1. **Reset during a reading whose speed the pill stepped.** `voice-set reset` removes the file; when the reading then ends, "save the pill's speed if it differs" would write the old speed back and undo the reset. The reset rebases the reading: only a step made after the reset is saved at its end (Task 14, `a_reset_during_a_reading_is_not_undone_by_its_end`).
2. **A stale Shield id.** The center lists devices, one is unplugged and re-plugged (USBGuard gives it a new id), the old id is sent: `shield allow <id>` allows only an id of the daemon's last listing, else `no such blocked device`, and nothing runs (Task 24, `allow_by_id_refuses_an_id_not_in_the_last_listing`).
3. **An SSID that nmcli escapes or that looks like an option** (`a:b\c`, `-x`, non-UTF-8): the terse parser unescapes, the network is one argv element, whole, exactly what the panel's table builds; a non-UTF-8 SSID has no Enter action, as in the panel (Task 29, `an_escaped_ssid_reaches_nmcli_whole`).
4. **A voice name that would forge a reply line.** A name with `\n` or `\t` is refused by `VoiceConfig::checked`, and the body encoder and decoder refuse it again, so no configuration can add a field to the line-based `voice-settings` body (Task 7, `a_name_with_a_newline_is_refused_both_ways`; Task 11, in `voices_are_checked`).
5. **The battery's state moves between the center's read and the press.** The laptop is unplugged, or the one-shot ends, after the tab drew `Charge to 100 % until unplugged`: `battery full` is refused with the panel's own condition, nothing reaches the keeper, and the tab reads again (Task 20, `battery_full_off_mains_is_refused_and_nothing_is_asked`).

## Settled in this plan (gaps of the spec)

Technical calls, named so the reviewer checks them:

- **`QuickReads`** are fields of `SessionCommands` (`night_light`, `kbd_backlight`, `kbd_backlight_dir`, `airplane`, `rfkill_dir`), not a new struct: it is already "what the control center reads of `[quick]`".
- **Wire framing.** Every new feature reply is `<kind> <len>\n<body>` as `outputs` and `shield`; `voice-set voice <len>\n<name>` as `outputs-try`. New reply kinds, not reused ones: `Reply::ShieldDevices` (the existing `Reply::Shield` stays the `status` text), `Reply::Battery`, `Reply::NightLight`, `Reply::Voice`. Bodies at most `MAX_FEATURE_BODY = 8 KiB`; unknown field, duplicate field, line over 4 KiB, count over its cap: refused.
- **`portal login`** is a new verb (not in the spec's table): the Wi-Fi list's `Log in…` runs `features::portal::open`, exactly what the bubble's click runs, rather than the center rebuilding the check URI. The portal state the row shows is read with `nmcli -t -f CONNECTIVITY general` (`portal`).
- **A foreground handoff** (`App::take_foreground`) carries the editor and `nmcli --ask device wifi connect <ssid>` into the window, beside `take_external` and `take_system_unit`; `run.rs` keeps its two known starters (`the_control_center_starts_the_known_tools_only` unchanged).
- **Saved Wi-Fi profiles** are matched by SSID with `nmcli -g 802-11-wireless.ssid connection show uuid <uuid>` for each `802-11-wireless` profile, at most 16, read when the tab is shown and after an action, never on the period.

Small product calls, listed in the report for the owner (defaults applied unless he says otherwise):

- Review Focus 1's rebase rule; Review Focus 2's refusal words `no such blocked device`.
- `[[power.entry]]` rows in the center honour `confirm` through the Confirmation box but **no countdown** (`countdown` is the menu's); the window is already a deliberate place.

---

## Progress overview

- [x] Lot 0a: room at the ceilings, the moves to `alpheus-common`, the `[quick]` reads (Tasks 1-5) — alone, first
- [x] Lot 0b: the verbs, their bodies, the daemon's `not yet`, the clients, the foreground handoff (Tasks 6-10) — alone, after 0a
- [ ] Lot V1: Voice, daemon side: `voices`, `{voice}`, state file, verbs, sample (Tasks 11-15) — parallel after 0b
- [ ] Lot V2: Voice, the tab, the helpers, docs, measurements (Tasks 16-19) — after V1, same worktree
- [ ] Lot P: Power: the battery section, the menu's own rows (Tasks 20-23) — parallel after 0b
- [ ] Lot S: Shield in Network (Tasks 24-26) — parallel after 0b
- [ ] Lot N: Network: airplane, VPN, the Wi-Fi list, share and portal login (Tasks 27-31) — parallel after 0b, **merged after S**
- [ ] Lot H: Home and Sound: DnD durations, keyboard backlight, night light switch, mute (Tasks 32-36) — parallel after 0b
- [ ] Lot D: Displays night light, Bluetooth paired devices (Tasks 37-41) — parallel after 0b

## File map

| File | Holds | Lot |
|---|---|---|
| `crates/alpheus-common/src/radios/{mod,rfkill,kbd_backlight}.rs` | moved sysfs readers, `plain`, `parse_level` | 0a |
| `crates/alpheus-common/src/quick_argv.rs` | `airplane_argv`, `kbd_argv`, `WifiEnter`, `wifi_enter_argv`, `vpn_argv` | 0a |
| `crates/alpheus-common/src/dnd_choices.rs` | moved `DndChoice`, `CHOICES`, `label`, `marked`, `dnd_request` | 0a |
| `crates/alpheus-common/src/power_menu.rs` | moved `PowerConfig`, `PowerEntryConfig`, its check | 0a |
| `crates/alpheus-common/src/backends/power.rs` | `SessionCommands` gains the `[quick]` reads; `PowerMenu` loaded beside it | 0a |
| `crates/alpheus-center/src/app/item.rs` | moved `Data`, `SliderId`, `ToggleId`, `Item` | 0a |
| `crates/alpheus-center/src/app/worker/tests.rs`, `app/run/terminal.rs` | moved | 0a |
| `crates/alpheus-common/src/launcher_ipc{,/verbs,/decode}.rs` | the new `Request`/`Reply` variants, `NightSet`, `VoiceSet`, `ReadVerb::Sample` | 0b |
| `crates/alpheus-common/src/wire/{mod,battery,night,shield,voice}.rs` + `tests.rs` each | bounded bodies | 0b |
| `crates/alpheus-common/src/backends/{daemon,battery,night,shield,voice,portal}.rs` | `ask`, `OLDER`, the `Daemon*` clients and fakes | 0b |
| `crates/alpheus-center/src/app/foreground.rs` | `Foreground`, `editor_argv` | 0b |
| daemon `features/launcher/socket_glue.rs` | the new routes | 0b |
| daemon `features/voice/{config,argv,settings,app,app/read}.rs`, `state_file.rs` | voices, `VoiceArg`, the state, verbs, sample | V |
| center `app/voice.rs`, `ui/voice.rs`, `tab.rs`, `action.rs` | the Voice tab | V |
| `contrib/{kyutai,pocket}-tts-lines` | `--print-voices` | V |
| daemon `features/battery/app.rs`; center `app/power.rs`, `ui/power.rs` | battery verbs and section, menu rows | P |
| daemon `shield/{mod,app}.rs`; center `app/network/shield.rs`, `ui/network.rs` | Shield | S |
| center `app/network.rs` (→ `app/network/{airplane,vpn,wifi}.rs`), `backends/{network,airplane}.rs`, daemon `features/portal/app.rs` | Network | N |
| center `app/home.rs`, `app/sound.rs`, `ui/home.rs`, `backends/{kbd,notifications,energy,sound}.rs` | Home and Sound | H |
| daemon `features/auto/{night,app/night}.rs`; center `app/displays/{placement,night}.rs`, `app/bluetooth.rs`, `backends/bluetooth.rs` | Displays and BT | D |

## Shared files (parallel lots)

Lot 0 adds every `Request`/`Reply` variant, route, body, `Daemon*` client and `Backends` field of the daemon path, so no two lots touch `launcher_ipc*`, `wire/`, `socket_glue.rs` or the daemon-path part of `backends/mod.rs`. What stays shared is **additive**: one enum arm or one list entry per lot, resolved on rebase by keeping both sides.

| File | Lots | What each adds |
|---|---|---|
| `crates/alpheus-center/src/app/item.rs` | V P S N H D | `Data` fields, `Item`/`ToggleId`/`SliderId` variants |
| `crates/alpheus-center/src/app/worker.rs` | V P S N H D | `Domain` variants (and `Domain::ALL`'s length), `Op`/`Update` variants, one arm each in `fetch_with` and `perform` |
| `crates/alpheus-center/src/app/action.rs` | V H | `Tab::Voice` (V), `Action::Mute` (H; `Action::ALL` length) |
| `crates/alpheus-center/src/app/mod.rs` | V P S N H D | one dispatch arm each (`items`, `activate`, `toggle`, `adjust`); bodies live in the tab files |
| `crates/alpheus-common/src/backends/mod.rs` | N H D | one tool-path field each (`airplane`, `kbd`; D none) |
| `crates/alpheus-center/tests/guardrails.rs` | N H D | `ops` entries; `ALLOWED` gains `rfkill` (N) |
| `crates/alpheus-center/src/ui/network.rs`, `app/network.rs` | S, N | S's Shield block, then N splits the file (N merges after S) |
| `docs/features/control-center.md`, `docs/configuration.md`, `CHANGELOG.md`, `docs/measurements.md` | all | one section or row each |

---

## Lot 0a: room, moves, `[quick]` reads

### Task 1: Room at the ceilings (moves)

`app/mod.rs` sits at 1148 of 1154, `run.rs` at 797, `worker.rs` at 758: every lot adds arms there. Moves only.

**Files:**
- Create: `crates/alpheus-center/src/app/item.rs`, `crates/alpheus-center/src/app/worker/tests.rs`, `crates/alpheus-center/src/app/run/terminal.rs`
- Modify: `crates/alpheus-center/src/app/{mod,worker,run}.rs`, `crates/alpheus-daemon/tests/size_ceiling.rs` (`app/mod.rs` entry lowered to its new size plus 45, the room the six lots share, never above the old entry)

**Interfaces:**
- Produces: `app::item::{Data, SliderId, ToggleId, Item}` re-exported from `app/mod.rs` as `pub use item::*;` (every path `crate::app::Item` keeps compiling); `run::terminal::TerminalFront` (`pub(super)`).

- [x] **Step 1:** Move `Data`, `SliderId`, `ToggleId`, `Item` and their docs into `app/item.rs` (header: `//! What a tab holds and what can be focused: the worker's data and the items.` + `Never: read or draw anything.`). Run `nix develop -c cargo test -q -p alpheus-center | tail` → PASS. Commit `refactor(center): the items and the data in app/item.rs`.
- [x] **Step 2:** Move `worker.rs`'s `#[cfg(test)] mod tests { … }` to `app/worker/tests.rs` (`#[cfg(test)] mod tests;`). Run → PASS, same test count (`-- --list | wc -l` before and after). Commit `refactor(center): the worker's tests in their own file`.
- [x] **Step 3:** Move `TerminalFront` and its `impl Front` to `app/run/terminal.rs`. Run → PASS. Commit `refactor(center): the terminal front in run/terminal.rs`.
- [x] **Step 4:** Lower the `app/mod.rs` entry; `--test size_ceiling` → PASS. Commit `chore(ceiling): app/mod.rs after the items' move`.

### Task 2: The radio readers move to `alpheus-common`

**Files:**
- Create: `crates/alpheus-common/src/radios/mod.rs` (`plain`, `parse_level`, `LEVEL_DIGITS`, `MAX_ENTRIES`), `radios/rfkill.rs`, `radios/kbd_backlight.rs` (moved with their inline tests)
- Modify: `crates/alpheus-common/src/lib.rs` (`pub mod radios;`), daemon `backlight.rs` (`plain` imported), `osd/mod.rs` (`parse_level` re-exported from common), `quick/{app,mod,draw,keys}.rs` and `tests/guardrails_quick.rs` (imports), daemon `lib.rs` (`pub use alpheus_common::radios::{rfkill, kbd_backlight};` so paths `alpheus_daemon::rfkill` keep working), `tests/guardrails.rs` (`RADIO_READERS` reads through `common_sources(&["radios/rfkill.rs", "radios/kbd_backlight.rs"])`; `NO_THREAD_NOR_COMMAND` drops the two daemon names in the same commit), `crates/alpheus-common/tests/boundaries.rs` (the two files on its no-command list, if it has one, else a new `the_radio_readers_run_nothing` there)

**Interfaces:**
- Produces: `alpheus_common::radios::{plain(name: &str) -> bool, parse_level(text: &str) -> Option<u32>}`; `alpheus_common::radios::rfkill::{read(dir: &Path) -> Option<Radios>, Radios, Radio, Kind, Airplane}`; `alpheus_common::radios::kbd_backlight::{find(dir: &Path) -> Option<Kbd>, reread, step, Kbd, KbdReread, SUFFIX, MAX_LEVEL}` (signatures unchanged).

- [x] **Step 1:** Move `plain` and `parse_level` (with `LEVEL_DIGITS`) to `radios/mod.rs`; the daemon imports them. Run `nix develop -c cargo test -q -p alpheus-common -p alpheus-daemon | tail` → PASS. Commit `refactor(common): the sysfs name and level checks in alpheus-common`.
- Note (review M1): `the_radio_readers_run_nothing` was never written; the no-command check is `the_tray_spawns_no_thread` (daemon `tests/guardrails.rs`), which `radios/*` joined, and the radio tests now live in `tests/guardrails_radios.rs`.
- [x] **Step 2:** Move `rfkill.rs` and `kbd_backlight.rs`; guardrail lists follow by name. Run the two crates' tests and `--test guardrails --test guardrails_quick` → PASS. Mutate: add `std::fs::write(` to `radios/rfkill.rs`'s production code, see `the_radio_readers_only_read` fail; add `.unwrap()`, see `the_radio_readers_have_no_panicking_path` fail; restore. Commit `refactor(common): the radio readers move to alpheus-common`.
- [x] **Step 3:** The moved files' headers name their new callers (`See:` the quick panel and the control center). Commit `docs(common): the radio readers' headers after the move`.

### Task 3: The panel's argv builders move to `alpheus-common`

**Files:**
- Create: `crates/alpheus-common/src/quick_argv.rs` (+ inline tests)
- Modify: daemon `quick/mod.rs` (`kbd_command`, `airplane_command` call it), `features/wifi/mod.rs` (`enter`, `send_password` call it), `quick/vpn.rs` (its up/down argv)

**Interfaces:**
- Produces in `quick_argv.rs`:
  - `pub fn airplane_argv(block: bool) -> Vec<String>` → `rfkill block|unblock wlan bluetooth wwan`
  - `pub fn kbd_argv(device: &str, level: u8) -> Vec<String>` → `brightnessctl --class=leds --device=<device> set <level>`
  - `pub enum WifiEnter<'a> { Disconnect { uuid: &'a str }, Saved { uuid: &'a str }, Open { ssid: &'a str }, Secured { ssid: &'a str } }`
  - `pub fn wifi_enter_argv(e: WifiEnter<'_>) -> Vec<String>` → `nmcli connection down uuid <u>` / `nmcli connection up uuid <u>` / `nmcli device wifi connect <ssid>` / `nmcli --ask device wifi connect <ssid>`
  - `pub fn vpn_argv(uuid: &str, up: bool) -> Vec<String>` → `nmcli connection up|down uuid <uuid>`

- [x] **Step 1:** In the daemon first (no move yet), make the four builders return `Vec<String>` and wrap them into `QuickAction` at the call sites; run `-p alpheus-daemon` → PASS. Commit `refactor(quick): the argv builders return plain argvs`.
- [x] **Step 2:** Move them to `quick_argv.rs` with their tests (`argv_of_each_kind` asserts the exact lines above). Run → PASS. Mutate: swap `down`/`up` in `Disconnect`, see the table test fail; restore. Commit `refactor(common): the quick panel's argv builders in alpheus-common`.

### Task 4: The DnD choices and the power menu's configuration move to `alpheus-common`

**Files:**
- Create: `crates/alpheus-common/src/dnd_choices.rs`, `crates/alpheus-common/src/power_menu.rs`
- Modify: daemon `quick/dnd.rs`, `config/quick.rs` (re-export `PowerConfig`, `PowerEntryConfig` from common; their check moves too), the daemon's callers

**Interfaces:**
- Produces: `alpheus_common::dnd_choices::{DndChoice, CHOICES: [DndChoice; 6], label(c: DndChoice, until: (u32, u32)) -> String, marked(on: Option<bool>, end: Option<(u8, u8)>, until: (u32, u32)) -> Option<usize>, dnd_request(c: DndChoice, until: (u32, u32), now: i64) -> Option<Request>}` (from `quick/dnd.rs`, unchanged; the daemon's `dnd_word` stays, it is the panel's); `alpheus_common::power_menu::{PowerConfig, PowerEntryConfig, POWER_ENTRIES_MAX, check_power(p: &PowerConfig) -> Result<(), String>}` (from `config/quick.rs`, unchanged but `pub`).

- [x] **Step 1:** Move `DndChoice`, `CHOICES` and the until computation with their tests. Run → PASS. Commit `refactor(common): the do-not-disturb choices in alpheus-common`.
- [x] **Step 2:** Move `PowerConfig`, `PowerEntryConfig` and their check with their tests; `tests/config_errors.rs` still passes unchanged. Commit `refactor(common): the power menu's configuration in alpheus-common`.

### Task 5: The control center reads the same `[quick]` and `[power]` keys

**Files:**
- Modify: `crates/alpheus-common/src/backends/power.rs` (`SessionCommands`, `from_text`, tests), daemon `config/quick.rs` (`QuickConfig`'s defaults for these keys come from `SessionCommands::default()`)

**Interfaces:**
- Produces: `SessionCommands` gains `pub night_light: Option<KeepAwake>`, `pub kbd_backlight: bool` (default true), `pub kbd_backlight_dir: PathBuf` (`/sys/class/leds`), `pub airplane: bool` (default true), `pub rfkill_dir: PathBuf` (`/sys/class/rfkill`), `pub dnd_until: (u32, u32)` (`08:00`, the daemon's `dnd_until_hm()` rule), `pub power: alpheus_common::power_menu::PowerConfig`. `from_text` reads `[quick] night_light` with the same checks as `keep_awake` (`quick.night_light.toggle: …`), the two bools, the two paths (absolute, else the daemon's error word), and `[power]` through `check_power`.

- [x] **Step 1: Write the failing tests** in `power.rs`'s tests:
  - `quick_reads_follow_the_daemon`: a table of `bar.toml` texts → `night_light` `Some`/`None` as `keep_awake`; `kbd_backlight = false` → false; `rfkill_dir = "/x"` → `/x`; absent → the defaults above; `rfkill_dir = "rel"` → `Err` naming `quick.rfkill_dir`.
  - `power_entries_are_read_in_file_order`: two `[[power.entry]]` → `power.entry[0].name == "first"`; `builtins = false` kept; an entry with `run = []` → `Err` naming `power.entry`.
  - `the_daemon_and_the_center_share_the_defaults`: `QuickConfig::default().rfkill_dir == SessionCommands::default().rfkill_dir` (and the three others) — in the daemon's config tests.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-common backends::power | tail` → FAIL (no such field).
- [x] **Step 3:** Implement.
- [x] **Step 4:** Run → PASS. Mutate: default `airplane` to false, see `quick_reads_follow_the_daemon` fail; restore.
- [x] **Step 5:** Commit `feat(common): the control center reads the panel's [quick] and [power] keys`.

---

## Lot 0b: the verbs, the bodies, the clients

### Task 6: New requests and replies on the socket

**Files:**
- Modify: `crates/alpheus-common/src/launcher_ipc.rs`, `launcher_ipc/verbs.rs`, `launcher_ipc/decode.rs`, `launcher_ipc/tests.rs`

**Interfaces:**
- Produces:
  - `Request::{Battery, BatteryAsk(bool), NightLight, NightLightSet(NightSet), ShieldDevices, ShieldAllowId(u32), VoiceSettings, VoiceSet(VoiceSet), PortalLogin}`; `ReadVerb::Sample` (word `sample`, in `ReadVerb::ALL`).
  - `pub enum NightSet { Auto, On, Off }` with `word(self) -> &'static str` / `parse(&str) -> Option<NightSet>`.
  - `pub enum VoiceSet { Speed(u16), Voice(String), Reset }`.
  - `Reply::{Battery(String), NightLight(String), ShieldDevices(String), Voice(String)}`.
  - `pub const MAX_FEATURE_BODY: usize = 8 * 1024;` `pub const MAX_VOICE_NAME: usize = 48;` `pub const NOT_YET: &str = "not yet";`
  - Wire: `battery` | `battery full` | `battery keep` | `night-light` | `night-light auto|on|off` | `shield devices` | `shield allow <id>` | `voice-settings` | `voice-set speed <hundredths>` | `voice-set voice <len>\n<name>` | `voice-set reset` | `read sample` | `portal login`; replies `battery <len>\n…`, `night-light <len>\n…`, `shield-devices <len>\n…`, `voice <len>\n…`.
  - `Request::reply_timeout`: `ShieldDevices` → `STATUS_TIMEOUT` (it lists, as `status`); the others `REPLY_TIMEOUT`.

- [x] **Step 1: Write the failing tests** (`launcher_ipc/tests.rs`):
  - `every_new_request_round_trips`: each variant above → `encode_request` → `RequestDecoder::feed` → equal.
  - `every_new_reply_round_trips`, including an empty body and one of `MAX_FEATURE_BODY` bytes.
  - `new_verbs_refuse_what_is_out_of_bounds`: `shield allow 12a`, `shield allow` (no id), `shield allow 99999999999`, `voice-set speed 3x`, `voice-set voice 49` (over `MAX_VOICE_NAME`), a voice name with `\n` or a NUL, `night-light dim`, `battery now`, a reply body of `MAX_FEATURE_BODY + 1` → each `Err(IpcError::…)`.
  - `an_older_daemon_refuses_with_an_unknown_word_or_request`: the old decoder's refusals (`unknown shield word "devices"`, `unknown request "battery"`) are what `is_older_refusal` (Task 9) matches; written as a table of the exact refusal strings.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-common launcher_ipc | tail` → FAIL.
- [x] **Step 3:** Implement; `docs/cli.md`'s protocol section lists the new words.
- [x] **Step 4:** Run → PASS. Mutate: drop the digits check on the Shield id, see `new_verbs_refuse_what_is_out_of_bounds` fail; restore.
- [x] **Step 5:** Commit `feat(ipc): the control center's new verbs on the launcher socket`.

### Task 7: The bounded bodies

**Files:**
- Create: `crates/alpheus-common/src/wire/mod.rs` (`Lines`: a bounded line reader over a body: at most `MAX_LINE = 4096` bytes a line, `MAX_FIELDS`, unknown or duplicate field refused), `wire/battery.rs`, `wire/night.rs`, `wire/shield.rs`, `wire/voice.rs`, each with `tests.rs` beside it (`wire/battery/tests.rs`…)
- Modify: `crates/alpheus-common/src/lib.rs`

**Interfaces:**
- Produces, each with `pub fn encode(x: &T) -> String` and `pub fn decode(body: &str) -> Result<T, String>`:
  - `wire::battery`: `pub enum BatteryBody { Off, On(BatteryInfo) }`; `pub struct BatteryInfo { pub limit: Option<(u8, u8)>, pub one_shot: bool, pub can_one_shot: bool, pub health: Option<u8>, pub cycles: Option<u32>, pub on_mains: Option<bool> }`. Text: `off` | `limitable`, `limit <s> <e>` or `limit none`, `one-shot on|off`, `can-one-shot yes|no`, `health <p> [<cycles>]` or absent, `on-mains yes|no|unknown`.
  - `wire::night`: `pub enum NightBody { Off, On { state: NightState, in_use: bool } }`; `pub enum NightState { Auto, OnUntil(u16), OffUntil(u16) }` (minutes of the day, < 1440). Text: `off` | `auto` / `on-until HH:MM` / `off-until HH:MM`, `in-use yes|no`.
  - `wire::shield`: `pub struct BlockedDevice { pub id: u32, pub vid_pid: String, pub name: String }`; `pub enum ShieldBody { Off, Unknown, Listed(Vec<BlockedDevice>), Unlisted }`; `pub const DEVICES_SHOWN: usize = 32;` Text: `off` | `unknown` | `unlisted` | `listed <n>` then `n` lines `<id>\t<vid:pid>\t<name>`; `vid:pid` is 4+4 lowercase hex; name ≤ 64 chars, no control character, no tab.
  - `wire::voice` (its `encode` returns `Result<String, String>`, Review Focus 4): `pub enum VoiceBody { Off, On(VoiceSettings) }`; `pub struct VoiceSettings { pub feed: FeedKind, pub speed: u16, pub speed_saved: bool, pub speed_at: SpeedPlace, pub voice: Option<VoicePick>, pub lexicon: Option<String>, pub voices: Vec<String> }`; `pub enum FeedKind { Lines, Run }`; `pub enum SpeedPlace { Engine, Player, Nowhere }`; `pub struct VoicePick { pub index: u8, pub from: VoiceFrom }`; `pub enum VoiceFrom { Saved, Config, Stale }`. Text: `reads no` | `reads yes`, `feed lines|run`, `speed <n> saved|config`, `speed-at engine|player|nowhere`, `voice <i> saved|config|stale` (absent with no voices), `lexicon <path>` (absent when unset), `voices <n>` + `n` names. `voices` ≤ 32, names ≤ `MAX_VOICE_NAME`, `index < n`, speed 50..=300 and a multiple of 5.

- [x] **Step 1: Write the failing tests**, one file per body:
  - `<body>_round_trips` over a table (each variant, the extremes: 32 devices, 32 voices, `cycles` absent, `limit none`, `00:00`/`23:59`).
  - `<body>_refuses_bad_text`: unknown field, a field twice, a line of 4097 bytes, `listed 33`, `voices 33`, `voice 3` with two voices, `speed 152`, `on-until 24:00`, `vid:pid` `12345:abcd`, an id `0x1f`.
  - `a_name_with_a_newline_is_refused_both_ways` (Review Focus 4): `pub fn name_ok(name: &str) -> bool` (1 to `MAX_VOICE_NAME` bytes, no control character) is false for `"A\nB"` and `"A\tB"`; `encode` returns `Err` for such a name (this body's encoder is `pub fn encode(x: &VoiceBody) -> Result<String, String>`); `decode` of the forged text `voices 1\nAlpha\nreads no\n` is `Err` (a field after the names).
  - `reads_no_is_the_whole_off_body`: `decode("reads no\n") == Ok(VoiceBody::Off)`; `decode("reads no\nspeed 100 config\n")` → `Err` (spec: "`reads no` and nothing else").
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-common wire | tail` → FAIL.
- [x] **Step 3:** Implement.
- [x] **Step 4:** Run → PASS. Mutate: raise `DEVICES_SHOWN` check to `<=` 33, see `shield_body_refuses_bad_text` fail; drop the duplicate-field check in `Lines`, see each `refuses_bad_text` with a doubled field fail; restore.
- [x] **Step 5:** Commit `feat(wire): bounded bodies for the battery, night light, Shield and voice replies`.

### Task 8: The daemon routes every new verb and answers `not yet`

**Files:**
- Modify: daemon `features/launcher/socket_glue.rs` (`route`: `Route::Battery`, `Route::NightLight`, `Route::Portal`; `ShieldDevices`/`ShieldAllowId` → `Route::Shield`; `VoiceSettings`/`VoiceSet` → `Route::Voice`), `features/battery/app.rs`, `features/auto/app/night.rs`, `features/portal/app.rs`, `shield/app.rs`, `features/voice/app.rs` (the stubs), `features/launcher/socket_glue/tests.rs`

**Interfaces:**
- Produces (each a free function, no `App` method; `APP_METHODS` unchanged):
  - `pub(crate) fn battery_request(app: &mut App, request: &Request) -> Reply` (in `features/battery/app.rs`)
  - `pub(crate) fn night_request(app: &mut App, request: &Request) -> Reply` (in `features/auto/app/night.rs`)
  - `pub(crate) fn portal_request(app: &mut App, request: &Request) -> Reply` (in `features/portal/app.rs`)
  - `pub(crate) fn shield_devices_verb(app: &mut App, request: &Request, conn: Conn)` (in `shield/app.rs`; it may wait, as `shield_verb`)
  - `voice::request` handles `VoiceSettings`, `VoiceSet` and `ReadVerb::Sample`.
  - Each answers `Reply::Error(NOT_YET.into())` for now; a stub carries `// Filled by Lot <X> (docs/superpowers/plans/2026-12-16-control-center-parity.md).`

- [x] **Step 1: Write the failing test** `every_new_verb_is_routed_and_answers_not_yet` in `socket_glue/tests.rs`: for each new `Request`, `route(&r)` is the expected `Route` (table), and none is `Route::Launcher`.
- [x] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-daemon socket_glue | tail` → FAIL.
- [x] **Step 3:** Implement; `--test ratchets` stays green (no `App` method, no root file).
- [x] **Step 4:** Run → PASS, and `--test ratchets --test guardrails --test guardrails_voice` → PASS. Mutate: route `Request::Battery` to `Route::Launcher`, see the table fail; restore.
- [x] **Step 5:** Commit `feat(socket): the control center's verbs routed, answered not yet`.

### Task 9: The clients of the daemon path

**Files:**
- Create: `crates/alpheus-common/src/backends/daemon.rs` (the shared `ask`), `backends/battery.rs`, `backends/night.rs`, `backends/shield.rs`, `backends/voice.rs`, `backends/portal.rs`; a `testing` module per client file (`#[doc(hidden)] pub mod testing`, as `displays::testing`) holding its fake
- Modify: `crates/alpheus-common/src/backends/displays.rs` (`ask`/`done` move to `daemon.rs`: its own commit first), `backends/mod.rs` (`Backends` gains `battery`, `night_light`, `shield`, `voice`, `portal`; `system` and `system_isolated` build the `Daemon*` ones on the same socket)

**Interfaces:**
- Produces:
  - `backends::daemon::{ask(socket: &Path, r: &Request) -> Result<Reply, String>, done(socket: &Path, r: &Request) -> Result<(), String>, OLDER, is_older_refusal(error: &str) -> bool}`; `pub const OLDER: &str = "the alpheus daemon is older than the control center; restart it";`. `ask` maps `NotFound`/`ConnectionRefused` → `NOT_RUNNING`, an unknown-request or unknown-word refusal → `OLDER`.
  - `pub trait BatteryLimit: Send + Sync { fn read(&self) -> Result<BatteryBody, String>; fn ask(&self, full: bool) -> Result<(), String>; }` — `DaemonBattery::new(socket: PathBuf)`; `testing::FakeBattery { body: Mutex<Result<BatteryBody, String>>, asked: Mutex<Vec<bool>> }`.
  - `pub trait NightLight: Send + Sync { fn read(&self) -> Result<NightBody, String>; fn set(&self, to: NightSet) -> Result<(), String>; }` — `DaemonNightLight`, `testing::FakeNightLight`.
  - `pub trait Shield: Send + Sync { fn devices(&self) -> Result<ShieldBody, String>; fn toggle(&self) -> Result<(), String>; fn allow(&self, id: u32) -> Result<(), String>; }` — `DaemonShield` (`toggle` sends the existing `shield toggle`), `testing::FakeShield`.
  - `pub trait VoiceControl: Send + Sync { fn read(&self) -> Result<VoiceBody, String>; fn set(&self, to: &VoiceSet) -> Result<(), String>; fn sample(&self) -> Result<(), String>; }` — `DaemonVoice`, `testing::FakeVoice`.
  - `pub trait Portal: Send + Sync { fn login(&self) -> Result<(), String>; }` — `DaemonPortal`, `testing::FakePortal`.

- [x] **Step 1:** Move `DaemonDisplays::ask` and `done` into `backends/daemon.rs` as free functions over the socket. Run → PASS. Commit `refactor(backends): the daemon socket's ask in backends/daemon.rs`.
- [x] **Step 2: Write the failing tests** (each client's tests, with the one-connection fake daemon of `displays.rs`'s tests, moved to `backends/daemon.rs` as `#[cfg(test)] pub(crate) fn serve`):
  - `<client>_decodes_the_daemon_body` and `<client>_sends_the_exact_request` (the request the fake daemon receives equals `Request::ShieldAllowId(7)`, `Request::VoiceSet(VoiceSet::Voice("Alpha".into()))`…).
  - `an_older_daemon_reads_as_older`: the fake answers `Reply::Error("malformed request: unknown request \"battery\"")` → `Err(OLDER)`; `unknown shield word "devices"` → `Err(OLDER)`; `Reply::Error("not yet")` → `Err("not yet")` (shown as is, never as older).
  - `no_daemon_reads_as_not_running`: no socket → `Err(NOT_RUNNING)`.
  - `an_unreadable_body_is_unexpected`: `Reply::Battery("limit 1\n")` → `Err` starting `unreadable battery state from the daemon`.
- [x] **Step 3:** Run `nix develop -c cargo test -q -p alpheus-common backends | tail` → FAIL; implement; run → PASS. Mutate: `is_older_refusal` matching only `unknown request`, see the Shield line fail; restore.
- [x] **Step 4:** Commit `feat(backends): the control center's clients of the daemon's new verbs`.

### Task 10: The foreground handoff

**Files:**
- Create: `crates/alpheus-center/src/app/foreground.rs` (+ inline tests)
- Modify: `crates/alpheus-center/src/app/mod.rs` (one field `foreground: Option<Foreground>`, the three methods' one-line bodies call `foreground.rs`), `app/run/terminal.rs` (`tools` runs it after the external tool and the system unit), `app/run.rs`'s test front if it fakes `tools`

**Interfaces:**
- Produces:
  - `pub struct Foreground { pub argv: Vec<String>, pub intro: Option<String>, pub tab: Tab }`
  - `impl App { pub fn queue_foreground(&mut self, f: Foreground); pub fn take_foreground(&mut self) -> Option<Foreground>; pub fn foreground_done(&mut self, f: &Foreground, r: Result<(), String>, now: Instant) }` (`foreground_done` refreshes the tab, an error becomes the status message and a toast, as `external_done`)
  - `pub fn editor_argv(visual: Option<&OsStr>, editor: Option<&OsStr>, path: &Path) -> Result<Vec<String>, &'static str>`: `$VISUAL` else `$EDITOR`, split on ASCII whitespace (`"code --wait"` works), the path last, whole; neither, blank, or not UTF-8 → `Err("set $EDITOR to edit")`. The variables come from `run.rs`'s `process_env()` (`nothing_but_the_real_entry_point_reads_the_process_environment` unchanged).

- [x] **Step 1: Write the failing tests:** `editor_from_visual_then_editor` (table: `VISUAL=vi` wins over `EDITOR=nano`; `EDITOR="code --wait"` → `["code", "--wait", "/l.txt"]`; both absent or `"  "` → the refusal); `a_queued_foreground_is_taken_once`; `a_failed_foreground_says_so_and_reads_again` (a pending `Request::Refresh` of the tab's domains after `foreground_done(Err)`).
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-center foreground | tail` → FAIL.
- [x] **Step 3:** Implement. `the_control_center_starts_the_known_tools_only` stays green unchanged.
- [x] **Step 4:** Run → PASS. Mutate: prefer `$EDITOR` over `$VISUAL`, see the table fail; restore.
- [x] **Step 5:** Commit `feat(center): a foreground handoff for the editor and nmcli's password prompt`.

---

## Lot V1: Voice, the daemon side

Worktree `.worktrees/ccp-voice`. Tasks 11 to 15 then, in the same worktree, Lot V2.

### Task 11: `[voice] voices`, `{voice}`, `sample` and `VoiceArg`

**Files:**
- Modify: daemon `features/voice/config.rs` (+ `config/tests.rs`), `features/voice/argv.rs` (+ tests), `features/voice/mod.rs` (re-exports), `tests/guardrails_voice.rs`

**Interfaces:**
- Produces:
  - `VoiceConfig` gains `pub voices: Vec<VoiceEntry>` and `pub sample: String` (default `This is how alpheus reads to you.`, 1 to 512 bytes, no NUL); `#[derive(Deserialize)] pub struct VoiceEntry { pub name: String, pub value: String }`.
  - `pub struct VoiceArg(String);` built only in `config.rs` by `pub fn voice_arg(&self, index: u8) -> Option<VoiceArg>`; `impl VoiceArg { pub(super) fn as_os(&self) -> &OsStr }` (no `Deref<Target = str>`).
  - `pub fn fill(template: &[String], out: Option<&Path>, file: Option<&Path>, dir: Option<&Path>, speed: Option<Speed>, voice: Option<&VoiceArg>) -> Vec<String>` (`{voice}` replaced whole, only with `Some`).
  - New guardrail `voice_args_are_built_only_from_the_config`: `VoiceArg(` appears in production code only in `features/voice/config.rs`.

- [x] **Step 1: Write the failing tests:**
  - `voices_are_checked` (table, each error names `voice.voices`, `voice.tts` or `voice.sample` and never the value): `{voice}` twice in `tts`; `{voice}` in `player`; `{voice}` without `voices`; `voices` without `{voice}`; 33 entries; a duplicate name; an empty name; a 49-byte name; a name with `\n` (Review Focus 4); a value with a NUL; a 4,097-byte value; `sample = ""`. A valid list passes.
  - `the_voice_reaches_only_its_argument_whole`: `fill(["eng", "--voice", "{voice}", "--dir", "{dir}"], …, Some(&arg))` → `["eng", "--voice", "voices/alpha.wav", "--dir", "/r"]`; with `None`, `{voice}` stays as written (unreachable after `checked`, documented); a value with spaces stays one element.
  - `voice_text_never_in_an_argv` stays as it is and passes (the signature adds `Option<&VoiceArg>`, no text type).
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon voice::config voice::argv | tail` → FAIL.
- [x] **Step 3:** Implement; every existing `fill` call passes `None` for now.
- [x] **Step 4:** Run → PASS with `--test guardrails_voice`. Mutate: build a `VoiceArg(` in `app/read.rs`, see the new guardrail fail; drop the `{voice}`-in-`player` check, see its line fail; restore.
- [x] **Step 5:** Commit `feat(voice): a list of voices in [voice] and the {voice} placeholder`.

### Task 12: `settings.rs` and the state file

**Files:**
- Create: daemon `features/voice/settings.rs` (header `Never: read a file, log, or panic.`), `features/voice/settings/tests.rs`
- Modify: daemon `state_file.rs` (+ its tests), `features/voice/mod.rs`, `tests/guardrails_voice.rs`

**Interfaces:**
- Produces in `settings.rs`:
  - `#[derive(Debug, Clone, Default, PartialEq, Eq)] pub struct Saved { pub speed: Option<Speed>, pub voice: Option<String> }` (the name lives only between the read and `Held::from`; no string is kept after it)
  - `pub fn parse(bytes: &[u8]) -> Saved`, `pub fn print(speed: Option<Speed>, voice: Option<&str>) -> String` (`speed=150\nvoice=Alpha\n`)
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Held { pub speed: Option<Speed>, pub voice: Option<u8>, pub stale: bool }`; `impl Held { pub fn from(saved: &Saved, config: &VoiceConfig) -> Held; pub fn speed(&self, config: &VoiceConfig) -> Speed; pub fn voice(&self, config: &VoiceConfig) -> Option<u8> }` (precedence, and `stale` when a saved name is not offered)
  - `pub fn body(config: &VoiceConfig, held: &Held, lexicon: Option<&Path>) -> VoiceBody` (`alpheus_common::wire::voice`)
- Produces in `state_file.rs`: `pub const VOICE_FILE: &str = "voice";` `const VOICE_READ_CAP: u64 = 256;` `pub fn read_voice(state_dir: &Path) -> PrivateRead` (cap 256; `TooLarge` read as nothing), `pub fn save_voice(state_dir: &Path, text: &str) -> io::Result<()>`, `pub fn remove_voice(state_dir: &Path) -> io::Result<()>` — never logging.
- New guardrail `the_voice_state_is_written_only_through_state_file`: no `write_private(`, `remove_private(`, `std::fs::` write or `File::create` under `features/voice/` naming the voice file; `VOICE_FILE` used only in `state_file.rs`.

- [x] **Step 1: Write the failing tests** (`settings/tests.rs`, `state_file.rs` tests):
  - `bad_state_leaves_the_value_unset` (table): absent, `garbage`, `speed=49`, `speed=301`, `speed=152`, `speed=`, invalid UTF-8 in the voice line, a line without `=`, an unknown key (the other value still read).
  - `precedence_of_speed_and_voice`: no state → config speed, first voice; state speed and voice → them; a stale name → index 0 and `stale`; `SpeedAt::Nowhere` → `body.speed_at == Nowhere` and the config speed ignored either way.
  - `the_body_says_reads_no_when_off`: `tts = []` → `VoiceBody::Off`.
  - `read_voice_refuses_what_is_not_ours` (state_file): a link, a directory, 257 bytes → not `Bytes`; mode 0600 after `save_voice`; `remove_voice` of an absent file is `Ok`.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon voice::settings state_file | tail` → FAIL.
- [x] **Step 3:** Implement.
- [x] **Step 4:** Run → PASS with `--test guardrails_voice` (`voice_logs_are_fixed_words` now scans `settings.rs`). Mutate: accept `speed=152`, see the table fail; make the stale case drop the name, see the precedence test fail; restore.
- [x] **Step 5:** Commit `feat(voice): the saved speed and voice, parsed, printed and ranked`.

### Task 13: `VoiceApp` holds the settings and the reading uses them

**Files:**
- Modify: daemon `features/voice/app.rs` (`Held` field, read at start), `features/voice/app/read.rs` (`ReadCx` carries `speed: Speed`, `voice: Option<&VoiceArg>`; `Reader::start` takes it), `features/voice/app/tests.rs`, `tests/guardrails_voice.rs`

**Interfaces:**
- Produces: `VoiceApp` gains `held: Held` and `state_dir: PathBuf`; `VoiceApp::in_dirs(config: &VoiceConfig, runtime: PathBuf, state: PathBuf) -> VoiceApp` (the test entry; `new` passes `paths::state_dir()`); the file is read only inside `if config.reads()`. `fn stale_logged: bool` field (one log). New guardrail `the_voice_state_is_read_only_when_read_aloud_is_on`: in `app.rs`, `read_voice(` appears once and after `.reads()` within the same function body.

- [ ] **Step 1: Write the failing tests:**
  - `off_costs_nothing` (spec): `tts = []`, a state directory that is a regular file (any read through it fails loudly, `dir_is_ours` refuses): `VoiceApp::in_dirs` builds, `held == Held::default()`, and the answer to `voice-settings` encodes `reads no` only.
  - `the_next_reading_uses_the_saved_speed_and_voice`: state `speed=150\nvoice=Beta\n`, `{voice}` in `tts`; a reading started on `FakeExecutor` records the argv with `voices/beta.wav` and the player's `{speed}` as `1.5`.
  - `a_stale_voice_falls_back_logs_once_and_keeps_the_file`: state `voice=Gone` → first voice in the argv; the file's bytes unchanged.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon voice::app | tail` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS with `--test guardrails_voice`. Mutate: move the read before the `reads()` check, see `off_costs_nothing` and the new guardrail fail; restore.
- [ ] **Step 5:** Commit `feat(voice): the reading starts with the saved speed and voice`.

### Task 14: `voice-settings`, `voice-set`, and the pill's speed kept

**Files:**
- Modify: daemon `features/voice/app.rs` (`answer_request` arms), `features/voice/app/read.rs` (the end of a reading), `features/voice/settings.rs` (`fn set(&mut Held, …)`), tests beside them

**Interfaces:**
- Produces:
  - `voice-settings` → `Reply::Voice(wire::voice::encode(&settings::body(…)))`.
  - `voice-set speed <n>` → refused `the reading speed is fixed: no {speed} in [voice] tts or player` when `Nowhere`, `speed 50 to 300 by 5` when out of range; `voice-set voice <name>` → refused `no such voice` when not offered, `read aloud is off: [voice] tts is not set` when off; `voice-set reset` → `remove_voice`, `Held` back to the config's. Each write only when the value changes (`Held` compared first).
  - `pub(super) fn reading_ended(app: &mut App)`: when the reading's speed differs from `Held`'s speed in effect **and** a step happened since the reading started or since the last reset (`Reading.stepped_since_base: bool`, set by a step, cleared by reset), save it once.
  - Logs: `voice: state not saved ({kind:?})`, `voice: state not removed ({kind:?})`.

- [ ] **Step 1: Write the failing tests:**
  - `set_writes_only_on_change`: two `voice-set speed 150` → one write (the file's mtime or a write counter in the test's dir); `voice-set voice Alpha` when Alpha is held → no write.
  - `set_refuses_with_fixed_words` (table above).
  - `reset_removes_the_file_and_restores_the_config`.
  - `a_stepped_speed_is_saved_once_at_the_end` (Q3): two `faster` steps then the reading ends → one write, `speed=150`; a reading with no step → no write; steps back to the start speed → no write.
  - `a_reset_during_a_reading_is_not_undone_by_its_end` (Review Focus 1): step to 1.5, `voice-set reset`, the reading ends → the file stays absent; a step after the reset → saved at the end.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon voice | tail` → FAIL.
- [ ] **Step 3:** Implement; no function over 60 lines (`--test ratchets`).
- [ ] **Step 4:** Run → PASS. Mutate: save on every step instead of at the end, see `a_stepped_speed_is_saved_once_at_the_end` fail; drop the rebase on reset, see Review Focus 1's test fail; restore.
- [ ] **Step 5:** Commit `feat(voice): the speed and voice set from the control center, the pill's speed kept`.

### Task 15: `read sample`

**Files:**
- Modify: daemon `features/voice/mod.rs` (`verdict`: `ReadVerb::Sample` as `Selection`), `features/voice/app.rs` (`Source::Sample(Instant)`, the arm), `crates/alpheus-launch/src/lib.rs` (`READ_WORDS` gains `sample`), `crates/alpheus-launch/src/usage.rs`, `crates/alpheus-daemon/tests/headless_session/voice.rs`

**Interfaces:**
- Produces: `Request::Read(ReadVerb::Sample)` → `read_text(app, Source::Sample(now), app.voice.sample().to_string())`; refused `dictation is running` while dictating; replaces a reading (its pill speed saved first, Task 14's rule).

- [ ] **Step 1: Write the failing tests:**
  - `the_sample_reads_like_a_selection` (app tests, `FakeExecutor`): the sample goes through the lexicon (`alpheus` → `alfeus` in a test lexicon appears on the engine's standard input, never in an argv), with the held speed and voice in the argv; refused while dictating; a reading in progress is stopped first.
  - `alpheus-launch`: `--read sample` encodes `read sample`; an older daemon's `unknown read word "sample"` → exit 3.
  - Headless (`#[ignore]`, stub engine and player scripts in the test's folder, `XDG_STATE_HOME` temporary): `voice_settings_saved_and_used_by_the_next_reading` (`voice-set speed 150`, `voice-set voice Beta`, then `read sample`: the stub engine's recorded argv holds `voices/beta.wav`, the player's `1.5`; the state file holds both), `voice_sample_reads_with_the_saved_voice` (restart the daemon: the saved voice is used), `voice_stale_voice_falls_back_and_is_kept` (state `voice=Gone`: first voice used, file unchanged).
- [ ] **Step 2:** Run the unit tests → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS; `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored voice` → PASS; `pgrep -u "$USER" -f 'alpheus-demon|sway'` shows nothing of the test's. Mutate: skip the lexicon for `Source::Sample`, see the unit test fail; restore.
- [ ] **Step 5:** Commit `feat(voice): read sample plays the configured sentence`.

## Lot V2: Voice, the tab

### Task 16: The Voice tab, read only

**Files:**
- Create: `crates/alpheus-center/src/app/voice.rs`, `crates/alpheus-center/src/ui/voice.rs`, `ui/voice/tests.rs`, snapshots under `ui/voice/snapshots/`
- Modify: `app/action.rs` (`Tab::Voice`), `app/tab.rs` (`TABS: [TabSpec; 9]`, row `title: "Voice", slug: "voice", aliases: &["read", "speech"], refresh: None, domains: &[Domain::Voice], label_width: 20`; the "1 to 8" comments become "1 to 9"), `app/worker.rs` (`Domain::Voice`, `Update::Voice(Result<VoiceBody, String>)`), `app/item.rs` (`Data.voice: Loadable<VoiceBody>`; `Item::VoiceSpeed`, `Item::VoiceChoice`, `Item::Button(Command::VoiceSample)`, `Command::VoiceLexicon`, `Command::VoiceReset`), `app/mod.rs` (one arm in `items`), `ui/tabs.rs`, `ui/mod.rs` (help "Tabs 1 to 9"), `ui/tests.rs` (`Tabs 1 to 9` and `1, 2, … 9`)

**Interfaces:**
- Produces: `pub(super) fn items(data: &Loadable<VoiceBody>) -> Vec<Item>` in `app/voice.rs` (off: none; `Nowhere`: no `VoiceSpeed`; no voices: no `VoiceChoice`; always `Try` and `Reset` when on; the lexicon row an item only when the lexicon is set); `ui::voice::draw` (rows of the spec's "What it shows": `Read aloud on · fed engine` / `one run per sentence`, `Speed ×1.50 … saved|bar.toml`, `Voice ‹ Alpha › saved`, `(saved voice not offered)`, `Try [ Read a sample ]`, `Pronunciations <path> [ Edit ]` / `not set in bar.toml` / `set $EDITOR to edit`, `Reset [ Back to bar.toml's speed and voice ]`; off: the one line `Read aloud is off: [voice] tts is not set in bar.toml` and `See docs/features/voice.md`).

- [ ] **Step 1: Write the failing tests:** `voice_items_follow_the_body` (table: `Off`, `Nowhere`, no voices, no lexicon, all); `the_voice_tab_is_ninth_and_keyed_9` (`Tab::from_slug("voice")`, `digit(8) == Some("9")`); snapshots at 80×24 and 87×26 for: off, on with everything, stale voice, fixed speed, daemon not running (`NOT_RUNNING`), older daemon (`OLDER`).
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-center voice | tail` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS (review each new snapshot by eye before accepting it). Mutate: show `VoiceChoice` with no voices, see the items table fail; restore.
- [ ] **Step 5:** Commit `feat(center): the Voice tab, tab 9`.

### Task 17: The Voice tab acts

**Files:**
- Modify: `crates/alpheus-center/src/app/voice.rs` (+ tests), `app/worker.rs` (`Op::VoiceSet(VoiceSet)`, `Op::VoiceSample`; `perform` arms through `b.voice`), `app/mod.rs` (dispatch arms only)

**Interfaces:**
- Produces in `app/voice.rs`: `pub(super) fn adjust(app: &mut App, up: bool)` (speed ±25, clamped 50..=300, one `Op::VoiceSet(Speed)` per step), `pub(super) fn choose(app: &mut App, right: bool)` (moves the shown choice; Enter sends `Op::VoiceSet(Voice(name))`), `pub(super) fn activate(app: &mut App, item: &Item, env: &dyn Fn(&str) -> Option<OsString>)` (Try → `Op::VoiceSample`; Edit → `queue_foreground(Foreground { argv: editor_argv(…)?, intro: None, tab: Tab::Voice })`, the refusal shown in the status line; Reset → `Op::VoiceSet(Reset)`). Every `Op::VoiceSet` lists `Domain::Voice` in `domains()` so the tab reads after it.

- [ ] **Step 1: Write the failing tests** (with `FakeVoice` and a fake env): `speed_steps_send_one_set_each` (`+` twice → `[Speed(125), Speed(150)]` from 100); `enter_on_a_voice_sends_its_name`; `edit_hands_the_editor_the_lexicon` (`VISUAL=vi` → foreground `["vi", "/home/u/.config/alpheus/lexicon.txt"]`, the path as the body gave it); `edit_without_an_editor_says_so` (no foreground, status `set $EDITOR to edit`); `reset_and_try_send_their_verb`; `each_change_reads_the_tab_again`.
- [ ] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: send `Speed` before clamping, see the 300 edge in `speed_steps_send_one_set_each` fail; restore.
- [ ] **Step 3:** Commit `feat(center): the Voice tab sets the speed and voice, tries and edits`.

### Task 18: `--print-voices` in the two wrappers

**Files:**
- Modify: `contrib/kyutai-tts-lines`, `contrib/pocket-tts-lines` (their header comments)

**Interfaces:**
- Produces: `--print-voices [--cache DIR]` prints, for each voice present in the local Hugging Face cache (Kyutai: `models--kyutai--tts-voices/snapshots/*/**/*.safetensors` with the `.wav.<hash>@240.safetensors` suffix turned back into `.wav`; Pocket: its short names whose file is cached), one TOML line `{ name = "<stem>", value = "<value>" },` sorted, then exits 0, **before** importing torch or the engine; never run by the daemon.

- [ ] **Step 1: Write the check** as a shell test in the worktree's scratch dir (`mktemp -d`, not committed beyond the script): a fake cache tree with two Kyutai embeddings and one stray file → `python3 -I contrib/kyutai-tts-lines --print-voices --cache <dir>` prints exactly two lines; an empty cache prints nothing and exits 0. Commit the check as `contrib/tests/print_voices.sh`, run by `nix flake check` if the flake already runs `contrib/` checks, else documented in the header.
- [ ] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: forget to strip the hash suffix, see the line compare fail; restore.
- [ ] **Step 3:** Commit `feat(contrib): print the cached voices as [voice] voices lines`.

### Task 19: Voice docs and measurements

**Files:**
- Modify: `docs/features/voice.md`, `docs/features/control-center.md` (the key table `1`…`9`, the Voice section), `docs/configuration.md` (`[voice] voices`, `sample`, `{voice}`, `speed`'s new wording), `docs/cli.md` (`--tab voice`, `--read sample`), `docs/decisions.md` ("A voice choice is kept by name and a stale one is kept, not used"; "The voice list is written in the configuration, not asked of the engine"; and, as Lot 0's, "The control center asks the daemon only for what lives in the daemon"), `CHANGELOG.md` `[Unreleased]` *Added*, `README.md` if it lists the tabs, `docs/measurements.md`

- [ ] **Step 1 (measurement agent, pc-simu, `flock -o`, back to back against `main`, release, three runs):** daemon startup PSS with `[voice]` off and on (`--test memory -- --exact voice::…`, the existing voice module; with `voices` and a state file for "on"); `alpheus` PSS on the Voice tab (`-p alpheus --test memory`); 0 wake-ups at rest with the center open on Voice (`--test cpu`, its at-rest case). Record deltas in `docs/measurements.md`, "### Control center parity: Voice (2026-12-…)".
- [ ] **Step 2:** Write the docs; the CHANGELOG line carries the measured deltas.
- [ ] **Step 3:** Run `nix develop -c cargo test -q --workspace | tail`, `clippy -D warnings`, `cargo doc` with `-D warnings` → PASS. Commit `docs(voice): the Voice tab, the saved settings and their cost`.

---

## Lot P: Power

Worktree `.worktrees/ccp-power`.

### Task 20: The daemon answers `battery`, `battery full|keep`

**Files:**
- Modify: daemon `features/battery/app.rs` (`battery_request`), `features/battery/panel.rs` (`button` made `pub(crate)` and reused, not copied), tests beside them, `crates/alpheus-daemon/tests/headless_session/` (one round trip in an existing battery-free module, `shared.rs` or a new `center_verbs.rs`)

**Interfaces:**
- Produces: `fn battery_body(bar: Option<&PowerState>, charge_limit: Option<bool>) -> BatteryBody` (pure, `features/battery/panel.rs`): `Off` unless a laptop battery with `limit`; `can_one_shot = button(live).is_some()` (the panel's rule); `battery full` → refused with `the charge limit is not asked here: charge_limit is not true in [battery]` when the key is not `true`, `not on mains` when off mains, `already charging to 100 %` during the one-shot; `battery keep` → refused `the limit is already kept` outside the one-shot; else `ask_charge_limit(full)` and `Done`.

- [x] **Step 1: Write the failing tests:** `battery_body_follows_the_reading` (table: desktop → `Off`; no limit → `Off`; limited 75–80, health 87, cycles 277, on mains → the full info); `battery_full_off_mains_is_refused_and_nothing_is_asked` (Review Focus 5: a tap counter stays 0); `keep_outside_the_one_shot_is_refused`; headless `battery_verb_round_trip` (`#[ignore]`, no UPower: the reply is `off`).
- [x] **Step 2:** Run `-p alpheus-daemon battery` → FAIL; implement; run → PASS. Mutate: compute `can_one_shot` without `on_mains`, see the table fail; restore.
- [x] **Step 3:** Commit `feat(battery): the charge limit answered to the control center`.

### Task 21: The Battery section of the Power tab

**Files:**
- Modify: `crates/alpheus-center/src/app/power.rs` (+ tests), `ui/power.rs`, `ui/power/tests.rs` (+ snapshots), `app/item.rs` (`Data.battery`), `app/worker.rs` (`Domain::Battery`, `Op::BatteryAsk(bool)`), `app/tab.rs` (Power: `domains: &[Domain::Battery]`, `refresh: None`), `crates/alpheus-center/tests/guardrails.rs` (`ops` gains `Op::BatteryAsk(true)`)

**Interfaces:**
- Produces: `pub(super) fn items(session: &SessionCommands, battery: &Loadable<BatteryBody>) -> Vec<Item>`: the button `Command::BatteryAsk(bool)` first when shown (`Keep the limit` during the one-shot; `Charge to 100 % until unplugged` when `can_one_shot`), then the session buttons; the section's lines `Health 87 % (277 cycles)`, `Limit 75 – 80 %` drawn above, hidden when `Off`; a daemon error shown in the section only.

- [x] **Step 1: Write the failing tests:** `the_battery_section_follows_the_daemon` (items table over `Off`, can-one-shot, one-shot, `NOT_RUNNING`); snapshots 80×24 and 87×26 (with and without the section).
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: show the button when `can_one_shot` is false, see the table fail; restore.
- [x] **Step 3:** Commit `feat(center): the battery's limit and health in the Power tab`.

### Task 22: The power menu's own rows

**Files:**
- Modify: `crates/alpheus-center/src/app/power.rs`, `app/item.rs` (`Command::PowerEntry(usize)`), `app/mod.rs` (`run_command` arm: `confirm` → the existing `Overlay::Confirm` with the entry's name), `app/worker.rs` (`Op::Run(Vec<String>)` through `SessionPower`'s executor, or `Op::PowerEntry(usize)` resolved by the worker from `SessionCommands.power`), `ui/power.rs`, snapshots

**Interfaces:**
- Produces: `items` appends `[[power.entry]]` in file order after the fixed buttons; `builtins = false` hides the fixed four (and Suspend stays, as the menu does — check `docs/features/power.md` and follow it); `confirm = true` asks; `countdown` is not used in the center (plan call, in the report).

- [x] **Step 1: Write the failing tests:** `own_rows_follow_the_menu` (file order; `builtins = false`); `a_confirming_row_asks_first` (`FakeExecutor` records nothing until Confirm, then the exact argv); snapshot 80×24 with two rows.
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: skip the confirmation, see the test fail; restore.
- [x] **Step 3:** Commit `feat(center): the power menu's own rows in the Power tab`.

### Task 23: Power docs and measurements

- [x] **Step 1 (measurement agent):** `alpheus` PSS on Power with and without the section; daemon at rest with the center open on Power (0 wake-ups). Back to back against the plan's branch after Lot 0, release, pc-simu. Record in `docs/measurements.md`.
- [x] **Step 2:** Docs: `docs/features/control-center.md` (Power), `docs/features/power.md` and `quick-settings.md` (one line each: the center has the same row, in Power), `CHANGELOG.md`. Commit `docs(power): the control center's battery section and menu rows`.

---

## Lot S: Shield

Worktree `.worktrees/ccp-shield`.

### Task 24: `shield devices` and `shield allow <id>`

**Files:**
- Modify: daemon `shield/mod.rs` (pure: `plan_devices(context: &VerbCtx) -> DevicesPlan`, `allow_known(ids: &[u32], id: u32) -> bool`, `ERR_NO_SUCH = "no such blocked device"` added to `ERR_ALL`), `shield/app.rs` (`shield_devices_verb`; `Waiter::Devices(Pending)` answered from the listing it waits for; `allow <id>` through the same allow path as the picker's choice), `shield/tests.rs`, `tests/guardrails.rs` (`the_shield_logs_name_nothing`'s scanned functions gain `shield_devices_verb`; its closed list gains no free text), headless `headless_session/shield.rs` (one round trip)

**Interfaces:**
- Produces: `shield devices` → `Reply::ShieldDevices(wire::shield::encode(&body))`: `Off`, `Unknown`, `Unlisted` (no `blocked` command, or the listing failed) or `Listed` (first 32, the panel's order); `shield allow <id>` → refused `ERR_UNKNOWN`/`ERR_OFF`/`ERR_NO_ALLOW`/`ERR_BUSY` as `plan_verb` does, `ERR_NO_SUCH` when `id` is not in the last listing; else the allow runs and `Done`.

- [x] **Step 1: Write the failing tests:** `devices_plan_follows_the_state` (table over `VerbCtx`); `allow_by_id_refuses_an_id_not_in_the_last_listing` (Review Focus 2: listing `[3, 5]`, allow 4 → `ERR_NO_SUCH`, nothing started; allow 5 → the allow argv with `5`); headless `shield_devices_round_trip` (stub `blocked` script printing two fixture devices, `[shield]` in the test's `bar.toml`).
- [x] **Step 2:** Run → FAIL; implement; run → PASS with `--test guardrails`. Mutate: drop `allow_known`, see Review Focus 2's test fail; restore.
- [x] **Step 3:** Commit `feat(shield): the blocked devices and allow by id for the control center`.

### Task 25: The Shield section of the Network tab

**Files:**
- Create: `crates/alpheus-center/src/app/network/shield.rs` (+ tests)
- Modify: `app/network.rs` (`items` appends `shield::items`), `ui/network.rs` (the Shield block after the existing rows), `ui/network/tests.rs` + snapshots, `app/item.rs` (`Data.shield`, `Item::ShieldDevice(u32)`, `ToggleId::Shield`), `app/worker.rs` (`Domain::Shield`, `Op::ShieldToggle`, `Op::ShieldAllow(u32)`), `app/tab.rs` (Network's `domains` gains `Domain::Shield` **last**: it may wait up to `STATUS_TIMEOUT`)

**Interfaces:**
- Produces: `pub(super) fn items(body: &Loadable<ShieldBody>) -> Vec<Item>`: hidden when the daemon answers `shield is not configured in bar.toml` (`ERR_NOT_CONFIGURED` text matched in one place); a switch; while on, one item per device (`vid:pid name`), Enter → `Op::ShieldAllow(id)`; words `Reading…` (Loading), `No blocked device`, `Cannot list the devices` (`Unlisted`), `Shield is off`.

- [x] **Step 1: Write the failing tests:** `shield_items_follow_the_body` (table); `enter_on_a_device_allows_its_id`; snapshots 80×24, 87×26 (on with two devices; off; not configured = no block).
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: list devices while off, see the table fail; restore.
- [x] **Step 3:** Commit `feat(center): Shield and its blocked devices in the Network tab`.

### Task 26: Shield docs and measurements

- [x] **Step 1 (measurement agent):** `alpheus` PSS on Network with Shield on; daemon at rest with the center open there (0 wake-ups). Record.
- [x] **Step 2:** Docs: `control-center.md` (Network: Shield), `shield.md`, `quick-settings.md` one line, `cli.md` (`shield devices`, `shield allow <id>` on the socket), `CHANGELOG.md`. Commit `docs(shield): the control center's Shield section`.

---

## Lot N: Network (merged after S)

Worktree `.worktrees/ccp-network`, rebased on S before merging. Its sections are children of `app/network.rs` in `app/network/` (S creates the folder with `shield.rs`; `network.rs` stays the parent, no split): the rebase meets only `items`' order (airplane first, then Wi-Fi, VPN, Shield last) and `ui/network.rs`'s blocks.

### Task 27: Airplane mode

**Files:**
- Create: `crates/alpheus-common/src/backends/airplane.rs` (+ tests), `crates/alpheus-center/src/app/network/airplane.rs`
- Modify: `backends/mod.rs` (`Backends.airplane: Arc<dyn AirplaneMode>`), `app/network.rs` (first row), `ui/network.rs`, snapshots, `app/item.rs` (`Data.airplane: Loadable<Option<Airplane>>`, `ToggleId::Airplane`), `app/worker.rs` (`Domain::Airplane`, `Op::SetAirplane(bool)`), `crates/alpheus-center/tests/guardrails.rs` (`ALLOWED` gains `"rfkill"`; arm `"rfkill" => assert!(c == "rfkill block wlan bluetooth wwan" || c == "rfkill unblock wlan bluetooth wwan")`; `ops` gains both)

**Interfaces:**
- Produces: `pub trait AirplaneMode: Send + Sync { fn read(&self) -> BResult<Option<Airplane>>; fn set(&self, block: bool) -> BResult<()>; }`; `SysAirplane::new(exec, rfkill_dir: PathBuf, shown: bool)` (`shown = session.airplane`; `false` → `Ok(None)` without reading); `set` runs `quick_argv::airplane_argv`.

- [ ] **Step 1: Write the failing tests:** `airplane_follows_the_radios` (a temporary rfkill tree: none → `None`; `airplane = false` → `None` and no read; all soft-blocked → on; one hard-blocked → `hard blocked` when all are); `space_runs_the_panels_command` (`FakeExecutor` line); snapshot with the row first.
- [ ] **Step 2:** Run → FAIL; implement; run → PASS with the center's guardrails. Mutate: unblock only `wlan`, see the guardrail's exact-line arm and the backend test fail; restore.
- [ ] **Step 3:** Commit `feat(center): airplane mode in the Network tab`.

### Task 28: VPN profiles

**Files:**
- Create: `crates/alpheus-center/src/app/network/vpn.rs`
- Modify: `crates/alpheus-common/src/backends/network.rs` (+ tests), `app/network.rs`, `ui/network.rs`, snapshots, `app/item.rs` (`Data.vpn`, `Item::Vpn(String)` by uuid), `app/worker.rs` (`Domain::Vpn`, `Op::Vpn { uuid: String, up: bool }`), center guardrails `ops`

**Interfaces:**
- Produces: `pub struct VpnProfile { pub name: String, pub uuid: String, pub active: bool }`; `Network::vpn_profiles(&self) -> BResult<Vec<VpnProfile>>` (`nmcli -t -f NAME,UUID,TYPE,ACTIVE connection show`, types `vpn` and `wireguard`, active first then by name, at most 16); `Network::vpn_set(&self, uuid: &str, up: bool) -> BResult<()>` (`quick_argv::vpn_argv`). Section hidden without a profile.

- [ ] **Step 1: Write the failing tests:** `vpn_profiles_are_parsed_bounded_and_ordered` (fixture with `work-vpn`, a WireGuard, an Ethernet profile, 20 VPNs → 16, escaped `:` in a name); `enter_brings_a_profile_up_or_down` (exact line); snapshot.
- [ ] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: keep 17, see the bound fail; restore.
- [ ] **Step 3:** Commit `feat(center): VPN profiles in the Network tab`.

### Task 29: The Wi-Fi list

**Files:**
- Create: `crates/alpheus-center/src/app/network/wifi.rs` (+ tests)
- Modify: `crates/alpheus-common/src/backends/network.rs`, `app/network.rs` (the list replaces `Choose a network`, which stays as `More…` = `External::Network`), `ui/network.rs`, snapshots, `app/item.rs` (`Data.wifi`, `Item::Wifi(Vec<u8>)` by SSID bytes, `Item::WifiMore`), `app/worker.rs` (`Domain::Wifi`, `Op::WifiEnter(WifiEnterOwned)`, `Op::WifiRescan`), center guardrails `ops`

**Interfaces:**
- Produces: `pub struct WifiNetwork { pub ssid: Vec<u8>, pub signal: u8, pub secured: bool, pub saved: Option<String>, pub active: bool }`; `Network::wifi_list(&self) -> BResult<Vec<WifiNetwork>>` (`nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan no`; one row per SSID at its strongest; hidden SSIDs dropped; at most 32, ordered as the panel: connected, saved, then by signal); saved profiles matched by `nmcli -g 802-11-wireless.ssid connection show uuid <uuid>`, at most 16 profiles, read on show and after an action only; `Network::rescan(&self) -> BResult<()>` (`nmcli device wifi rescan`, asked once when the tab is shown with the radio on). Enter: `WifiEnter` through `quick_argv::wifi_enter_argv`; `Secured` with no saved profile → `queue_foreground(Foreground { argv: wifi_enter_argv(Secured{ssid}), intro: Some("NetworkManager asks for the password below."), tab: Tab::Network })`; a non-UTF-8 SSID has no Enter action.

- [ ] **Step 1: Write the failing tests:** `wifi_list_is_one_row_per_ssid_bounded_and_ordered`; `an_escaped_ssid_reaches_nmcli_whole` (Review Focus 3: `a\:b\\c` in the terse output → argv element `a:b\c`; `-x` stays one element after `connect`; non-UTF-8 → no action); `each_kind_runs_the_panels_command` (Connected/Saved/Open exact lines; Secured → a foreground, nothing through the executor); `the_period_never_rescans` (two refreshes of the Network domains → no `rescan` line; showing the tab → one).
- [ ] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: rescan in `fetch_with`, see `the_period_never_rescans` fail; restore.
- [ ] **Step 3:** Commit `feat(center): the Wi-Fi networks listed and joined in the Network tab`.

### Task 30: Share and `Log in…`

**Files:**
- Modify: daemon `features/portal/app.rs` (`portal_request`: `PortalLogin` → `app.portal.open(&*app.exec)` when in portal state, else `Reply::Error("no login page")`; the popup is not touched), its tests; center `app/network/wifi.rs` (`share` on the connected network when `alpheus-wifi-qr` sits beside the running `alpheus`: `qr_program`-like check through the injected `current_exe`; runs `[program, "--uuid", uuid]` through the executor, detached), `backends/network.rs` (`Network::portal(&self) -> BResult<bool>`: `nmcli -t -f CONNECTIVITY general` = `portal`), snapshots

**Interfaces:**
- Produces: `Item::WifiShare`, `Item::WifiLogin`; `Op::WifiShare(String)`, `Op::PortalLogin` (through `b.portal`). The QR path helpers (`qr_path`, `share_argv`) are moved to `alpheus_common::quick_argv` first if the center needs them (a move, its own commit).

- [ ] **Step 1: Write the failing tests:** daemon `portal_login_opens_only_in_portal_state` (`FakeExecutor`: one `xdg-open <url>` line in portal state, none otherwise); center `share_shows_only_beside_the_program` and `log_in_shows_only_in_portal_state`.
- [ ] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: open without the portal state, see the daemon test fail; restore.
- [ ] **Step 3:** Commit `feat(center): share a network and log in to a portal from the Network tab`.

### Task 31: Network docs and measurements

- [ ] **Step 1 (measurement agent):** `alpheus` PSS on Network (list of 32 networks and 16 VPNs from a fake); daemon at rest with the center open on Network (0 wake-ups); the time of one Network refresh on the X230t with the saved-profile reads (budget: no slower than today's refresh by more than one `nmcli` run on the period). Record.
- [ ] **Step 2:** Docs: `control-center.md` (Network), `quick-settings.md` one line each (Airplane, Wi-Fi, VPN), `network.md` (`portal login`), `cli.md`, `CHANGELOG.md`. Commit `docs(network): the control center's airplane mode, VPN and Wi-Fi list`.

---

## Lot H: Home and Sound

Worktree `.worktrees/ccp-home`.

### Task 32: Do-not-disturb durations

**Files:**
- Modify: `crates/alpheus-common/src/backends/notifications.rs` (+ tests), `crates/alpheus-center/src/app/home.rs`, `app/item.rs` (`Data.dnd: Loadable<DndState>`), `app/mod.rs` (`Overlay::DndDurations(usize)`; one arm), `ui/home.rs`, `ui/overlays.rs`, snapshots, `app/worker.rs` (`Op::SetDndUntil(DndEnd)`)

**Interfaces:**
- Produces: `pub struct DndState { pub on: bool, pub until: Option<i64> }`; `Notifications::dnd_state(&self) -> BResult<DndState>` (the state file's text, as the daemon writes it); `Notifications::set_dnd_end(&self, end: DndEnd) -> BResult<()>` (`dnd on for <s>` / `dnd on until <t>`); the list from `dnd_choices::CHOICES`, its labels from `dnd_choices::label`, the request from `dnd_choices::dnd_request` (`Off`, `30 minutes`, `1 hour`, `2 hours`, `Until 08:00` from `[quick] dnd_until`, `Until I turn it off`); Space toggles as today; Enter or → opens it; the tile `until HH:MM` when timed.

- [x] **Step 1: Write the failing tests:** `the_six_durations_send_the_panels_requests` (each choice → the exact `Request`); `a_timed_dnd_reads_until`; snapshots (Home dashboard with `until 09:30`; the list open) at 80×24 and 87×26.
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: send `For(3600)` for `30 minutes`, see the table fail; restore.
- [x] **Step 3:** Commit `feat(center): do-not-disturb for a while from Home`.

### Task 33: The keyboard backlight

**Files:**
- Create: `crates/alpheus-common/src/backends/kbd.rs` (+ tests)
- Modify: `backends/mod.rs` (`Backends.kbd`), `app/home.rs` (a `SliderId::Kbd` after Brightness), `app/item.rs` (`Data.kbd: Loadable<Option<Kbd>>`), `app/worker.rs` (`Domain::KbdBacklight`, `Op::SetKbd(String, u8)`), `ui/home.rs` (a third gauge in the brightness card), snapshots, center guardrails `ops`

**Interfaces:**
- Produces: `pub trait KbdBacklight: Send + Sync { fn read(&self) -> BResult<Option<Kbd>>; fn set(&self, device: &str, level: u8) -> BResult<()>; }`; `SysKbd::new(exec, dir: PathBuf, shown: bool)` (`radios::kbd_backlight::find`; `set` runs `quick_argv::kbd_argv`; 0 allowed; steps over the LED's own levels with `kbd_backlight::step`).

- [x] **Step 1: Write the failing tests:** `kbd_follows_the_led` (temporary LED tree: none → hidden; `kbd_backlight = false` → hidden, no read; a ThinkPad-like max 2 → three steps 0,1,2); `the_slider_runs_brightnessctl_on_the_led` (exact line); dashboard snapshots at 87×26 with and without the gauge (Home's dashboard fits a third gauge: snapshot first, spec "Left to the builder").
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: step by percent instead of levels, see the max-2 table fail; restore.
- [x] **Step 3:** Commit `feat(center): the keyboard backlight on Home`.

### Task 34: The `[quick]` night light switch

**Files:**
- Modify: `crates/alpheus-common/src/backends/energy.rs` (keep awake's reader generalised over a `KeepAwake`-shaped toggle), `app/home.rs`, `app/item.rs` (`ToggleId::NightLight`, `Data.night_quick`), `action.rs` (`Command::ToggleNightLight`), `app/worker.rs` (`Domain::NightQuick`, `Op::ToggleNightLight { now_on: bool }`), `ui/home.rs` (a fifth tile), snapshots

**Interfaces:**
- Produces: `Energy::night_light(&self) -> BResult<Option<bool>>`, `Energy::toggle_night_light(&self) -> BResult<()>`, exactly keep awake's rules (shown only with a `toggle`; `Ready(None)` shows `·`).

- [x] **Step 1: Write the failing tests:** `night_light_follows_keep_awakes_rules` (the keep-awake test table, run for both toggles); snapshots of the dashboard with the fifth tile at 80×24 and 87×26.
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: read `keep_awake`'s state for night light, see the table fail; restore.
- [x] **Step 3:** Commit `feat(center): the [quick] night light switch on Home`.

### Task 35: Mute in the Sound tab

**Files:**
- Modify: `crates/alpheus-common/src/backends/sound.rs` (+ tests), `app/action.rs` (`Action::Mute`, `Action::ALL` 31, its name `mute` for `config.toml [keys]`), `app/keymap.rs` (default `m`), `app/sound.rs`, `ui/sound.rs` (`muted` dim after the percentage), snapshots, `app/worker.rs` (`Op::ToggleMute(NodeRef)`), center guardrails `ops`, the help's key list

**Interfaces:**
- Produces: `Sound::toggle_mute(&self, node: NodeRef) -> BResult<()>` → `wpctl set-mute <id>|@DEFAULT_AUDIO_SOURCE@ toggle`; `m` on a focused node toggles it; the default input's row reads the panel's Microphone state.

- [x] **Step 1: Write the failing tests:** `m_mutes_the_focused_node` (exact line for `Id(64)`); `m_is_bound_by_default_and_rebindable` (`[keys] mute = ["u"]`); Sound snapshots with a muted input.
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: send `set-mute <id> 1` instead of `toggle`, see the exact line fail; restore.
- [x] **Step 3:** Commit `feat(center): mute any audio node with m`.

### Task 36: Home and Sound docs and measurements

- [x] **Step 1 (measurement agent):** `alpheus` PSS on Home and on Sound; daemon at rest with the center open on Home (0 wake-ups); **the open time of Home's dashboard on the X230t** (`mae@192.168.1.20`, binaries built on pc-simu), back to back against the plan's branch after Lot 0: budget **under 2 ms more** (spec). Record.
- [x] **Step 2:** Docs: `control-center.md` (Home, Sound, the key table: `m`), `configuration.md` (`config.toml [keys]` default for `mute`), `quick-settings.md` one line each, `CHANGELOG.md`. Commit `docs(center): Home's keyboard backlight, night light and DnD durations, Sound's mute`.

---

## Lot D: Displays and Bluetooth

Worktree `.worktrees/ccp-displays`.

### Task 37: Room in `app/displays.rs` (move)

**Files:**
- Create: `crates/alpheus-center/src/app/displays/placement.rs`
- Modify: `app/displays.rs`, `crates/alpheus-daemon/tests/size_ceiling.rs` (its entry lowered, or removed when under 800)

- [x] **Step 1:** Move the pure placement helpers (`place_label` … `wrap`, lines ~153-355 today) to `app/displays/placement.rs`, `pub(super)` where `displays.rs` calls them. Run `-p alpheus-center` and `--test size_ceiling` → PASS. Commit `refactor(center): the displays' placement helpers in their own file`.

### Task 38: The daemon answers `night-light`

**Files:**
- Modify: daemon `features/auto/night.rs` (`NightLight::set`), `features/auto/app/night.rs` (`night_request`, `night_body`), `features/auto/night/tests.rs`, headless `headless_session/auto.rs` (one round trip, no gamma global → `off`)

**Interfaces:**
- Produces: `pub fn set(&mut self, now: LocalMinute, to: NightSet)` on `NightLight`: `Auto` clears the hold; `On`/`Off` hold until the schedule next settles on that state (the `toggle` rule), and a choice equal to the schedule is no hold; `pub(crate) fn night_body(auto: &AutoApp, epoch: i64) -> NightBody` (`Off` when `[auto] night_light` is absent or no gamma global; `in_use` when every control failed).

- [x] **Step 1: Write the failing tests:** `set_follows_the_toggles_rule` (table at 22:00 with a 21:00–07:00 night: `Off` → `OffUntil(07:30-end-of-dawn)`, `On` → no hold, `Auto` → clears); `night_body_is_off_without_the_table`; headless `night_light_round_trip`.
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: make `On` hold even when the schedule is already on, see the table fail; restore.
- [x] **Step 3:** Commit `feat(auto): the night light answered to the control center`.

### Task 39: The Night light row in Displays

**Files:**
- Create: `crates/alpheus-center/src/app/displays/night.rs`
- Modify: `app/displays.rs` (one item), `ui/displays.rs`, snapshots, `app/item.rs` (`Item::NightLight`, `Data.night_auto`), `app/worker.rs` (`Domain::NightAuto`, `Op::NightSet(NightSet)`)

**Interfaces:**
- Produces: one row `Night light  ‹ auto ›` / `on until 07:12` / `off until 07:12`; ←/→ cycles `auto → on → off`; `in use` (dim) when every control failed; hidden on `Off`; a daemon error shown in the row only.

- [x] **Step 1: Write the failing tests:** `the_night_row_follows_the_body` (items table); `left_right_send_the_next_state`; snapshots 80×24 and 87×26.
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: hide the row on `in_use`, see the table fail; restore.
- [x] **Step 3:** Commit `feat(center): the night light row in Displays`.

### Task 40: Paired Bluetooth devices

**Files:**
- Modify: `crates/alpheus-common/src/backends/bluetooth.rs` (+ tests), `crates/alpheus-center/src/app/bluetooth.rs`, `ui/bluetooth.rs`, snapshots, `app/item.rs` (`Data.paired`, `Item::BtDevice(String)` by MAC), `app/worker.rs` (`Domain::Paired`, `Op::BtConnect { mac: String, on: bool }`), center guardrails `ops`

**Interfaces:**
- Produces: `Bluetooth::paired(&self) -> BResult<Vec<BtDevice>>` (`bluetoothctl devices Paired`, at most 32), `Bluetooth::set_connected(&self, mac: &str, on: bool) -> BResult<()>` (`bluetoothctl connect|disconnect <mac>`; a MAC checked as six hex pairs before any run); connected first then by name; `Pair a device` (`bluetui`) kept last. Owner's decision (2026-12-16): `connect` and `disconnect` run with a 15 s bound (`Executor::run_within`, only those two), and the row reads `connecting…` / `disconnecting…` while the command runs.

- [x] **Step 1: Write the failing tests:** `paired_devices_are_parsed_bounded_and_ordered` (fixture `Example Mouse`, `00:11:22:33:44:55`); `enter_connects_or_disconnects` (exact lines); `a_malformed_mac_runs_nothing`; snapshots.
- [x] **Step 2:** Run → FAIL; implement; run → PASS. Mutate: drop the MAC check, see its test fail; restore.
- [x] **Step 3:** Commit `feat(center): paired Bluetooth devices connect and disconnect`.

### Task 41: Displays and Bluetooth docs and measurements

- [x] **Step 1 (measurement agent):** `alpheus` PSS on Displays and BT; daemon at rest with the center open on each (0 wake-ups). Record.
- [x] **Step 2:** Docs: `control-center.md` (Displays, BT), `auto.md` and `quick-settings.md` one line each, `cli.md` (`night-light`), `CHANGELOG.md`. Commit `docs(center): the night light row and the paired Bluetooth devices`.

---

## Final checks (after the last lot merges, on the plan's branch)

- [ ] `nix develop -c cargo fmt --all --check`; `clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`; `cargo doc` with `-D warnings`.
- [ ] `nice -n 19 tests/ignored.sh` (headless and private-bus suites) on pc-simu; `pgrep` shows nothing left.
- [ ] `--test ratchets --test size_ceiling` and every `guardrails*` → PASS with no list widened except `ALLOWED`'s `rfkill` (Task 27) and the Shield scan's new function name (Task 24).
- [ ] One `alpheus-reviewer` over the whole branch against the spec and this plan's Review Focus.
- [ ] The owner's notes (spec, "Notes for the owner"): `{voice}` and `voices` in nixos-config, `[voice] sample`; written for him, never made.
