# Durability Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository the batch rule of AGENTS.md ("Token economy") overrides the per-task loop: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot.

**Goal:** remove every remnant the spec inventories (code, comments, docs and guards describing yesterday), then add source-reading tests so the same remnants fail CI.

**Architecture:** bugs first (A), compatibility (B), traces of replaced programs (C), comments and docs (E), then guard fixes (D) and the rules (F) last, so the rules land on a clean tree with no allowlist. The rules live in a new test target, `crates/alpheus-common/tests/durability.rs`, that reads sources only and reuses the daemon's comment-aware scanner through `#[path]`.

**Tech Stack:** Rust workspace (cargo, nix dev shell), Markdown docs, one shell recipe.

**Spec:** `docs/superpowers/specs/2026-12-06-durability-design.md` (item ids A1…F8 below are the spec's; its tables give the file and line anchors, as of 5fbefe7c, and are not repeated here).

**Branch and place:** `docs/durability-design`, worktree `.worktrees/durability`. Never `main`.

## Global Constraints

- No feature added; the only feature removed is `[wallpaper] set` / `restart` (B1). Hyprland, niri, `--visible`, FakeMako stay.
- No new dependency, thread, timer or poll. No change outside the repository; what the owner's machine needs goes in the lot's report as a note, not in a file of his.
- A guard is only widened, corrected in text or name, or has a fixture string changed with the assertion identical. Every edit of a `guardrails*.rs`, `boundaries.rs` or a guard's support file is **its own commit**. The spec's approval is the owner's authorisation for the edits it lists (spec, decision 4); any other guard change stops the lot and asks.
- **A moved file stays under every guard that covered it**: the move commit points the guard at the new path in the same commit (a path string change, nothing else).
- Moves and renames are their own commits (`git mv`, no content change beyond paths and `use` lines).
- Log lines: one fixed sentence; a retired key's **name** may appear, never its value (AGENTS.md "No private data"). A new log line follows its feature's guardrail in `crates/alpheus-daemon/tests/guardrails.rs`.
- House policy (spec "The house policy for removals"): a retired key is accepted with one log line **per start** for one release, then refused through the file's existing unknown-key rule. Warnings ship in the next release (0.4.4 if the owner keeps patch numbering); `refused_from = "0.4.5"`. The release session confirms both numbers.
- CHANGELOG lines go under `## Unreleased`, and each one about a key says plainly what happens if the key is left in (for `bar.toml`/`launcher.toml`: the whole file falls back to the defaults).
- History is moved, never only deleted: to `docs/history/` or already in git.
- Tests first, and each new test or rule is mutated once to prove it bites (CONTRIBUTING.md); the mutation is reverted and named in the lot report.
- Never `flake.lock`; `flake.nix` only in Task 11. Stage by name; read `git diff --cached` before each commit; attribution trailers on every commit.
- Commands run in `nix develop -c …`. Each lot ends green on: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace -q | tail`.
- Measurement: a lot that changes production code (Lots 1–4) is measured back to back against the lot's base commit, per `docs/measurements.md` (daemon startup and steady PSS with `Pss_File`/`Pss_Anon`, `alpheus` TUI, `alpheus-launch`), on pc-simu. The figures go in the lot's tick commit body, not in `measurements.md` (restructured in Lot 6). A comment-only lot proves it instead: `git diff <base> -- 'crates/**.rs'` filtered through `production_code_without_comments` is empty (a one-off check, written in the report).

## Review Focus

1. **A user upgrades with `[wallpaper] set = …` still in `launcher.toml`.** Expected: the file's existing unknown-key path (defaults + one log line naming `set`), and a CHANGELOG line saying so. Pinned by a test in Task 6.
2. **DND tile with no state directory, an unreadable file, or no daemon.** Expected: the tile shows the file's state (absent file = off), a change reports the daemon as absent with the center's existing wording, nothing panics. Pinned in Task 3.
3. **An old daemon answering `unknown word` to a sub-word** (`--quick sound`, `--timer pause`), versus a daemon error that is not "unknown". Expected: the first exits 3 with the generic message naming the option; the second keeps its own exit code and message. Pinned in Task 8.
4. **A warned alias set together with its replacement** (`[tray] tooltips` and top-level `tooltips`; `translucent` and `ghost` in two files). Expected: precedence unchanged from 0.4.3; exactly one log line per start, none on a reload. Pinned in Task 7.
5. **Markdown anchors in F2**: headings with backticks, accents, `&`, or repeated titles. Expected: GitHub's slug rule (lowercase; drop everything but letters, digits, spaces, `-`, `_`; spaces to `-`; a repeat gets `-1`, `-2`); no false failure on today's docs. Pinned in Task 25.

---

## - [x] Lot 1 : the two bugs (A1, A2)

### Task 1: the timer knows `alpheus-lock` (A1)

**Files:** Modify `crates/alpheus-daemon/src/timer/lockscreen.rs` (`LOCKERS`, module comment).

- [ ] **Step 1: failing test** in the file's tests: `alpheus_lock_is_a_known_locker` asserting `is_locker("alpheus-lock")` is true (use the predicate at line ~35 under its real name).
- [ ] **Step 2:** run it, expect FAIL.
- [ ] **Step 3:** add `"alpheus-lock"` to `LOCKERS` (array length 7). Note the `-` suffix rule (`rest.starts_with('-')`) means `alpheus` alone must still be false: add `assert!(!is_locker("alpheus"))` to the same test. Reword the module comment that rests on "hyprlock and hypridle 0.1.7 (the owner's setup)" to the general reason.
- [ ] **Step 4:** run, expect PASS; mutate (drop the entry), see FAIL, revert.
- [ ] **Step 5:** commit `fix(timer): the lock check knows alpheus's own lock screen`.

### Task 2: the DND file's text and the toggle-state reader move to `alpheus-common` (moves, two commits)

**Files:**
- Move: `Saved`, `saved_text`, `parse_saved` (+ their tests) from `crates/alpheus-daemon/src/notify/dnd.rs` to new `crates/alpheus-common/src/dnd_file.rs`, with `DND_FILE` from `crates/alpheus-daemon/src/state_file.rs:30`.
- Move: `crates/alpheus-daemon/src/quick/state.rs` and `StateForm` / `state_form` from `crates/alpheus-daemon/src/config/quick.rs` to new `crates/alpheus-common/src/toggle_state.rs`.
- Modify: `use` lines in the daemon; guard path strings in `crates/alpheus-daemon/tests/guardrails.rs` (Global Constraints: the no-panic and model guards that listed `notify/dnd.rs` / `quick/state.rs` now also read the new common files).

**Interfaces — Produces:**
- `alpheus_common::dnd_file::{Saved, saved_text(Saved) -> String, parse_saved(&str) -> Saved, DND_FILE: &str}`
- `alpheus_common::toggle_state::{StateForm, state_form(&str) -> Result<StateForm, String>, read(state: &str, proc_root: &Path, env: &dyn Fn(&str) -> Option<OsString>) -> Option<bool>, expand, process_running}`

- [ ] **Step 1:** move the DND items; daemon re-imports; `cargo test --workspace -q` green; commit `refactor(common): the do-not-disturb file's text is read in alpheus-common`.
- [ ] **Step 2:** move the toggle-state reader; `read_capped` is already in common; same check; commit `refactor(common): the quick toggles' state reader lives in alpheus-common`.
- [ ] **Step 3:** if a guard list must follow, that path change is a third commit `test(guardrails): the moved readers stay under their guards`.

### Task 3: the center's do-not-disturb tile goes through the daemon (A2, DND)

**Files:** Modify `crates/alpheus-common/src/backends/notifications.rs` (replace the `shell-ctl` backend), `crates/alpheus-center/src/app/worker.rs`; Modify `crates/alpheus-center/tests/guardrails.rs` (`ALLOWED` drops `shell-ctl`, own commit).

**Interfaces:**
- Consumes: `dnd_file::{parse_saved, DND_FILE}` (Task 2), `paths::state_dir()`, `launcher_ipc::{Request::Dnd(DndVerb), exchange_waiting, socket_path}`.
- Produces: `pub struct DaemonDnd { state_dir: PathBuf, socket: PathBuf }` with `DaemonDnd::new(state_dir, socket)`, implementing the existing notifications trait (keep its method names; the worker does not change shape). Reading = file present → on (any `Saved`), absent → off. Changing = `Request::Dnd(DndVerb::On|Off)` answered `Reply::Done`.

- [ ] **Step 1: failing tests** in `notifications.rs` (temp dirs, no real socket path of the session):
  - `the_tile_reads_the_daemons_file`: absent → `false`; empty file → `true`; `until 99` → `true`; `sharing` → `true`.
  - `no_state_directory_reads_off` (Review Focus 2).
  - `a_change_without_a_daemon_says_so`: socket path in an empty temp dir → `Err` whose text equals the center's existing "daemon not running" wording (take it from the displays backend's `ask`, do not invent one).
  - `a_change_is_one_dnd_request`: a test listener on a temp socket receives exactly `encode_request(&Request::Dnd(DndVerb::On))` and answers `done`.
- [ ] **Step 2:** run, expect FAIL (type missing).
- [ ] **Step 3:** implement `DaemonDnd`; drop `const TOOL = "shell-ctl"` and its fakes; wire it in `worker.rs` with `paths::state_dir()` and `socket_path(&paths::runtime_dir())`. Rewrite the module header (no `shell-ctl`, no `wm-set`).
- [ ] **Step 4:** run, PASS; mutate (`absent → true`), FAIL, revert.
- [ ] **Step 5:** commit `fix(center): the do-not-disturb tile reads and changes the daemon's state`; then `ALLOWED` minus `shell-ctl` as `test(center): the command allowlist drops shell-ctl` (array length 11).

### Task 4: the center's Keep awake tile follows `[quick] keep_awake` (A2, Keep awake)

**Files:** Modify `crates/alpheus-common/src/backends/power.rs` (`SessionCommands::load` also reads `keep_awake`), `crates/alpheus-common/src/backends/energy.rs`, `crates/alpheus-center/src/app/worker.rs` and the tile's drawing; Modify `crates/alpheus-center/tests/guardrails.rs` (`ALLOWED` drops `tools-menu`, own commit).

**Interfaces:**
- Consumes: `toggle_state::read` (Task 2), the `Executor`.
- Produces: `SessionCommands { …, keep_awake: Option<KeepAwake> }`, `pub struct KeepAwake { pub toggle: Vec<String>, pub state: String }` (`None` when `toggle` is empty, as the daemon hides its row). `Energy::keep_awake() -> BResult<Option<bool>>` (`None` = state unknown, `state = ""`); `toggle_keep_awake()` runs `toggle` as given. `KEEP_AWAKE_FLAG` (`garder-eveille`) is deleted.

- [ ] **Step 1: failing tests** (FakeExecutor, temp files, a fake `/proc` dir — never the real `/proc`):
  - `keep_awake_is_read_from_quick`: a bar.toml with `keep_awake = { toggle = ["my-awake"], state = "file:/tmp-dir/flag" }` loads both fields; with `toggle = []` → `None`.
  - `the_tile_reads_the_file_form` / `the_tile_reads_the_process_form` / `an_empty_state_is_unknown` (→ `Ok(None)`).
  - `the_toggle_runs_the_configured_argv`: FakeExecutor calls == `["my-awake"]`.
  - `no_keep_awake_says_not_configured`: the center's tile text when `keep_awake` is `None` (draw test on `TestBackend`; the exact wording is an English sentence of the builder's choice, in the style of the Power tab's hidden actions).
- [ ] **Step 2:** run, FAIL.
- [ ] **Step 3:** implement; delete the `tools-menu` path and the flag. Module header rewritten.
- [ ] **Step 4:** PASS; mutate, FAIL, revert.
- [ ] **Step 5:** commit `fix(center): Keep awake follows bar.toml's [quick] keep_awake`; then `test(center): the command allowlist drops tools-menu` (length 10). Docs: `docs/features/control-center.md` lines on both tiles, in the same commit as the code they describe. Measure (Global Constraints), tick Lot 1.

---

## - [x] Lot 2 : the house policy and the expired or dateless keys (B1–B5)

### Task 5: the policy and its table

**Files:** Create `crates/alpheus-common/src/retired.rs`; Modify `crates/alpheus-common/src/lib.rs`, `docs/decisions.md` (new entry "A removed key warns for one release, then is refused", Source: this table and Task 26's test), `CONTRIBUTING.md` (the four rules, in a short section).

**Interfaces — Produces:**
```rust
pub struct RetiredKey { pub file: &'static str, pub key: &'static str, pub replacement: &'static str, pub refused_from: &'static str }
pub const RETIRED_KEYS: &[RetiredKey];
pub fn warning(k: &RetiredKey) -> String; // one fixed sentence: "<file>: <key> is retired, use <replacement>; it is refused from <version>"
```
Entries (filled by Task 7): `colors.toml` 7-key form → 16 roles; `theme.toml` style `translucent` → `ghost`; `bar.toml` `[tray] tooltips` → top-level `tooltips`; `bar.toml` `[resources] graph` → nothing (replacement `"(none, ignored)"`). All `refused_from = "0.4.5"`.

- [ ] **Step 1:** test `each_warning_names_key_replacement_and_version` on a sample entry; FAIL; implement; PASS; commit `feat(common): one table of retired keys and their warning`.
- [ ] **Step 2:** decisions.md entry + CONTRIBUTING section; commit `docs(decisions): a removed key warns for one release, then is refused`.

### Task 6: `[wallpaper] set` / `restart` are removed (B1)

**Files:** spec B1 anchors (`wallpaper.rs` `Retired`/`retired_*`, `launcher/config.rs`, `startup.rs`, the tests, `configuration.md`, `features/wallpaper.md`, `decisions.md` entry), plus `CHANGELOG.md`.

- [ ] **Step 1: failing test** `a_retired_wallpaper_key_is_now_unknown`: a `launcher.toml` with `[wallpaper] set = ["x"]` takes the file's existing unknown-key path (defaults + its log line), asserted the same way the file's other unknown-key tests assert (Review Focus 1). FAIL today (the key is accepted).
- [ ] **Step 2:** delete the retired path; drop the dead `check_command(.., required)` parameter and the "setter" comments; replace the `swaybg` argv fixture of the `fill` test with a neutral name. The decisions entry for the one-release grace is marked superseded by Task 5's policy (it moves in Task 18).
- [ ] **Step 3:** PASS; mutate; revert. CHANGELOG: "`[wallpaper] set` and `restart` are no longer accepted: a `launcher.toml` that still holds them falls back to the defaults, with one log line naming the key."
- [ ] **Step 4:** commit `feat(wallpaper)!: the retired set and restart keys are refused`.

### Task 7: the four dateless aliases warn (B2–B5)

**Files:** `alpheus-common/src/theme/mod.rs` (7-key form), `theme/settings.rs` (`translucent`), daemon `config.rs` (`[tray] tooltips`), `config/resources.rs` (`graph`, range check dropped); `retired.rs` entries; `configuration.md`, `themes.md` (the "still works" promises become "warned, refused from 0.4.5"); `CHANGELOG.md`.

- [ ] **Step 1: failing tests**, one per alias, each asserting (a) the value is still honoured as in 0.4.3, (b) exactly one warning equal to `retired::warning(&entry)` is produced on load, (c) loading twice in one process (a reload) produces none the second time — or, where the loader is pure, that the warning is returned once and the caller logs once per start (test the caller). One test for the both-set case of `[tray] tooltips` (Review Focus 4). Theme warnings go through the theme's existing invalid-file warning channel (center status line, daemon log), not a new one.
- [ ] **Step 2:** FAIL; implement; drop `graph`'s range check; PASS; mutate one; revert.
- [ ] **Step 3:** one commit per alias (`feat(theme): the 7-key colors.toml warns, refused from 0.4.5`, …); CHANGELOG lines in each. Note for the owner in the lot report: his matugen template, if 7-key, will warn (spec question 2). Measure, tick Lot 2.

---

## - [x] Lot 3 : one rule for old daemons, pre-0.1.0 paths, history comments (B6, B7, B9, D7)

### Task 8: `alpheus-launch` has one generic "daemon too old" rule (B6)

**Files:** `crates/alpheus-launch/src/lib.rs:557-805` (the per-verb table), its tests; `docs/cli.md` (exit 3 wording only if it names the table).

**Interfaces — Produces:** `fn too_old(option: &str, error: &str) -> Option<String>`: `Some(message)` when `error` is the daemon's unknown-request or unknown-word answer (the exact `socket::describe` texts the table matches today), else `None`. Message: one fixed sentence naming the option, e.g. "the running daemon is older than this alpheus-launch and does not know `--quick`; restart it". Exit code 3 unchanged.

- [ ] **Step 1: failing tests:** `an_unknown_request_exits_3_naming_the_option`, `an_unknown_word_exits_3_naming_the_option` (`--quick sound`), `another_daemon_error_keeps_its_own_exit` (Review Focus 3). Keep the existing exit-3 tests that still apply; delete the per-row ones.
- [ ] **Step 2:** FAIL; replace the table with `too_old`; PASS; mutate (match only unknown request), FAIL on the word test, revert.
- [ ] **Step 3:** commit `refactor(launch): one rule answers every daemon too old for an option`.

### Task 9: the pre-0.1.0 `PokeAnswer::Older` paths go (B7)

**Files:** spec B7 anchors (`backends/displays.rs`, `launcher_ipc.rs:146-164`, `backends/diagnostics.rs:351-387`, center `diagnostics.rs:343`, `worker.rs:175,310`).

- [ ] **Step 1:** check rule 4 with `git show v0.1.0:crates/…` that `displays` and `failed-refresh` were known to v0.1.0's daemon; quote the two lines in the report.
- [ ] **Step 2:** remove `PokeAnswer::Older` and its branches and tests; an unknown answer now falls in the ordinary error path. Test `an_unknown_request_is_an_ordinary_error` on the poke client.
- [ ] **Step 3:** commit `refactor(common): no compatibility path for daemons older than 0.1.0`.

### Task 10: history comments say today's reason; test-only code is test-only (B9, D7)

**Files:** B9 anchors (`settings.rs:440-445`, center `theme.rs:328`, `launcher/config.rs:264-277`, `launcher_ipc.rs:56-57`); D7: `deadline.rs:36` `armed`, `launcher_ipc::split_lines`, `theme::settings::parse_settings`.

- [ ] **Step 1:** rewrite the B9 comments (behaviour unchanged).
- [ ] **Step 2:** `armed` behind `#[cfg(test)]` (drop its `allow(dead_code)`); `split_lines` and `parse_settings` become `#[cfg(test)]` or private, whichever compiles with callers; `cargo clippy` clean.
- [ ] **Step 3:** two commits (`docs(code): …`, `refactor: test-only helpers are compiled only for tests`). Measure Lot 3, tick.

---

## - [x] Lot 4 : traces of replaced programs (C1–C7)

### Task 11: comparison scaffolding and three dev-shell packages go (C1)

**Files:** `crates/alpheus-daemon/tests/cpu/outside.rs` (setter comparisons ~197-258, hyprlock comparison ~288-493, `ALPHEUS_HYPRLOCK_CONF`); `flake.nix` (`wbg`, `awww`, `hyprlock`).

- [ ] **Step 1:** delete; keep `wallpaper_swaybg_on_the_drawn_images`. `cargo test --release -p alpheus-daemon --test cpu -- --list` still lists it.
- [ ] **Step 2:** `nix develop -c true` evaluates; `git diff --cached` shows no `flake.lock`.
- [ ] **Step 3:** commit `test(cpu): drop comparisons for decisions already taken`, then `build(nix): the dev shell drops wbg, awww and hyprlock`.

### Task 12: two moves (C6, C7)

- [ ] **Step 1:** `git mv crates/alpheus-common/src/fallback.rs …/terminal.rs` and `fallback/` → `terminal/`; `mod`/`use` lines; guard path strings in the same commit if any. Commit `refactor(common): fallback becomes terminal, its only content`.
- [ ] **Step 2:** `git mv` `hypr-evenements.txt` → `hypr-events.txt`, `niri-evenements.jsonl` → `niri-events.jsonl` (find them with `git ls-files | grep evenements`) and their `include_str!`/paths. Commit `test(fixtures): English names for the event recordings`.

### Task 13: comments and fixtures stop naming the owner's tools (C5)

**Files:** the C5 list; fixture source `tools-menu` → `my-menu` (~12 files, `git grep -l '"tools-menu"' crates`); `docs/cli.md:218`.

- [ ] **Step 1:** rewrite comments generically; rename fixture strings outside `guardrails.rs`; commit `test: fixtures use a neutral menu name`.
- [ ] **Step 2:** in `guardrails.rs`, strings only, assertions identical; `git diff` shows only string literals changed; own commit `test(guardrails): neutral fixture names, assertions unchanged`.
- [ ] **Step 3:** `git grep -n 'tools-menu\|shell-ctl\|wm-set' crates` remaining hits each justified in the report (`wm-set` default stays, spec follow-up; `tools-menu.md` page names stay).

### Task 14: install, compositors, README, wallpaper and lock pages say today's truth (C2–C4)

**Files:** `docs/features/wallpaper.md` (setter table out), `docs/features/lock.md` ("Wiring, for the owner" → generic wiring: an idle daemon's lock command = `alpheus-lock`), `docs/install.md`, `docs/compositors.md`, `README.md`.

- [ ] **Step 1:** rewrite per spec C2–C4: bind `alpheus` (or `alpheus-launch --center`), float app id `alpheus`; Mango and Sway are daily and tested for real; Hyprland and niri supported, tested against fakes and recordings; README examples lead with Mango or Sway.
- [ ] **Step 2:** one commit per page group (`docs(install): …`, `docs(compositors): …`). Measure Lot 4 (Task 12 touched production code), tick.

---

## - [x] Lot 5 : comments in code say today's reason (E1–E4)

The search that finds the hits is F1's own pattern (Task 25), run now by hand:
`git grep -nE '//.*(\b(Task|Lot) [0-9]|plan(.s)? (Decision|bound|Task)|spec §|spec Acceptance|this delivery|Renamed from|now removed|docs/superpowers/)' crates` plus E2's narration words (`used to`, `no longer`, `as before`).

### Task 15: `alpheus-lock`, `alpheus-common`, `alpheus-center`, `alpheus-launch` and the small crates (E1–E3)

- [ ] **Step 1:** rewrite each hit to the present reason, or point at `docs/features/<page>.md` / a decisions entry by title. Where a spec holds the only explanation, copy the needed paragraph into the feature page first (same commit). The 44 `alpheus-lock` lines citing the v1 spec: `docs/features/lock.md` is the target.
- [ ] **Step 2:** the E3 false comments in these crates corrected.
- [ ] **Step 3:** the pattern above returns nothing in these crates. One commit per crate (`docs(lock): comments state today's reasons`, …).

### Task 16: `alpheus-daemon` (E1–E3)

- [ ] Same three steps for `crates/alpheus-daemon` (the `See: docs/superpowers/specs/…` headers become feature-page pointers). Comments inside `guardrails*.rs` are text-only edits in their own commit.

### Task 17: AGENTS.md and ARCHITECTURE.md name every crate (E4)

- [ ] **Step 1:** AGENTS.md "The code": all 12 `crates/*`, one line each; `alpheus-launch` its own crate.
- [ ] **Step 2:** ARCHITECTURE.md crate table complete (`alpheus-lock`, `alpheus-polkit`, `alpheus-polkit-prompt`, `alpheus-keyring-prompt`, `alpheus-pinentry`, `alpheus-card`, `alpheus-paint`), plus the wallpaper (decode thread, background surfaces).
- [ ] **Step 3:** commit `docs(agents): every crate is named`. Comment-only check (Global Constraints), tick Lot 5.

---

## - [x] Lot 6 : decisions, measurements, work files (E5–E7)

### Task 18: `decisions.md` keeps current decisions (E5)

**Files:** `docs/decisions.md`; Create `docs/history/decisions-superseded.md`; Create `docs/superpowers/notes/2026-12-06-trial-statuses.md`.

- [ ] **Step 1:** move the superseded entries whole (the 8 of the spec, plus the wallpaper grace entry of Task 6), each preceded by "Replaced by: <title>"; `decisions.md` header points to the history file. The 1578 entry ("no more system pieces are replaced") moves too, replaced by the polkit, lock, keyring and wallpaper entries.
- [ ] **Step 2:** "six styles" text without `translucent`; the 5 stale `Source:` test names corrected (Task 26's check finds them: run its logic by hand, or write it first if simpler).
- [ ] **Step 3:** the 66 "awaiting confirmation at the trial" entries listed in the notes file as a table (title, date, one empty column "settled / reopen"); statuses in `decisions.md` unchanged (spec question 3). The exec session shows this file to the owner.
- [ ] **Step 4:** commits `docs(decisions): superseded entries move to docs/history`, `docs(decisions): sources name existing tests`.

### Task 19: `measurements.md` keeps current figures (E6)

**Files:** `docs/measurements.md`; Create `docs/history/measurements-log.md`.

- [ ] **Step 1:** keep: Method, How to run, Memory (comparison, one current component table), non-resident parts, polkit, keyring, CPU budgets, X230t factor, lock. Move: every "surface plan, Task N", "lightening pass" lot, "menus plan" section and per-delivery rows, in their order, to the log, which opens with one line saying what it is.
- [ ] **Step 2:** the component table has a `### Latest delivery` subsection: the only place a "vs. the delivery before this one" row may live (Task 26 pins it).
- [ ] **Step 3:** links into moved sections updated (`git grep -n 'measurements.md#'`). Commit `docs(measurements): per-task logs move to docs/history`.

### Task 20: `docs/superpowers/` says it is history (E7)

- [ ] Create `docs/superpowers/README.md` (work files of finished or ongoing plans, never a statement of today; checkboxes are not status; code never cites them); `git mv docs/superpowers/bugs/machine-id-abort.md docs/superpowers/bugs/resolved/`. Commit `docs(superpowers): the work files say what they are`. Tick Lot 6.

---

## - [x] Lot 7 : guards cover what they claim (D1–D6)

Every commit of this lot touches a guard file: each alone, each only widening or correcting text.

### Task 21: the guards that missed new files (D1)

- [ ] **Step 1:** `quick/more.rs` joins `the_quick_panel_has_no_panicking_path` and `QUICK_MODEL_FILES`; `NO_THREAD_NOR_COMMAND` membership follows `quick/app.rs`'s today (report which). `notify/battery_alert.rs` joins `the_notification_server_has_no_panicking_path`.
- [ ] **Step 2:** all green (if a widened guard fails, the production code is fixed, never the list). Commit `test(guardrails): the quick and notification guards cover their newer files`.

### Task 22: a list in a guarded folder must name every file (D2)

**Files:** `crates/alpheus-daemon/tests/support/files.rs` (helper); `guardrails.rs` (callers).

**Interfaces — Produces:** `pub fn folder_fully_listed(list: &[&str], folder: &Path, excluded: &[(&str, &str)]) -> Vec<String>` — the `.rs` files under `folder` (relative names, as the lists write them) neither in `list` nor in `excluded` (`(name, reason)`, reason non-empty). Callers assert the result is empty with a message naming the files and saying "list it or exclude it with a reason".

- [ ] **Step 1: failing test** in the support's own tests with a temp folder: an unlisted sibling is returned; an excluded one is not; an empty reason panics.
- [ ] **Step 2:** implement; apply to each literal list over a folder (about 35; the report lists each list and its folder, and every exclusion with its reason). Existing `unmatched_entries` (missing files) stays: the two directions together.
- [ ] **Step 3:** mutate (add an empty `.rs` under a guarded folder) → FAIL, remove. Commits: helper, then callers.

### Task 23: allowlists checked both ways; crate lists derived (D3, D4)

- [ ] **Step 1 (D3):** center `ALLOWED` and each log-word list: the test records what its own exercise reached and asserts every entry was reached at least once ("entry never used: …"). Mutate by adding a dead entry → FAIL.
- [ ] **Step 2 (D4):** `boundaries.rs` `dbus_stays_in_the_daemon` and `nucleo_stays_in_the_daemon` read the workspace members from the root `Cargo.toml` (`[workspace] members`, parsed with the `toml` already in dev-deps, or a line scan), minus a `const EXCEPTIONS: &[(&str, &str)]` (crate, reason) — e.g. `alpheus-polkit` / `alpheus-keyring-prompt` may use D-Bus. Mutate by adding a fake member name → it is checked.
- [ ] **Step 3:** two commits.

### Task 24: guard text and production-code reading corrected (D5, D6)

- [ ] **Step 1 (D5):** `crates/alpheus-daemon/tests/guardrails_center.rs` uses `support/code.rs` `production_code` (add the `#[path]` module) instead of `split("#[cfg(test)]")`; test of the support function with an early `#[cfg(test)]` field already exists or is added.
- [ ] **Step 2 (D6):** the `dbus_crossroads` doc comments, the "20 → 17" arithmetic, `a_malformed_call_is_answered_with_crossroads_error` renamed to what it checks; the vacuous check stays (frozen record).
- [ ] **Step 3:** two commits. Tick Lot 7.

---

## - [ ] Lot 8 : the rules that make it hold (F1–F8, D8)

### Task 25: the `durability` target: comments, paths, crates (F1, F2, F3)

> Lot 7 lessons, for Lot 8: F1's pattern misses history told through a replaced library's name (`src/session_bus/watcher.rs` doc comments ~30, 81, 97, 119, 224 and the test `introspection_is_what_crossroads_wrote` describe the wire contract as "what crossroads sent"): rewrite them in the present tense in this lot (E2), whether or not the rule catches them. The root `Cargo.toml` comment on `dbus` ("Daemon and alpheus-polkit only") misses `alpheus-keyring-prompt`, and a stray tray-watcher comment sits before `png`. `size_ceiling` is red at 19894963 and 03c3cbf4 (green from 082e5a1a): squash or keep them together at merge. The support modules' own tests run once per guard target that includes them (four times); harmless, left as is.

**Files:** Create `crates/alpheus-common/tests/durability.rs` and `crates/alpheus-common/tests/durability/` (one module per rule if it grows); reuse `crates/alpheus-daemon/tests/support/code.rs` through `#[path = "../../alpheus-daemon/tests/support/code.rs"]`.

**Interfaces — Produces:** in the target, `fn comments(text: &str) -> Vec<(usize, String)>` (line number, comment text; built on the same lexer as `without_comments`, raw strings and string literals excluded), `fn markdown_links(text: &str) -> Vec<(usize, String)>`, `fn slug(heading: &str) -> String` (Review Focus 5 rule).

- [ ] **Step 1: failing tests of the helpers** (`comments` skips `"// not a comment"` in strings and raw strings; `slug("The `dnd` file & you") == "the-dnd-file--you"`; repeated headings get `-1`).
- [ ] **Step 2: rules:**
  - `no_comment_cites_plans_or_narrates_history` (F1): the pattern of Lot 5 over every `crates/**/*.rs` comment.
    Lot 5 found the pattern too narrow and too loose: match case-insensitively (`Spec § 1:` slipped by), join a comment block before matching (a citation split over two `///` lines slipped by), add `(plan, Decision N)` and `spec "Section"` forms, and put word boundaries on the narration words (`used to` matched "refused to", `as before` matched "arenas before"). About 70 `no longer` comments describe runtime state, so `no longer` cannot be in the rule as a bare phrase.
  - `cited_paths_exist` (F2): `docs/…`/`crates/…` paths in comments, and relative Markdown links (with anchors) in `docs/**/*.md`, `README.md`, `AGENTS.md`, `CONTRIBUTING.md`; skip `docs/superpowers/`, `docs/history/`, `docs/wiki/` as sources and targets; skip `http(s):` links.
  - `every_crate_is_documented` (F3): each `crates/*` directory appears in AGENTS.md "The code" and ARCHITECTURE.md's crate table.
- [ ] **Step 3:** green on the cleaned tree; mutate each (seed a `// Task 3` line, a dead link, a fake `crates/x` dir in a temp copy or a parameterised inner function) → FAIL, revert. CONTRIBUTING.md drops the manual `lychee` step for internal links. Commit `test(durability): comments, links and crates stay current`.

### Task 26: decisions, retired keys, measurements (F4, F5, F8)

- [ ] `decisions_stay_current` (F4): every backticked name in a `Source:` line resolves to a `fn <name>` somewhere under `crates/`; no entry body contains "Superseded"; every quoted title cross-reference resolves to a heading. Lot 6 lessons: a `Source:` line also names struct fields (`recently_closed`, `power_after_unblock`), a kernel symbol (`get_residency`) and commit hashes (`a42b66b9`, `a66d350a`); the rule checks only names that look like tests (or those entries are reworded), never an allowlist. "Superseded" is matched outside link targets (`history/decisions-superseded.md` is linked from the header and the wallpaper entry); a quoted title may resolve to a heading of `docs/history/decisions-superseded.md` when it is a link there.
- [ ] `retired_keys_have_an_end` (F5): for each `RETIRED_KEYS` entry, if the workspace version (`env!("CARGO_PKG_VERSION")`, compared numerically) ≥ `refused_from`, fail with "refuse <key> now (policy step 2)". Plus a source check that each retired path in the code names its table entry (the builder picks the marker, e.g. the call to `retired::warning`), so an alias outside the table fails.
- [ ] `measurements_stay_current` (F8): no heading in `docs/measurements.md` matching `Task \d|Lot \d|plan, Task`; "vs. the delivery before this one" only under `### Latest delivery`.
- [ ] Mutate each, revert. Commit `test(durability): decisions, retired keys and measurements stay current`.

### Task 27: every `#[ignore]` suite has a command (D8, F7) and the rules are written down

**Files:** Create `tests/ignored.sh`; Modify `AGENTS.md` (Commands), `CONTRIBUTING.md` ("What a comment and a doc may say"), `docs/STYLE.md` §2 (one sentence).

- [ ] **Step 1:** `tests/ignored.sh` runs each test target that holds `#[ignore]` tests, one `cargo test -q -p <crate> --test <target> -- --include-ignored` line per target (release and `--test-threads=1` where the target's doc comment requires it), under `nice -n 19`, each in the isolated harness the target already uses; `set -eu`; a `--list` flag prints the targets. Never run against the session (AGENTS.md).
- [ ] **Step 2:** `ignored_suites_are_listed` (F7) in `durability.rs`: every `crates/*/tests/*.rs` target (and `src` unit test modules, under the crate's lib target) containing `#[ignore` appears in `tests/ignored.sh`. Mutate by removing a line → FAIL.
- [ ] **Step 3:** docs: AGENTS.md names the recipe; CONTRIBUTING.md section (F1–F8 in one paragraph each line); STYLE.md §2 sentence: "a comment never narrates history or cites a work file". Commits: recipe + test, then docs. Tick Lot 8.

After Lot 8: final review of the whole branch in its own session; merge only on the owner's go.
