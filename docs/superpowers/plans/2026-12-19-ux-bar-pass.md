# UX pass 3, the bar: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Tooltips name the secondary clicks; media, privacy, Shield and the timer get a tooltip; the calendar names its keys.

**Architecture:** `tooltips.rs` gains `clicks(bar, m) -> Option<String>` and `module(bar, m) -> Option<String>` (base text, then clicks); `wayland/pointer.rs`'s hover fire calls `module`. New base functions `media`, `privacy`, `shield`, `timer` in `tooltips.rs`, wired in `modules.rs`. The calendar's `render` pushes one dim row.

**Tech Stack:** Rust, the daemon's bar.

**Spec:** `docs/superpowers/specs/2026-12-19-ux-bar-pass-design.md`

## Global Constraints

- Nothing resident; the text is built when the tooltip shows, as today.
- English; no private field (track, app, device name) in any tooltip.
- Commands: `nix develop -c cargo test -q -p alpheus-daemon --lib tooltips features::calendar session_bus::hover actions`, then the ratchets, guardrails, clippy, fmt and the doc paths test.

## Review Focus

- A module whose base tooltip is None (a feed waiting): no tooltip at all, not clicks alone.
- `quick` not in `modules`: the volume's left goes to the tab; the legend must not claim the panel (left is never named, so only check right/middle/wheel stay right).
- `[bindings.volume] middle = "none"`: no `middle:` part.
- `[actions] open_tab` set: the right click still says the tab.
- The privacy module while nothing is captured: no tooltip.

---

### Task 1: The click legend

**Files:** Modify `crates/alpheus-daemon/src/tooltips.rs`, `wayland/pointer.rs:268`; Test: `crates/alpheus-daemon/src/tooltips/tests.rs`.

- [ ] **Step 1: Failing tests.** `the_volume_tooltip_names_its_clicks`: a ready sink at 40 % → `module(bar, Volume) == "Volume 40 % · right: Sound tab · middle: mute · wheel: volume"`. `a_binding_changes_the_legend`: `[bindings.volume] middle = "none"` drops `middle:`; `right = ["foo"]` reads `right: your command`; `wheel_up = "launcher"` reads `wheel up: launcher · wheel down: volume down`. `no_base_text_no_tooltip`: sound waiting → `module` None. `the_legend_follows_the_dispatch`: for each module with a tooltip, default config with `quick`, for Right, Middle and WheelUp: the legend names the button iff `actions::action`, `toggles_dnd`, `timer_middle` or `media_control` acts.
- [ ] **Step 2:** run, watch them fail.
- [ ] **Step 3:** implement `clicks` and `module`; pointer.rs calls `tooltips::module`.
- [ ] **Step 4:** run; mutate (drop the binding override; name a button the dispatch ignores) and watch each fail.
- [ ] **Step 5: Commit** `feat(bar): a tooltip names what the right and middle clicks and the wheel do`.

### Task 2: Tooltips for media, privacy, Shield and the timer

**Files:** Modify `tooltips.rs`, `modules.rs`; Test: `tooltips/tests.rs`, the guardrail `tooltips_name_no_private_field` stays green.

- [ ] **Step 1: Failing tests.** media playing → `Playing · middle: play/pause · wheel: track`; nothing playing → None; privacy active → starts with `Capture in progress`, inactive → None; Shield on → `Shield mode on · right: Network tab`; timer at rest → `Focus timer · middle: pause`… as the dispatch says.
- [ ] **Step 2:** run, fail. **Step 3:** implement. **Step 4:** run, mutate, fail.
- [ ] **Step 5: Commit** `feat(bar): media, privacy, Shield and the timer have a tooltip`.

### Task 3: The calendar names its keys

**Files:** Modify `crates/alpheus-daemon/src/features/calendar/mod.rs` (`render`); Test: its tests and snapshots.

- [ ] **Step 1:** failing test `the_calendar_names_its_keys`: the last rendered row reads `← → month · esc close`. **Step 2:** fail. **Step 3:** implement (dim). **Step 4:** run, accept the snapshot after reading its diff.
- [ ] **Step 5:** `docs/features/bar.md`, `docs/features/calendar.md`, `CHANGELOG.md`; checks; **Commit** `feat(calendar): the popup names its keys`.
