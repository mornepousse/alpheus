# Network extras: the Wi-Fi QR code and the captive portal — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy"); the measurements of Lot 5 get their own small agent (memory `anticiper-mesures-pc-simu`).

**Goal:** A `share` action and a Tools entry that open a card with the connected Wi-Fi's QR code and password, and one `Wi-Fi login needed` bubble per captive-portal episode whose click opens the login page.

**Architecture:** The portal is a new daemon feature, `features/portal/`: a pure machine fed by the `NetState` the network reader already produces (its `limited: bool` becomes `reach: Reach` plus the raw `connectivity`), wired through one `App` field. The QR code is a new short-lived program, `crates/alpheus-wifi-qr`, over `alpheus-card` (which gains a picture body and an opt-in click), reading the profile and the secret through `nmcli`; the daemon only finds it beside its own executable and spawns it. The Wi-Fi list first moves, alone, to `features/wifi/`.

**Tech Stack:** Rust 2024; dbus-rs on the D-Bus thread (`Bus` trait, `FakeBus`); `alpheus-card` (smithay-client-toolkit 0.21, calloop); `alpheus_common::exec` (`FakeExecutor`); `qrcodegen` 1.8 in `alpheus-wifi-qr` only.

**Spec:** `docs/superpowers/specs/2026-12-15-network-extras-design.md` (approved; its sections "Answered by the owner" and "Settled after the builder check" override the text above them).

## Global Constraints

- `[network] portal`: an argv, default `["xdg-open"]`, the URL appended as the last argument; `[]` = no bubble and no `Log in…` row (the tooltip's `login needed` stays). A blank program or a NUL is an error naming the key: `network.portal: the program is blank`, `network.portal: an argument holds a NUL`. The QR code has no key.
- Portal signal: NetworkManager `Connectivity` 2 only. 3 keeps `limited connectivity`; 0, 1, 4 say nothing. The episode resets only on raw 4, offline, or NetworkManager absent; 0 and 1 do not reset it. A daemon started in a portal sees an edge.
- Bubble: summary `Wi-Fi login needed` (primary link Wi-Fi) or `Network login needed`; body `Click to open the login page`; one action `default` labelled `Open`; urgency Normal; `expire_ms: 0`; tag `portal`; through `Center::notify` (rules and do-not-disturb apply); only while alpheus's server holds the name; closed (`CloseReason::Closed`) when the state reaches 4. Nothing opens without the click.
- URL: `ConnectivityCheckUri` when it starts with `http://`, is ASCII with no space or control character, and is at most 512 bytes; otherwise `http://nmcheck.gnome.org/check_network_status.txt`. Never `https://`.
- Connectivity re-check: `nmcli networking connectivity check`, spawned once when the Wi-Fi detail opens in portal or limited state; never on a timer, never on the click.
- QR card: title `Wi-Fi QR code`; the code first, then `Network  <ssid>`, `Password  <password>` (wrapped by display width, never cut); open network: `Open network, no password`. Closes on Esc, Enter, `q`, a click, the compositor's close, and by itself after 2 minutes (`CLOSE_AFTER = 120 s`).
- The code: black on white whatever the theme; quiet zone 4 modules; module side `max(3, floor(room / (size + 8)))` physical pixels, integer, no smoothing; the card widens when that floor is under 3. Error correction Medium, boost off.
- Refusal messages, exactly: `Enterprise networks cannot be shared by QR code`; `Enhanced Open networks cannot be shared by QR code`; `The password is not stored here: no QR code is possible`; `This network's name cannot be put in a QR code`; `Could not read the password`; `Not connected to a Wi-Fi network`.
- Payload: NetworkManager's `nmc_wifi_qr_uri_new`: `WIFI:S:<ssid>;[T:<type>;][P:<secret>;][H:true;];`, `\ " : ; ,` escaped with `\`. `key-mgmt` → `T:`: none → `nopass`; `none` → `WEP` (`wep-key0`); `wpa-psk`, `sae`, `wpa-none` → `WPA` (`psk`); `owe`, `wpa-eap`, `wpa-eap-suite-b-192`, `ieee8021x`, anything else → refused, never read.
- The secret: never an argument, a log, a `Debug`, the daemon's memory; read with `nmcli -s -g <field> connection show uuid <uuid>`, capture bound one line, 128 bytes, deadline 60 s; into `alpheus_card::secret::Secret`; the capture buffer wiped at once (`alpheus_card::secret::wipe_bytes`). `harden()` before anything is read. The card's turn (`ask_turn`) only after the secret was read.
- Log lines are fixed words: daemon `portal: open`, `portal: open could not start (<exec_word>)`; program (through `alpheus_card::log` with program `alpheus-wifi-qr`) `shown`, `refused`, `no secret`, `nmcli failed`. Never an SSID, URL, argv, uuid or password.
- Nothing at rest: no new source, thread, timer or wake-up in the daemon; one `stat` per quick-panel open and per Tools open; `qrcodegen` linked into `alpheus-wifi-qr` only.
- `App`: one new field, `portal: crate::features::portal::PortalApp` (`APP_FIELDS` 73 → 74). One new `impl App` method, `portal_feed`, paid for by first moving an App method that touches at most two objects onto its object (`APP_METHODS` unchanged in the end).
- Ratchets and ceilings only go down: no function over 60 lines, a production file ≤ 800 lines, a test file ≤ 1 500; `tests/guardrails.rs` is listed at 6 824 and stands at 6 822. A move is its own commit; the moved file's short header and guardrail lists in the next commit.
- Tests first, each mutated to see it fail (CONTRIBUTING, "Tests first, and tests that bite"); fixtures anonymised (`Maison-Test`, `Bureau-Test`); never a real `nmcli`, `xdg-open` or bus.
- Every commit ends with the two trailers, as separate lines:
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
  `Claude-Session: https://claude.ai/code/session_01CeSMKfiqsLPmD3wrStEErL`
- Branch `feat/network-extras` in `.worktrees/network-extras` (never on `main`, never `flake.lock`; `Cargo.lock` changes with `qrcodegen` and is committed with Task 11).

## Review Focus

1. **A portal on Ethernet with the Wi-Fi radio off.** The bubble reads `Network login needed`, and the Wi-Fi detail, which shows `Wi-Fi is off`, still offers `Log in…` (Task 8, `log_in_row_shows_with_the_radio_off`).
2. **A click on the bubble after the episode ended** (state reached 4, the bubble already closed, a late click arrives): nothing spawns (Task 6, `a_click_after_the_episode_spawns_nothing`).
3. **The primary link changes inside an episode** (Wi-Fi to Ethernet while still in portal): no second bubble (Task 6, `a_link_change_inside_an_episode_gives_no_second_bubble`).
4. **A password of wide characters** (CJK, emoji) longer than a row: it wraps by display width on as many rows as it needs, no `…`, no character split (Task 9, `a_wide_password_wraps_by_width_never_cut`).
5. **A HiDPI output at scale 2.** Modules are whole physical pixels computed on the physical room, the quiet zone white on every side (Task 9, `modules_are_whole_physical_pixels_at_scale_2`).

---

## Lot overview

- [x] Lot 1 : the moves: the quick allowlist test, the Wi-Fi list to `features/wifi/`, its follow, `valid_uuid` (Tasks 1-4)
- [x] Lot 2 : the captive portal: reading, machine, wiring, panel (Tasks 5-8)
- [x] Lot 3 : the card's picture and the `alpheus-wifi-qr` program (Tasks 9-12)
- [x] Lot 4 : the daemon's two entry points and the packaging (Tasks 13-15)
- [ ] Lot 5 : measurements (own agent) and docs (Tasks 16-17)

The order is the spec's: the move alone, then the portal (no new crate, no source), then the card crate, then the daemon's entry points.

## File map

| File | Holds |
|---|---|
| `crates/alpheus-daemon/tests/guardrails_quick.rs` | `every_quick_command_stays_on_the_allowlist`, moved out of `guardrails.rs` |
| `src/features/wifi/mod.rs` | `Wifi` (was `quick/wifi.rs`): state, keys, lines, presses, draw dispatch |
| `src/features/wifi/attempt.rs` | `Attempt`, `Outcome`, `Kind`, `Pick`, `Field`, the attempt's helpers |
| `src/features/wifi/rows.rs` | `network_row`, `password_row`, `bars`, `steps`, `label`, `hidden`, `refused` |
| `src/features/wifi/follow.rs` | `WifiFollow`, `wifi_scope`, `wifi_closed`, `followed`, `resumed` (from `quick/app.rs`) |
| `src/features/wifi/share.rs` | `PROGRAM`, `qr_program`, `share_argv`, `SHARE_TAG`, the tag's columns |
| `src/features/wifi/tests.rs` | the Wi-Fi list's tests (was `quick/wifi/tests.rs`) |
| `src/features/portal/mod.rs` | `Portal` (pure machine), `Order`, `bubble`, `FALLBACK_URL`, `login_url` |
| `src/features/portal/config.rs` | `NetworkConfig` and its check |
| `src/features/portal/app.rs` | `PortalApp`, `impl App { portal_feed }` |
| `src/features/portal/tests.rs` | the machine's tests |
| `crates/alpheus-daemon/tests/guardrails_network.rs` | log guardrails of `features/portal/` and `features/wifi/share.rs` |
| `crates/alpheus-card/src/picture.rs` | `Picture` (square grid, wiped on drop), `module_px` |
| `crates/alpheus-wifi-qr/src/{main,lib,payload,nm,code,app}.rs` | the program: `payload.rs` pure profile and payload, `nm.rs` the nmcli steps, `code.rs` the encoder, `app.rs` the card's driver |
| `crates/alpheus-daemon/tests/guardrails_wifi_qr.rs` | the program's guardrails |
| `crates/alpheus-daemon/tests/wifi_qr_headless.rs`, `wifi_qr_memory.rs` | the card on the harness's sway; its PSS (`#[ignore]`) |
| `docs/features/network.md` | the feature page |

---

## Lot 1: the moves

Each task is a move commit (nothing else changes) followed by one commit that gives the moved file its short header (`docs/STYLE.md`) and names it in every guardrail list that named its old place.

### Task 1: The quick allowlist test leaves `guardrails.rs`

`guardrails.rs` has 2 lines of room under its listed 6 824; Tasks 8 and 13 add lines to this test.

**Files:**
- Create: `crates/alpheus-daemon/tests/guardrails_quick.rs` (header as `guardrails_auto.rs`'s: why separate, scanners in `support/code.rs`)
- Modify: `crates/alpheus-daemon/tests/guardrails.rs` (the test and any helper only it uses leave), `crates/alpheus-daemon/tests/size_ceiling.rs` (`guardrails.rs`'s entry lowered to its new size)

- [ ] **Step 1:** Move `every_quick_command_stays_on_the_allowlist` with the `use` lines and helpers it alone needs; a helper both files need is copied into the new file only if under 10 lines, else moved to `tests/support/`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon --test guardrails_quick --test guardrails --test size_ceiling | tail` → PASS, same test count in total (`--list` before and after).
- [ ] **Step 3:** Commit `refactor(guardrails): move the quick allowlist test to its own file`.

### Task 2: The Wi-Fi list moves to `features/wifi/`

**Files:**
- Move: `src/quick/wifi.rs` → `src/features/wifi/mod.rs`, `attempt.rs`, `rows.rs` (the split of the file map; `mod.rs` re-exports what `quick/` and the tests use); `src/quick/wifi/tests.rs` → `src/features/wifi/tests.rs`
- Modify: `src/features/mod.rs` (`pub mod wifi;`), `src/quick/mod.rs` (drop `pub mod wifi;`; `pub use crate::features::wifi;` is **not** added: every `crate::quick::wifi::` path is rewritten), every importer (`quick/{mod,app,bt,vpn,tests}.rs`, `quick/app/tests.rs`, `quick/vpn/tests.rs`, `quick/tests/vpn_panel.rs`, `tests/guardrails*.rs`), `tests/size_ceiling.rs` (the `quick/wifi.rs` entry removed: each new file is under 800)

**Interfaces:**
- Produces: `crate::features::wifi::{Wifi, Attempt, Outcome, Pick, Field, Kind, Network, NM_GONE, ACTIVATION_BOUND, CONNECT_TIMEOUT, VALUE_CELLS, ...}`, the same names and signatures as today. Items the tests reach across files are `pub(super)`, never `pub` for a test.

- [ ] **Step 1:** Move and split; change no line of logic.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon | tail` and `--test ratchets --test size_ceiling --test guardrails --test guardrails_quick` → PASS, same test count.
- [ ] **Step 3:** Commit `refactor(wifi): move the Wi-Fi list to features/wifi`.
- [ ] **Step 4:** Headers for the three files; in `tests/guardrails.rs`, `"quick/wifi.rs"` becomes `"features/wifi/mod.rs"`, `"features/wifi/attempt.rs"`, `"features/wifi/rows.rs"` in each list that named it (the `NO_THREAD_NOR_COMMAND` list near line 1723, `QUICK_MODEL_FILES`, `the_quick_panel_has_no_panicking_path`, `the_wifi_password_goes_to_stdin_only_and_is_wiped_after`); `docs/ARCHITECTURE.md` "Where each feature stands" gains a Wi-Fi row (`features/wifi/`, `sources/dbus/wifi.rs`, moved: yes) and line 376's `wifi.rs` points there. Mutate: drop one name from `QUICK_MODEL_FILES`, put `unsafe {}` in `rows.rs` → the guardrail fails; restore.
- [ ] **Step 5:** Commit `docs(wifi): headers and guardrail lists after the move`.

### Task 3: The Wi-Fi follow leaves `quick/app.rs`

**Files:**
- Move: `WifiFollow` and `wifi_scope`, `wifi_closed`, `followed`, `resumed` (`quick/app.rs` lines 295-390) → `src/features/wifi/follow.rs`
- Modify: `quick/app.rs` (imports), `tests/size_ceiling.rs` (`quick/app.rs`'s entry lowered to its new size), the guardrail lists that name `quick/app.rs` for panics and `Debug` (`follow.rs` joins them by name)

- [ ] **Step 1:** Move; same checks as Task 2 Step 2. Commit `refactor(wifi): move the attempt's follow to features/wifi`.
- [ ] **Step 2:** Header and lists; mutate as Task 2 Step 4. Commit `docs(wifi): the follow's header and guardrail lists`.

### Task 4: `valid_uuid` moves to `alpheus-common`

The program of Lot 3 checks `--uuid` exactly as the daemon does, and must not depend on the daemon.

**Files:**
- Move: `valid_uuid` and `UUID_MAX` from `crates/alpheus-daemon/src/sources/dbus/wifi.rs` → `crates/alpheus-common/src/backends/network.rs`; their tests (`sources/dbus/wifi/tests.rs:133-134` and any other) with them
- Modify: `sources/dbus/wifi.rs`, `sources/dbus/vpn.rs` (import `alpheus_common::backends::network::valid_uuid`)

**Interfaces:**
- Produces: `pub fn alpheus_common::backends::network::valid_uuid(s: &str) -> bool` (unchanged body).

- [ ] **Step 1:** Move; `nix develop -c cargo test -q -p alpheus-common -p alpheus-daemon | tail` → PASS. Commit `refactor(network): move valid_uuid to alpheus-common`.

---

## Lot 2: the captive portal

### Task 5: `Reach` in `NetState`

**Files:**
- Modify: `src/system.rs` (`NetState::Online`), `src/sources/dbus/network.rs` (and its tests), `src/segments.rs`, `src/tooltips.rs`, `src/hooks/mod.rs`, and every test constructor of `NetState::Online` (`segments/tests.rs`, `tooltips/tests.rs`, `hooks/tests.rs`, `layout/tests.rs`, `sources/dbus/tests.rs`)

**Interfaces:**
- Produces in `system.rs`:
  - `pub enum Reach { Full, Limited, Portal { uri: Option<Box<str>> } }` (`Debug, Clone, PartialEq, Eq`)
  - `NetState::Online { link: Link, vpns: usize, reach: Reach, connectivity: u8 }`: `connectivity` is NMConnectivityState as read (0 when absent); `reach` is what the bar shows of it: 2 → `Portal`, 3 → `Limited`, 0, 1, 4 → `Full`.
- Produces in `network.rs`: `fn check_uri(raw: Option<&str>) -> Option<Box<str>>`: kept only when it starts with `http://`, is ASCII, holds no space or control character and is at most 512 bytes; read from the same `GetAll` answer (`ConnectivityCheckUri`), and only when `Connectivity` is 2.
- Tooltip: `Reach::Portal` adds `login needed`, `Reach::Limited` `limited connectivity`. Segment: both keep today's `{icon} !` in `Style::ERROR`. Hooks: unchanged behaviour (`limited` was never an edge).

- [ ] **Step 1: Write the failing tests** (`network.rs` tests, `FakeBus`):
  - `connectivity_maps_to_reach`: a table, `Connectivity` 0, 1, 2, 3, 4 → `Full`, `Full`, `Portal { uri }`, `Limited`, `Full`, with `connectivity` equal to the value read.
  - `the_check_uri_is_read_only_in_portal_state`: `ConnectivityCheckUri = "http://check.example/test"` with 3 → `Limited` (no URI kept); with 2 → `Portal { uri: Some("http://check.example/test") }`.
  - `a_bad_check_uri_is_dropped`: `https://check.example/`, `http://a b/`, `http://é.example/`, a 513-byte `http://` URI, a control character → `Portal { uri: None }`; a 512-byte one is kept.
  - `tooltips/tests.rs`: `Wi-Fi · login needed` for a portal, `Wi-Fi · limited connectivity` still for 3.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon network tooltips segments hooks | tail` → FAIL (no `Reach`).
- [ ] **Step 3:** Implement; replace `LIMITED` by the mapping.
- [ ] **Step 4:** Run → PASS. Mutate: map 2 to `Limited`; accept `https://` → red; restore.
- [ ] **Step 5:** Commit `feat(network): the portal state and its check URI, read with the rest`.

### Task 6: `[network] portal` and the portal machine

**Files:**
- Create: `src/features/portal/mod.rs`, `config.rs`, `tests.rs`
- Modify: `src/features/mod.rs`, `src/config.rs` (`raw!` gains `network: NetworkConfig = Default::default()`; `BarConfig` gains `pub network: NetworkConfig`, checked in `from_text`; the `//!` key list), `src/config/tests.rs`

**Interfaces:**
- Produces in `config.rs`: `pub struct NetworkConfig { pub portal: Vec<String> }` (serde, `deny_unknown_fields`, default `["xdg-open"]`); `pub(crate) fn check_network(n: &NetworkConfig) -> Result<(), String>` with the two errors of Global Constraints.
- Produces in `mod.rs`:
  - `pub const FALLBACK_URL: &str = "http://nmcheck.gnome.org/check_network_status.txt";`
  - `pub fn login_url(uri: Option<&str>) -> &str` (the URI, else `FALLBACK_URL`)
  - `pub fn bubble(wifi: bool) -> Incoming` (Global Constraints' bubble; `crate::notify::text::action("default", "Open")`)
  - `pub enum Order { Bubble { wifi: bool }, Close(u32) }`
  - `pub struct Portal` with:
    - `pub fn new(cfg: &NetworkConfig) -> Portal`: armed; with `portal = []` it never orders anything and `login()` is `None`.
    - `pub fn net(&mut self, net: Option<&NetState>, serving: bool) -> Vec<Order>`: `connectivity` 2 while armed disarms and gives `Bubble` (or, not serving, keeps the bubble owed); 4 re-arms, forgets an owed bubble and closes a shown one; `Offline` or `Absent` re-arms and forgets an owed bubble; 0, 1, 3 and `None` (the feed is down) change nothing. While in portal state it keeps the last `uri` and whether the link is a Wi-Fi.
    - `pub fn serving(&mut self) -> Vec<Order>`: the server took its name: an owed bubble is given while still in portal state.
    - `pub fn bubble_given(&mut self, id: u32)`
    - `pub fn clicked(&mut self, id: u32) -> Option<Vec<String>>`: the argv plus the URL when `id` is the episode's bubble; forgets the id.
    - `pub fn login(&self) -> Option<Vec<String>>`: the argv plus the URL while in portal state and `portal` is not empty.

- [ ] **Step 1: Write the failing tests** (`features/portal/tests.rs`; `online(link, c)` builds a `NetState` with connectivity `c`):
  - `one_bubble_per_episode`: 2, 2, 3, 2 → one `Bubble`; then 4 → `Close(id)`; then 2 → a second `Bubble`.
  - `zero_and_one_do_not_reset`: 2, 0, 1, 2 → one bubble.
  - `offline_and_absent_reset`: 2, `Offline`, 2 → two; 2, `Absent`, 2 → two; 2, `None`, 2 → one.
  - `no_bubble_on_three_zero_one`.
  - `a_start_in_a_portal_is_an_edge`: the first message 2 → `Bubble`.
  - `an_owed_bubble_comes_with_the_server`: 2 with `serving = false` → nothing; `serving()` → `Bubble`; 2 then 4 then `serving()` → nothing.
  - `the_title_follows_the_link`: `bubble(true).summary == "Wi-Fi login needed"`, `bubble(false).summary == "Network login needed"`, body, `expire_ms == 0`, tag `portal`, urgency Normal, action `default`/`Open`.
  - `a_click_opens_the_url`: `clicked(id)` → `["xdg-open", "http://check.example/test"]`; a configured `["firefox", "--new-window"]` gives `["firefox", "--new-window", <url>]`; with `uri: None` the URL is `FALLBACK_URL`.
  - `a_click_after_the_episode_spawns_nothing` (Review Focus 2): 2, bubble given, 4, then `clicked(id)` → `None`; an unknown id → `None`.
  - `a_link_change_inside_an_episode_gives_no_second_bubble` (Review Focus 3): `online(Wifi, 2)` then `online(Ethernet, 2)` → one bubble.
  - `empty_portal_gives_nothing`: `portal = []` → no order on any input, `login() == None`.
  - `login_only_in_portal_state`.
  - `config/tests.rs`: absent → `["xdg-open"]`; `[]` accepted; `[" "]` and a NUL give the two errors; an unknown key under `[network]` refused.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon portal config | tail` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS. Mutate: re-arm on 3; re-arm on 0; drop the `serving` check → red; restore.
- [ ] **Step 5:** Commit `feat(portal): the [network] table and the portal machine`.

### Task 7: The portal wired

**Files:**
- Create: `src/features/portal/app.rs`, `crates/alpheus-daemon/tests/guardrails_network.rs`
- Modify: `src/wayland.rs` (field `pub(crate) portal: crate::features::portal::PortalApp`, built in `App::new`), `src/startup.rs` (`on_bar_message` calls `self.portal_feed(&m)` after `self.auto_feed(&m)`), `src/notify/bubbles_surface.rs` (`notify_activate` calls `self.portal.clicked(id, &*self.exec)` after `shutdown_notice_clicked`), `src/notify/app.rs` (`notify_view`'s serving edge calls `self.portal_feed(&Msg::Notifications(view))`), `tests/ratchets.rs` (`APP_FIELDS` 74)

**Interfaces:**
- Consumes: Task 6's `Portal`.
- Produces in `app.rs`:
  - `pub(crate) struct PortalApp { machine: Portal }` with `pub(crate) fn new(config: &BarConfig) -> PortalApp`, `pub(crate) fn clicked(&mut self, id: u32, exec: &dyn Executor)`, `pub(crate) fn open(&self, exec: &dyn Executor)` (both spawn `login`/`clicked`'s argv through `exec.spawn` and log `portal: open` or `portal: open could not start ({})` with `crate::log::exec_word`).
  - `impl App { pub(crate) fn portal_feed(&mut self, m: &Msg) }`: `Msg::Network` → `machine.net`, `Msg::Notifications(v)` with `v.serving` → `machine.serving()`; each `Bubble` through `notify_act(|s| s.act(|c| { id = c.notify(bubble(wifi), ..); c.take_effects() }))` then `bubble_given(id)` (id 0 = dropped by a rule: nothing kept); each `Close(id)` through `c.close(id, CloseReason::Closed, now)`.

- [ ] **Step 1:** Free one App method first, in its own commit `refactor(<scope>): move <method> onto <object>`: an `impl App` method that touches at most two objects moves onto its object; lower `APP_METHODS` by one; `--test ratchets` → PASS.
- [ ] **Step 2: Write the failing tests:**
  - `features/portal/app.rs` tests, with `FakeExecutor`: `a_click_spawns_the_argv_and_the_url` (exact command line), `nothing_spawns_on_the_edge` (`calls()` empty after a 2), `an_opener_that_cannot_start_logs_one_word` (`spawn` answers `NotFound`: one call, no panic).
  - `guardrails_network.rs`, built as `guardrails_auto.rs`: `portal_and_share_logs_carry_no_private_value` (every `log(` of `features/portal/` and `features/wifi/share.rs` is a fixed string or formats only `exec_word(`; a line naming `uri`, `url`, `argv`, `ssid` or `uuid` fails), with a `a_leaking_line_would_be_seen` self-test.
  - Ratchet: `APP_FIELDS` 74, `APP_METHODS` back at its value.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `nix develop -c cargo test -q -p alpheus-daemon portal | tail`, `--test guardrails_network --test ratchets --test guardrails` → PASS; the headless suite at `nice -n 19` stays green. Mutate: call `machine.net` with `serving = true` always; log the URL → red; restore.
- [ ] **Step 5:** Commit `feat(portal): one bubble per portal, opened by its click`.

### Task 8: `Log in…` and the re-check in the Wi-Fi detail

**Files:**
- Modify: `src/quick/mod.rs` (`Live` gains `pub login: bool, pub recheck: bool`, set in `live_with` from `bar.network` and `bar.config.network.portal`; `QuickAction` gains `PortalLogin` and `RunEach(Vec<(Vec<String>, String)>)`; `Quick`'s fit passes them to `wifi.fit`), `src/features/wifi/{mod,attempt}.rs` (`Line::PortalLogin`, `Pick::Login`; `Wifi` keeps `login` and `recheck` from `fit`; `open_detail` gives `RunEach([rescan?, check?])` or `Run`/`Redraw` as today when the check is not due), `src/quick/app.rs` (`quick_action`: `PortalLogin` → `self.portal.open(&*self.exec)` then close the panel; `RunEach` spawns each like `Run`), `tests/guardrails_quick.rs` (record `RunEach`; allow `nmcli networking connectivity check`; `expected` gains it; a `Live` with `login: true, recheck: true` exercised)

**Interfaces:**
- Produces: `Wifi::fit(&mut self, config: &QuickConfig, login: bool, recheck: bool)`; `QuickAction::PortalLogin`; `QuickAction::RunEach(Vec<(Vec<String>, String)>)` (argv, what: each spawned as `Run` is, then a repaint).
- Lines: `… networks, Separator, [Log in…], [More…]`; the separator once when either row shows.

- [ ] **Step 1: Write the failing tests** (`features/wifi/tests.rs`):
  - `log_in_row_only_in_portal_state`: `login: true` → `Line::PortalLogin` above `Line::WifiMore`; `false` → none.
  - `enter_and_click_on_log_in_give_portal_login`.
  - `log_in_row_shows_with_the_radio_off` (Review Focus 1): radio off (`OFF_NOTE`), `login: true` → the row is there and Enter on it gives `PortalLogin`.
  - `the_detail_rechecks_once_in_portal_or_limited`: `recheck: true`, radio on → `RunEach([nmcli device wifi rescan, nmcli networking connectivity check])`; radio off → `RunEach([check])`; `recheck: false` → today's actions; a key or a press inside the open detail never gives the check.
  - `quick/tests.rs` (or `features/wifi/tests.rs` if `quick/tests.rs` would pass 1 500): `live_with` sets `login` only for `Reach::Portal` with a non-empty `[network] portal`, `recheck` for `Portal` and `Limited`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** `nix develop -c cargo test -q -p alpheus-daemon wifi quick | tail`, `--test guardrails_quick --test guardrails` → PASS. Mutate: show the row on `Limited`; give the check on every key → red; restore.
- [ ] **Step 5:** Commit `feat(portal): Log in… and the connectivity re-check in the Wi-Fi detail`.

---

## Lot 3: the card's picture and `alpheus-wifi-qr`

### Task 9: `alpheus-card` draws a picture and hears a click

**Files:**
- Create: `crates/alpheus-card/src/picture.rs` (+ `picture/tests.rs`)
- Modify: `crates/alpheus-card/src/{lib,card,draw,shell}.rs` and their tests

**Interfaces:**
- Produces in `picture.rs`:
  - `pub struct Picture { size: u16, dark: Vec<u8> }` (no `Debug`); `pub fn new(size: u16, dark: impl Iterator<Item = bool>) -> Option<Picture>` (`None` unless exactly `size²` modules); `pub fn size(&self) -> u16`; `pub fn dark(&self, x: u16, y: u16) -> bool`; `Drop` wipes `dark` with `secret::wipe_bytes`.
  - `pub const QUIET: u16 = 4; pub const MIN_MODULE_PX: u32 = 3;`
  - `pub fn module_px(room_px: u32, size: u16) -> u32`: `max(MIN_MODULE_PX, room_px / (size + 2*QUIET))`.
- Produces in `card.rs`:
  - `Body::Picture(PictureView<'a>)`, `pub struct PictureView<'a> { pub picture: Option<&'a Picture>, pub pairs: &'a [(&'a str, &'a str)] }`
  - `rows()` for a picture body: title; the pairs (`label` padded to the widest label + 2, the value hard-wrapped by display width onto as many rows as it needs, continuation rows indented to the value's column, never `…`); the message (wrapped as today); keys. No users, no notice row.
  - `pub fn picture_after(view: &View) -> Option<usize>`: `Some(0)` (under the title) when the body holds a picture.
- Produces in `draw.rs`: `card_size(fonts, rows, picture: Option<u16>, scale) -> (u32, u32)` (the height grows by the tile, `ceil(module_px × (size + 8) / scale)` logical px; the width grows when `room / (size + 8) < 3`, to `3 × (size + 8)` physical px of room); `paint(.., picture: Option<(&Picture, usize)>, ..)` draws the tile (white `Rgb(255,255,255)`, modules `Rgb(0,0,0)`, filled rectangles, centred) after row `at`, the rows below moved down by the tile's height.
- Produces in `shell.rs`: `BodyKind::Picture`; `action_of(Picture, Enter) = Submit`, `Escape` and `Text('q')` = `Cancel`, else `None`. `Driver` gains `fn clicks(&self) -> bool { false }` and `fn click(&mut self) -> Next { Next::Stay }`; the shell binds the seat's pointer only when `driver.clicks()`, and a button press on the card or a scrim calls `driver.click()`. The rows built for a draw have their span texts wiped (`wipe_bytes`) once painted.

- [ ] **Step 1: Write the failing tests:**
  - `module_px_is_an_integer_floor_with_a_floor_of_three`: `module_px(400, 41) == 8`, `module_px(100, 41) == 3`.
  - `the_quiet_zone_is_white_on_every_side`: paint a 21-module picture with every module dark, under the dark theme's roles; the 4-module band round it is pure white, every module the same integer size, the corners black.
  - `black_and_white_under_a_dark_theme`: no theme colour inside the tile.
  - `modules_are_whole_physical_pixels_at_scale_2` (Review Focus 5): at scale 2, module edges fall on whole physical pixels and the tile is computed on the physical room.
  - `the_card_widens_for_a_large_code`: a 177-module picture at scale 1 gives a width whose room holds `3 × 185` px.
  - `a_wide_password_wraps_by_width_never_cut` (Review Focus 4): a 40-character CJK value under `Password` gives rows of at most the inner width each, their concatenation the value, no `…`.
  - `picture_rows_order`: title, pairs, message, keys; `picture_after == Some(0)`; no picture → `None`.
  - `picture_keys`: Enter → `Submit`, Esc and `q` → `Cancel`, `a` → `None`.
  - `a_driver_without_clicks_binds_no_pointer` (the polkit card unchanged): a `Driver` that does not override `clicks` reports `false`.
  - The existing card tests (field and confirm cards) stay green unchanged.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-card | tail` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run, plus `-p alpheus-polkit-prompt -p alpheus-keyring-prompt -p alpheus-pinentry` → PASS. Mutate: quiet zone 3; round the module size; drop the wipe → red; restore.
- [ ] **Step 5:** Commit `feat(card): a picture body and an opt-in click`.

### Task 10: The crate, its profile reading and its payload

**Files:**
- Create: `crates/alpheus-wifi-qr/Cargo.toml` (`[[bin]] alpheus-wifi-qr`; dependencies `alpheus-common`, `alpheus-card`, `smithay-client-toolkit`, `libc`; `[lints] workspace = true`), `src/lib.rs`, `src/payload.rs` (+ `payload/tests.rs`)
- Modify: root `Cargo.toml` (`members` gains `crates/alpheus-wifi-qr`)

**Interfaces:**
- Produces in `payload.rs`:
  - `pub enum KeyMgmt { None, Wep, Wpa }` and `pub enum Refusal { NotConnected, Enterprise, EnhancedOpen, NotStored, BadName, NoSecret }` with `pub fn message(self) -> &'static str` (the six texts of Global Constraints; `NoSecret` is `Could not read the password`).
  - `pub struct Profile { pub ssid: String, pub hidden: bool, pub kind: KeyMgmt }` (no `Debug`).
  - `pub fn unescape_terse(line: &str) -> String`: undoes nmcli's `\:` and `\\`.
  - `pub fn active_wifi(stdout: &[u8]) -> Option<String>`: the uuid of the first `802-11-wireless` line of `UUID,TYPE`, checked with `valid_uuid`.
  - `pub fn profile(stdout: &[u8]) -> Result<Profile, Refusal>`: the six lines of step 3 (ssid, hidden, key-mgmt, psk-flags, wep-key-flags, wep-tx-keyidx); flags parsed from their leading integer; bit 1 or 2 of the flag that applies → `NotStored`; the `key-mgmt` table → `Enterprise`, `EnhancedOpen`; an SSID not UTF-8 (nmcli prints it as given) or holding a control character → `BadName`.
  - `pub fn secret_field(kind: KeyMgmt, wep_key: u8) -> Option<&'static str>`: `None` → `None`, `Wep` → `802-11-wireless-security.wep-key<wep_key>` (0 to 3), `Wpa` → `802-11-wireless-security.psk`.
  - `pub fn payload(p: &Profile, secret: Option<&Secret>) -> Result<Box<Secret>, Refusal>`: the escaped `WIFI:` string pushed into a new `Secret`; a secured kind with no or an empty secret → `NoSecret`.
- Left to this task (spec "Left to the builder"): nmcli's `-g` output format for several fields of one connection (one line each, `:` and `\` escaped) is read from nmcli's source, and the fixtures follow it; record what was found in the file's header.

- [ ] **Step 1: Write the failing tests** (anonymised SSIDs):
  - `escapes_each_special_character`: an SSID `a\b"c:d;e,f` and a password `p;w,d:"x\` → `WIFI:S:a\\b\"c\:d\;e\,f;T:WPA;P:p\;w\,d\:\"x\\;;`.
  - `key_mgmt_table`: `sae`, `wpa-psk`, `wpa-none` → `T:WPA`; no security → `T:nopass` and no `P:`; `none` → `T:WEP`; `H:true;` only when hidden.
  - `refusals`: `owe` → `EnhancedOpen`; `wpa-eap`, `wpa-eap-suite-b-192`, `ieee8021x`, `foo` → `Enterprise`; psk-flags `1 (agent-owned)` and `2 (not saved)` → `NotStored`, `0 (none)` → ok; wep-key-flags for WEP likewise; an SSID with `\u{7}` → `BadName`.
  - `an_empty_secret_is_no_code`: `Wpa` with an empty `Secret` → `Err(NoSecret)`.
  - `an_ssid_holding_a_colon_is_unescaped`: the fixture line `Caf\:e-Test` → `Caf:e-Test`.
  - `active_wifi_picks_the_first_wireless_line` and refuses an invalid uuid.
  - Each refusal's message text, exactly.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-wifi-qr | tail` → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate: drop the `,` escape; treat flag 2 as stored → red; restore.
- [ ] **Step 5:** Commit `feat(wifi-qr): the profile reading and the QR payload`.

### Task 11: The nmcli steps and the encoder

**Files:**
- Create: `crates/alpheus-wifi-qr/src/nm.rs` (+ tests), `src/code.rs` (+ tests), `tests/fixtures/qr-medium.txt` (the matrix)
- Modify: root `Cargo.toml` (`[workspace.dependencies] qrcodegen = "1.8"` with its comment: why, alpheus-wifi-qr only, `docs/decisions.md`), the crate's `Cargo.toml`, `Cargo.lock`, `crates/alpheus-common/tests/boundaries.rs`

**Interfaces:**
- Produces in `nm.rs`:
  - `pub const SECRET_LIMITS: CaptureLimits = CaptureLimits { deadline: 60 s, max_bytes: 128, max_lines: 1 }`; the profile reads use `deadline: 10 s` (my call), small caps.
  - `pub enum Read { Code { profile: Profile, payload: Box<Secret>, secret: Option<Box<Secret>> }, Refused(Refusal) }`
  - `pub fn read(exec: &dyn Executor, uuid: Option<&str>) -> Read`: steps 2 to 4 of the spec, in order, through `exec.capture`; the secret's `Captured.stdout` wiped with `wipe_bytes` right after its bytes were pushed into the `Secret` (and on every error path); a `Capped`, `TimedOut`, non-zero exit or empty line → `NoSecret`.
- Produces in `code.rs`: `pub fn encode(payload: &Secret) -> Option<Picture>`: `QrCode::encode_segments_advanced(&[QrSegment::make_bytes(bytes)], QrCodeEcc::Medium, Version::MIN, Version::MAX, None, false)`, copied into `alpheus_card::picture::Picture`.
- Note for the feature page: `qrcodegen` keeps its own unwiped copies of the payload while encoding; the process is undumpable and ends when the card closes.

- [ ] **Step 1: Write the failing tests:**
  - `nm.rs`, `FakeExecutor`: `the_exact_lines_in_order` (no `--uuid`: `nmcli -g UUID,TYPE connection show --active`, then the five-field line, then `nmcli -s -g 802-11-wireless-security.psk connection show uuid <u>`); `no_secret_line_for_a_refused_network_or_flags_1_or_2`; `no_secret_line_for_an_open_network`; `the_secret_is_never_an_argument` (no call holds the fake password); `secret_limits_are_one_line_128_bytes_60_s` (`capture_limits()`); `a_capped_secret_is_could_not_read`; `a_failed_nmcli_is_could_not_read`; `no_wireless_line_is_not_connected`; `an_invalid_uuid_reads_nothing` (`--uuid -x` → `Refused`, `calls()` empty).
  - `code.rs`: `encodes_like_qrencode`: the payload `WIFI:S:Maison-Test;T:WPA;P:fake-pass-1234;;` gives the matrix of `tests/fixtures/qr-medium.txt`, made once with `nix shell nixpkgs#qrencode -c qrencode -l M -8 -t ASCII` (the command in the fixture's first line). If the two differ by mask alone, stop: report BLOCKED with both matrices, never loosen the test.
  - `boundaries.rs`: `qrcodegen_stays_in_the_wifi_qr_program` (every other member's closure is free of it, and `alpheus-wifi-qr` carries it); `the_wifi_qr_program_carries_no_bus_nor_daemon` (`dbus`, `zbus`, `alpheus-daemon`, `ratatui` absent).
- [ ] **Step 2:** Run `-p alpheus-wifi-qr -p alpheus-common --test boundaries` → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate: skip the wipe; read the secret before the flags check; boost on → red; restore.
- [ ] **Step 5:** Commit `feat(wifi-qr): read the secret through nmcli and encode the code`.

### Task 12: The program, its card and its guardrails

**Files:**
- Create: `crates/alpheus-wifi-qr/src/main.rs`, `src/app.rs` (+ tests), `crates/alpheus-daemon/tests/guardrails_wifi_qr.rs`
- Modify: `crates/alpheus-daemon/Cargo.toml` (dev-dependency `alpheus-wifi-qr`, only if the guardrail or headless test needs its constants)

**Interfaces:**
- Produces in `app.rs`:
  - `pub const CLOSE_AFTER: Duration = Duration::from_secs(120);`, `pub const NAMESPACE: &str = "alpheus-wifi-qr";`, `pub const KEYS: &str = "Esc close";`
  - `pub fn parse_args(args: impl Iterator<Item = OsString>) -> Result<Option<String>, ()>`: nothing, or `--uuid <u>` with `valid_uuid(u)`; anything else `Err`.
  - `pub struct Qr` (the `Driver`): `view` gives title `Wi-Fi QR code`, `Body::Picture`, pairs `[("Network", ssid), ("Password", password)]` (`[("Network", ssid)]` plus the message `Open network, no password` when open), a refusal as the message alone; `action`: `Submit` or `Cancel` → `Next::Exit(0)`; `clicks` → `true`; `click` → `Exit(0)`; `pub fn expired(&mut self) -> Next` → `Exit(0)`.
  - `pub fn run(exec: &dyn Executor, uuid: Option<String>) -> i32`: `nm::read`, encode, logs `shown`/`refused`/`no secret`/`nmcli failed`, `shell::connect`, then the turn exactly as `alpheus-polkit-prompt/src/app.rs::run` (`ask_turn` → `Now` or `Later`), and on `begin`: `show()` and one `calloop::timer::Timer::from_duration(CLOSE_AFTER)` whose callback applies `expired()`.
- `main.rs`: `alpheus_card::log::set_program("alpheus-wifi-qr")`, `install_panic_hook`, `alpheus_card::harden::harden()`, `RAYON_NUM_THREADS=1` (as the polkit prompt), `parse_args` (an `Err` logs `bad arguments` and exits 2), `run(&SystemExecutor::new(..), uuid)`.

- [ ] **Step 1: Write the failing tests:**
  - `app.rs`: `parse_args_takes_only_a_valid_uuid`; `the_view_of_a_code`, `the_view_of_an_open_network`, `the_view_of_a_refusal` (no picture); `every_way_out_exits` (Enter, Esc, `q`, click, `expired()` → `Exit(0)`); `close_after_is_two_minutes`.
  - `guardrails_wifi_qr.rs` (as `guardrails_keyring.rs`, over `alpheus-wifi-qr` and `alpheus-card`): `harden_comes_first_in_main` (before `parse_args`, `read`, any `capture`); `logs_are_fixed_words` (+ its bite self-test); `nothing_that_holds_the_secret_derives_debug` (`Profile`, `Read`, `Picture`, `Qr` carry no `Debug`; no `{:?}` naming `secret`, `payload`, `password`); `the_capture_buffer_is_wiped` (`nm.rs`: `wipe_bytes(` on the captured stdout after the push, on each path); `the_turn_is_asked_after_the_secret` (`ask_turn(` follows `nm::read(` in `run`); `the_close_timer_is_armed_once` (one `Timer::from_duration(CLOSE_AFTER)`).
  - The daemon's `d_bus_is_confined_to_sources_and_read_only` and `only_the_runners_capture_and_never_through_a_shell` pass unchanged (no edit to them).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** `nix develop -c cargo test -q -p alpheus-wifi-qr -p alpheus-card | tail`, `-p alpheus-daemon --test guardrails_wifi_qr --test guardrails` → PASS. Mutate: `harden()` after `parse_args`; `ask_turn` before `read`; a `{:?}` of the profile → red; restore.
- [ ] **Step 5:** Commit `feat(wifi-qr): the card program`.

---

## Lot 4: the daemon's entry points and the packaging

### Task 13: The `share` tag in the Wi-Fi detail

**Files:**
- Create: `src/features/wifi/share.rs` (with its inline tests)
- Modify: `src/features/wifi/{mod,rows}.rs` (`Wifi` gains `pub share: Option<PathBuf>`; the connected row's tag; `s`; `press` gains `x: u16`), `src/quick/keys.rs` (passes the column), `src/quick/app.rs` (at the panel's open, `q.wifi.share = share::qr_program(std::env::current_exe(), Path::is_file)`: the one stat), `tests/guardrails_quick.rs`, `tests/guardrails_network.rs` (names `share.rs`), `tests/guardrails.rs` lists (`share.rs` joins the quick-model, no-panic and `Debug` lists)

**Interfaces:**
- Produces in `share.rs`:
  - `pub const PROGRAM: &str = "alpheus-wifi-qr"; pub const SHARE_TAG: &str = "share";`
  - `pub fn qr_path(exe: io::Result<PathBuf>) -> Option<PathBuf>` (the executable's directory joined with `PROGRAM`, no stat) and `pub fn qr_program(exe: io::Result<PathBuf>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf>` (as `alpheus-polkit`'s `prompt_path`).
  - `pub fn share_argv(program: &Path, uuid: &str) -> Vec<String>`: `[<program>, "--uuid", uuid]`, `None`-free: the caller only asks for a `Kind::Connected(Some(uuid))`.
- Behaviour: on `Kind::Connected(Some(uuid))` with `share` set, the tag is `share` (`Style::MUTED`; an attempt's `…` and `failed` still win); `s` with that row picked, or a left press on the tag's columns, gives `QuickAction::RunAndClose { argv: share_argv(..), what: "wifi share" }`; a press elsewhere on the row keeps today's disconnect. Without `share`, no tag and `s` does nothing.

- [ ] **Step 1: Write the failing tests:**
  - `share.rs`: `qr_program_is_beside_the_executable` (a temporary directory; absent → `None`; a failed `current_exe` → `None`).
  - `features/wifi/tests.rs`: `the_share_tag_only_on_the_connected_row_with_the_program`; `s_on_the_connected_row_shares` (exact argv `/fake/bin/alpheus-wifi-qr --uuid 11111111-2222-4333-8444-555555555555`, `RunAndClose`); `s_elsewhere_does_nothing`; `a_click_on_the_tag_shares_and_elsewhere_disconnects`; a snapshot of the connected row reading `share`.
  - `guardrails_quick.rs`: `keys` gains `Key::Char('s')`; `fresh_wifi` sets `share = Some("/fake/bin/alpheus-wifi-qr")`; the allowlist arm `["/fake/bin/alpheus-wifi-qr", "--uuid", u] => *u == UUID_HOME`; `expected` gains that line.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** `nix develop -c cargo test -q -p alpheus-daemon wifi quick | tail`, `--test guardrails_quick --test guardrails --test guardrails_network --test ratchets` → PASS. Mutate: tag on every saved row; `s` without the program → red; restore.
- [ ] **Step 5:** Commit `feat(wifi): share the connected network as a QR code`.

### Task 14: The Tools entry

**Files:**
- Modify: `src/launcher/tools/catalog.rs` (`BuiltinAction::WifiQr`; `Context` gains `pub wifi_qr: bool`; `BUILTINS` 44 → 45 with the row below after `night_light`; `shown`: `WifiQr => c.wifi_qr`), `src/launcher/tools/app.rs` (`Commands` gains `pub wifi_qr: Option<&'a Path>`; `builtin_argv`: `WifiQr` → `[<path>]`, `Err("not installed")` when `None`; `tools_context` fills `wifi_qr` with `qr_program(..).is_some()`, the one stat of the open; `Commands` gets `qr_path(std::env::current_exe())`, no stat; `run_builtin` runs it with the spawned arms), `launcher/tools/app/tests.rs`, `catalog` tests (`the_table_is_the_specs`)
- Row: `b("wifi.qr", "Wi-Fi QR code", QUICK, "Show a code that joins this Wi-Fi", '\u{F0432}', BuiltinAction::WifiQr)` (no default letter).

- [ ] **Step 1: Write the failing tests:** `the_wifi_qr_entry_follows_the_program` (`wifi_qr: false` → hidden, `true` → shown in Quick settings, no letter); `the_wifi_qr_entry_spawns_the_program_alone` (`builtin_argv` → `Some(["/fake/bin/alpheus-wifi-qr"])`, no argument); the description is at most 40 characters (the table's test).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** `nix develop -c cargo test -q -p alpheus-daemon launcher::tools | tail` → PASS. Mutate: show it without the program → red; restore.
- [ ] **Step 5:** Commit `feat(tools): the Wi-Fi QR code entry`.

### Task 15: Packaging and the card on the harness's sway

**Files:**
- Modify: `flake.nix` (`alpheus-demon`: `crates = [ "alpheus-daemon" "alpheus-wifi-qr" ];`, `tests = [ "alpheus-daemon" "alpheus-paint" "alpheus-wifi-qr" "alpheus-card" ];`, the comment over `crates` names the daemon's two)
- Create: `crates/alpheus-daemon/tests/wifi_qr_headless.rs` (`#[ignore]`, built as `polkit_prompt_headless.rs`)

- [ ] **Step 1: Write the failing tests** (`wifi_qr_headless.rs`): the program built as a sibling (`common::polkit::build_sibling`), started in the harness (cleared environment, its own runtime directory, its own process group) with a `PATH` holding only a fake `nmcli` script that answers the fixtures (never the real one):
  - `the_card_shows_the_code_at_scale_1_and_2`: a grim capture of the card holds a white square with a black finder pattern in each of three corners, the quiet zone white, at output scale 1 and 2.
  - `escape_closes_it`: `wtype` Escape (against that sway only) → exit 0 within 5 s.
  - `a_refused_network_shows_its_message_and_no_code`.
  - Afterwards `pgrep` finds nothing of the test's.
- [ ] **Step 2:** `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test wifi_qr_headless -- --include-ignored | tail` → FAIL first (no binary path), then PASS after the build wiring.
- [ ] **Step 3:** `nix build .#alpheus-demon` → `result/bin/alpheus-wifi-qr` and `result/bin/alpheus-demon` both present (on pc-simu, Task 16's worktree, if the P16 must stay free).
- [ ] **Step 4:** Commit `build(flake): ship alpheus-wifi-qr beside the daemon, and test its card on sway`.

---

## Lot 5: measurements and docs

### Task 16: Measurements (its own agent, budget stated in its brief)

Heavy runs go to pc-simu in a remote worktree, never its main checkout: push `feat/network-extras` to the `pc-simu` remote (or `pc-simu-vpn`), `git worktree add ~/projets/alpheus/.worktrees/network-extras feat/network-extras` and `.worktrees/network-extras-base main`, each built in its own target directory. Before starting, read-only: who holds `/tmp/alpheus-memory.lock`, leftover `fake-*` or `sleep` processes, stale worktrees; report them, kill nothing not started by this agent. Every memory or headless run is `nice -n 19 flock -o /tmp/alpheus-memory.lock nix develop -c ...`. A failure that repeats only counts after three `--exact` reruns. Remove both remote worktrees at the end.

**Files:**
- Create: `crates/alpheus-daemon/tests/wifi_qr_memory.rs` (as `keyring_memory.rs`: the program in a user namespace of its own so its `smaps_rollup` stays readable; `require_release`; `PSS_MAX_KB` and `PEAK_MAX_KB` = first measurement + 25 %, rounded up to the half megabyte, the figures in the comment)
- Modify: `docs/measurements.md` (a section "Network extras (2026-12-xx)")

- [ ] **Step 1:** Write `wifi_qr_memory.rs`: `pss_while_shown_is_bounded` and `nothing_is_left_after_the_close` (the process gone, its group empty, after Escape and after a refusal).
- [ ] **Step 2:** Measure, three runs each, back to back against `main`:
  - the daemon: `--test memory` (all of it) with the default `[network]` and no portal: equal to `main` within the drift; `--test launch_memory` and `-p alpheus --test memory` unchanged;
  - the daemon's release binary size, against `main`;
  - `alpheus-wifi-qr`'s release size with the encoder, and with `code::encode` replaced by a stub in a scratch copy (never committed): the encoder's own cost;
  - `wifi_qr_memory.rs`: PSS and peak while shown.
- [ ] **Step 3:** Record the table and the method in `docs/measurements.md`; commit `test(wifi-qr): the card's memory, and the network extras' measurements`.

### Task 17: Docs

**Files:**
- Create: `docs/features/network.md` (what, use, the refusals, the NixOS paragraph with the `[connectivity] uri` setting, the polkit question, the rules its tests enforce, cost)
- Modify: `docs/features/README.md`, `bar.md` (the tooltip's `login needed`), `quick-settings.md` (`share`, `s`, `Log in…`, the re-check), `tools-menu.md` (the entry), `docs/configuration.md` (`[network] portal`, checked against `config.rs`), `docs/cli.md` (`alpheus-wifi-qr [--uuid <uuid>]`), `docs/decisions.md` (three entries: "The Wi-Fi QR code is a program of its own", "The QR encoder is a crate, not a copy" with the measured size, "A portal opens only on a click, over http"), `docs/ARCHITECTURE.md` (the crate table gains `alpheus-wifi-qr`, "twelve" → "thirteen"; the Portal row; the Wi-Fi row's files), `AGENTS.md` (crate list), `CHANGELOG.md` (Unreleased), `crates/alpheus-daemon/src/sources/dbus/wifi.rs` header (secrets are never asked for here; the QR card reads one through nmcli, `docs/features/network.md`)

- [ ] **Step 1:** Read NixOS's NetworkManager polkit rules (nixpkgs' module, not a real `nmcli`) to answer whether an active local user reads a system profile's secret without a prompt; write the answer in the feature page.
- [ ] **Step 2:** Write the pages. `nix develop -c cargo test -q -p alpheus-daemon --test wiki | tail` (the wiki's `bar.toml` examples still load) → PASS.
- [ ] **Step 3:** The full set: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items`, `nix flake check` → green (on pc-simu).
- [ ] **Step 4:** Commit `docs(network): the network extras' page, decisions and configuration`.

---

## Notes for the owner (not tasks: nothing here edits his configuration)

- **Portal detection on the three machines** needs, in `nixos-config`:

  ```nix
  networking.networkmanager.settings.connectivity = {
    uri = "http://nmcheck.gnome.org/check_network_status.txt";  # its body is NM's default response
    interval = 300;                                              # seconds, NM's default
  };
  ```

  Each check tells the host the machine's public address every 5 minutes and on each new connection; Fedora's `http://fedoraproject.org/static/hotspot.txt` (with `response = "OK"`) works the same. Which host, if any, is his choice. Without it NetworkManager never reports a portal, and the feature stays silent.
- **The real trial is his:** the QR card on a real profile (whether NetworkManager asks polkit for the secret on his machines, Task 17 Step 1 gives the reading), a phone scanning it, and a real portal.

## Progress notes

- **QR mask (Task 11, decided by the orchestrator, 2026-12-15).** qrcodegen picks mask 2 by its
  penalty, qrencode mask 7; with the mask forced to 7 the matrices have 0 differing modules. The
  standard leaves the mask to the encoder, so production keeps qrcodegen's automatic mask.
  `encodes_like_qrencode` forces mask 7 (`encode_with`, a private path `encode` calls with `None`)
  and compares the whole matrix; `the_automatic_mask_only_differs_by_the_mask` checks the automatic
  code has the same size and differs only where the two mask patterns differ or in the format bits.
  Version, error correction, data placement and format stay pinned: nothing was loosened.
- **nmcli's terse output (Task 11), read from NetworkManager's `src/nmcli` (utils.c, nmcli.c,
  connections.c, settings.c).** A `:` or `\` in a value is escaped with `\`, nothing else. `-g`
  keeps `connection show` tabular, each requested `setting.property` is its own line, and a
  setting the profile lacks prints nothing: an open network gives two lines, not five.
- **Task 12:** `PictureView.pairs` became `&[(&'static str, String)]` (a driver cannot lend slices
  of strings it builds); `alpheus-wifi-qr` got its crate entries and a short `docs/features/network.md`
  so the durability tests are green before Task 17, which extends the page.
