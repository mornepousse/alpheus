# Settings in the control center — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot (3 to 5 tasks), one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy"); one final review of the whole branch. The measurements go to one small measurement agent with a budget (memory `anticiper-mesures-pc-simu`).

**Goal:** A tenth tab of the control center, **Settings** (key `0`), sets the everyday keys of `bar.toml` and `launcher.toml` on four pages (Bar, Launcher, Notifications, Automations); the Appearance tab gains Opacity and keeps working when `theme.toml` is read-only. Every change is validated by the daemon's own checks, saved in `$XDG_STATE_HOME/alpheus/settings.toml` (written by the daemon only), applied to the running bar at once, or by a confirmed self-restart when it starts or stops a source; each row says where its value comes from and has a Reset; each page has Reset this page and Show as TOML.

**Architecture:** The daemon owns the file. One `const` table of settable keys in `alpheus-common` (`settings::keys`) drives both sides: the daemon refuses any other key, the center draws its pages from it. New socket verbs `settings …` (bounded line bodies in `wire/settings.rs`, a `DaemonSettings` client and a fake). The daemon's new feature `features/settings/` holds the saved values (one `App` field), lays them over `bar.toml` at start one key at a time, validates a change by re-running the very checks of `bar.toml` on a candidate built from the effective configuration (`config/assemble.rs`: `Raw::from_config`, `set_key`, `finish`), writes through `state_file`, and hands the change to one apply function per page (`features/settings/apply/<page>.rs`). The launcher's keys are laid over `launcher.toml` at each read, from memory. The theme keys are laid over `theme.toml` inside the one resolver (`resolve_dir` gains a `&ThemeSaved`), for every reader. A class S change ends the loop and `execv`s `/proc/self/exe` after `shut_down`. The center's tab is a shell (page rail, generic rows from the table, text box, lists, Reset, Show as TOML, the restart confirmation) that each page lot fills.

**Tech Stack:** Rust 2024; `toml` and `serde` (already in the daemon and `alpheus-common`); `libc` (`execv`, `access`, already a dependency of the three crates); ratatui `TestBackend` snapshots; `FakeExecutor`; `alpheus_common::temp_path::TempPath`; the headless harness of `crates/alpheus-daemon/tests/common` with temporary `XDG_RUNTIME_DIR` and `XDG_STATE_HOME`. No new dependency, thread, timer, watch or poll.

**Spec:** `docs/superpowers/specs/2026-12-18-center-settings-design.md`. Its "Decisions (owner, 2026-12-18)" (D1-D6) override everything; a step marked **(Dn)** follows that answer.

**Branches:** the plan's branch `feat/center-settings` from `main` once `docs/center-settings` is merged, in `.worktrees/settings`. Each lot runs in `.worktrees/set-<lot>` on `feat/set-<lot>`, cut from `feat/center-settings` when its dependencies are merged there, and merges back by rebase. Order and parallelism in "Progress".

## Global Constraints

From the spec:

- The settings file `$XDG_STATE_HOME/alpheus/settings.toml`: written and read **by the daemon only** through `state_file` (`write_private`, `remove_private`, `read_private` with a 16 KiB cap; a link or a foreign file is `NotOurs`, ignored, one fixed log line, the file kept). Read once at start, only if it exists. Written only when a value changes, the whole file printed in the table's order; removed when its last key is reset. The only other readers are the theme's (center, cards, lock), read-only, the `[theme]` table only (Lot T).
- Only the table's keys are accepted; any other key in the file is ignored with one log line naming the key, never its value. Out of scope, file-only: commands, hooks, bindings, actions, the launcher's sources, file actions and tools, Shield's commands, the voice engines' commands, `[colors]`.
- Granularity: a scalar replaces the file's key; a list (`modules`, `resources.show`, `disk_mounts`, `osd.kinds`, `notifications.rules`, `auto.shield.trusted_wifi`, `font.fallback`) replaces the whole list; `auto.night_light` is one value; tables merge key by key.
- Precedence per key: saved, else the user's file, else the default. Tags: `saved`, `bar.toml` / `launcher.toml` / `theme.toml` (the file's value differs from the default), nothing for the default, `not applied` for a stale saved value. The hint says what Reset goes back to (`Reset: 22 from bar.toml`, `Reset: 22, the default`) and a masked file value (`bar.toml says 24`).
- Validation: the same checks and the same words as `bar.toml` / `launcher.toml` / `theme.toml`, including the cross-key ones; the user's file is never read again on a change; at start, saved values are laid over one key at a time, in the table's order, a failing key dropped alone (stays in the file, `stale`, logged once by key name).
- Classes: **L** in place, **R** a surface or reader rebuilt in place, **S** the daemon restarts itself after a confirmation when the change starts or stops a source (`needs` differ) **(D2)**: same pid, `shut_down` first, histories cleared, an open launcher closed.
- Center: tab `Settings`, slug `settings` (aliases `prefs`, `preferences`), key `0`, four pages **(D1)**; Opacity on Appearance, shown under `ghost` only; `Shift+↑`/`Shift+↓` moves a row of an ordered list, written in `docs/keys.md` **(D4)**; rules added by picking the app from the notification history, newest first, `Other…` opening the text box **(D5)**; `Show as TOML` per page, read-only, in the file's own words **(D6)**; theme, mode, style (and `module_colors`) go to the settings file when `theme.toml` cannot be written, same precedence **(D3)**.
- The tab reads `settings` when shown and after each change, never on a period (`refresh: None`). Without the daemon: `backends::daemon::NOT_RUNNING`'s line and nothing else; an older daemon: `OLDER`.
- Log lines are fixed words, at most a count or a key name: `settings: {n} saved settings in use`, `settings: a saved setting was not applied: {key}`, `settings: unknown key ignored: {key}`, `settings: file not ours`, `settings: not saved ({kind:?})`, `settings: restarting`, `settings: restart failed ({kind:?})`. Never a value, an app name, a path, a format string, a font name, an SSID.

The plan's own:

- **Ratchets.** `App` gains exactly one field, `settings: crate::features::settings::SettingsApp` (`APP_FIELDS` 53 → 54, in Lot F1's commit, reason in the commit body), and no method (`APP_METHODS` stays 530; the verbs are free functions `fn(&mut App, &SettingsVerb) -> Reply`, the `voice::request` precedent). No function over 60 lines (`tests/ratchets/long_functions.rs`). No production file over 800 lines (`tests/size_ceiling.rs`): `config.rs` (763) and `startup.rs` (780) make room first (Lot F1, moves), `alpheus-center/src/ui/appearance.rs` (755) before Lot T grows it, `app/mod.rs` (744) takes one dispatch arm per lot at most.
- **A move is its own commit** and changes nothing else; a moved file is renamed in every guardrail list that named it, in the same commit.
- **Guardrails are never loosened.** New guards go in `crates/alpheus-daemon/tests/guardrails_settings.rs` (daemon) and `crates/alpheus-center/tests/guardrails.rs` (one `ops` entry per new `Op`).
- **Never a real session tool, bus or daemon.** `FakeExecutor`, `FakeSettings`, temporary `XDG_STATE_HOME`/`XDG_CONFIG_HOME`; the restart only in the headless harness, `pgrep` after; never the owner's `bar.toml`, `theme.toml` or daemon.
- **Fixtures are anonymised:** apps `Fictional Chat`, `Example Mail`; SSIDs `home-5g`, `cafe-guest`; fonts `Example Sans`; paths under the test's `TempPath`.
- **Tests first**, red for the right reason, then mutated once (the mutation is named in the step), red, restored (`CONTRIBUTING.md`).
- One logical change per commit, `type(scope): …`, body says why. Stage by name, read `git diff --cached`. Every commit ends with, after a blank line:
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
  `Claude-Session: https://claude.ai/code/session_01CeSMKfiqsLPmD3wrStEErL`
- Never on `main`, never `flake.lock`. Each lot runs, before its review: `nix develop -c cargo fmt --all --check`, `nix develop -c cargo clippy --workspace --all-targets -- -D warnings`, `nix develop -c cargo test --workspace -q | tail`, `RUSTDOCFLAGS="-D warnings" nix develop -c cargo doc --workspace --no-deps --document-private-items`; the heavy suites only where a task says so, at `nice -n 19`, `pgrep` after.
- Docs are Lot Z's, except a module header or a doc comment that a task's code needs.

## Review Focus

Failure modes the spec leaves open, each pinned by a test in the task that owns it:

1. **A saved value that masks a later home-manager switch.** After a rebuild changes `height` in `bar.toml`, the saved `height` still wins; the row must say `bar.toml says <n>` and Reset must land on the new file value read at start, not the one of the first set (`reset_goes_back_to_the_file_value_read_at_this_start`, Task 7).
2. **Idempotence of the checks.** The candidate is built from the effective configuration, already checked once; a check that transforms (`battery.checked`, `auto.checked`, `voice.checked`, the trimmed rule apps, `resolve_shield`) applied twice must give the same configuration, or every set would drift (`finish_of_from_config_is_the_identity`, Task 6, over the default and a full fixture with `[shield]`, `[voice]`, rules and `[auto]`).
3. **A restart that loops or leaks.** A class S set writes the file **before** the restart; the restarted daemon must read it, apply it and not restart again; no descriptor of the old image may survive (the lock taken again, the socket rebound, no `pgrep` leftover) (`a_restart_applies_the_saved_modules_once_with_the_same_pid`, Task 9).
4. **A stale reply in the center.** The tab's rows come from one `settings` reply; a second set sent before the first's re-read must be built from the row's current value, not the reply's (a slider held on `→`): each step sends the value the row shows, and the re-read never moves the selection (`steps_held_on_a_slider_send_consecutive_values`, Task 12).
5. **Appearance on a link that becomes writable, or the reverse.** The decision is taken at open and checked again at the write; a `PermissionDenied` or `ReadOnlyFilesystem` write falls back, any other error stays an error, and a writable write resets the saved keys it covers, so no saved value masks what the user just chose (`a_write_refused_by_the_filesystem_falls_back_to_the_settings`, `a_writable_theme_toml_wins_over_a_saved_key`, Task T3).
6. **The rules picker and the matcher.** The name picked from the history must match the next notification of that app (case and trim as the matcher compares), or the rule is silently dead (`a_picked_app_matches_its_next_notification`, Task N3).
7. **A launcher read that bypasses the overlay.** One `LauncherConfig::load` left in `center/app.rs` or `wallpaper/app.rs` ignores the saved values on that path (guardrail `launcher_config_is_loaded_only_through_the_overlay`, Task 10).

## Settled in this plan (gaps of the spec)

Technical calls, named so the reviewer checks them:

- **Validation:** refactor, not a kept start text. `config.rs`'s `raw!`, `Raw` and the tail of `from_text` move to `config/assemble.rs`; `finish(raw) -> Result<BarConfig, String>` runs every check and builds the config; `from_text` = `Raw::from_table` + `finish`. A candidate is `Raw::from_config(&effective)` + `set_key(path, value)` + `finish`. Nothing of `bar.toml`'s text is kept; the base configuration (for `file` origins and Reset) is held only once something is saved (`Option<Box<BarConfig>>`, cloned at the first set).
- **Values on the wire** are one-line TOML (`toml::Value` printed inline); the key's own type parses them (`set_key` deserialises into the field's type with the same `read` as the file, so a type error has the file's words).
- **Verbs:** `Request::Settings(SettingsVerb)`, one route; replies `Reply::Settings(String)` (bodies) and `Reply::Restart(String)` (the reason phrase of a class S check). Body cap 32 KiB, line cap `wire::MAX_LINE`.
- **The restart:** `startup::run` returns `Ending { Exit(i32), Restart }`; `main` calls `startup::stop::exec_self()` on `Restart`, after `run` has returned (the lock file and the socket dropped, `shut_down` done). `exec_self` unblocks the signals `block_signals` blocked, then `execv("/proc/self/exe", argv)`; on failure it logs `settings: restart failed ({kind:?})` and exits 1.
- **`--page`:** `alpheus --tab settings --page notifications` travels as `tab = "settings/notifications"` in `CenterAsk` (no new wire field); the center splits on `/`; an unknown page opens the first.
- **Theme readers:** `resolve_dir(dir, saved: &ThemeSaved, portal)`; `ThemeSaved::read(state_dir)` (capped, `O_NOFOLLOW`, `[theme]` only) for the center, the cards and the lock; the daemon passes what it holds.
- **Appearance's decision:** `libc::access(target, W_OK)` on the canonical target (or the directory when absent): no open, so no inotify event; the write keeps its own fallback.
- **`module_colors`** follows theme, mode and style to the settings file: the same Enter writes it.
- **Show as TOML on Appearance** too, when a theme key is saved, in `theme.toml`'s words.

---

## Progress

- [x] **Lot F0** — common: the key table, the verbs, the bodies, the client (Tasks 1-4). Alone, first. *Medium.*
- [x] **Lot F1** — daemon foundation, part 1: room, one validator, the file and the start overlay (Tasks 5-7). After F0; **parallel with F2**. *Large.*
- [x] **Lot F1b** — daemon foundation, part 2: the verbs and the restart decision, the self-restart, the launcher overlay (Tasks 8-10). After F1, in the same worktree (`.worktrees/set-f1`), a fresh implementer; **parallel with F2**. *Large.*
- [x] **Lot F2** — center foundation: the tab shell, rows, text box and lists, Reset, Show as TOML, restart confirmation (Tasks 11-14). After F0; **parallel with F1 and F1b**; merges after F1b. *Large.*
- [x] **Lot B** — the Bar page (Tasks B1-B4). After F1b + F2; parallel with L, N, A, T. *Large.*
- [x] **Lot L** — the Launcher page (Tasks L1-L3). After F1b + F2; parallel. *Small.*
- [x] **Lot N** — the Notifications page and the OSD (Tasks N1-N4). After F1b + F2; parallel. *Medium.*
- [x] **Lot A** — the Automations page (Tasks A1-A4). After F1b + F2; parallel. *Medium.*
- [x] **Lot T** — the theme keys and Appearance (Tasks T1-T4). After F1b + F2; parallel. *Medium.*
- [x] **Lot Z** — docs, measurements (Tasks Z1-Z3 done; Z4 final review is the orchestrator's). After all; on `feat/center-settings`. *Medium.*

Merge order of the page lots: **L, N, A, B, T** (B after N and A: the three use `restarts()`; the later rebase keeps every arm).

## Files owned by each lot

| Lot | Owns |
|---|---|
| F0 | `alpheus-common/src/settings/{mod,keys}.rs` (+ `keys/tests.rs`), `wire/settings.rs` (+ `tests.rs`), `launcher_ipc{.rs,/verbs.rs,/decode.rs,/tests.rs}` (the `Settings` variants), `backends/settings.rs`, `backends/mod.rs` (one field); daemon `features/launcher/socket_glue.rs` (one route) |
| F1, F1b | daemon `config.rs`, `config/assemble.rs` (new), `startup.rs`, `startup/stop.rs` (new), `main.rs`, `features/settings/{mod,file,overlay,class,app,apply}.rs` and `apply/{bar,launcher,notify,auto,theme}.rs` (stubs), `features/mod.rs`, the `App` struct (one field), `features/launcher/{host.rs,config.rs}`, `features/center/app.rs`, `features/wallpaper/app.rs` (the load call only), `tests/{ratchets.rs,guardrails_settings.rs,headless_settings.rs}` |
| F2 | center `app/tab.rs`, `app/action.rs` (`Tab::Settings`, `Action::{MoveUp,MoveDown,Reset}`), `app/item.rs` (`Item::Setting`), `app/worker.rs` (`Domain::Settings`, `Op`/`Update` arms), `app/mod.rs` (dispatch arms), `app/settings.rs` + `app/settings/{rows,edit,lists,pages}.rs` + `app/settings/pages/{bar,launcher,notifications,automations}.rs` (stubs), `ui/settings.rs` (+ snapshots), `crates/alpheus/src/mode*.rs` (`--page`), `alpheus-center/tests/guardrails.rs` |
| B | daemon `features/settings/apply/bar.rs`, the bar surfaces' resize, `Fonts` rebuild, the resources reader rebuild; center `app/settings/pages/bar.rs` |
| L | daemon `features/settings/apply/launcher.rs`, `features/wallpaper/` (backdrops on a `dir` change); center `app/settings/pages/launcher.rs` |
| N | daemon `features/settings/apply/notify.rs`, `features/notify/` (history trim, re-layout, the `apps` list), `features/osd/`; center `app/settings/pages/notifications.rs`, `app/settings/picker.rs` (new) |
| A | daemon `features/settings/apply/auto.rs`, `features/auto/`, `features/clipboard/` (late bind, drop), `features/battery/`, `features/timer/`, `features/voice/` (`max_seconds`); center `app/settings/pages/automations.rs` |
| T | `alpheus-common/src/theme/{settings.rs,saved.rs}` (new `saved.rs`), daemon `features/settings/apply/theme.rs`, `watch.rs`, `startup.rs` (`theme` call only), `alpheus-card/src/shell.rs`, `alpheus-lock/src/lib.rs`, center `theme.rs`, `theme_file.rs`, `app/appearance.rs`, `ui/appearance.rs` (+ the move out) |
| Z | `docs/**`, `CHANGELOG.md`, `README.md` |

## Shared files (parallel lots)

| File | Lots | Rule |
|---|---|---|
| center `app/mod.rs` | F2, N, T | F2 adds the Settings arms; N one arm for the picker overlay, T one for Appearance's Reset; keep both sides |
| center `app/item.rs` | F2, N | `SettingItem` variants (N: `PickApp`) |
| daemon `features/settings/class.rs` | B, N, A | each adds the rows of its keys to the table test `restart_decision_table`; the function itself is F1's |
| daemon `tests/guardrails_settings.rs` | F1, N, T | N: `apps` never logged; T: the theme reader opens with `O_NOFOLLOW` |
| `crates/alpheus-daemon/tests/size_ceiling.rs` | F1, T | only lowered |

---

## Lot F0: the key table, the verbs, the client

Worktree `.worktrees/set-f0`, branch `feat/set-f0`.

### Task 1: The table of settable keys

**Files:** Create `crates/alpheus-common/src/settings/mod.rs` (`pub mod keys;`), `settings/keys.rs`, `settings/keys/tests.rs`; modify `alpheus-common/src/lib.rs`.

**Interfaces (used by every later lot):**

```rust
pub enum Page { Bar, Launcher, Notifications, Automations, Appearance }
impl Page { pub const LISTED: [Page; 4]; pub fn slug(self) -> &'static str; pub fn from_slug(s: &str) -> Option<Page>; pub fn title(self) -> &'static str; }
pub enum File { Bar, Launcher, Theme }            // whose words; File::name() -> "bar.toml" …
pub enum Class { InPlace, Rebuild, MayRestart }   // L, R, S of the spec
pub enum Widget {
    Switch,
    Slider { min: f64, max: f64, step: f64, off: Option<f64> }, // `off`: the value that reads "off"
    Chooser(&'static [&'static str]),
    Text { max: usize },
    Path,
    Words { all: &'static [&'static str], ordered: bool },      // modules, show, kinds
    Strings { max_items: usize, max_len: usize, ordered: bool }, // disk_mounts, fallback, trusted_wifi
    Rules, NightLight,
}
pub struct Key { pub path: &'static str, pub page: Page, pub label: &'static str, pub widget: Widget, pub class: Class, pub file: File }
pub const KEYS: &[Key];                 // in the spec's table order: the file's print order too
pub fn key(path: &str) -> Option<&'static Key>;
pub fn on_page(page: Page) -> impl Iterator<Item = &'static Key>;
```

Every key of the spec's table, labels in the docs' words (`Bar height`, `Clock format`, …), `theme.opacity` and the four D3 theme keys on `Page::Appearance`. Paths are dotted (`launcher.wallpaper.dir`, `auto.shield.trusted_wifi`); the `launcher.` and `theme.` prefixes are the file's `[launcher]` and `[theme]` tables.

- [ ] **Step 1: failing tests** in `keys/tests.rs`: `every_path_is_unique_and_dotted`; `each_page_has_its_keys_in_the_spec_order` (exact path lists per page); `sliders_have_min_below_max_and_a_step_that_divides_the_range`; `slider_bounds_match_the_spec` (`height` 12..64 by 1, `font.size` 6..48 by 0.5, `osd.timeout_ms` 600..5000 by 100, `theme.opacity` 0.3..1.0 by 0.05, `voice.max_seconds` 5..300 by 5, `notifications.history` 0..200, `auto.power_saver` off or 5..50); `page_slugs_round_trip` (`settings`'s pages `bar`, `launcher`, `notifications`, `automations`); `no_out_of_scope_key` (no path ends in `command`, `commands`, `hooks`, `bindings`, `actions`, `sources`, `colors`, `tts`, `stt`).
- [ ] **Step 2:** implement; PASS. Mutate: swap `font.size`'s step to 1.0; `slider_bounds_match_the_spec` fails; restore. Commit `feat(common): the table of keys the control center can set`.

### Task 2: The verbs on the socket

**Files:** Modify `alpheus-common/src/launcher_ipc.rs`, `launcher_ipc/verbs.rs`, `launcher_ipc/decode.rs`, `launcher_ipc/tests.rs`.

**Interfaces:**

```rust
pub enum SettingsVerb {
    List,                                   // settings
    Check { key: String, value: String },   // settings check <key> <len>\n<toml>
    Set { key: String, value: String },     // settings set <key> <len>\n<toml>
    Reset(String),                          // settings reset <key>
    ResetPage(Page),                        // settings reset-page <page>
    Toml(Page),                             // settings toml <page>
    Apps,                                   // settings apps
}
Request::Settings(SettingsVerb)
Reply::Settings(String)   // a body: `settings <len>\n<body>`
Reply::Restart(String)    // a check's answer: the change restarts the bar; the reason phrase
```

A key is checked against `keys::key` at decode (unknown → `Malformed`); a value at most `wire::MAX_LINE` bytes, one line; a body at most `MAX_SETTINGS_BODY = 32 * 1024`.

- [ ] **Step 1: failing tests**: `settings_verbs_round_trip` (each variant encodes and decodes to itself); `an_unknown_key_is_refused_at_decode`; `a_value_with_a_newline_or_over_max_line_is_refused`; `a_settings_body_over_its_cap_is_refused`; `restart_reply_round_trips`; `an_older_daemon_refusal_reads_as_older` (the existing unknown-request words map to `OLDER`).
- [ ] **Step 2:** implement; PASS. Mutate: drop the key check in decode; `an_unknown_key_is_refused_at_decode` fails; restore. Commit `feat(ipc): the settings verbs`.

### Task 3: The bodies

**Files:** Create `alpheus-common/src/wire/settings.rs`, `wire/settings/tests.rs`; modify `wire/mod.rs`.

**Interfaces:**

```rust
pub enum Origin { Saved, File, Default, Stale }
pub struct Row { pub key: &'static Key, pub origin: Origin, pub value: String, pub file_value: Option<String>, pub note: Option<String> }
pub struct SettingsBody { pub rows: Vec<Row>, pub shield: bool, pub stt: bool }  // the two row-hiding facts
pub fn encode(b: &SettingsBody) -> Result<String, String>;
pub fn decode(body: &str) -> Result<SettingsBody, String>;
pub fn encode_apps(apps: &[String]) -> Result<String, String>;
pub fn decode_apps(body: &str) -> Result<Vec<String>, String>;   // at most MAX_APPS = 32
pub fn quote(s: &str) -> String;          // a TOML basic string
pub fn list(items: &[String]) -> String;  // `["a", "b"]`
```

Line form `<key>\t<origin>\t<value>[\t<file value>][\t<note>]`; tabs and newlines inside a value are TOML-escaped by `quote`, so a tab in a line is always a separator.

- [ ] **Step 1: failing tests**: `a_body_round_trips_with_every_origin`; `a_value_with_a_tab_cannot_add_a_field` (an app name `a\tb` in a rules value decodes to the same value); `an_unknown_key_line_is_refused`; `at_most_one_line_per_key`; `apps_round_trip_and_over_32_is_refused`; `quote_and_list_parse_back_with_toml` (each output parsed by `toml::from_str` gives the input).
- [ ] **Step 2:** implement; PASS. Mutate: emit a raw tab in `quote`; `a_value_with_a_tab_cannot_add_a_field` fails; restore. Commit `feat(wire): the settings bodies`.

### Task 4: The client, the fake, the daemon's `not yet`

**Files:** Create `alpheus-common/src/backends/settings.rs`; modify `backends/mod.rs` (one `settings: Arc<dyn SettingsControl>` field), daemon `features/launcher/socket_glue.rs` (`Route::Settings` answering `Reply::Error("not yet")`).

**Interfaces:**

```rust
pub enum Verdict { Applies, Restarts(String) }
pub trait SettingsControl: Send + Sync {
    fn list(&self) -> BResult<SettingsBody>;
    fn check(&self, key: &str, value: &str) -> BResult<Verdict>;
    fn set(&self, key: &str, value: &str) -> BResult<()>;
    fn reset(&self, key: &str) -> BResult<()>;
    fn reset_page(&self, page: Page) -> BResult<()>;
    fn toml(&self, page: Page) -> BResult<String>;
    fn apps(&self) -> BResult<Vec<String>>;
}
pub struct DaemonSettings { socket: PathBuf }   // DaemonSettings::new(socket)
pub struct FakeSettings { /* Mutex<SettingsBody>, Mutex<Vec<String>> asked, next_error, verdict */ }
```

- [ ] **Step 1: failing tests**: `no_socket_reads_not_running`; `an_error_reply_is_the_daemons_words`; `the_fake_records_each_ask_in_order`; daemon `settings_verbs_answer_not_yet_until_the_feature_lands` (socket_glue unit test).
- [ ] **Step 2:** implement; PASS. Mutate: map `Reply::Error` to `NOT_RUNNING`; the second test fails; restore. Commit `feat(center): the settings client and its fake`.

---

## Lots F1 and F1b: the daemon's foundation

Worktree `.worktrees/set-f1`, after F0. Parallel with F2. F1 is Tasks 5-7; F1b, Tasks 8-10, starts on F1's reviewed head in the same worktree.

### Task 5: Room (moves)

**Files:** Create `crates/alpheus-daemon/src/config/assemble.rs`, `startup/stop.rs`; modify `config.rs`, `startup.rs`, `tests/size_ceiling.rs` (entries lowered only).

- [ ] **Step 1:** Move `read`, the `raw!` macro, its invocation and `with_trimmed_apps` to `config/assemble.rs` (`pub(super)`), nothing else. `cargo test -q -p alpheus-daemon | tail` → PASS, same count. Commit `refactor(config): the raw sections in config/assemble.rs`.
- [ ] **Step 2:** Move `shut_down`, `shutdown_grace`, `exit_code` to `startup/stop.rs`. PASS. Commit `refactor(startup): the stop in startup/stop.rs`.

### Task 6: One validator for a file and for a change

**Files:** Modify `config/assemble.rs`, `config.rs` (`from_text` calls `finish`), `config/tests.rs` or a new `config/assemble/tests.rs`.

**Interfaces:**

```rust
impl Raw { pub(crate) fn from_config(c: &BarConfig) -> Raw; }
pub(crate) fn finish(raw: Raw) -> Result<BarConfig, String>;                 // every check of from_text, then the build
pub(crate) fn set_key(raw: &mut Raw, path: &str, value: toml::Value) -> Result<(), String>; // settable bar keys only
pub(crate) fn get_key(c: &BarConfig, path: &str) -> Option<toml::Value>;      // the value a row shows
```

`set_key`/`get_key` are one match over the table's bar paths (generated by a small `macro_rules!`, each arm one field); `check_bar_basics` and `check_dirs` take `&Raw` as today.

- [ ] **Step 1: failing tests**: `finish_of_from_config_is_the_identity` (default, and a full fixture with `[shield]`, `[voice]`, rules, `[auto]`: `finish(Raw::from_config(&c)) == Ok(c)`) **(Review Focus 2)**; `set_key_has_the_files_words` (for `height`, `font.size`, `notifications.timeout`, `osd.timeout_ms`: min−1, min, max, max+1 through `set_key`+`finish` and through `from_text` of a one-key `bar.toml` give the same `Ok`/`Err` and the same words); `cross_key_checks_refuse_a_candidate` (`timeout_min` above `timeout`; `auto.night_light` with `[quick] night_light`; `dnd` in `osd.kinds` without `notifications` in `modules`; `auto.shield` without `[shield]`); `get_key_covers_every_bar_path_of_the_table` (`keys::KEYS` with `File::Bar` all answer `Some` on the default).
- [ ] **Step 2:** implement; PASS. Mutate: skip `check_osd` in `finish`; `cross_key_checks_refuse_a_candidate` fails; restore. Commit `refactor(config): one validator for bar.toml and a single change`.

### Task 7: The file, the held values, the start overlay

**Files:** Create `features/settings/{mod,file,overlay}.rs` (+ `tests.rs`), `apply.rs` and `apply/{bar,launcher,notify,auto,theme}.rs` (each `pub(super) fn apply(app: &mut App, key: &'static Key) -> Applied { Applied::AtNextStart }`); modify `features/mod.rs`, the `App` struct (`settings` field), `tests/ratchets.rs` (`APP_FIELDS` 54), `startup.rs` (`load_settings` lays the overlay; one log line).

**Interfaces:**

```rust
pub struct Saved { pub bar: toml::Table, pub launcher: toml::Table, pub theme: toml::Table } // settable keys only
pub fn parse(text: &str) -> (Saved, Vec<&'static str>);   // unknown keys, by name
pub fn print(s: &Saved) -> String;                        // table order; "" when empty
pub enum ReadFile { Absent, Read(Saved), NotOurs, TooLarge }
pub fn read(state_dir: &Path) -> ReadFile;                // read_private, 16 KiB
pub fn write(state_dir: &Path, s: &Saved) -> io::Result<()>; // write_private, or remove_private when empty
pub fn overlay(base: &BarConfig, saved: &Saved) -> (BarConfig, Vec<Stale>); // one key at a time, table order
pub struct Stale { pub key: &'static str, pub words: String }
pub struct SettingsApp { pub saved: Saved, pub base: Option<Box<BarConfig>>, pub stale: Vec<Stale>, pub restart: bool }
impl SettingsApp { pub fn at_start(config: BarConfig, state_dir: &Path) -> (SettingsApp, BarConfig); pub fn origin(&self, key: &Key, effective: &BarConfig) -> Origin; }
pub enum Applied { Now, AtNextStart, Restart(&'static str) }
```

- [ ] **Step 1: failing tests** (temporary `XDG_STATE_HOME`): `parse_print_round_trip`; `an_unknown_key_is_ignored_and_named_never_its_value`; `a_file_over_16_kib_is_refused_and_kept`; `a_link_is_not_ours`; `saved_over_file_over_default_per_key` (scalar, list replacing the whole list, `[clock]` merging key by key); `one_bad_saved_value_is_dropped_alone_and_kept_in_the_file`; `no_file_holds_nothing` (`base` is `None`, `saved` empty); `reset_goes_back_to_the_file_value_read_at_this_start` **(Review Focus 1)**; `the_start_logs_the_count_only`.
- [ ] **Step 2:** implement; PASS. Mutate: apply the saved keys all at once instead of one by one; `one_bad_saved_value_is_dropped_alone_and_kept_in_the_file` fails; restore. Commit `feat(settings): the saved settings, laid over bar.toml at start`.

### Task 8: The verbs and the restart decision

**Files:** Create `features/settings/{app,class}.rs` (+ tests); modify `socket_glue.rs` (the route calls `settings::app::request`), `tests/guardrails_settings.rs` (new).

**Interfaces:**

```rust
pub(crate) fn request(app: &mut App, verb: &SettingsVerb) -> Reply;
pub fn restarts(before: &BarConfig, after: &BarConfig) -> Option<&'static str>; // reason phrase, e.g. "to start the Bluetooth reader"
pub(crate) fn body(app: &App) -> SettingsBody;     // bar, launcher (file read once per `settings`, not per open) and theme rows
pub fn page_toml(s: &Saved, page: Page) -> String;  // the page's saved lines, printed by `print`
```

`restarts` compares `needs_of(modules, osd).or(auto.needs())`, `sound_scope`, `camera_wanted`, `keyboard_wanted` (the facts `Plan::of` reads), never anything else. `Set`: candidate → refuse with the check's words, or write, update `App.bar.config`, call `apply::apply`; a `Restart` sets `app.settings.restart = true` after the reply is queued. `Check` never writes. `Apps` answers an empty `Reply::Settings` until Lot N.

- [ ] **Step 1: failing tests**: `check_changes_nothing` (file absent after a `check`); `set_validates_writes_and_reports` (a refused `height = 99` writes nothing and replies the file's words); `set_the_same_value_writes_nothing` (mtime unchanged); `reset_page_removes_only_that_pages_keys`; `the_last_reset_removes_the_file`; `restart_decision_table` (modules order changed → `None`; `bluetooth` added → `Some`; last `volume` user removed → `Some`; `osd.kinds` gains `brightness` with no backlight module → `Some`; `auto.power_saver` set with no battery module → `Some`; `clock.format` → `None`); `toml_of_a_page_parses_as_bar_toml_to_the_same_values`; guardrails `settings_file_written_only_through_state_file`, `no_log_line_in_settings_formats_a_value` (every `log(` in `features/settings/` has a literal or `{key}`/`{n}`/`{kind:?}` only).
- [ ] **Step 2:** implement; PASS. Mutate: let `restarts` ignore `auto.needs()`; the table's `auto.power_saver` row (UPower not running before) fails; restore. Commit `feat(settings): the settings verbs and the restart decision`.

### Task 9: The self-restart

**Files:** Modify `startup.rs` (`run() -> Ending`; `main_loop` ends when `settings.restart`), `startup/stop.rs` (`exec_self`), `main.rs`; create `tests/headless_settings.rs` (`#[ignore]`).

**Interfaces:** `pub enum Ending { Exit(i32), Restart }`; `pub fn run() -> Ending`; `pub fn exec_self() -> i32` (returns only on failure).

- [ ] **Step 1: failing tests**: unit `the_loop_ends_on_a_restart_request` (a flag set by a set ends `main_loop` as `Mail::Stop` does); `exec_self_unblocks_the_signals_first` (the mask it would pass is empty, via a seam returning the mask); headless `a_restart_applies_the_saved_modules_once_with_the_same_pid` (sway harness, temporary state dir: `settings set modules` adding `bluetooth` → `Done`; the pid of the daemon is unchanged, the socket answers `settings` with `modules` `saved`, the log has one `settings: restarting` and one `launcher socket ready` after it, no second restart within 2 s; afterwards `pgrep` finds nothing of the test) **(Review Focus 3)**; headless `the_restarted_daemon_stops_on_sigterm`.
- [ ] **Step 2:** implement; `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_settings -- --include-ignored` → PASS; `pgrep -f alpheus-demon` shows only the owner's. Mutate: drop the restart flag check; the headless test times out; restore. Commit `feat(settings): the bar restarts itself for a change that starts or stops a source`.

### Task 10: The launcher's keys, from memory

**Files:** Modify `features/launcher/config.rs` (`LauncherConfig::from_table`, `load_over`), `host.rs` (`read_config` takes the saved table), `features/center/app.rs`, `features/wallpaper/app.rs`, `startup.rs` (`settings` uses `load_over`), `tests/guardrails_settings.rs`.

**Interfaces:** `pub fn load_over(path: &Path, saved: &toml::Table) -> (LauncherConfig, Option<String>, Vec<Stale>)`; `pub(crate) fn read_config(app: &App) -> LauncherConfig` (the only caller of `load_over`).

- [ ] **Step 1: failing tests**: `saved_launcher_values_apply_at_the_next_open` (a `launcher.rows = 12` set, then `read_config` → 12 with `launcher.toml` saying 8); `a_saved_launcher_value_that_no_longer_passes_is_dropped_for_that_open_and_reported_stale`; `the_open_reads_no_settings_file` (with the file removed after start, the saved value still applies); guardrail `launcher_config_is_loaded_only_through_the_overlay` **(Review Focus 7)**.
- [ ] **Step 2:** implement; PASS. Mutate: leave `wallpaper/app.rs` on `LauncherConfig::load`; the guardrail fails; restore. Commit `feat(settings): the launcher's saved keys at each open`.

---

## Lot F2: the control center's foundation

Worktree `.worktrees/set-f2`, after F0. Parallel with F1 (works against `FakeSettings`).

### Task 11: The tab, its pages, `0`

**Files:** Modify `app/action.rs` (`Tab::Settings`), `app/tab.rs` (`TABS: [TabSpec; 10]`, `digit`), `app/worker.rs` (`Domain::Settings`, `Update::Settings(Result<SettingsBody, String>)`, `Op::Settings(SettingsOp)`), `app/item.rs`; create `app/settings.rs`, `app/settings/pages.rs` + `pages/{bar,launcher,notifications,automations}.rs` (each `pub(super) fn rows(b: &SettingsBody) -> Vec<RowView>`: the generic rows of `keys::on_page`), `ui/settings.rs`; modify `crates/alpheus/src/mode*.rs` (`--page`).

**Interfaces:**

```rust
pub struct SettingsTab { pub page: Page, pub rows: Vec<RowView>, pub body: Loadable<SettingsBody> }
pub struct RowView { pub key: &'static Key, pub value: String, pub tag: Option<&'static str>, pub hint: String, pub dim: Option<&'static str> }
pub enum SettingItem { Row(&'static str), Entry(&'static str, usize), Add(&'static str), ResetPage, ShowToml }
Item::Setting(SettingItem)
pub enum SettingsOp { Set { key: &'static str, value: String }, Check { .. }, Reset(&'static str), ResetPage(Page), Toml(Page), Apps }
pub fn digit(index: usize) -> Option<&'static str>; // "1".."9", then "0" for index 9
```

`←`/`→` on the page rail, `Ctrl+PageUp`/`Ctrl+PageDown` anywhere in the tab; below 84 columns a first row of page chips.

- [ ] **Step 1: failing tests**: `tab::digits_one_to_nine_then_zero` (`digit(9) == Some("0")`, `digit(10) == None`; the old `digits_for_the_first_nine_tabs_only` replaced); `settings_slug_and_aliases_open_the_tab`; `page_rail_and_ctrl_page_keys_change_page`; `tab_page_flag_opens_the_page` (`--tab settings --page notifications` → `CenterAsk { tab: Some("settings/notifications"), .. }`, an unknown page → first page); `the_tab_reads_settings_when_shown_and_never_on_a_period`; `no_daemon_shows_the_not_running_line_only`; snapshot `settings_bar_page_87x26` and `settings_bar_page_classic`.
- [ ] **Step 2:** implement; PASS. Mutate: give `TabSpec.refresh` a period; the read test fails; restore. Commit `feat(center): the Settings tab and its pages`.

### Task 12: Rows: tags, hints, switches, sliders, choosers

**Files:** `app/settings/rows.rs` (+ tests), `ui/settings.rs`.

**Interfaces:** `pub fn row_view(key: &'static Key, row: &Row) -> RowView`; `pub fn step(key: &Key, shown: &str, dir: i8) -> Option<String>` (next slider value from what the row shows, clamped, `off` handled); `pub fn chooser_next(key: &Key, shown: &str, dir: i8) -> Option<String>`.

- [ ] **Step 1: failing tests**: `tags_follow_the_origin` (`saved`, `bar.toml`, none, `not applied`); `hint_says_what_reset_goes_back_to` (`Reset: 22 from bar.toml`, `Reset: 22, the default`, `bar.toml says 24` when masked; a stale row shows the check's words); `switch_toggles_with_enter_and_space`; `steps_held_on_a_slider_send_consecutive_values` (three `→` before any reply send 23, 24, 25, and the re-read does not move the selection) **(Review Focus 4)**; `slider_off_value_reads_off` (`notifications.history = 0`); `chooser_moves_with_arrows_and_saves_on_enter`.
- [ ] **Step 2:** implement; PASS. Mutate: build the next step from the reply's value; Review Focus 4's test fails; restore. Commit `feat(center): the settings rows, their tags and their hints`.

### Task 13: The text box and the lists, `Shift+↑`/`Shift+↓`

**Files:** `app/settings/{edit,lists}.rs` (+ tests), `app/action.rs` (`Action::MoveUp`, `Action::MoveDown`, bound to `Shift+Up`/`Shift+Down`), `app/mod.rs` (an `Overlay::SettingText(TextEdit)` arm).

**Interfaces:** `pub struct TextEdit { pub key: &'static Key, pub text: String, pub error: Option<String> }`; `pub fn moved(items: &[String], at: usize, up: bool) -> Option<(Vec<String>, usize)>`; `pub fn words_value(all: &[&str], on: &[String]) -> String`.

- [ ] **Step 1: failing tests**: `text_box_keeps_its_text_and_shows_the_refusal` (a `FakeSettings` error; the box stays open with the words under it); `ctrl_u_clears_and_esc_cancels`; `shift_arrows_move_a_row_and_save_the_list_once` (one `Set` per move, the whole list); `a_row_at_the_top_does_not_move_up` (no ask); `fixed_word_lists_toggle_each_word`; `add_and_delete_on_free_lists` (`Delete` and `x`; `max_items` respected: the `Add…` row is dim at the cap); snapshot `settings_text_box_with_error`.
- [ ] **Step 2:** implement; PASS. Mutate: send a `Set` per moved row; the "once" test fails; restore. Commit `feat(center): text boxes and ordered lists in Settings`.

### Task 14: Reset, Reset this page, Show as TOML, the restart confirmation

**Files:** `app/settings.rs`, `app/mod.rs` (the `Confirm` arm gains `Asked::Setting { key, value, reason }` and `Asked::ResetPage(Page)`), `ui/settings.rs`; `alpheus-center/tests/guardrails.rs` (`ops` entries).

- [ ] **Step 1: failing tests**: `r_resets_the_selected_saved_row_only` (no ask on a row without a saved value; the hint shows `r Reset` only then); `reset_this_page_asks_first` (`Reset the bar's settings?`; No sends nothing); `show_as_toml_shows_the_daemons_lines_in_the_report_view` (`[ Copy ]` through `[diagnostics] copy`; with nothing saved the button is dim, `nothing saved on this page`); `a_restart_change_is_checked_then_confirmed` (`Verdict::Restarts("to start the Bluetooth reader")` → `The bar restarts to start the Bluetooth reader. Notification and clipboard histories are cleared.`; Yes sends the set; No sends nothing); `after_a_restart_the_tab_reads_again_on_the_next_refresh`.
- [ ] **Step 2:** implement; PASS. Mutate: send the set before the confirmation; the confirm test fails; restore. Commit `feat(center): reset, show as TOML and the restart question in Settings`.

---

## Lot B: the Bar page

After F1b + F2. Worktree `.worktrees/set-bar`.

### Task B1: Clock keys, in place

**Files:** `features/settings/apply/bar.rs`, the clock's tick choice.

- [ ] **Step 1: failing tests**: `clock_format_applies_at_the_next_tick` (state test: `Applied::Now`, the next text uses it); `a_seconds_format_rechooses_the_tick_period` (minutes → seconds and back, the timer re-armed once, never a second timer); `calendar_and_week_numbers_apply_at_the_next_open`. Mutate: skip the re-arm; the period test fails; restore. Commit `feat(settings): clock keys apply at the next tick`.

### Task B2: Height and fonts, rebuilt in place

**Files:** `apply/bar.rs`, the bar surfaces (size and exclusive zone), `Fonts` rebuild (glyph caches dropped).

- [ ] **Step 1: failing tests**: `height_resizes_every_bar_and_its_exclusive_zone` (state test over two outputs); `a_font_change_rebuilds_fonts_once_and_drops_the_caches`; headless `height_and_font_apply_without_a_restart` (same pid, layer size read back from sway's tree). Mutate: resize without the exclusive zone; the first test fails; restore. Commit `feat(settings): bar height and fonts apply in place`.

### Task B3: Modules and resources

**Files:** `apply/bar.rs`, the layout rebuild on every output, the resources reader rebuild, `features/settings/class.rs` (rows of `restart_decision_table`).

- [ ] **Step 1: failing tests**: `modules_order_rebuilds_the_layout_without_a_restart`; `a_module_whose_source_is_not_running_restarts` (`Applied::Restart`); `resources_show_and_mounts_rebuild_the_reader_on_the_same_timer` (no second timer; the mount types read again); `resources_losing_its_last_reader_restarts`. Mutate: return `Now` for an added Bluetooth module; the restart test fails; restore. Commit `feat(settings): modules and resources from the control center`.

### Task B4: The Bar page

**Files:** center `app/settings/pages/bar.rs` (+ snapshot tests).

- [ ] **Step 1: failing tests**: `modules_list_has_cells_then_features_without_a_cell` (`osd`, `quick`, `displays` after the dim line, not movable); `disks_measured_caps_at_four`; `fallback_fonts_is_an_ordered_list`; snapshot `settings_bar_page_full`. Commit `feat(center): the Bar page`. Headless suite: `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_settings -- --include-ignored`.

---

## Lot L: the Launcher page

After F1b + F2. Worktree `.worktrees/set-launcher`.

### Task L1: The launcher keys

**Files:** `apply/launcher.rs`.

- [ ] **Step 1: failing tests**: `rows_search_history_apply_at_the_next_open`; `query_history_zero_deletes_nothing` (the history file untouched); `skin_tone_applies_at_the_next_symbol`. Mutate: apply `query_history = 0` as a delete; the test fails; restore. Commit `feat(settings): launcher keys from the control center`.

### Task L2: The wallpaper folder and remember

**Files:** `apply/launcher.rs`, `features/wallpaper/app.rs`.

- [ ] **Step 1: failing tests**: `a_dir_set_creates_the_backdrops_and_unset_drops_them` (the backdrops freed: their count goes to 0); `remember_looks_up_the_name_in_the_new_folder`; `remember_off_deletes_nothing`. Mutate: keep the old backdrops on unset; the test fails; restore. Commit `feat(settings): the wallpaper folder applies in place`.

### Task L3: The Launcher page

**Files:** center `app/settings/pages/launcher.rs`.

- [ ] **Step 1: failing tests**: `zero_reads_off_for_search_history_and_recent_files`; `skin_tone_is_a_chooser_of_six_words`; `wallpaper_folder_accepts_a_tilde_path`; snapshot `settings_launcher_page`. Commit `feat(center): the Launcher page`.

---

## Lot N: the Notifications page and the OSD

After F1b + F2. Worktree `.worktrees/set-notify`.

### Task N1: Bubbles and history

**Files:** `apply/notify.rs`, `features/notify/` (trim, re-layout).

- [ ] **Step 1: failing tests**: `timeouts_apply_to_the_next_bubble`; `timeouts_are_checked_together` (`timeout_min` above `timeout` refused with the file's words); `max_visible_and_width_relayout_at_the_next_stack_change`; `history_shrink_trims_at_once_newest_kept`; `dnd_while_sharing_applies_at_the_next_capture`. Mutate: trim oldest-last; the trim test fails; restore. Commit `feat(settings): notification keys apply in place`.

### Task N2: The OSD

**Files:** `apply/notify.rs`, `features/osd/`, `class.rs` (rows).

- [ ] **Step 1: failing tests**: `osd_timeout_applies_at_the_next_pill`; `a_kind_with_its_source_running_applies_in_place`; `a_kind_bringing_a_source_restarts`. Commit `feat(settings): OSD keys from the control center`.

### Task N3: Rules and the apps of the history **(D5)**

**Files:** `features/settings/app.rs` (`Apps`), `features/notify/` (`apps(&self) -> Vec<String>`: distinct, newest first, at most 32, in the matcher's form), center `app/settings/picker.rs`, `app/item.rs` (`SettingItem::PickApp(usize)`), `app/mod.rs` (one overlay arm), `tests/guardrails_settings.rs` (`apps_never_logged`).

**Interfaces:** daemon `pub fn apps(&self) -> Vec<String>` on the notifications' object; center `pub struct AppPicker { pub apps: Vec<String>, pub at: usize }` with `Other…` last.

- [ ] **Step 1: failing tests**: `apps_are_newest_first_each_once_at_most_32`; `history_zero_answers_an_empty_list`; `a_picked_app_matches_its_next_notification` (pick `Fictional Chat` from the history, set the rule `mute`, the next notification of `Fictional Chat` is muted) **(Review Focus 6)**; center `picker_lists_the_apps_then_other`, `other_opens_the_text_box`, `empty_history_shows_only_other`; `a_new_rule_then_takes_its_action_and_urgency`. Mutate: store the display label instead of the matcher's form; Review Focus 6's test fails; restore. Commit `feat(settings): per-app rules picked from the notification history`.

### Task N4: The Notifications page

**Files:** center `app/settings/pages/notifications.rs`.

- [ ] **Step 1: failing tests**: `osd_rows_follow_the_notification_rows`; `dnd_kind_is_dim_without_notifications_in_modules` (the reason in the hint); snapshot `settings_notifications_page`. Commit `feat(center): the Notifications page`.

---

## Lot A: the Automations page

After F1b + F2. Worktree `.worktrees/set-auto`.

### Task A1: Night light, power saver, headset pause, trusted Wi-Fi

**Files:** `apply/auto.rs`, `features/auto/`, `class.rs` (rows).

- [ ] **Step 1: failing tests**: `night_light_set_creates_the_machine_and_unset_drops_it_and_the_gamma_objects`; `a_ramp_in_progress_restarts_from_the_current_temperature`; `night_light_refused_with_quick_night_light` (the file's words); `power_saver_needing_upower_restarts_otherwise_in_place`; `headset_pause_needing_sound_restarts`; `trusted_wifi_needs_a_configured_shield`. Mutate: keep the gamma manager bound after unset; the first test fails; restore. Commit `feat(settings): automations apply in place or restart`.

### Task A2: Charge limit, displays, clipboard

**Files:** `apply/auto.rs`, `features/battery/`, `features/clipboard/`.

- [ ] **Step 1: failing tests**: `charge_limit_is_applied_as_at_a_reconnection`; `charge_limit_reset_leaves_it_alone`; `displays_auto_applies_at_the_next_hotplug`; `clipboard_off_drops_clipboard_app_and_its_history`; `clipboard_on_binds_data_control_with_an_empty_history`. Mutate: keep `ClipboardApp` on off; the drop test fails; restore. Commit `feat(settings): charge limit, display profiles and clipboard from the control center`.

### Task A3: Timer and dictation

**Files:** `apply/auto.rs`, `features/timer/`, `features/voice/`.

- [ ] **Step 1: failing tests**: `pomodoro_lengths_apply_at_the_next_start_and_a_running_one_keeps_its_own`; `max_seconds_applies_at_the_next_recording`. Commit `feat(settings): timer and dictation limits from the control center`.

### Task A4: The Automations page

**Files:** center `app/settings/pages/automations.rs`.

- [ ] **Step 1: failing tests**: `night_light_group_off_hours_sun` (From/To or Latitude/Longitude shown by mode; saved as one value); `trusted_wifi_hidden_without_shield`; `dictation_limit_dim_without_stt` (reason in the hint); `power_saver_zero_reads_off`; snapshot `settings_automations_page`. Commit `feat(center): the Automations page`.

---

## Lot T: the theme keys and Appearance **(D3)**

After F1b + F2. Worktree `.worktrees/set-theme`.

### Task T1: The saved theme in the one resolver

**Files:** Create `alpheus-common/src/theme/saved.rs` (+ tests); modify `theme/settings.rs` (`parse_settings`'s per-key arms become `apply_key`), every `resolve_dir` caller: daemon `startup.rs` (`theme`), `watch.rs` (`reload_settings`), `alpheus-card/src/shell.rs`, `alpheus-lock/src/lib.rs`, center `theme.rs`.

**Interfaces:**

```rust
pub struct ThemeSaved(toml::Table);              // `[theme]` of the settings file, settable keys only
impl ThemeSaved { pub fn read(state_dir: &Path) -> ThemeSaved; pub fn from_table(t: toml::Table) -> ThemeSaved; pub fn is_empty(&self) -> bool; pub fn get(&self, key: &str) -> Option<&toml::Value>; }
// the daemon's `Saved.theme` (Lot F1) becomes a `ThemeSaved` in this task
pub fn apply_key(s: &mut ThemeSettings, w: &mut Vec<String>, key: &str, value: &toml::Value); // shared with parse_settings
pub fn resolve_dir(dir: &Path, saved: &ThemeSaved, portal: impl FnOnce() -> Option<Mode>) -> (ThemeSettings, Resolved);
```

- [ ] **Step 1: failing tests**: `saved_over_theme_toml_over_default_key_by_key` (a saved `mode` with `theme.toml`'s `theme` and `style`); `an_invalid_saved_value_is_dropped_with_theme_tomls_words`; `read_refuses_a_link_a_fifo_and_over_16_kib` (each reads as empty); `only_the_theme_table_is_kept`; one per reader: `the_lock_passes_the_saved_theme`, `the_card_passes_the_saved_theme`, `the_center_passes_the_saved_theme` (a fixture state dir with `mode = "light"`, the roles are light's); guardrail `the_theme_reader_opens_with_o_nofollow`. Mutate: apply the saved values before `load_settings`; the precedence test fails; restore. Commit `feat(theme): saved theme keys laid over theme.toml in every reader`.

### Task T2: The daemon sets the theme keys

**Files:** `apply/theme.rs`, `features/settings/app.rs` (theme keys validated through `apply_key`: a warning is a refusal with its words), `watch.rs` (`theme_changed` passes `self.settings.saved.theme`).

- [ ] **Step 1: failing tests**: `opacity_set_resolves_at_once_without_a_watch_event` (`theme_changed` called by the set; no inotify read needed); `an_unknown_theme_name_is_refused_with_theme_tomls_words`; `a_hand_edit_of_theme_toml_keeps_the_saved_values_on_top`; `the_mode_file_follows_a_saved_mode`. Mutate: skip `theme_changed` after the set; the first test fails; restore. Commit `feat(settings): theme keys applied by the daemon at once`.

### Task T3: Appearance writes where it can

**Files:** First a move: `ui/appearance.rs` (755) moves its preview drawing to `ui/appearance/preview.rs`, own commit `refactor(center): the Appearance preview in its own file`. Then `theme_file.rs` (`writable`), `app/appearance.rs`.

**Interfaces:** `pub enum Where { ThemeToml, Saved }`; `pub fn writable(dir: &Path) -> Where` (`libc::access` on the canonical target or the directory); `pub(crate) fn falls_back(e: &io::Error) -> bool` (`PermissionDenied`, `ReadOnlyFilesystem`).

- [ ] **Step 1: failing tests**: `a_0444_target_behind_a_link_is_saved`; `a_read_only_directory_without_the_file_is_saved`; `writable_opens_nothing` (the file's mtime and an inotify on its directory see no event); `a_read_only_theme_toml_sends_one_set_per_dirty_key_and_stays_untouched` (`FakeSettings` asks: `theme.theme`, `theme.style`; status `Saved in alpheus's settings: theme.toml is read-only`); `a_write_refused_by_the_filesystem_falls_back_to_the_settings` and `another_write_error_stays_an_error` **(Review Focus 5)**; `a_writable_theme_toml_wins_over_a_saved_key` (written, then `Reset(theme.mode)` asked) **(Review Focus 5)**; `read_only_without_the_daemon_says_so_and_changes_nothing`. Mutate: fall back on every error; `another_write_error_stays_an_error` fails; restore. Commit `feat(center): Appearance saves its choices when theme.toml is read-only`.

### Task T4: Opacity, tags, Reset and Show as TOML on Appearance

**Files:** `app/appearance.rs`, `ui/appearance.rs`, `app/mod.rs` (Appearance's `r` arm).

- [ ] **Step 1: failing tests**: `opacity_row_shows_under_ghost_only`; `opacity_steps_by_0_05_through_the_settings_verbs` (never `theme.toml`, even writable); `saved_theme_rows_are_tagged_saved_and_r_resets_them`; `show_as_toml_appears_only_with_a_saved_theme_key_in_theme_tomls_words`; snapshot `appearance_with_saved_mode_and_opacity`. Commit `feat(center): Opacity, saved tags and reset on Appearance`.

---

## Lot Z: docs, measurements, the final review

On `feat/center-settings`, after every lot is merged.

### Task Z1: Docs

**Files:** `docs/configuration.md` ("Where the files are and when they are read": the settings file, precedence, Reset; each settable row: "also settable from the control center (Settings › <page>)"); `docs/features/settings.md` (new: what, use, the file, precedence, validation, classes, the restart, the theme keys, the rules its tests enforce, cost); `docs/features/control-center.md` (the Settings tab, pages, widgets, keys, `0`…`9`; Appearance's Opacity, saved tags, read-only fallback); `docs/features/themes.md` (the saved theme keys); `docs/features/notifications.md` (rules from the history); `docs/keys.md` (`0`, `r`, `Shift+↑`/`Shift+↓` for any ordered list **(D4)**, `Ctrl+PageUp`/`Ctrl+PageDown`); `docs/cli.md` (`--tab settings`, `--page`, the `settings` verbs); `docs/decisions.md` ("Saved settings live in the state directory and are written by the daemon only", "A bad saved value is dropped alone", "A change that starts or stops a source restarts the daemon", "Appearance writes theme.toml when it can, else the settings file"); `docs/features/README.md` (the new page); `README.md` if it lists the tabs.

- [x] **Step 1:** write; every key of `keys::KEYS` named in `configuration.md` with its page (a doc test in `guardrails_settings.rs`: `every_settable_key_is_documented_with_its_page`). Commit `docs(settings): the settings in the control center`.

### Task Z2: Measurements

One measurement agent with a budget, back to back against `main` built in its own target directory (`docs/measurements.md`), on pc-simu (`flock -o`):

- daemon startup PSS: no settings file, an empty one, a full one (every key); budget: no file = within noise of `main`; full ≤ +16 KiB;
- at-rest wake-ups: unchanged (`--test cpu`);
- a font change's peak and the PSS after it vs a fresh start with that font (within noise);
- the launcher's open time with a saved `[launcher]` table (no new read);
- the control center's PSS on the Settings tab and its open time on the X230t;
- one class S restart: time to `launcher socket ready`.

- [ ] **Step 1:** record in `docs/measurements.md`. Commit `docs(measurements): settings in the control center`.

### Task Z3: CHANGELOG

- [ ] **Step 1:** `CHANGELOG.md` under `## Unreleased` / `### Added`: the Settings tab (four pages, Reset, Show as TOML), Appearance's Opacity and read-only fallback, the self-restart, with the measured cost. Commit `docs(changelog): settings in the control center`.

### Task Z4: Final checks and review

- [ ] **Step 1:** fmt, clippy, `cargo test --workspace`, doc build, `nice -n 19 tests/ignored.sh` for the headless and memory suites, `nix build .#alpheus-demon .#alpheus .#alpheus-launch`, `pgrep` clean. Check the trailers of every commit of the branch (memory `trailers-sous-agents`).
- [ ] **Step 2:** one `alpheus-reviewer` on the whole branch against the spec and this plan's Review Focus; the owner's go before any merge to `main`.
