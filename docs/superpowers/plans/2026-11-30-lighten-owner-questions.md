# Lighten pass: questions for the owner

Written during the unattended run of 2026-11-30/12-01. Each question holds work back; nothing here was
decided without the owner.

## Q1. Lot 6 Task 18: the three daemon splits move code out of frozen guardrail paths

The splits are done and parked, untouched, on branch `refactor/lighten-lot6-task18-parked`
(`77462ec8..a51b41ca`, 17 commits, Task 17 included). Only Task 17 (`alpheus-common`) went into
`refactor/lighten`.

What the moves do to `crates/alpheus-daemon/tests/guardrails.rs`, which the pass may not edit:

- **Red:** `no_log_line_names_a_program_an_error_text_or_a_panic_payload` allowlists
  `("launcher/view.rs", "error: {e}", …)`. After SPLIT-24 the line lives in `launcher/view/rows.rs` and
  `launcher/view/preview.rs`, so the test fails.
- **Silently narrower:**
  - `the_notification_server_has_no_panicking_path` names `notify/mod.rs` and `session_bus/codec.rs`.
    The code moved to `notify/text.rs`, `session_bus/codec/menu.rs` and `session_bus/codec/signal.rs`
    would no longer be scanned.
  - `NO_THREAD_NOR_COMMAND` names `notify/mod.rs`, which would no longer cover `notify/text.rs`.
    `session_bus/` is a folder entry, so it still covers the codec files.

**Recommendation:** allow one commit that adds the new paths to these three lists, the same reason text
on each new allowlist row. That keeps today's protection whole rather than loosening it. Then the
parked commits are rebased onto `refactor/lighten`. The alternative is to drop SPLIT-24, -25 and -27
from the pass.

## Q2. The `dbus_crossroads` guard is now vacuous

`guardrails.rs:2133` (`uses_crate(&t, "dbus_crossroads")`) can no longer fail, because Lot 5 Task 14
removed the crate. Outside the frozen file, the Lot 5 Task 14 fix round adds `dbus-crossroads` to `GONE` in
`crates/alpheus-common/tests/boundaries.rs`, so its return fails a test (check that commit landed).

**Question:** should the vacuous test be deleted from `guardrails.rs`, or kept as a frozen record?

## Q3. Lot 10 Task 25: `quick/mod.rs` has the same problem as Q1

`quick/mod.rs` is named exactly in three lists of the frozen `guardrails.rs`:
- `NO_THREAD_NOR_COMMAND` (about line 2313);
- `QUICK_MODEL_FILES` in `the_quick_model_and_its_state_reader_only_read` (about line 3241);
- the list of `the_quick_panel_has_no_panicking_path` (about line 3678).

SPLIT-05 moves code into `quick/{keys,follow,rows}.rs`. The new files would be in none of the three lists, so the bans on threads, commands, writes and panics would stop applying to that code without any test going red. Task 25 has not been started; Task 26 (painter) goes ahead, because `painter/` is a folder entry.

**Question:** same as Q1. My recommendation: one guardrail commit, authorised by you, that adds the new paths to the three lists (this only widens the checks); then Task 25 runs as planned. The alternative is to drop SPLIT-05 from the pass.

## Q4. The harmless-poweroff guardrail reads only the two root files

`a_test_that_schedules_a_shutdown_configures_a_harmless_poweroff` (`guardrails.rs`, about line 4350) reads `include_str!("headless_session.rs")` and `include_str!("memory.rs")`. Lots 7 and 8 split both suites into modules (`tests/headless_session/*.rs`, `tests/memory/*.rs`) and kept every shutdown test in the roots, so nothing escapes today. A comment beside each root's `mod` lines says so. But a future shutdown test written in a module would not be scanned, and no test would go red.

**Question:** may one guardrail commit widen this test to read the modules too? It only widens the scan. My recommendation is yes: read every file under `tests/headless_session/` and `tests/memory/`, like `no_test_spawns_wl_copy_outside_the_harness_helper` already walks the tree.

## Answers (owner, 2026-12-01)

- **Q1 and Q3: widen.** One authorised guardrail commit adds the new paths to the lists Q1 and Q3 name
  (same reason text on each new allowlist row); it only widens the checks. Then the parked Task 18 commits
  are rebased onto `refactor/lighten`, and Task 25 runs as planned.
- **Q2: keep** the vacuous `dbus_crossroads` guard as a frozen record; `boundaries.rs`'s `GONE` holds the real check.
- **Q4: widen.** One authorised guardrail commit makes the harmless-poweroff test read every file under
  `tests/headless_session/` and `tests/memory/`, as `no_test_spawns_wl_copy_outside_the_harness_helper` walks the tree.

These are the only edits to `guardrails.rs` the pass may make, and each one only widens a check.

## Noted for later (owner, 2026-12-01)

- `the_poweroff_bar_is_harmless` (`guardrails.rs`, about line 4362) checks `TIMER_POWEROFF_BAR` in the root
  `memory.rs` only. A suite module that defined its own such constant with `systemctl` would satisfy the
  Q4 scan unchecked. The owner chose to leave this for a later decision.
- The widening of `the_notification_rules_log_nothing` (it reads `notify/text.rs` too) was authorised as
  Q1's missed fourth list; it only widens the check.
- **Q3's missed fourth list (2026-12-01): widen.** `the_wifi_password_goes_to_stdin_only_and_is_wiped_after`
  named `quick/mod.rs` by exact path; Lot 10's `7df96b71` adds `quick/rows.rs`, `keys.rs`, `follow.rs`. The owner kept it;
  `guardrails.rs`'s ceiling follows (7 329).
