# Durability: the code and docs say only what is true today — design

Date: 2026-12-06. Status: draft, for the owner's review. Written during an unattended night: the
owner asked for the decisions to be taken ("prends les décisions"). Each decision is marked
**(my call)** where the owner did not state it; the owner's veto on any of them is a one-line edit
before the plan.

## Intent

alpheus is public and written mostly by agents. An agent reads a comment, a doc page, a decision
or a guard as the truth about today and builds on it. Over October to December the project
replaced a dozen outside programs (tools-menu, swaybg, hyprlock, mako, swayosd, polkit-gnome,
gcr-prompter), added then removed a program (`alpheus-surface`), dropped Hyprland from the owner's
machines, and was written plan by plan, task by task. Each of those left remnants that still
compile and still run: code for a state that can no longer exist, comments and docs describing
yesterday, guards that quietly stopped covering moved code, and a promised deprecation whose
deadline passed without anyone acting.

The owner's word for the goal is durability: the project must age well. Two things make that true:

1. **Clean out what is no longer current** (this pass).
2. **Make the cleaning hold**: mechanical rules, each a test, so the same remnants fail CI instead
   of piling up again. The lightening pass of 2026-11-30 removed dead code the compiler could see;
   this pass targets what the compiler cannot see, and only a date, a tag or a decision can tell
   is dead.

RAM: removing code lowers `Pss_File` a little (three quarters of the daemon's PSS is its binary's
pages). It is measured per batch as always, but it is a consequence, not the goal. The owner set
aside the session's other processes (portals, keyring, Xwayland) for this pass.

## Goals

1. Every remnant of the inventory below is removed, rewritten to today's truth, or kept with a
   reason written next to it.
2. One house policy for removing a config key, a name or a format, applied to every alias that
   lives today without an end date.
3. Guards cover what they claim: a file split out of a guarded folder, or an allowlist entry no
   longer used, fails a test.
4. Comments and agent-facing docs carry no plan, task or lot numbers, no history narration, and no
   citation of a file that does not exist; a test enforces it.
5. Agent-facing docs (AGENTS.md, ARCHITECTURE.md, decisions.md, measurements.md) describe the
   current project: every crate, current decisions only, current figures only.
6. Two real bugs found by the inventory are fixed (below, part A).

## Non-goals

- No feature added, and no feature removed except the expired wallpaper keys. Hyprland, niri, the
  `--visible` dmenu option and the FakeMako coexistence contract all stay (decisions below).
- No change outside this repository: the owner's NixOS configuration, `bar.toml`, `theme.toml`
  and the session's processes are untouched; what they need becomes a note for the owner.
- No new dependency, thread, timer or poll. No rewrite of a subsystem.
- The default `[workspaces] command = wm-set` (a script of the owner's own session shipped as a
  public default) is a real portability problem but a feature design of its own: listed under
  follow-ups, not done here.

## Anti-goals (failure even if it "works")

- A guard loosened, a privacy log rule weakened, a budget raised. Every guard change in this pass
  only widens or corrects a check.
- A user's config silently changing meaning. A removed key is warned about for one release first,
  except where a promise already ran out (the wallpaper keys).
- History lost: what leaves `decisions.md` or `measurements.md` is moved to an archive file or is
  already in git, never just deleted without a trace a reader can find.
- A pass that costs more tokens than it saves (the 0.2.0 lesson): no sweep of the whole repo for
  style; only the listed items, and rules that stop new ones.

## Approaches

- **A. Clean once.** Work through the inventory, commit, done. Cheapest now; the same remnants come
  back with the next plan, as they came back after the lightening pass (`quick/more.rs` arrived
  outside the guards a day after their widening).
- **B. Clean, then lock in with rules (chosen, my call).** The inventory, plus a few source-reading
  tests that make each class of remnant fail CI. Costs one more batch; it is the only option that
  answers "durability".
- **C. Rules only, fix as met.** Write the rules, mark the current hits as an allowlist, let
  features clean them over time. Allowlists of known debt never shrink in practice; rejected.

## The house policy for removals (my call)

Adopted as a decision in `docs/decisions.md` ("A removed key warns for one release, then is
refused"), and in CONTRIBUTING.md:

1. A key, value name or file format that leaves is **accepted with one log line per start** naming
   the key and what replaces it (the key's name is allowed in a log; never its value), for exactly
   one release, and announced in the CHANGELOG with the version it will be refused in.
2. The next release refuses it: the key becomes unknown and the file's **existing** rule for an
   unknown key applies, unchanged (for `bar.toml`, `launcher.toml`: the whole file falls back to the
   defaults with one log line naming the key, `config.rs:134`; for a colour file: the theme's
   existing invalid-file fallback with its warning). No new per-key parser path (my call). Because
   that fallback is broad, both the step-1 CHANGELOG line and the step-2 one say plainly what
   happens if the key is left in.
3. A silent alias with no end date is not allowed. Each existing one enters step 1 in the next
   release.
4. A compatibility path for a state that only existed **before v0.1.0** (2026-11-25, the first
   public tag) is removed outright: no released version can have produced it. `git show
   v0.1.0:<path>` is the test.

The deadline is counted in releases, not dates: releases go patch by patch, on the owner's call.

## The inventory and what happens to each item

Sources: four read-only inventories of main at 0.4.3 (5fbefe7c), each item checked against the
tree; the key ones re-checked by hand. Line numbers are as of that commit.

### A. Bugs (fixed first, each with a failing test)

| Item | Where | Fix |
|---|---|---|
| A1. The timer's lock check does not know alpheus's own lock screen: a scheduled shutdown under `alpheus-lock` reads "not locked". | `crates/alpheus-daemon/src/timer/lockscreen.rs:27` (`LOCKERS`) | Add `alpheus-lock`; reword the module comment, which rests on "hyprlock and hypridle 0.1.7 (the owner's setup)", to name the general reason. |
| A2. The control center's Keep awake and do-not-disturb tiles call the owner's retired scripts (`tools-menu "Garder éveillé"`, `shell-ctl dnd-*`): on any other machine both show "not found". The bar went native in October. | `crates/alpheus-common/src/backends/energy.rs`, `backends/notifications.rs`, `crates/alpheus-center/src/app/worker.rs` | DND: the tile **reads** the state file the daemon already writes (`notify/app.rs:201`, `state_file::save_dnd` in the state directory) and **changes** it through the daemon's existing `dnd on|off|toggle` request, as the bar's verbs do. No new request or protocol (my call, after the builder check). The pure parse of that file (`notify/dnd.rs`, `Saved`) moves to `alpheus-common` so both read it the same way (a move, its own commit). Daemon not running: the tile shows the file's state and a change reports the daemon as absent, as the center's other daemon-backed tiles do. Keep awake reads `[quick] keep_awake = { toggle, state }` from `bar.toml`, as the daemon does; absent → the tile says it is not configured. The French flag `garder-eveille` goes with it. The center's guard `ALLOWED` drops `tools-menu` and `shell-ctl` (narrows it). |

### B. Expired and dateless compatibility

| Item | Where | Decision |
|---|---|---|
| B1. `[wallpaper] set` / `restart`, "accepted and ignored for one release" from 0.4.2; 0.4.3 shipped. | `wallpaper.rs:25-88` (`Retired`, `retired_*`), `launcher/config.rs:295`, `startup.rs:140`, tests, `configuration.md:771-775`, `features/wallpaper.md:34-40`, `decisions.md:2544` | **Remove now**, refused from the next release; CHANGELOG says so. Also drop the dead `check_command(.., required)` parameter and the "setter" comments (`wallpaper.rs:22,103,118`, `wallpaper/app.rs:91`), and the `swaybg` argv fixture of the `fill` test. |
| B2. 7-key `colors.toml` beside the 16 roles. Pre-0.1.0, but `configuration.md:915-917` and `themes.md:300` promise it "still works". | `alpheus-common/src/theme/mod.rs:108-295` + 7-key fixtures in 9 test files | **Policy step 1** (warn one release, then remove). The owner's own matugen template may still be 7-key: a note for the owner. |
| B3. `translucent` → `ghost` (0.4.1), silent alias. | `theme/settings.rs:243-249` | Policy step 1. |
| B4. `[tray] tooltips`, old spelling of top-level `tooltips` (0.2.0), silent. | `config.rs:282,395-397,665` | Policy step 1. |
| B5. `[resources] graph`, parsed, range-checked, ignored since before 0.1.0; it was in v0.1.0's sample config. | `config/resources.rs:5-84`, `config.rs:534-535` | Policy step 1 (users copied the sample); drop the range check now. |
| B6. `alpheus-launch`'s "daemon too old" table: one row per verb, most rows for verbs that existed in v0.1.0. | `crates/alpheus-launch/src/lib.rs:557-805` | **Replace with one generic rule (my call):** a daemon reply "unknown request" or "unknown word" → exit 3 with one fixed message naming the option. The exit-3 contract (`docs/cli.md`) is unchanged for callers; the table and its ~90 lines go, and new verbs need no new row. |
| B7. "Daemon too old" for `displays` and `failed-refresh` (`PokeAnswer::Older`): pre-0.1.0. | `backends/displays.rs:20,51`, `launcher_ipc.rs:146-164`, `backends/diagnostics.rs:351-387`, center `diagnostics.rs:343`, `worker.rs:175,310` | **Remove** (policy rule 4); B6's generic rule covers an unforeseen old daemon anyway. |
| B8. Display profiles keyed by the compositor's description instead of make/model/serial: pre-0.1.0, but on the IPC wire. | `displays/mod.rs:127-142`, `profiles.rs`, `wire.rs:133,227`, `outputs/model.rs:144` | **Kept for now.** The owner's own profile file may hold old keys; removing it is the one rule-4 item that needs his check (question 1 below). |
| B9. Comments explaining a kept behaviour by history ("as before themes existed", "an old file stays valid", "reads as before", "until 0.4.x"). | `settings.rs:440-445`, center `theme.rs:328`, `launcher/config.rs:264-277`, `launcher_ipc.rs:56-57` | Behaviour kept; comment says today's reason. |
| Kept, with reason | `translucent`-style version fallbacks for protocols (`screencopy` < v3, `xdg_wm_base` < v3, `discrete` wheel, data-control, foot colours); the Hyprland < 0.56.2 grab rule (`popup.rs:178`); the "too old" rows for verbs added after 0.1.0 (now covered by B6); `mode.rs:88` (center without daemon support). | | Negotiated at run time or still reachable by an upgrade without restart. |

### C. Traces of replaced programs and the owner's private stack

| Item | Decision |
|---|---|
| C1. Measurement scaffolding for decisions already taken: `tests/cpu/outside.rs` setter comparisons (swaybg/wbg/awww, 197-258) and the hyprlock comparison (288-493, which copies the owner's private hyprlock config through `ALPHEUS_HYPRLOCK_CONF`); `flake.nix` dev-shell packages `wbg`, `awww`, `hyprlock`. | **Remove (my call).** Keep `wallpaper_swaybg_on_the_drawn_images`, which `wallpaper.md` names as its reference; `alpheus-lock/tests/acceptance.rs` already keeps hyprlock's figures as its bound. The dev shell gets lighter (hyprlock pulls Hyprland's libraries). |
| C2. `docs/features/wallpaper.md` "Which setter" table; `docs/features/lock.md` "Wiring, for the owner" (`shell-ctl lock`, `pidof hyprlock`). | Setter table removed (the measurement stays in measurements.md history). Lock wiring rewritten as generic wiring (an idle daemon's lock command = `alpheus-lock`). |
| C3. Install snippets and README binds for the pre-0.4.0 setup (`foot --app-id alpheus-tui -e alpheus` + float rules). | Rewritten: bind `alpheus` (or `alpheus-launch --center`), float app id `alpheus`, as the 0.4.0 CHANGELOG says. |
| C4. `compositors.md` and `install.md` still rank Mango "less proven" / "not tested" and Hyprland first; Hyprland is now tested only against `FakeHyprland` and recorded fixtures. | Rewritten to the truth: Mango and Sway are the daily, tested-for-real compositors; Hyprland and niri are supported and tested against fakes and recordings, not on real sessions. README examples lead with Mango or Sway. |
| C5. Comments and fixtures naming `tools-menu`, `shell-ctl`, `wm-set`, "as Hyprland reports them" where the code no longer depends on them (backend file headers, `alpheus-launch/src/lib.rs:40`, test comments, `displays/mod.rs`, `startup.rs:466-471`, `cli.md:218`); fixtures using `tools-menu` as a source name (~12 files). | Rewritten generically; fixture source renamed `my-menu` as `configuration.md` already does. In `guardrails.rs` only the string changes, never what is asserted. Pages named `tools-menu.md` (the native Tools menu) keep their name. |
| C6. `alpheus-common/src/fallback.rs` now only holds `has_terminal()`. | Renamed `terminal.rs` (its own commit, a move). |
| C7. French fixture names `hypr-evenements.txt`, `niri-evenements.jsonl`. | Renamed `*-events.*` (a move). |
| Kept, with reason | Hyprland support (~1,000 lines, decision 1 below); FakeMako and the queue-don't-replace contract (public users run mako or dunst); fuzzel `--dmenu` compatibility; `--visible` (decision 2); `wl-copy` defaults; idle left to hypridle/swayidle; `tests/vm` bridges, until the owner's NixOS switch lands (then a follow-up removes them). |

### D. Guards that stopped covering what they claim

| Item | Decision |
|---|---|
| D1. `quick/more.rs` (added 2026-12-01) is outside `the_quick_panel_has_no_panicking_path`, `NO_THREAD_NOR_COMMAND` and `QUICK_MODEL_FILES`; `notify/battery_alert.rs` is outside the notification server's no-panic list. | Widen each list (`more.rs` builds `RunAndClose` argv: it joins the no-panic and model lists; whether it belongs in `NO_THREAD_NOR_COMMAND` follows what `quick/app.rs`, which builds the same kind of argv, does today). **This spec's approval is the owner's authorisation** for these `guardrails.rs` edits; each only widens. |
| D2. About 35 literal file lists in `guardrails.rs` panic on a missing file but never notice a new sibling file. | New helper `folder_fully_listed(list, folder, excluded_with_reason)` in the guards' support code; every literal list in a guarded folder goes through it, so a split fails until the new file is listed or excluded with a reason. Authorised by this spec; it only widens. |
| D3. Allowlists checked one way only (center `ALLOWED`, log-word lists): a retired tool's permission stays open. | Reverse check: each entry must be reached at least once by the test's own exercise. |
| D4. `boundaries.rs` hard-codes crate lists for `dbus_stays_in_the_daemon` and `nucleo_stays_in_the_daemon`; `alpheus-lock`, `alpheus-pinentry`, `alpheus-card` are not covered. | Derive the list from the workspace members, with explicit, reasoned exceptions. |
| D5. `guardrails_center.rs:33` reads production code as "everything before the first `#[cfg(test)]`": an early `#[cfg(test)]` field silently hides the rest of the file. | Use `support/code.rs` `production_code`, as the daemon's guards do. |
| D6. Stale text inside guards: the `dbus_crossroads` doc comments (`guardrails.rs:1748,1785`), the center guard's call arithmetic (`center/tests/guardrails.rs:116`, "20 → 17" against `>= 17 + 30`), test name `a_malformed_call_is_answered_with_crossroads_error`. | Text and name corrected. The vacuous `dbus_crossroads` check itself stays, as the owner decided on 2026-12-01 (frozen record). |
| D7. `deadline.rs:36` `armed`: a production field with `allow(dead_code)` "because `#[cfg(test)]` would hide the rest of the file from the guardrails"; field-level `#[cfg(test)]` has been handled since bd83fa19. Two `pub` functions used only by tests (`launcher_ipc::split_lines`, `theme::settings::parse_settings`). | `armed` behind `#[cfg(test)]`; the two functions become test-only or private. |
| D8. 30 `#[ignore]` suites (private buses, tray, polkit, keyring, pinentry, lock, screencopy, calendar locale) run by no command written in AGENTS.md, CONTRIBUTING.md or CI; their commands live in doc comments or old plans. | One recipe lists them all (a `tests/ignored.sh` that runs each, isolated, at `nice -n 19`), named in AGENTS.md; a test fails when a test target holds `#[ignore]` tests and is not in the recipe. CI is not changed in this pass (cost and runner limits are the owner's call: follow-up). |

### E. Comments and agent-facing docs

| Item | Decision |
|---|---|
| E1. ~120 comment lines citing plans, tasks, lots and numbered spec sections (`Task 13b`, `Lot 3`, `plan Decision 7`, `spec § 3`), 44 of them in `alpheus-lock` citing a v1 spec that exists only on `archive/lock-v1`; ~55 `See: docs/superpowers/specs/...` module headers. | Each rewritten to today's reason, or pointed at `docs/features/<page>.md` or a `docs/decisions.md` entry by title (STYLE.md §2 already asks for this). Code no longer cites `docs/superpowers/`; where a spec holds the only explanation, the needed part moves into the feature page first. |
| E2. ~45 lines of history narration ("used to", "Renamed from", "now removed"). | Rewritten as present-tense reasons, or deleted when the history is the only content. |
| E3. 7 comments false today (`alpheus-lock/src/lib.rs:1`, `external_tools.rs:15` `real_launcher`, `launcher/view/tests.rs:122` old test name, `acceptance.rs:2`, two menus-unify section names, the center guard arithmetic). | Corrected. |
| E4. `AGENTS.md` "The code" lists 4 of 12 crates and puts `alpheus-launch` inside the daemon crate; `ARCHITECTURE.md` lacks `alpheus-lock`, `alpheus-polkit` and the wallpaper (decode thread, background surfaces). | Both completed. |
| E5. `docs/decisions.md`: 8 superseded entries keep full bodies (6 on `alpheus-surface`, the setter child, `open_tab`); "The daily core is polished, and no more system pieces are replaced" (line 1578) is contradicted by four crates and is not marked; "six styles" still describes `translucent`; 5 live entries cite tests that were renamed; 66 entries still say "Status: awaiting confirmation at the trial" for features shipped since. | Superseded entries move whole to `docs/history/decisions-superseded.md`, each with a line naming the entry that replaced it; `decisions.md` keeps current decisions only, and its header points to the history file **(my call)**. Line 1578 marked superseded by the polkit, lock, keyring and wallpaper entries. Stale sources corrected. The 66 statuses: listed in one table for the owner to confirm in a single pass (question 3); until he does, they stay as they are. The house policy above becomes a new entry. |
| E6. `docs/measurements.md`: about half (~800 of ~1,540 lines) is per-task logs, 340 lines of them measuring the removed `alpheus-surface`; the component table mixes current figures with "vs. the delivery before this one" rows. | Current figures stay (method, how to run, comparison, one current component table, non-resident parts, polkit, keyring, CPU budgets, X230t factor, lock). Per-task and per-delivery logs move to `docs/history/measurements-log.md` **(my call)**; links into them are updated. |
| E7. `docs/superpowers/`: 51 work files, all describing finished work; 17 of 21 plans show unticked boxes for shipped work; `bugs/machine-id-abort.md` is resolved; nothing says these are history. | A `docs/superpowers/README.md` says: work files of finished or ongoing plans, never a statement of today; checkboxes are not status; code never cites them (E1, enforced by F1). The resolved bug note moves to `docs/superpowers/bugs/resolved/`. Files are not deleted (the flow writes there; history is cheap on disk). |

### F. The rules that make it hold

Each is a test. They live in a new test target that reads sources only (`crates/alpheus-common/tests/durability.rs`, my call: outside `guardrails.rs`, which stays frozen), runs in the ordinary `cargo test --workspace`, and carries its own mutation proof (a seeded bad line makes it fail).

| Rule | What it checks |
|---|---|
| F1. Comment vocabulary | No comment in `crates/**` matches `\b(Task|Lot) \d`, `plan('s)? (Decision|bound|Task)`, `spec §`, `spec Acceptance`, `this delivery`, `Renamed from`, `now removed`, or cites `docs/superpowers/`. |
| F2. Cited paths exist | Every `docs/…` or `crates/…` path in a comment or in a Markdown link of `docs/`, README, AGENTS.md, CONTRIBUTING.md exists (anchors included for Markdown). Excluded: `docs/superpowers/` and `docs/history/` (archives, never repaired) and `docs/wiki/` (wiki-style links); F1 already keeps code from citing the first two. Replaces the manual `lychee` step for internal links. |
| F3. Crates are documented | Every `crates/*` directory is named in AGENTS.md "The code" and in ARCHITECTURE.md's crate table. |
| F4. Decisions stay current | In `decisions.md`: every `Source:` test name resolves to a `fn` in the tree; no entry carries "Superseded"; title cross-references resolve (77/77 today, pinned). |
| F5. Deprecations have an end | Every key accepted through a "retired" or alias path is listed in one table (`alpheus-common`, `RETIRED_KEYS`: key, replacement, refused-from version); a test fails when the workspace version reaches the refused-from version and the key is still accepted. This turns the house policy into a clock that rings. |
| F6. Guard lists cover their folders | D2's `folder_fully_listed` and D3's reverse allowlist check (in the guards themselves). |
| F7. Ignored suites are listed | D8's check. |
| F8. Measurements stay current | No heading in `measurements.md` matching `Task \d`, `Lot \d`, `plan, Task`, and no row "vs. the delivery before this one" older than the latest release section; history goes to the log file. |

The rules are added to CONTRIBUTING.md ("What a comment and a doc may say") and STYLE.md §2 gets one sentence: a comment never narrates history or cites a work file.

## Order of work (for the plan)

Bugs first (A), then compatibility (B), then traces (C), then the docs (E), then the guard fixes
and rules (D, F) last, so the rules land on a clean tree and need no allowlist. Moves and renames
are their own commits. Every batch that touches production code is measured against the base
(daemon startup and steady PSS with `Pss_File`/`Pss_Anon`, `alpheus` TUI, `alpheus-launch`), back
to back, per `docs/measurements.md`; a doc-only batch is not measured.

## Decisions taken tonight (my calls; each can be vetoed in one line)

1. **Hyprland stays supported** (~1,000 lines, the headless suites' default fake backend). It is a
   public product choice with users outside the owner's machines; this pass only makes the docs
   honest about how it is tested. Dropping it would be its own design.
2. **`--visible` stays**: a small, documented dmenu option; its only known caller is gone, but it
   is public CLI and costs nothing at rest.
3. Approach B; the house policy; the generic exit-3 rule (B6); removal of the comparison
   scaffolding and three dev-shell packages (C1); `docs/history/` for moved decisions and
   measurement logs (E5, E6); the rules' home in a new test target (F).
4. Approving this spec is the owner's authorisation for **every** guard-file edit it lists (C5's
   fixture strings, D1-D7), as AGENTS.md requires for `guardrails.rs`. Each either widens a check,
   corrects its text or name, or changes a fixture string with the assertion left identical; none
   loosens. The plan keeps guard-file edits in their own commits, so each can be read alone.

## Questions left for the owner (none blocks the plan)

1. **B8**: does your displays profile file still hold profiles saved before 0.1.0 (keys that are a
   compositor description rather than make/model/serial)? If not, the compatibility branch goes
   (rule 4); if yes, it enters the policy's one-release warning.
2. **B2**: is your matugen template still writing the 7-key `colors.toml`? Either way the policy
   warns first; this only tells whether your own session will show the warning.
3. **E5**: 66 decisions say "awaiting confirmation at the trial". The plan will list them in one
   table; you mark each "settled" or "reopen". Untouched rows keep their status.

## Notes for the owner (outside this repository, not done)

- The polkit and keyring switches in nixos-config are still pending; the `tests/vm` bridges stay
  until they land.
- If your session still starts `tools-menu`, `shell-ctl` or `wl-paste --watch cliphist store`, they
  are no longer used by alpheus once A2 lands (the clipboard history is native).

## Follow-ups (not in this pass)

- A public default for `[workspaces] command` instead of `wm-set` (per-compositor native default).
- Running the `#[ignore]` suites in CI (runner cost and time are the owner's call).
- Removing the `tests/vm` bridges after the NixOS switch.
- The session processes the owner first mentioned (portals, Xwayland at start, duplicate
  gnome-keyring): a separate study.

## Left to the builder

The exact batching; the wording of each rewritten comment and doc; how `folder_fully_listed`
reports; the shape of the `RETIRED_KEYS` table; which existing scanner code
(`support/code.rs`, the inventory's link and identifier scanners) the rules reuse.
