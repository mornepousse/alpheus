# UX pass 2, the launcher: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** The All mode's empty field lists the working prefixes, and the footer names `Ctrl+⏎` where it differs from Enter.

**Architecture:** The placeholder becomes a `Cow<'a, str>` built in `view/panel/launcher.rs::sheet` from the launcher's config and state; `view/panel.rs` cuts it at a ` · ` boundary when it does not fit. The footer gains three static hint arrays chosen in `hints()`.

**Tech Stack:** Rust, the daemon's launcher view.

**Spec:** `docs/superpowers/specs/2026-12-19-ux-launcher-pass-design.md`

## Global Constraints

- Nothing resident: no new field on `Launcher`, no thread, no timer.
- Every footer fits 58 cells by the existing test's measure.
- Commands: `nix develop -c cargo test -q -p alpheus-daemon --lib features::launcher`, then clippy and fmt on the touched files.

## Review Focus

- A configured `[prefixes] tools = ""` or `files = ""`: the item is left out, not shown as ` tools`.
- `recent_files = 0`: `~ files` is left out even with `prefixes.files` set.
- A box at its narrowest (60 columns): the placeholder ends on a whole item.
- `--password`, dmenu, `--calc`, the switcher, the Tools mode: no prefix placeholder.
- `copy = []`: the calculator footer has no Copy and no Copy all.

---

### Task 1: The placeholder lists the prefixes

**Files:** Modify `crates/alpheus-daemon/src/features/launcher/view/sheet.rs` (`Field::placeholder: Cow<'a, str>`), `view/panel.rs` (draw, cut), `view/panel/launcher.rs` (`fn prefix_placeholder(l: &Launcher) -> String`), the other `Field { … }` sites; Test: `view/panel/launcher/tests.rs`, `view/panel.rs`'s tests.

- [ ] **Step 1: Failing tests.** `the_empty_all_field_lists_the_working_prefixes`: default config in the 232×49 panel, row 0 contains `? web · : symbols · / tools · ~ files · $ shell · > commands · 2+2 maths` (no `"`: clipboard off), and after typing `x` contains none of it. `a_prefix_that_is_off_is_left_out`: `search = ""` drops `? web`, `prefixes.tools = ""` drops `/ tools`, `recent_files = 0` drops `~ files`, the clipboard on adds `" clipboard` after `$ shell`. `only_the_all_mode_lists_prefixes`: `--calc`, `--windows`, dmenu, password and the Windows tab show no `? web`. `cut_at_item(text, room)`: `("a · bb · ccc", 6) → "a · bb"`, `(…, 5) → "a"`, `(…, 99)` whole, `(…, 0) → ""`.
- [ ] **Step 2:** run, watch them fail.
- [ ] **Step 3:** implement; `cut_at_item` in `view/panel.rs`, applied where the placeholder is written (room = `stop - x - 1`).
- [ ] **Step 4:** run the launcher tests: all pass. Mutate (drop the `recent_files` condition; cut mid-item) and watch a test fail each time.
- [ ] **Step 5: Commit** `feat(launcher): the empty field lists the prefixes that work`.

### Task 2: The footer names Ctrl+⏎

**Files:** Modify `view/panel/launcher.rs` (`hints`, new `DETACH_HINTS`, `SHELL_HINTS`, `CALC_HINTS`, `CALC_BARE_HINTS`); Test: the existing `the_footer_names_what_enter_does_for_each_source_and_fits_the_narrowest_box`.

- [ ] **Step 1: Failing test changes.** `>btop` → `⏎ Run, Ctrl+⏎ Detached, Tab Mode, Esc Close`; `$ ls` → `⏎ Run, Ctrl+⏎ In terminal, Tab Mode, Esc Close`; `2+2` → `⏎ Copy, Ctrl+⏎ Copy all, Tab Mode, Esc Close`; lone calc → `⏎ Copy, Ctrl+⏎ Copy all, Esc Close`; `copy = []` → `Esc Close`. Each pushed to `all` (the 58-cell check).
- [ ] **Step 2:** run, watch it fail.
- [ ] **Step 3:** implement: `Ctrl+⏎ Detached` only for `(Mode::Commands, Source::Command)`, as `secondary()` does.
- [ ] **Step 4:** run: pass; mutate (Detached in All mode) and watch it fail.
- [ ] **Step 5:** `docs/features/launcher.md` (the placeholder in "Using it", the footer keys) and `CHANGELOG.md` *Unreleased*; clippy, fmt, the doc paths test.
- [ ] **Step 6: Commit** `feat(launcher): the footer names what Ctrl+Enter does`.
