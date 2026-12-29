# Split in place (steps 1 to 3) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository it runs in batches (AGENTS.md, "Token economy"): one implementer per batch, one reviewer per batch.

**Goal:** Inside the present repository, cut the code into the four products of the split so that
each group builds and tests with its own crates only, with no visible change.

**Architecture:** `alpheus-common` loses everything that is not shared by two products: the
shell–center protocol and shared readers go to a new crate `alpheus-ipc` (shell group), the
center-only modules go to `alpheus-center`, polkit's request to `alpheus-polkit`, three config
helpers to `alpheus-config`. Then the last compile-time links between products become run-time
ones, and the judge and the CI prove the four groups.

**Tech Stack:** Rust workspace (cargo, 35 crates), the judge `crates/alpheus-arch`, Nix flake, GitHub
Actions.

**Spec:** `docs/superpowers/specs/2026-12-29-split-by-product.md`

## Global Constraints

- No run-time contract C1 to C14 of the spec changes: socket path and `alpheus-launcher/1` header,
  reply bodies, file names and formats, binary names and arguments, folder names.
- No visible change: same messages, same files read and written, same programs started.
- Groups: **core** = alpheus-common, alpheus-base, alpheus-paint, alpheus-surface; **shell** =
  alpheus-daemon, alpheus-launch, alpheus-ipc and every crate only they use (the spec's table);
  **control** = alpheus (bin), alpheus-center; **guard** = alpheus-lock, alpheus-polkit,
  alpheus-polkit-prompt, alpheus-keyring-prompt, alpheus-pinentry, alpheus-wifi-qr, alpheus-card.
  alpheus-arch stays with the shell.
- Allowed edges between groups: any group → core; control → alpheus-ipc. Nothing else.
- This is a restructuring (owner's rule of 2026-12-21): tests at the end of each batch, not per
  move; new logic (the wifi-qr lookup) is tested first and its mutations proved.
- A move is its own commit; moves and the import rewrites they need are scripted by the
  orchestrator (AGENTS.md); implementers do the design tasks.
- No re-export to keep old paths alive: callers name the new path (the re-export ratchet only goes
  down).
- Heavy suites on pugin or pc-simu-vpn, never locally; one local compilation at a time, `-j 8`.

## Review Focus

1. A center built from the cut tree talks to a daemon built from the old tree (C1 unchanged): pin
   the request and reply bytes as golden fixtures in alpheus-ipc (Task A1) before anything moves.
2. The run-time mode file, theme.toml and bar.toml `[font]` are read the same by the lock and the
   cards after `theme` and `config::font` stay in core: the existing theme tests stay in core and
   pass unchanged.
3. The Wi-Fi card is found on the `PATH` and, when it is missing, the center's Share row and the
   Tools item hide (Task D1 tests both).
4. The dnd state file keeps its name and folder after `DND_FILE` moves (Task A2 test).
5. A guard test that moved out of `alpheus-daemon/tests` still runs in CI: the CI matrix (Task E2)
   lists the guard group's headless and private-bus suites.

---

## Batch A: the protocol leaves core (step 1, first half)

### Task A1: create `alpheus-ipc` with the protocol's golden fixtures

**Files:**
- Create: `crates/alpheus-ipc/Cargo.toml`, `crates/alpheus-ipc/src/lib.rs`, `crates/alpheus-ipc/AGENTS.md`, `crates/alpheus-ipc/MAP.md`
- Create: `crates/alpheus-ipc/tests/golden.rs`, `crates/alpheus-ipc/tests/golden/*.bin`
- Modify: `Cargo.toml` (members, workspace dependency), `crates/alpheus-arch/tests/it/edges.rs` (orchestrator)

**Interfaces:**
- Produces: crate `alpheus_ipc`, depending on `alpheus-common` and `alpheus-base` only (core).

- [ ] **Step 1: Write `golden.rs`**: for each verb of `launcher_ipc::verbs` and each reply body
  of `wire`, encode a fixed value and compare it to the bytes in `tests/golden/<name>.bin`;
  decode the bytes back and compare to the value. Fixtures are written once from the present code
  (a `#[ignore]`d `record_golden` test), then committed.
- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-ipc` → the crate compiles empty and
  the golden test fails (the modules are not there yet), proving it reads the files.
- [ ] **Step 3:** the fixtures also hold a sample `displays.toml` and bar.toml's `[quick]` and
  `[power]` tables, each read by the present readers in the same test (C5, C7).
- [ ] **Step 4: Commit** the crate shell and fixtures; the judge's `CRATES` table names it in
  the shell group (orchestrator edit). The orchestrator writes `docs/contracts.md` (the spec's
  C1 to C14 table, each row naming its fixture or test) in the same batch.

### Task A2: move the protocol modules (scripted, orchestrator)

**Files:**
- Move: `crates/alpheus-common/src/{launcher_ipc, wire, center_control, settings, dnd}` →
  `crates/alpheus-ipc/src/`
- Move: `crates/alpheus-common/src/backends/daemon.rs` → `crates/alpheus-ipc/src/daemon.rs`
- Move: `DND_FILE` (`alpheus-common/src/dnd/file.rs`) → `crates/alpheus-base/src/files/state_file.rs`
  (base already re-exports it; it becomes its owner)
- Modify: every caller's `use alpheus_common::<module>` → `use alpheus_ipc::<module>`; the
  callers' `Cargo.toml` gain `alpheus-ipc`

- [ ] **Step 1:** one commit per module, `git mv` then the import rewrite; the golden test of A1
  passes after `launcher_ipc` and `wire` arrive.
- [ ] **Step 2:** a test in `crates/alpheus-base/src/files/tests/` asserts `DND_FILE` is the same
  name as before (the literal copied from the old file).
- [ ] **Step 3:** `cargo check --workspace --all-targets -j 8` and the judge green after each
  commit.

### Task A3: the shared readers move (scripted, orchestrator)

**Files:**
- Move to `crates/alpheus-ipc/src/`: `displays`, `radios`, `backends/{sound, bluetooth, network}`,
  `backends/power/session_commands.rs`, `config/{power_menu, terminals}`,
  `diagnostics/query/preset.rs`

- [ ] **Step 1:** one commit per module, `git mv` then the import rewrite.
- [ ] **Step 2:** `radios/quick_argv.rs`'s header rule (no second copy of the command lines)
  stays true: grep shows one definition.
- [ ] **Step 3:** batch check: clippy `--workspace --all-targets -D warnings`, judge, `cargo test
  -p alpheus-ipc -p alpheus-common`; workspace tests and headless on the build machine. Review.

## Batch B: core keeps only what two products share (step 1, second half)

### Task B1: the center's modules move to `alpheus-center` (scripted, orchestrator)

**Files:**
- Move: `alpheus-common/src/config/center` → `alpheus-center/src/config/`;
  `alpheus-common/src/diagnostics` (all but `query`) → `alpheus-center/src/diagnostics/`; the rest of
  `alpheus-common/src/backends` (airplane, battery, brightness, diagnostics, displays client,
  energy, env, kbd, night, notifications, portal, power but `session_commands`, set, settings,
  shield) → `alpheus-center/src/backends/`. `backends::{error, result}`, `config::toggle_state` and
  `config::toml_errors` stay in core: both sides use them (spec, "What the foundation keeps").
- Move: `crates/alpheus-daemon/tests/wiki.rs` (it reads `config::center::Config`) → `crates/alpheus-center/tests/wiki.rs`
- Modify: `crates/alpheus-center/src/lib.rs:15`: the re-exports of core's modules become `mod`
  declarations of the moved ones; `exec` is imported from core where used.

- [ ] **Step 1:** one commit per module. A module the daemon or another shell crate still names
  (grep `alpheus_common::backends::<m>` outside the center) stops the move: report it, it belongs to
  alpheus-ipc instead.
- [ ] **Step 2:** `cargo test -p alpheus-center` and the judge green.

### Task B2: polkit's request and the config helpers (scripted, orchestrator)

- Move: `alpheus-common/src/polkit_request` → `crates/alpheus-polkit/src/request/` (a `pub`
  module; alpheus-polkit-prompt depends on alpheus-polkit's library); `config/retired` →
  `crates/alpheus-config/src/`.
- [ ] **Step 1:** one commit per move; `cargo check --workspace --all-targets` green.

### Task B3: core's boundary test (implementer)

**Files:**
- Modify: `crates/alpheus-common/tests/boundaries.rs`
- Create: a test in `crates/alpheus-common/tests/` that lists core's modules

- [ ] **Step 1: Write** `core_holds_no_protocol`: alpheus-common's `lib.rs` declares exactly
  `backends` (error and result only), `config` (font, toggle_state, toml_errors), `exec`, `files`, `local_time`, `paths`, `process`, `secret`, `temp_path`,
  `text`, `theme`; and no file under `crates/alpheus-common/src` names `launcher_ipc`, `wire`,
  `settings::keys`, `center_control` or `displays`.
- [ ] **Step 2: Run** it on the tree before B1 → FAIL naming `backends`; after B1 and B2 → PASS.
- [ ] **Step 3:** batch check as A3; review.

## Batch C: the last compile-time links become run-time ones (step 2)

### Task C1: the Wi-Fi card is found on the `PATH` (implementer, new logic: tests first)

**Files:**
- Modify: `crates/alpheus-ipc/src/radios/quick_argv.rs:16`, `crates/alpheus-center/src/app/center/run/mod.rs:166`
- Create: one lookup `fn wifi_qr_program(path_dirs: &[PathBuf], beside: &Path, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf>`
  in `crates/alpheus-ipc/src/radios/wifi_qr.rs`, used by both callers
- Modify: `crates/alpheus-wifi-qr/src/network/nm.rs:18`: its own `valid_uuid` copy, so it no
  longer names `alpheus_common::backends::network`
- Test: `crates/alpheus-ipc/src/radios/tests/wifi_qr.rs`

- [ ] **Step 1: Write the tests:** found in the first `PATH` folder that has it; beside the
  program when no `PATH` folder has it; `None` when neither has it; a center with `None` shows no
  Share row (an existing center test pattern: the binary missing).
- [ ] **Step 2: Run** → FAIL (no function).
- [ ] **Step 3: Implement**; the two callers use it; the old beside-only lookups go.
- [ ] **Step 4: Run** → PASS; prove each test by a hand mutation.
- [ ] **Step 5: Commit.**

### Task C2: the guard group's tests leave the daemon (scripted, orchestrator)

**Files:**
- Create: `crates/alpheus-guard-tests/` (test-only crate, `publish = false`, no `src` beyond an
  empty `lib.rs`), in the guard group
- Move: `crates/alpheus-daemon/tests/{keyring_prompt_headless, pinentry_headless,
  polkit_prompt_headless, wifi_qr_headless, keyring_memory, pinentry_memory, polkit_memory,
  wifi_qr_memory, polkit_private_bus, guardrails_keyring, guardrails_polkit, guardrails_wifi_qr}.rs`,
  `tests/common/{gcr_client, pinentry, locker}.rs`, `tests/support/polkit.rs` → its `tests/`
- Copy: the sway harness parts they use (`tests/common/{mod, sway, drive, images, fixtures}.rs`),
  trimmed to what they call
- Modify: `crates/alpheus-daemon/Cargo.toml`: drop the dev-dependencies on alpheus-keyring-prompt
  and alpheus-card; the eleven `build_sibling` calls build within the guard group

- [ ] **Step 1:** moves in their own commits; the base-test lines in
  `crates/alpheus-arch/base-tests.txt` follow the new paths (no hash change: the bodies are the
  same).
- [ ] **Step 2:** on the build machine: `cargo test -p alpheus-guard-tests -- --include-ignored`
  runs the same number of tests as the moved files did before (count them first).

### Task C3: the lists split by group (orchestrator: judge-class files)

- Modify: `crates/alpheus-daemon/tests/ratchets/{visibility_lists, nesting_lists, names,
  type_files_lists, inline_tests_lists, feature_paths}.rs`: the rows of guard and control files
  move to a ratchet test in their group (`crates/alpheus-guard-tests/tests/ratchets.rs`,
  `crates/alpheus-center/tests/ratchets.rs`), with the same values.
- Modify: `crates/alpheus-common/tests/boundaries.rs`: each assertion goes to the group whose
  crates it names (shell: daemon, dbus, nucleo, launch; control: "TUI carries no Wayland";
  guard: polkit, qrcodegen); core keeps its own.
- [ ] **Step 1:** no row's value changes; the total count of rows is the same before and after.
- [ ] **Step 2:** batch check as A3 plus `cargo test -p alpheus-guard-tests` on the build
  machine; review.

## Batch D: prove the four groups (step 3)

### Task D1: the judge knows the groups (orchestrator)

**Files:**
- Modify: `crates/alpheus-arch/tests/it/edges.rs`: a `GROUP` column beside `CRATES`, and a rule
  `no_crate_names_another_product`: a crate's normal and dev dependencies are in its group or in
  core, plus alpheus-ipc for control.
- [ ] **Step 1:** add the rule; run the judge on the tree before Batch C → FAIL naming the daemon's
  dev-dependency on alpheus-card; after → PASS.

### Task D2: each group builds alone (implementer)

**Files:**
- Modify: `.github/workflows/ci.yml`: a matrix job `group` with one entry per group, running
  `cargo test -q -p <each crate of the group>` and `cargo clippy -p <…> --all-targets -D
  warnings`; the guard entry also runs its headless and private-bus suites.
- Create: `scripts/group.sh <core|shell|control|guard>` printing the group's `-p` arguments from
  the judge's table (one source of truth), used by the CI and by hand.

- [ ] **Step 1:** run `scripts/group.sh` for each group on the build machine with `cargo test`;
  each passes alone.
- [ ] **Step 2:** commit; push to the build machine only.

## Batch E: one folder per product (scripted, orchestrator)

The owner's decision: the repository keeps its name, and the products are folders inside it.

- Move: `crates/<name>` → `crates/<group>/<name>` for the four groups `core`, `shell`, `control`,
  `guard` (the table of Global Constraints); one commit per group, `git mv` only.
- Modify in the same commit: the workspace `members` and path dependencies, `flake.nix` paths,
  CI paths, `base-tests.txt` paths, the judge's tables, and every path cited in the living docs
  (a script rewrites `crates/<name>` → `crates/<group>/<name>`; the judge's living-documents check
  proves none is left).
- [ ] **Step 1:** judge green after each group; `nix build .#alpheus-demon .#alpheus` on the build
  machine after the last.

### Final

- [ ] Workspace, headless, private-bus and memory suites on the build machine; mutants on the
  changed lines (`scripts/mutants.sh`); a whole-branch review; the owner's go to merge.
- [ ] Then the owner's decision point (spec, revised decisions): measure for a few weeks whether
  commits stay within one group (`git log --name-only` by group) before any separate repository.
