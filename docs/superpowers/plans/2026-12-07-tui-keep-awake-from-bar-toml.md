# The control center's Keep awake follows bar.toml: the remaining delta

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** finish the spec. Most of it already shipped; what is left is to hide the Keep awake tile when it is not configured, and to refuse an invalid `[quick] keep_awake` the way the daemon does.

**Architecture:** `SessionCommands` (`alpheus-common/src/backends/power.rs`) is the control center's one reader of bar.toml's `[quick]`. It gains the daemon's checks of `keep_awake`, so a bar.toml the bar falls back on is also a fallback for the TUI. The Home tab's items, tiles, palette and refresh list then follow `app.session.keep_awake`, the way the Power tab's buttons follow `session.shows`.

**Tech Stack:** Rust, ratatui (`alpheus-center`), `toml`/serde (`alpheus-common`), insta snapshots, `FakeExecutor`.

**Spec:** `docs/superpowers/specs/2026-12-07-tui-keep-awake-from-bar-toml-design.md`

## Already on main, not redone here

The spec describes the code as it stood before the durability plan's Lot 1 (`docs/superpowers/plans/2026-12-06-durability.md`). Commits `ba400735` and `5ed3a6a1` (2026-12-06) already deliver these parts of the spec:

- `Energy` runs `[quick] keep_awake.toggle` as given and reads `.state` (`backends/energy.rs`, `KeepAwake` in `power.rs`).
- `state_form` and the state reader live in `alpheus-common/src/toggle_state.rs`; the daemon imports them (`alpheus-daemon/src/config/quick.rs:4`). That is the spec's "move" commit, already made.
- An empty `state` draws `·` and pressing the tile still runs the toggle (`App::toggle_unknown`).
- `tools-menu` and `garder-eveille` appear nowhere in `crates/`. `docs/compositors.md:171` already lists the TUI's tile under `[quick] keep_awake`.
- The toggle runs through `run_ok`: timed and checked, like the TUI's other actions. Changing that is out of this plan's scope.

**Still to do, from the spec:**
1. hide the tile when there is no `toggle` (today it shows "Keep awake is not configured in bar.toml's [quick]");
2. treat an invalid `keep_awake` as "bar.toml invalid", which hides the tile;
3. bring the docs and the changelog in line.

## Global Constraints

- No new dependency, thread, timer or polling. The only cost change is one fewer read when the tile is hidden.
- Never run a real command in a test: `FakeExecutor` only (AGENTS.md).
- No log line or toast carries the toggle's command, its arguments or the state path. The existing guardrails in `crates/alpheus-daemon/tests/guardrails.rs` stay green and are not loosened.
- The checks match the daemon's `check_quick` (`alpheus-daemon/src/config/quick.rs:92-125`) for `keep_awake`: blank program, an argument containing NUL, a `state` without a `toggle`, and a `state` that `state_form` refuses.
- Everything in English. One logical change per commit; each commit carries its docs.

## Review Focus

1. **A bar.toml with a `[quick]` that has no `keep_awake`, or no bar.toml at all.** Today's test App uses `SessionCommands::default()` (`keep_awake: None`), so after the change every existing Home snapshot would silently lose its fourth tile. `testing::app()` must configure Keep awake so the existing snapshots keep it; a new snapshot shows the three-tile row. (Task 2)
2. **Focus or a click on the energy profile card once the tile is gone.** `PROFILE` is index 6 today and becomes 5. A hard-coded constant would make a click on the profile card land on nothing, or on the wrong item. (Task 2, test `hidden_keep_awake_shifts_the_profile_item`)
3. **No silent retry, no failure mark for a tile that does not exist.** When not configured, `Domain::KeepAwake` is never sent to the worker: the backend's `NotConfigured` error would otherwise mark the domain failed and be retried every 15 s. (Task 2)
4. **The palette.** "Keep awake" is offered only when the tile is. (Task 2)
5. **`state = "file:"` (empty path) or `"proc:x"` (unknown form) with a valid toggle.** The bar refuses the whole file. The TUI must say "bar.toml invalid: quick.keep_awake.state: …" and fall back to the defaults, not show a tile reading `·` forever. (Task 1)

---

## - [x] Lot 1 : hide the unconfigured tile, refuse an invalid keep_awake (Tasks 1–3)

### Task 1: `SessionCommands::from_text` refuses an invalid `[quick] keep_awake`

**Files:**
- Modify: `crates/alpheus-common/src/backends/power.rs:77-94` (`from_text`) and its test module
- Read: `crates/alpheus-daemon/src/config/quick.rs:92-125` (the reference checks), `crates/alpheus-common/src/toggle_state.rs` (`state_form`)

**Interfaces:**
- Consumes: `alpheus_common::toggle_state::state_form(&str) -> Result<StateForm, String>`.
- Produces: `SessionCommands::from_text(&str) -> Result<SessionCommands, String>`, same signature, now `Err` for an invalid `keep_awake`. `load` is unchanged: it already turns `Err(m)` into the defaults (with `keep_awake: None`) and `"bar.toml invalid: {m}"`.

- [x] **Step 1: Write the failing tests** in `power.rs`'s tests:

```rust
#[test]
fn an_invalid_keep_awake_is_refused_like_the_daemon_refuses_it() {
    for (text, want) in [
        ("[quick]\nkeep_awake = { toggle = [\" \"] }", "quick.keep_awake.toggle: the program is blank"),
        ("[quick]\nkeep_awake = { toggle = [\"a\", \"b\\u0000\"] }", "quick.keep_awake.toggle: an argument holds a NUL"),
        ("[quick]\nkeep_awake = { state = \"file:/x\" }", "quick.keep_awake.state without a toggle"),
        ("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"proc:x\" }", "quick.keep_awake.state: "),
    ] {
        let err = SessionCommands::from_text(text).unwrap_err();
        assert!(err.starts_with(want), "{text}: {err}");
    }
}

#[test]
fn an_invalid_keep_awake_falls_back_with_the_invalid_message() {
    // load() through a temp file holding the "proc:x" case: defaults, keep_awake None,
    // message starting "bar.toml invalid: quick.keep_awake.state: ".
}

#[test]
fn a_valid_keep_awake_is_kept() {
    let c = SessionCommands::from_text("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"process:x\" }").unwrap();
    assert_eq!(c.keep_awake, Some(KeepAwake { toggle: vec!["a".into()], state: "process:x".into() }));
}
```

- [x] **Step 2: Run them and check they fail**: `nix develop -c cargo test -q -p alpheus-common power:: 2>&1 | tail`. Expected: the first two fail (today every case is `Ok`).
- [x] **Step 3: Implement.** In `from_text`, check the raw `keep_awake` before building it, using the daemon's messages word for word: `"{key}: the program is blank"`, `"{key}: an argument holds a NUL"`, `"quick.keep_awake.state without a toggle (the row shows only with one)"`, `"quick.keep_awake.state: {m}"` from `state_form`. A `state` given with an empty `toggle` is an error, no longer silently dropped. The four session commands keep their current leniency: the Power tab already hides a blank one, and changing that is outside the spec.
- [x] **Step 4: Run the tests and check they pass**, then mutate: remove the `state_form` call and check that test case 4 fails; restore it.
- [x] **Step 5: Commit** `fix(common): the control center refuses an invalid [quick] keep_awake as the bar does`. The body says why: a bar.toml the bar falls back on must not leave the TUI with a tile reading `·` forever. Update the doc comment of `from_text` ("Unreadable text" → "unreadable or invalid text").

### Task 2: the Home tab hides Keep awake when it has no toggle

**Files:**
- Modify: `crates/alpheus-center/src/app/home.rs:17-29` (`items`), `crates/alpheus-center/src/app/mod.rs:646` (call site) and the refresh loop at `:559-570`, `crates/alpheus-center/src/app/action.rs:333-339` (`palette_entries`), `crates/alpheus-center/src/ui/home.rs:49-56,171-200` (index constants, tile row), `crates/alpheus-center/src/app/mod.rs` `testing` module (`app()`/`full_session()` around `:1008-1035`)
- Modify: `crates/alpheus-common/src/backends/energy.rs:1-6` (header: "With no toggle configured the tile says so" → the tile is hidden; the `NotConfigured` error stays as the backend's safety net)
- Test: `crates/alpheus-center/src/ui/home/tests.rs`, `crates/alpheus-center/src/app/tests.rs`, `crates/alpheus-center/src/app/action.rs` tests

**Interfaces:**
- Consumes: `App::session: SessionCommands`, whose field `keep_awake: Option<KeepAwake>` is `None` when not configured (or after Task 1's fallback).
- Produces: `home::items(session: &SessionCommands) -> Vec<Item>`, the same parameter as `power::items`.

- [x] **Step 1: Write the failing tests:**
  - `app/tests.rs` `home_items_follow_keep_awake`: with `a.session.keep_awake = None`, `a.items()` is `[Slider(Volume), Slider(Brightness), Toggle(Wifi), Toggle(Bluetooth), Toggle(Dnd), Profile]`; with `Some(..)` it is today's seven items.
  - `ui/home/tests.rs` `hidden_keep_awake_shifts_the_profile_item`: render without Keep awake; the hit region of the profile card maps to item index 5, and no hit region carries `ToggleId::KeepAwake`.
  - `ui/home/tests.rs` `home_dashboard_without_keep_awake`: an insta snapshot of the three-tile row (Wi-Fi, Bluetooth, Do not disturb, sharing the width through `split(.., 3)`).
  - `action.rs` `the_palette_drops_keep_awake_when_unconfigured`: `palette_entries(.., &SessionCommands::default())` holds no "Keep awake"; with a configured `keep_awake` it does. Move the "Keep awake" expectation out of `the_palette_lists_every_action` (which passes the default session) into the configured case.
  - `app/tests.rs` `an_unconfigured_keep_awake_is_never_read`: on the Home tab with `keep_awake: None`, the domains the refresh step requests never contain `Domain::KeepAwake`, on the first load or at a later tick.
- [x] **Step 2: Run them and check they fail**: `nix develop -c cargo test -q -p alpheus-center 2>&1 | tail`.
- [x] **Step 3: Implement.**
  - `home::items(session)` leaves out `Toggle(KeepAwake)` when `session.keep_awake.is_none()`.
  - In `ui/home.rs`, `PROFILE` and `KEEP_AWAKE` stop being fixed constants. Take the profile's index from `app.items()` (its position of `Item::Profile`); the tile row is `split(.., n)` with `n = 3 | 4`.
  - `palette_entries` filters `Command::ToggleKeepAwake` on `session.keep_awake.is_some()`.
  - The refresh loop skips `Domain::KeepAwake` when not configured.
  - `testing::app()` gets a configured `keep_awake` (toggle `["keep-awake-test"]`, state `""`), so every existing snapshot keeps its four tiles unchanged.
- [x] **Step 4: Run the tests and check they pass**; `cargo insta` shows only the new snapshot and no change to the existing ones. Mutate: make `home::items` always include the tile and check that `home_items_follow_keep_awake` and the profile-index test fail; restore it.
- [x] **Step 5: Commit** `fix(center): the Home tab hides Keep awake when bar.toml gives it no toggle`. The body says why: the owner's choice A in the spec, in line with the bar's hidden row and the Power tab's hidden buttons. In the same commit, update the docs below.
  - `docs/features/control-center.md:833-836`: replace "With no `toggle` the tile says `Keep awake is not configured…`" with: the tile, its palette entry and its read are absent with no `toggle`, or when bar.toml is absent or invalid. Update the sketch at `:795` and `:822` if it implies four tiles unconditionally.
  - `docs/configuration.md:280`: "The keep-awake row." → "The keep-awake row, and the control center's Keep awake tile (hidden with no `toggle`)."
  - `CHANGELOG.md` *Unreleased › Fixed*, the entry "The control center's two tiles": "says it is not configured when there is none" → "is hidden when bar.toml gives it no toggle, and a bar.toml whose `keep_awake` the bar refuses now hides it too".

### Task 3: whole-workspace checks and the cost

**Files:** none changed unless a check fails.

- [x] **Step 1:** `nix develop -c cargo fmt --all --check`, `nix develop -c cargo clippy --workspace --all-targets -- -D warnings`, `nix develop -c cargo test -q --workspace 2>&1 | tail`. All three exit 0.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon --test guardrails 2>&1 | tail`: green and unmodified (`git diff main -- crates/alpheus-daemon/tests/guardrails.rs` is empty).
- [x] **Step 3:** `grep -rn "tools-menu\|garder-eveille" crates/alpheus-common/src crates/alpheus-center/src crates/alpheus/src` prints nothing.
- [x] **Step 4:** Cost. The `alpheus` TUI's PSS, back to back against this branch's base commit, per `docs/measurements.md`. Expected: no measurable change; the figure goes in the lot's tick commit body. The daemon is not touched by this plan (`git diff main --stat -- crates/alpheus-daemon/src` is empty), so it is not measured.
- [x] **Step 5:** tick Lot 1 in this plan and commit `docs(plan): Lot 1 of the Keep awake delta done`.

### Lot 1 notes (2026-12-07)

- Commits: `43642f9c` (Task 1), `c3fa66a4` (Task 2), `676ee610` (doc counts after review).
- Departures, approved in review: `App::with_session` so the first refresh follows bar.toml;
  `profile_index` computed from `keep_awake.is_some()` and checked against `items()`;
  `Tab::read_domains` in `app/action.rs` (`app/mod.rs` stays under its size ceiling).
- Task 3 Step 3: the grep prints 4 lines, all in `toggle_state.rs`'s `#[cfg(test)]` module, on
  main before this plan; left as they are.
- Cost: `alpheus` TUI PSS, 3 back-to-back pairs against 254c4160: start 3157 → 3033 KB (the
  unconfigured read is skipped), after the tab tour and 20 cycles unchanged within 4 KB.
- Known limit, within the spec: only `keep_awake` mirrors the daemon's `check_quick`. A bar.toml
  the bar refuses for another reason (`step`, `dnd_until`, `night_light.state`, an unknown key)
  still leaves the control center on the configured values.
