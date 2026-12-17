# Consistency: one way into each place, one word for each thing — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot (3 to 5 tasks), one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy"); one final review of the whole branch.

**Goal:** Every module's clicks follow one rule, every way into the quick panel lands on its own section without a jump, a `quick` button opens the whole panel, every popup can be opened from a key (`--popup <module>`), session actions ask the same question with the same words on every surface, the cards clear their field on Ctrl+U, and the bar, Tools, the control center, the notices and the docs use one name for each thing.

**Architecture:** No new mechanism. The mouse rule is the `ModuleSpec` table (`modules.rs`) and `module_action` (`actions.rs`); the panel's sections are `Focus` (`features/quick/types.rs`) and `Quick::new` (`features/quick/mod.rs`); the new verbs are `QuickVerb` words and one `Request::Popup` that replays the left click's path; the Tools rows are `BUILTINS` entries (`features/launcher/tools/catalog.rs`); the session rules live in `alpheus-common/src/backends/power.rs` (control center) and `crates/alpheus-daemon/src/session.rs` (bar); words are string edits pinned by tests. Six lots by surface, in parallel worktrees, then one closing task on the plan's branch.

**Tech Stack:** Rust 2024; ratatui `TestBackend` snapshots (control center); `FakeExecutor`; the headless harness of `crates/alpheus-daemon/tests/common` (temporary `XDG_RUNTIME_DIR`). No new dependency, thread, timer or poll.

**Spec:** `docs/superpowers/specs/2026-12-17-consistency-design.md`. Its "Decided behaviour" is the text; its open questions Q1-Q5 gate the steps marked **(Qn)**: until the owner answers, such a step is skipped and the lot reports it, it does not guess. The answer, once given, is copied into the spec under "Answered by the owner".

**Branches:** the plan's branch `feat/consistency` in `.worktrees/consistency`. Each lot runs in `.worktrees/cons-<lot>` on `feat/cons-<lot>`, cut from `feat/consistency` after this plan is committed, and merges back in the order **A, B, C, D, W, E** (C strictly after A, B after A). The later merge rebases and resolves the shared files by the rules below. The closing task Z runs on `feat/consistency` after all six.

## Global Constraints

From the spec:

- Mouse rule: left = the module's popup (with `quick` for the quick-panel modules), else its tab; right = its control-center tab (Shield → `network`, battery → `power`, failed → `diagnostics`), else nothing; middle on volume = `wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle`, always; the user's `[bindings]` win. Resources' right click is Q3.
- The `quick` cell: `[quick] glyph`, default `"\u{F062E}"`, at most one character; left = `Focus::Top`, right = the control center with no tab (`{tab}` = `home` under `[actions] open_tab`). `glyph = ""` is Q5.
- Sections: network → Wi-Fi detail at once, `…` until the state; `--quick vpn` the same; Bluetooth → detail; Shield (module, `--quick shield`, Tools) → detail; battery (module, `--quick battery`) → Battery row, no detail; `--quick dnd` → DnD detail; volume → Volume row (Q1). A missing row → the first row, exit 0.
- `--popup <module>`: the left click of that module on the focused output; words `media privacy shield volume network bluetooth battery resources notifications timer clock power` (Q4); not on the bar → exit 2 `the <module> module is not on the bar`; 250 ms debounce.
- Tools: `quick` / `Quick settings` / `Open the quick settings panel`; `notifications` / `Notifications` / `Open the notification history`; `tab.voice` / `Voice` / `Open the control center's Voice tab`; `voice.read` / `Read selection` / `Read the selected text aloud` (with `[voice] tts`); `voice.dictate` / `Dictate` / `Turn your speech into text` (with `[voice] stt`); `quick.sound` described `Set the volume in quick settings`; `shutdown` labelled `Schedule power off`; `tab.appearance` `Appearance` / `Open the control center's Appearance tab`; `tab.diagnostics` / `Open the control center's Diagnostics tab`.
- Session: questions `Reboot?` / `Power off?` before Reboot and Power off only, on every surface; Log out runs at once; no Suspend in the control center; `[power] builtins = false` hides the quick panel's session buttons; Space = Enter on the quick session row; countdown outside the menu is Q2.
- Keys: Ctrl+U clears every card's field (Esc still cancels); Power profile row `‹ Balanced ›`, Enter/Space/→ next, ← previous; every bar popup with a list selects its first row at open (notifications: newest) and hover selects; no wrap.
- Words: `Power profile`; tab titles `Bluetooth`, `Diagnostics`, `Appearance`; failed notice body `Click to open Diagnostics` + `default` action → `diagnostics`; battery low/critical notice + `default` action → `power`; `Copy failed`, `Save failed`, Shield bodies `Command failed`, power off failure `Power off` / `Power off failed`; docs `Esc`; Oxford spelling (`colour`, `-ize`).

The plan's own:

- **Ratchets only go down.** `crates/alpheus-daemon/tests/ratchets.rs` (`APP_FIELDS` 53, `APP_METHODS` 531), `tests/ratchets/long_functions.rs`, `tests/size_ceiling.rs` (800 production lines, 1500 test lines). `App` gains no field and no method; a removed method lowers `APP_METHODS` in the same commit. `popup.rs` (766), `features/quick/app.rs` (768), `features/quick/bt.rs` (768) are near the ceiling: a lot that must grow one first moves code out, its own commit. `features/quick/tests.rs` is at 1444 of 1500: new quick tests go in new files under `features/quick/tests/` (one `mod` line each in `tests.rs`).
- **Guardrails are never loosened.** `tests/guardrails.rs` is at its ceiling: a new guard goes in a topical `guardrails_<x>.rs`. Tightening an allowed list (the center's `systemctl suspend`) is allowed and done in the commit that removes the use.
- **Tests first**, red for the right reason, then mutated once (the mutation is named in the step), red, restored (`CONTRIBUTING.md`).
- **Never a real session tool, bus or daemon.** `FakeExecutor` with exact argv; the headless harness for `#[ignore]`d round trips; `pgrep` after.
- **Every log line is a fixed word.** A `--popup` log names at most the module (`popup: verb volume`), never more.
- One logical change per commit, `type(scope): …`, body says why; a move is its own commit. Stage by name, read `git diff --cached`. Every commit ends with, after a blank line:
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
  `Claude-Session: https://claude.ai/code/session_01CeSMKfiqsLPmD3wrStEErL`
- Never on `main`, never `flake.lock`. Each lot runs `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace -q | tail` and the doc build before its review; heavy suites only where a task says so, at `nice -n 19`.

## Review Focus

1. **The right click must not lose mute silently.** A user with `quick` off had mute on the right button; after Lot A it is on the middle button. The bar.md table and the CHANGELOG line say so (`right_click_never_mutes`, `middle_click_mutes_volume_with_or_without_quick`).
2. **No jump in the Wi-Fi detail.** The state arriving after the user moved (a key, a wheel notch) must never change the selection or close the detail (`the_state_arriving_never_moves_the_selection`).
3. **`--popup` cannot open what the click cannot.** A module not in `modules`, a cell not drawn on the focused output (Shield's state unknown, ⏻ with no row), or the quick-panel modules without `quick` must behave as the click (tab) or refuse with exit 2, never open a popup anchored nowhere (`popup_of_a_module_not_on_the_bar_is_refused`).
4. **Removing Suspend leaves no path to `systemctl suspend`** in the control center: neither the palette, a key nor a stale `Command` (`no_suspend_anywhere_in_the_center`; the center's allowed list loses the line).
5. **A notice click opens a tab only on its own `default` action** of a live notice: a dismiss, a right click, or a late click on a replaced notice opens nothing (`a_dismiss_opens_nothing`).
6. **Ctrl+U wipes the secret,** it does not only hide it: the buffer is zeroed as Backspace does (`ctrl_u_wipes_the_secret_bytes`).

## Progress

- [ ] Lot A: bar clicks and the quick panel's entry points (Tasks A1-A5)
- [ ] Lot B: session actions on the three surfaces (Tasks B1-B4) — merges after A
- [ ] Lot C: `--popup` and the Tools catalog (Tasks C1-C4) — merges after A
- [ ] Lot D: keys, cards and the key-grammar page (Tasks D1-D4)
- [ ] Lot W: words and notices (Tasks W1-W4)
- [ ] Lot E: docs that no longer match (Tasks E1-E3)
- [ ] Closing task Z: the words guard, the counts, the final review

## Files owned by each lot

| Lot | Owns |
|---|---|
| A | `crates/alpheus-daemon/src/{modules.rs,modules/tests.rs,actions.rs,actions/tests.rs,segments*}` (the quick cell), `config/quick.rs`, `features/quick/{types.rs,mod.rs,follow.rs}`, `features/quick/tests/focus.rs` (new), `features/wifi/` (the `…` row), `features/shield/app.rs` (`shield_open_detail` removed), `features/launcher/tools/join.rs`, `alpheus-common/src/launcher_ipc/verbs.rs` (`QuickVerb` only), `alpheus-launch/src/{parse.rs,tests.rs}` (`--quick` words), `tests/ratchets.rs` (`APP_METHODS` down); docs `features/bar.md`, `features/shield.md` |
| B | `alpheus-common/src/backends/power.rs`, `alpheus-center/src/{app/power.rs,ui/power.rs,ui/controls.rs,ui/tests.rs,app/run.rs}`, `alpheus-center/tests/guardrails.rs` (one line out), `crates/alpheus-daemon/src/session.rs`, `features/quick/tests/session_row.rs` (new); docs `features/power.md` (session part), `docs/decisions.md` |
| C | `alpheus-common/src/{launcher_ipc.rs,launcher_ipc/decode.rs,launcher_ipc/tests.rs}`, `launcher_ipc/verbs.rs` (`PopupVerb` only), `alpheus-launch/src/{lib.rs,usage.rs}`, `features/launcher/socket_glue.rs`, `popup/` (a new file for the verb), `features/launcher/tools/{catalog.rs,catalog/,app.rs}`, `tests/guardrails_tools.rs`; docs `features/tools-menu.md` |
| D | `crates/alpheus-card/src/{field.rs,card.rs}`, `features/quick/{draw.rs,keys.rs}`, `features/quick/tests/keys_rows.rs` (new), `features/power/{mod.rs,app.rs,tests.rs}`, `features/resources/`, `features/media/` (popup selection and hover); docs `docs/keys.md` (new), `features/README.md`, `features/{lock,polkit,keyring-prompt,media,resources,timer}.md` |
| W | `alpheus-center/src/{app/tab.rs,ui/rail.rs,ui/tabs.rs,app/labels.rs,ui/hit.rs}` and their snapshots, `features/failed/mod.rs`, `features/battery/alert.rs`, `features/notify/bubbles_surface.rs`, `features/captures/mod.rs`, `features/shield/mod.rs`, `features/timer/shutdown.rs`; docs `features/{failed.md,captures.md,notifications.md}` (notice parts) |
| E | docs only: `docs/STYLE.md`, `docs/configuration.md` (Type column, `tab_9`, spelling), `features/control-center.md` (hue list, Shield subsection), `features/{notifications,privacy,lock}.md` (`Esc` only), `features/failed.md` (#30 line only) |

## Shared files (parallel lots)

| File | Lots | Rule |
|---|---|---|
| `CHANGELOG.md` | all | each lot adds **its own bullets** under one `## Unreleased` / `### Changed` heading, its first bullet starting with the lot's subject (`**Bar clicks.**`, `**Session actions.**`, `**Keyboard reach.**`, `**Keys.**`, `**Words.**`, `**Docs.**`); on rebase keep both sides, in merge order. Lot A creates the heading; another lot that finds none creates it, and the rebase keeps one. |
| `docs/configuration.md` | A (`[quick] glyph`), B (`builtins` row), E (Type column, `tab_9`, spelling) | edit only the rows named; E touches no row A or B edits |
| `docs/cli.md` | A (`--quick` row), C (`--popup` row, usage, the 250 ms list) | one row each |
| `docs/features/quick-settings.md` | A (entry points, "Opening"), B (session row), D (Power profile row, keys) | each its own paragraphs |
| `docs/features/control-center.md` | B (Power section), W (tab names), E (hues, Shield subsection) | W renames titles last: it merges after B; E after W |
| `docs/features/power.md` | B (questions, builtins), C (debounce sentence), D (selection at open, hover) | one paragraph each |
| `features/quick/tests.rs` | A, B, D | one `mod` line each |
| `features/quick/keys.rs` | A (only the `focus_pending` lines, if it removes the flag), D | A touches no key arm |
| `features/launcher/tools/catalog.rs` | A (the Quick block, `BuiltinAction::Shield` out), C (everything else) | the `BUILTINS: [Builtin; N]` length is the sum on C's rebase (45 + 1 + 4 = 50) |

---

## Lot A: bar clicks and the quick panel's entry points

Worktree `.worktrees/cons-bar`, branch `feat/cons-bar`. Findings 1, 2, 3, 4, 6, 29, 32 and the `quick` button.

### Task A1: One mouse rule

**Files:** Modify `crates/alpheus-daemon/src/modules.rs` (Shield `tab: Some("network")`; battery `tab: Some("power")`), `actions.rs` (`module_action`), `actions/tests.rs`, `modules/tests.rs`.

**Interfaces:** `fn module_action(bar: &Bar, m: ModuleId, b: Button) -> Option<Action>` keeps its signature; the arms become: left on a popup module → `None` (the popup path) when the popup applies, else `open_tab`; right → `open_tab(bar, m)` for any module with a tab (resources keeps `[actions] resources`, **(Q3)**); middle on volume → `wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle`.

- [ ] **Step 1: failing tests** in `actions/tests.rs`: `right_click_opens_the_tab_on_every_module_that_has_one` (table over volume, network, Bluetooth, Shield, battery, failed, with and without `quick`: `Action::Center(CenterAsk { tab: Some(<slug>), then: None })`, slugs `sound`, `network`, `bluetooth`, `network`, `power`, `diagnostics`); `right_click_never_mutes` (no module's right click is a `wpctl set-mute` argv); `middle_click_mutes_volume_with_or_without_quick` (exact argv `["wpctl","set-mute","@DEFAULT_AUDIO_SINK@","toggle"]`); `shield_without_quick_opens_the_network_tab`; `modules_without_a_tab_ignore_the_right_click` (media, privacy, timer, clock, notifications, power → `None`); `bindings_still_win_over_the_rule` (a `[bindings]` right on volume is the bound command).
- [ ] **Step 2:** run `-p alpheus-daemon actions` → FAIL; implement; PASS. Mutate: keep the old `(Volume, Right) => mute` arm first; `right_click_never_mutes` fails; restore.
- [ ] **Step 3:** commit `feat(bar): one mouse rule for every module`.

### Task A2: The panel's sections without a jump

**Files:** Modify `features/quick/types.rs` (`Focus` gains `Battery`, `Dnd`; `Focus::of` maps battery), `features/quick/mod.rs` (`Quick::new`), `features/quick/follow.rs` (`spend_wifi_focus`, the VPN twin), `features/wifi/` (the detail's `…` row while `state` is `None`); Create `features/quick/tests/focus.rs`.

**Interfaces:** `Quick::new(focus, …)` opens at once: `Wifi` → `open_wifi`, `Vpn` → the VPN detail, `Bluetooth` → `open_bt` (as today), `Shield` → `open_shield`, `Dnd` → `open_dnd`; `Battery`, `Sound` → the row selected, no detail; a focus whose row is not shown → the first row. `focus_pending` is removed if nothing else needs it (technical call).

- [ ] **Step 1: failing tests** in `tests/focus.rs`: `wifi_focus_opens_the_detail_before_the_state` (detail open, Wi-Fi selected, the list row reads `…`); `the_state_arriving_never_moves_the_selection` (open on Wi-Fi, press ↓ inside the detail, deliver the state: selection and detail unchanged); `vpn_focus_opens_the_detail_at_once`; `shield_focus_opens_the_shield_detail`; `dnd_focus_opens_the_dnd_detail` (six choices drawn); `battery_focus_selects_the_battery_row_without_detail`; `a_focus_without_its_row_falls_back_to_the_first` (table over Battery, Dnd, Shield, Wifi with their rows hidden).
- [ ] **Step 2:** run → FAIL; implement; PASS. Mutate: leave `Focus::Shield` selecting the row only; `shield_focus_opens_the_shield_detail` fails; restore.
- [ ] **Step 3:** commit `feat(quick): every entry opens its own section at once`.

### Task A3: The battery module and the `quick` button

**Files:** Modify `modules.rs` (battery: `popup: Some(ModulePopup::Quick)`, `popup_needs_quick: true`; `quick`: a `segment`), `segments*` (the quick cell), `config/quick.rs` (`glyph: String`, default `"\u{F062E}"`, checked), `actions.rs` (the quick cell's clicks), `modules/tests.rs`, `config/tests.rs`. If `popup.rs` must grow past 800, first move a block out (its own commit `refactor(popup): …`).

**Interfaces:** `QuickConfig.glyph: String`; check: more than one `char` → error naming `[quick] glyph`; `""` **(Q5)**. Left on `ModuleId::Quick` → the panel with `Focus::Top` (no `quick`-gating needed: the module is `quick`); right → `Action::Center(CenterAsk { tab: None, then: None })`, or `[actions] open_tab` with `{tab}` = `home`.

- [ ] **Step 1: failing tests:** `quick_glyph_defaults_to_tune` (`"\u{F062E}"`); `quick_glyph_of_two_characters_is_refused` (the error names `[quick] glyph`); `quick_cell_draws_its_glyph`; `quick_cell_left_opens_the_whole_panel` (`Focus::of` → `Top`, popup `Quick`); `quick_cell_right_opens_the_center_without_a_tab`; `battery_left_click_with_quick_opens_the_panel_on_battery` (`Focus::Battery`); `battery_left_click_without_quick_opens_the_power_tab`; extend `modules/tests.rs`'s gated list with battery.
- [ ] **Step 2:** run → FAIL; implement; PASS. Mutate: give the quick cell `tab: Some("home")` and its right click `open_tab`; `quick_cell_right_opens_the_center_without_a_tab` fails; restore.
- [ ] **Step 3:** **(Q5)** once answered: `quick_glyph_empty_draws_no_cell` (or `…_is_refused`).
- [ ] **Step 4:** commit `feat(quick): a bar button that opens the whole panel`.

### Task A4: `--quick shield|dnd|battery` and the Quick block of Tools

**Files:** Modify `alpheus-common/src/launcher_ipc/verbs.rs` (`QuickVerb` gains `Shield`, `Dnd`, `Battery`; `ALL` of 8), the daemon's `QuickVerb → Focus` mapping, `alpheus-launch/src/tests.rs`, `features/launcher/tools/catalog.rs` (the Quick block only: new first entry `quick`; `quick.shield` → `BuiltinAction::Quick(QuickVerb::Shield)`; `BuiltinAction::Shield` removed with its `shown` arm; `quick.sound` description), `features/launcher/tools/join.rs` (`open_shield` gone), `features/shield/app.rs` (`shield_open_detail` gone), `tests/ratchets.rs` (`APP_METHODS` lowered by the methods removed).

- [ ] **Step 1: failing tests:** `quick_words_round_trip` (verbs tests: each of the 8 encodes and parses back; `"battery"`, `"dnd"`, `"shield"` parse); launch `parse_quick_new_words` (`--quick shield|dnd|battery` → the variants; `--quick power` still `unknown option`); catalog `quick_settings_entry_comes_first_and_opens_the_top` (id `quick`, label `Quick settings`, description `Open the quick settings panel`, `Quick(QuickVerb::Top)`, shown only with `quick`); `tools_shield_goes_through_the_quick_verb`; `quick_sound_description_says_volume` (`Set the volume in quick settings`).
- [ ] **Step 2:** run → FAIL; implement; PASS. Mutate: map `QuickVerb::Shield` to `Focus::Top`; a focus test fails; restore.
- [ ] **Step 3:** commit `feat(quick): shield, dnd and battery words, and a Quick settings entry`.

### Task A5: Docs and the changelog

**Files:** `docs/features/bar.md` (the mouse table of the spec replaces the "other button" sentence, #29; the `quick` cell), `docs/features/quick-settings.md` (entry points table; removes "the right click opens the control center's tab" for Shield wording that disagrees), `docs/features/shield.md` (#29 line), `docs/configuration.md` (`[quick] glyph` row and example; battery's `open_tab` row now `power`), `docs/cli.md` (`--quick` row: the 8 words and what each opens), `CHANGELOG.md` (**Bar clicks.**, naming the mute moving to the middle button).

- [ ] **Step 1:** write; `grep -n "Diag\|right one, or the left one" docs/features/bar.md` empty of the old rule. Commit `docs(bar): the mouse rule and the quick panel's entry points`.

---

## Lot B: session actions on the three surfaces

Worktree `.worktrees/cons-session`, branch `feat/cons-session`. Finding 8 (except Space, Lot D) and #14's control-center questions. Merges after A.

### Task B1: The control center asks before Reboot and Power off only, in their words

**Files:** Modify `alpheus-common/src/backends/power.rs` (`PowerAction::question`, `needs_confirm`), `alpheus-center/src/{app/power.rs,ui/power.rs}` headers, tests beside them and `alpheus-center/src/ui/tests.rs`.

**Interfaces:** `needs_confirm` = `Reboot | Poweroff`; `question`: `Reboot?`, `Power off?` (Lock and Log out no longer have one; the function returns `Option<&'static str>` or stays total with only the two reachable: technical call).

- [ ] **Step 1: failing tests:** `only_reboot_and_power_off_ask` (table over `ALL`); `questions_use_the_action_words` (`Reboot?`, `Power off?`); center `logout_runs_at_once` (`FakeExecutor` sees the `[quick] logout` argv after one activation, no dialog drawn); update the snapshot that asserted `Shut down the computer?` to `Power off?`.
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: put `Logout` back in `needs_confirm`; `logout_runs_at_once` fails; restore.
- [ ] **Step 3:** commit `fix(center): ask before reboot and power off only, in the bar's words`.

### Task B2: No Suspend in the control center

**Files:** Modify `backends/power.rs` (`PowerAction::Suspend` and the `systemctl suspend` fallback removed; `ALL` of 4), `alpheus-center/src/ui/controls.rs`, palette/commands that listed it, `ui/tests.rs`, `app/run.rs` tests, `alpheus-center/tests/guardrails.rs` (`systemctl suspend` out of the allowed lines).

- [ ] **Step 1: failing tests:** `power_tab_lists_four_actions` (`["Lock","Log out","Reboot","Power off"]`); `no_suspend_anywhere_in_the_center` (in `alpheus-center/tests/guardrails.rs`: no production line of the crate contains `"suspend"` as an argv word or `Suspend` as a label).
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: keep the fallback `run_ok(e, "systemctl", &["suspend"])`; the guard fails; restore.
- [ ] **Step 3:** commit `fix(center): drop the Suspend button`.

### Task B3: `[power] builtins = false` hides the quick panel's session row

**Files:** Modify `crates/alpheus-daemon/src/session.rs` (a `configured`-like reader that also takes `[power] builtins`, used by the quick panel; the ⏻ menu's call site unchanged in meaning), the one call in `features/quick/mod.rs` (one line; coordinate with A), Create `features/quick/tests/session_row.rs`.

- [ ] **Step 1: failing tests:** `builtins_false_hides_the_session_buttons` (no session button drawn, no row selectable); `builtins_true_keeps_them`; the ⏻ menu's `power/tests.rs` builtins test still passes unchanged.
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: ignore `builtins` in the new reader; the first test fails; restore.
- [ ] **Step 3:** commit `fix(quick): builtins = false hides the session buttons too`.
- [ ] **Step 4 (Q2):** once answered, the countdown in the quick panel: `countdown_runs_after_the_confirming_press_in_the_panel` (the button reads the menu's countdown text; a key cancels it); its own commit `feat(quick): the power countdown in the panel`.

### Task B4: Docs

**Files:** `docs/features/power.md` (one confirmation rule; the countdown per Q2; remove "the quick panel keeps its session buttons"), `docs/features/control-center.md` (Power section: four buttons, two questions), `docs/features/quick-settings.md` (session row), `docs/configuration.md` (`builtins` row and its example comment), `docs/decisions.md` (a "No Suspend in the control center" entry: alpheus never handles sleep), `CHANGELOG.md` (**Session actions.**).

- [ ] **Step 1:** write; commit `docs(power): one confirmation rule on every surface`.

---

## Lot C: `--popup` and the Tools catalog

Worktree `.worktrees/cons-reach`, branch `feat/cons-reach`. Findings 5 (verb and Tools entry), 7, #14's Tools label, #15's Tools labels, 25, 31. Merges after A.

### Task C1: `Request::Popup` on the wire and in `alpheus-launch`

**Files:** Modify `alpheus-common/src/launcher_ipc.rs` (`Request::Popup(PopupVerb)`), `launcher_ipc/verbs.rs` (`PopupVerb`, 12 words, `word`/`parse`/`ALL`), `launcher_ipc/decode.rs`, `launcher_ipc/tests.rs`, `alpheus-launch/src/{parse.rs,usage.rs,lib.rs,tests.rs}`.

**Interfaces:** `pub enum PopupVerb { Media, Privacy, Shield, Volume, Network, Bluetooth, Battery, Resources, Notifications, Timer, Clock, Power }` **(Q4: the words)**; `Invocation::Popup(PopupVerb)`; exit 2 replies printed as other verbs do.

- [ ] **Step 1: failing tests:** `popup_words_round_trip`; launch `parse_popup` (each word); `popup_needs_a_word` and `popup_unknown_word_is_refused` (`unknown option`); `popup_goes_alone` (`--popup media --power` → `only one of`); usage lists `--popup <module>`.
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: drop `Clock` from `ALL`; the round trip fails; restore.
- [ ] **Step 3:** commit `feat(launch): --popup <module> on the wire`.

### Task C2: The daemon opens a popup as the left click does

**Files:** Modify `features/launcher/socket_glue.rs` (the route); Create one file under `crates/alpheus-daemon/src/popup/` for `fn popup_request(app: &mut App, verb: PopupVerb) -> Reply` (a free function, no `App` method), its tests; `crates/alpheus-daemon/tests/headless_session/` (one `#[ignore]`d round trip in an existing module).

**Interfaces:** finds the module's cell on the focused output, then runs the click path the bar uses for `Button::Left` (popup toggle with the module's `Focus`, or `Action::Center`); not on the bar → `Reply::Error("the <module> module is not on the bar")` (exit 2); within 250 ms of the same popup's open → ignored.

- [ ] **Step 1: failing tests:** `popup_of_a_module_not_on_the_bar_is_refused` (exact text); `popup_volume_without_quick_asks_for_the_sound_tab`; `popup_battery_with_quick_opens_the_panel_on_battery`; `second_popup_within_250ms_is_ignored`; headless `popup_verb_opens_the_notifications_panel` (`#[ignore]`).
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: skip the "on the bar" check; the first test fails; restore. `APP_METHODS` unchanged.
- [ ] **Step 3:** commit `feat(popup): --popup opens a module's popup from a key`.

### Task C3: Tools: Notifications, Voice, and the full names

**Files:** Modify `features/launcher/tools/catalog.rs` (entries `notifications`, `tab.voice`, `voice.read`, `voice.dictate`; `BuiltinAction::Popup(PopupVerb)`, `Read`, `Dictate` or the existing verbs' types; `Context` gains `tts`, `stt`; `shutdown` label; `tab.appearance`, `tab.diagnostics` strings), `tools/app.rs` (running them after the box closes), catalog tests, `tests/guardrails_tools.rs` if it pins the list.

- [ ] **Step 1: failing tests:** `notifications_entry_follows_the_module`; `voice_tab_entry_is_always_shown`; `read_and_dictate_follow_tts_and_stt` (table over the four combinations); `voice_entries_replay_their_verbs` (`--read selection`, `--dictate toggle`); `tab_entries_use_full_tab_names` (`Appearance`, `Open the control center's Appearance tab`; `Open the control center's Diagnostics tab`); `schedule_power_off_label` (id `shutdown` unchanged).
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: show `voice.read` on `stt`; the table fails; restore.
- [ ] **Step 3:** commit `feat(tools): notifications and voice entries, full tab names`.

### Task C4: Docs

**Files:** `docs/cli.md` (`--popup` row, synopsis, the 250 ms list gains `--power` and `--popup`, #31), `docs/features/power.md` (one sentence: `--power` is debounced), `docs/features/tools-menu.md` (new entries; the real count, #25, read from `BUILTINS` after the rebase on A), `docs/features/voice.md` (Tools entries), `docs/features/notifications.md` (`--popup notifications`, the Tools entry), `CHANGELOG.md` (**Keyboard reach.**).

- [ ] **Step 1:** write; commit `docs(cli): --popup, the debounced verbs and the Tools entries`.

---

## Lot D: keys, cards and the key-grammar page

Worktree `.worktrees/cons-keys`, branch `feat/cons-keys`. Findings 9 (page), 10, 11, 12, and Space on the quick session row (#8).

### Task D1: Ctrl+U clears every card's field

**Files:** Modify `crates/alpheus-card/src/field.rs` (`key`), `card.rs` if the key translation needs it, tests beside them.

**Interfaces:** Ctrl+U → the secret wiped (as repeated Backspace, zeroed), `Action::Changed` when it had text, `Action::None` when empty; Esc still `Cancel`.

- [ ] **Step 1: failing tests:** `ctrl_u_clears_the_field`; `ctrl_u_wipes_the_secret_bytes` (Review Focus 6: the buffer's bytes are zero after); `ctrl_u_on_an_empty_field_changes_nothing`; `escape_still_cancels`.
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: truncate the length without zeroing; the wipe test fails; restore.
- [ ] **Step 3:** commit `feat(card): Ctrl+U clears the field`.

### Task D2: The quick panel's Power profile row and its session row

**Files:** Modify `features/quick/draw.rs` (`‹ <profile> ›`), `features/quick/keys.rs` (Power profile: Enter/Space/→ next, ← previous; session row: Space = Enter), Create `features/quick/tests/keys_rows.rs`.

- [ ] **Step 1: failing tests:** `power_profile_row_draws_both_arrows` (`‹ Balanced ›`, no lone `›`); `right_steps_forward_and_left_steps_back` (the profile command argv for each, `FakeExecutor`); `space_steps_the_profile`; `space_activates_the_session_button` (Space on Reboot draws `Reboot? ⏎`, a second Space within the window runs the reboot argv); `space_on_lock_locks_at_once`.
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: map ← to "next"; the step test fails; restore.
- [ ] **Step 3:** commit `fix(quick): the power profile row steps both ways, Space acts on the session row`.

### Task D3: Every popup selects its first row and follows the pointer

**Files:** `features/power/{mod.rs,app.rs,tests.rs}` (first row at open), `features/resources/` (same), `features/media/` (hover selects), the quick panel's hover if it does not select, any other popup that differs (the implementer lists them in the commit body).

- [ ] **Step 1: failing tests:** `power_menu_opens_on_its_first_row`; `resources_popup_opens_on_its_first_row`; `media_hover_selects_the_button`; `quick_hover_selects_the_row` (if it did not); `notifications_panel_still_opens_on_the_newest`; `lists_never_wrap` (↓ on the last row of each stays).
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: open the ⏻ menu with `selected: None`; its test fails; restore.
- [ ] **Step 3:** commit `fix(popup): first row selected at open, hover selects, everywhere`.

### Task D4: The key-grammar page

**Files:** Create `docs/keys.md` ("Key grammar": one table, a row per chord: role, surfaces, named exceptions — Ctrl+P is the control center's palette, Ctrl+W closes a notes tab, Tab per surface, Esc cancels a card); link it from `docs/features/README.md` and `docs/STYLE.md`; update `docs/features/{power,resources,media,timer,quick-settings,lock,polkit,keyring-prompt}.md` key paragraphs for D1-D3; `CHANGELOG.md` (**Keys.**).

- [ ] **Step 1:** write; every chord listed in a surface's page appears in `keys.md` (`grep` check in the commit body). Commit `docs(keys): the key grammar, one page`.

---

## Lot W: words and notices

Worktree `.worktrees/cons-words`, branch `feat/cons-words`. Findings 13, 15 (control center), 16, #14's power off failure notice. Merges after B.

### Task W1: "Power profile" and the full tab titles

**Files:** `alpheus-center/src/{ui/tabs.rs,app/labels.rs,ui/hit.rs}` (`Power profile`), `app/tab.rs` (titles `Bluetooth`, `Diagnostics`, `Appearance`; the comment on "theme"), `ui/rail.rs` (`RAIL_W` fits the longest title; `RAIL_MIN_W` moves only if the content no longer fits), center snapshots, any center help or keycap text naming `Diag`/`BT`/`Theme`.

- [ ] **Step 1: failing tests:** `power_tab_row_reads_power_profile`; `tab_titles_are_full_names`; `rail_fits_every_title` (icon + title + number ≤ `RAIL_W` for every tab); snapshots updated at the minimum size.
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: `RAIL_W` back to 16; `rail_fits_every_title` fails; restore.
- [ ] **Step 3:** commit `fix(center): full tab names and Power profile`.

### Task W2: Notices that say "click" do what they say

**Files:** `features/failed/mod.rs` (`incoming`: body `Click to open Diagnostics`, `default` action, a tag), `features/battery/alert.rs` (`default` action, a tag), `features/notify/bubbles_surface.rs` (the click hook: a tag-to-tab table beside the shutdown and portal hooks, asking `CenterAsk` through `[actions] open_tab` or the managed window), tests beside them.

- [ ] **Step 1: failing tests:** `failed_notice_has_a_default_action_and_says_click`; `battery_alert_has_a_default_action` (low and critical); `click_on_the_failed_notice_asks_for_diagnostics`; `click_on_the_battery_notice_asks_for_power`; `a_dismiss_opens_nothing` (right click, late click on a replaced id: no `CenterAsk`). `APP_METHODS` unchanged.
- [ ] **Step 2:** FAIL; implement; PASS. Mutate: route on any activation, not only `invoked`; `a_dismiss_opens_nothing` fails; restore.
- [ ] **Step 3:** commit `feat(notify): the failed and battery notices open their tab`.

### Task W3: Every failure reads "<thing> failed"

**Files:** `features/captures/mod.rs` (`Copy failed`, `Save failed`), `features/shield/mod.rs` (`FAILED` = `Command failed`), `features/timer/shutdown.rs` (`failure`: `Power off` / `Power off failed`), their tests.

- [ ] **Step 1: failing tests** updated to the exact strings: `copy_failure_reads_copy_failed`, `save_failure_reads_save_failed`, `shield_failures_read_command_failed`, `power_off_failure_notice_words`.
- [ ] **Step 2:** FAIL; implement; PASS. Commit `fix(notify): one shape for failures`.

### Task W4: Docs

**Files:** `docs/features/control-center.md` (tab names), `docs/features/{failed,captures,notifications,shield}.md` and the battery alerts' paragraph wherever it lives (`grep -rn "Battery low" docs`) (notice words and actions), `docs/features/tools-menu.md` only if it quotes a tab title, `CHANGELOG.md` (**Words.**).

- [ ] **Step 1:** write; `grep -rn '"BT"\|Diag tab\|Theme tab\|Energy profile' docs/features` empty. Commit `docs: one name for each tab and each failure`.

---

## Lot E: docs that no longer match

Worktree `.worktrees/cons-docs`, branch `feat/cons-docs`. Findings 17, 23, 26, 27, 28, 30 (25, 29, 31, 32 belong to C and A). Docs only; merges last.

### Task E1: Section E corrections

**Files:** `docs/configuration.md` (`tab_1`…`tab_9`, #26), `docs/features/control-center.md` (Voice in the hue list with `accent2`, #27; the Shield subsection moved under Network, #28), `docs/features/failed.md` (the click goes to the managed window unless `[actions] open_tab` is set, #30). Re-locate each with `grep -n`; verify against the code (`alpheus-center/src/app/action.rs`, `ui/rail.rs`, `app/tab.rs`).

- [ ] **Step 1:** edit; commit `docs: section E of the consistency audit`.

### Task E2: One spelling, one name for Esc

**Files:** `docs/STYLE.md` (a "Words" rule: `Esc` for the key; Oxford spelling, `colour` with `-ize`), `docs/features/{notifications,privacy,lock}.md` and any other doc saying `Escape` for the key, `docs/configuration.md` (`recogniser` → `recognizer`, `authorisation` → `authorization` and the like; UI strings in code are not touched here — a later `colour`/`-ise` mismatch in code is reported, not fixed).

- [ ] **Step 1:** `grep -rn "Escape\b\|recognis\|authoris\|organis" docs/` → edit → empty except quoted code. Commit `docs(style): Esc and Oxford spelling`.

### Task E3: The Type column of path keys

**Files:** `docs/configuration.md` (each path key: `path (~/ allowed)` or `absolute path`, as the code reads it: `[captures] dir`, `[wallpaper] dir`, `[voice] lexicon`, `[tools] binds_files` accept `~/`; the `*_dir` seams absolute), checked against each key's reader.

- [ ] **Step 1:** edit; `CHANGELOG.md` (**Docs.**); commit `docs(config): one Type for path keys`.

---

## Closing task Z (on `feat/consistency`, after all six lots)

**Files:** Create `crates/alpheus-daemon/tests/guardrails_words.rs`.

- [ ] **Step 1: guard** `ui_strings_use_one_word_each`: no production string literal in `alpheus-daemon`, `alpheus-center` or `alpheus-common` contains `Shut down`, `Shutdown` (as a UI word; the `shutdown` id and `timer::shutdown` module excepted by exact allow-list), `Restart the computer`, `Energy profile`, `"BT"`, `"Diag"`, or a notice body ending in `failed.`. Mutate: put `Energy profile` back in a label; the guard fails; restore.
- [ ] **Step 2:** `tools-menu.md`'s count equals `BUILTINS.len()` (a doc test in `guardrails_tools.rs` if one does not exist).
- [ ] **Step 3:** full checks (fmt, clippy, `cargo test --workspace`, doc build, `nice -n 19 tests/ignored.sh` for the headless and private-bus suites touched), `pgrep` clean. Commit `test(guardrails): one word for each thing`.
- [ ] **Step 4:** one `alpheus-reviewer` on the whole branch; the owner's go before any merge to `main`.
