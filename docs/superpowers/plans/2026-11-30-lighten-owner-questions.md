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
