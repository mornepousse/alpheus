# Adding a module: the recipe, walked through the timer

A bar module is a feature that draws something in the bar, may open a popup, and may take a verb
from `alpheus-launch`. This page lists what a new one has to touch, in the order to do it, and
points at the focus timer for each step: the timer is a small, complete module with a chip, a
popup, a verb, a state file and a configuration section, and it follows the
[house style](STYLE.md). Its page for users is [`features/timer.md`](features/timer.md). Read
[`ARCHITECTURE.md`](ARCHITECTURE.md) first for the vocabulary (the [glossary](GLOSSARY.md) explains
each term at its first use here) and [`tour.md`](tour.md) for how a message reaches the screen.

**Where a new module lives.** A feature is two halves in two crates
([`ARCHITECTURE.md`](ARCHITECTURE.md), "How a feature is laid out"). The timer's are:

| Piece | The timer's file |
|---|---|
| the pure model | `crates/alpheus-timer/src/focus/` |
| the popup's content | `crates/alpheus-timer/src/popup/timer_popup.rs` |
| the model's tests | `crates/alpheus-timer/src/focus/tests/` |
| the chip in the bar | `crates/alpheus-bar/src/layout/segments/mod.rs` (`timer`) |
| the configuration | `crates/alpheus-config/src/panels/timer_config.rs` |
| the glue | `crates/alpheus-daemon/src/features/timer/app/mod.rs` |

The pure half (state, decisions, drawing) is a leaf crate, or a module of a family crate when the
feature is small (`crates/alpheus-popups/`, `crates/alpheus-status/`). It names no Wayland type, no
loop, no socket, no other leaf and never `App`; it takes what it reads as arguments and returns its
own `Out`. The glue is the feature's folder in the daemon: the files that name `App`, Wayland, the
loop and the socket. What two features share goes to a lower crate: plain data to `alpheus-vocab`,
a model a reader fills to `alpheus-sources`, shared drawing and the launch of a command to
`alpheus-bar`. Each file's tests are a child module of that file (inline, or a `tests.rs` in that
file's folder once long).

A new crate, a new request, a new bar module and a new log line each need a row in the judge
(`crates/alpheus-arch/`, step 9); `cargo test -q -p alpheus-arch` names the missing row. The root holds the
feature's object in one `App` field, typed with its full `crate::features::` path, and one mapper
of its `Out` in `crates/alpheus-daemon/src/startup/route/`; nothing else is added to `App`.
`crates/alpheus-daemon/tests/ratchets.rs` counts the fields, the methods, the files at the root and the functions
over 60 lines, and its figures only go down.

> **The timer's glue is older than the rule.** It still has `impl App` methods (`timer_do`,
> `timer_toggle`, `timer_closed`). Where the steps below say `App::timer_x`, a new feature writes a
> method on its own object that answers an `Out`, and the root's mapper carries it out.

Paths are given from the repository's root; one that starts with `src/` or `tests/` is the
daemon's (`crates/alpheus-daemon/`) unless the step names another crate. Lines
are not given because they move; search for the name.

The shape to aim for is always the same: a **pure model** (the leaf crate: state, changes, what is
shown; it reads no clock, file or process), the [glue](GLOSSARY.md#glue) (the daemon's
`features/<name>/`: the clock, the keys, the files, the loop), and a few lines in the shared tables
of `alpheus-config`, `alpheus-vocab` and `alpheus-bar` that make the daemon aware of it.
Start from the test, as [`CONTRIBUTING.md`](../CONTRIBUTING.md) requires: each step below says
where its test goes.

**Compiling in the middle.** The pieces name each other: the row of `MODULES` names the segment
and the popup, the glue reads the configuration. Add the row in step 3 with `segment: None` and
`popup: None` (the defaults of `row(...)`), and fill them in at steps 4 and 7; until the glue
exists, leave the `Msg` arm in step 2 as the only reader of the new `Bar` field.

## 1. The pure model: `crates/alpheus-timer/src/focus/`

Start here, with its tests. `crates/alpheus-timer/src/focus/timer.rs` begins with the `//!` header STYLE asks for (what it
is, `Never:` lines, `See:` line), and its folder is declared in `crates/alpheus-timer/src/lib.rs`. The folder holds, one type per file:

- the state, `Timer`, a small value never edited in place: `Timer::apply(self, Change, &Lengths,
  now) -> Timer`;
- the changes, `Change`, and the ends, `End`;
- what the bar shows, `TimerChip` (a [chip](GLOSSARY.md#chip)) and `Timer::chip`, and when it next
  changes, `Timer::next_change(now, each_second)`;
- the state file's line (`Timer::saved`, `Timer::parse_saved`) and the notification an end
  becomes (`incoming`).

Every time is passed in (`now` in Unix milliseconds): the model never reads a clock, which is why
`crates/alpheus-timer/src/focus/tests/` can test any moment (`a_late_end_is_applied_once_and_the_next_phase_starts_now`,
`the_chip_reads_minutes`, `the_saved_line_round_trips`). Write these tests first and watch them
fail for the right reason.

## 2. `Msg` and the `Bar` field

A module whose bar text lives in `state::bar::Bar` adds a `Msg` variant (`crates/alpheus-bar/src/state/msg.rs`, `enum Msg`) and an
arm in `Bar::apply` (`crates/alpheus-bar/src/state/bar.rs`) returning whether the display changed, **even when no source thread feeds it**:
the timer sends `Msg::Timer` itself, from `timer_chip` in its glue. The timer's variant is
`Msg::Timer(Option<TimerChip>)` with `Msg::Timer(chip) => set_if_changed(&mut self.timer, chip)`,
and the latest value is kept in a `Bar` field (`pub timer: Option<TimerChip>`). The test
`a_timer_message_redraws_only_on_change` is in `crates/alpheus-bar/src/state/tests/bar.rs`.

## 3. Name it: `ModuleId`, `GroupKind`, its row, its place

The variant is in `alpheus-config`, the block in `alpheus-surface`, the row and the layout in
`alpheus-bar`.

- **The variant.** `crates/alpheus-config/src/bar/module_id.rs`, `enum ModuleId`: add `Timer` with a
  one-line doc, and the same entry at the same place in `ModuleId::ALL` just below it. The variants
  are in the default bar's order, left to right; the timer sits just before `Clock`. Add a new
  variant where the module should appear by default and do not reorder the others: moving a
  variant changes the default bar order for every user who has no `modules` of their own, and
  shifts the indices of `MODULES`.
  `the_timer_module_sits_just_before_the_clock` (`crates/alpheus-config/src/bar/tests/module_id.rs`) pins the place.
- **The block.** `crates/alpheus-surface/src/grid/group_kind.rs`, `enum GroupKind`: a module forms a [block](GLOSSARY.md#block) with
  the neighbours that share its kind. Add a variant (`GroupKind::Timer`, "a block of its own") or
  reuse an existing kind (sound, network, Bluetooth and battery share `Status`).
- **The row.** `crates/alpheus-bar/src/state/modules/table.rs`, the `MODULES` table: one `ModuleSpec` per variant, in the
  variant's order (`COUNT` is the table's length; the test `one_row_per_module_in_variant_order` in
  `crates/alpheus-bar/src/state/tests/modules.rs` pins each row's `id` to its index). The timer's row sets its hue
  (`Hue::Yellow`), its `segment` (a closure calling `segments::timer`), its `popup`
  (`ModulePopup::Timer`) and its `group` (`GroupKind::Timer`). A module whose left click opens a
  tab of the control center also sets `tab` (`Some("sound")` for volume); the timer has none.
- **The name in `bar.toml`.** It comes from serde's `rename_all = "lowercase"` on `ModuleId`; the
  string in `row(ModuleId::Timer, "timer", ...)` must equal it, which
  `names_are_the_bar_toml_spelling` checks by parsing each row's name.
- **What it needs.** `Needs` (`crates/alpheus-config/src/bar/needs.rs`) are the sources a module asks for
  (`Needs::BATTERY`, `Needs::TRAY`...): a module that is not in `modules` costs nothing because
  `wanted` (`crates/alpheus-daemon/src/startup/wanted.rs`) reads only these flags. The timer needs none (it runs on the loop with one
  [deadline timer](GLOSSARY.md#deadline-timer)), so its row sets no `needs`. A module with its own
  source thread or connection adds a flag, its reader goes in `alpheus-sources` (or
  `alpheus-sources-dbus` for the system bus), and `start_sources` or `start_modules` in
  `crates/alpheus-daemon/src/startup/run/start.rs` starts it when the flag is set.
- **A narrow bar.** `REMOVAL` in `crates/alpheus-bar/src/layout/bar.rs` lists the order in which modules disappear when
  space runs short; the timer is there (after `Launcher`, before `Failed`), pinned by
  `the_timer_is_a_block_of_its_own_before_the_clock` (`crates/alpheus-bar/src/layout/tests/bar.rs`). A module missing from
  `REMOVAL` is never dropped, like the clock.

## 4. The segment

The segment is what the module draws in the bar: `segments::timer(chip, module_colors)` in
`crates/alpheus-bar/src/layout/segments/mod.rs` returns a `Segment` of styled pieces (the glyph, the text), using
`module_segment(ModuleId::Timer, pieces)` so that it has one click zone aimed at
`Target::Module(ModuleId::Timer)`. Colours come from the `Style` helpers and the hue (`icon_style`,
`text_style`): states win over hues (dim when paused, warning when `done`). The tests are in
`crates/alpheus-bar/src/layout/tests/segments.rs` (a snapshot of the cells) and the layout tests above. Now fill in the row's
`segment` field.

## 5. Configuration keys

All of it is in `alpheus-config`.

- `crates/alpheus-config/src/panels/timer_config.rs` (one file per section, in the folder of its role): a struct for the section (`TimerConfig`, with `#[serde(default,
  deny_unknown_fields)]` and a `Default`), a line in the `raw!` key list of `crates/alpheus-config/src/bar/raw.rs` (the file as parsed) and a field on
  `BarConfig`, and a check function called while loading (`check_timer`: every length 1 to 180,
  `rounds` 1 to 12, a non-blank sound program). An invalid value is refused with a message, never
  silently clamped. Tests: `timer_defaults_and_bounds` in `crates/alpheus-config/src/bar/tests/timer_config.rs`, and a row or two in
  `crates/alpheus-daemon/tests/config_errors.rs` (an unknown key, a wrong type) so the section's error words are pinned.
- The header comment of `crates/alpheus-config/src/bar/mod.rs` lists every key with its default; add yours there.
- `docs/configuration.md`: a table for the section (`### [timer]`) with key, type, default, bounds
  and meaning, and a link to the feature page. Every default in that table comes from the code,
  never the other way round.
- An unused option costs nothing: with `timer` absent from `modules`, `TimerApp::enabled` is false
  and `timer_do` returns at its first line.

## 6. The glue: `features/timer/app/mod.rs`

`crates/alpheus-daemon/src/features/timer/app/mod.rs` (declared in `crates/alpheus-daemon/src/features/mod.rs`) ties the model to the daemon. Its header says what it never does (start a
thread, wait for the sound, log a command). The pieces:

- `TimerApp` holds the model, the lengths, two `DeadlineTimer`s (`deadline`, the countdown's, and
  `shutdown_deadline`, the scheduled shutdown's) and the popup's countdown row.
  It is a field of `App` (`pub(crate) timer: crate::features::timer::app::TimerApp` in
  `crates/alpheus-daemon/src/wayland/app/mod.rs`), built there with `TimerApp::new(&bar.config)`.
- `App::timer_do(Change)`: the one place a change is made. It applies an end already due, then the
  change, saves the file (`TimerApp::save`), logs one fixed line, sends the chip (`timer_chip`, which
  does `self.bar.apply(Msg::Timer(chip))` and raises the `dirty` flag) and re-arms the deadline
  (`TimerApp::sync`).
- `timer_tick` (the deadline's callback), `timer_end` (notification and sound), and two calls from
  `crates/alpheus-daemon/src/startup/run/`: `timer_load` (read the state file at start, from `start_modules` in `start.rs`) and `timer_check_clock` (called from `mod.rs` by
  the clock's minute tick, because a monotonic timer stops during a suspend).
- the click path: `timer_toggle` and `timer_closed`, called from the popup's arms (step 7), and
  `timer_middle_click`, routed by `actions::direct::timer_middle` (`crates/alpheus-bar/src/input/actions/direct.rs`),
  which decides that a middle click on the chip is the daemon's own and runs no command.

Tests of the glue that need no Wayland live in `crates/alpheus-daemon/src/features/timer/app/tests.rs`
(`effects_follow_dnd_serving_and_the_sound`, `change_lines_are_fixed_words`,
`a_due_end_is_applied_before_the_change`): the functions that matter are free functions over plain
values (`step`, `change_step`, `effects`, in `crates/alpheus-timer/src/steps/`) precisely so
that they can be tested alone.

**One deadline, armed only while there is something to wait for.** That is the rule that keeps the
daemon at zero [wake-ups](GLOSSARY.md#wake-up) at rest: see [`decisions.md`](decisions.md), "One
deadline, armed only while a timer runs". Any timer you add is a `DeadlineTimer` that is armed from
one function (`TimerApp::sync`) and released when its reason ends.

## 7. The popup, if it has one

A module popup is three small additions (then fill in the row's `popup` field):

1. The names. `crates/alpheus-vocab/src/popup/module_popup.rs`: a `ModulePopup` variant
   (`Timer`); it is shared data, so it lives in `alpheus-vocab`, whose public names are a snapshot
   of the judge (`vocab_api_is_snapshotted` fails until the orchestrator records the new one).
   `crates/alpheus-daemon/src/shell/popup/popup_body.rs`: a `PopupBody` variant (`Timer`) and its arm in
   `module_popup`.
2. The content. `crates/alpheus-timer/src/popup/timer_popup.rs`: the popup's pure content (`TimerPopup`, `items`, `render`, `key`, `hover`,
   `press`, `scroll`); it answers a `TimerAction` and changes nothing itself (tests in
   `crates/alpheus-timer/src/popup/tests/`). It draws through the shared `list` rows, so the keys and the mouse
   behave as in the other menus.
3. The arms, in the daemon. There is no table of popups: every match over `ModulePopup` and
   `PopupBody` is exhaustive, so the compiler names each place to fill. They are the click on the
   module and the close in `crates/alpheus-daemon/src/shell/popup/kinds.rs` (the timer's call
   `timer_toggle` and `timer_closed`), and the key and the pointer in `popup_key` and
   `popup_pointer` (`crates/alpheus-daemon/src/shell/popup/pointer.rs`), which give the event to the
   model and carry out the action it answers (`timer_action`). The toggle does not open a surface:
   it asks the host, which opens it after the dispatch; the guardrail
   `the_module_popups_ask_the_host_and_the_table_is_gone`
   (`crates/alpheus-daemon/tests/guardrails_host.rs`) lists each toggle and fails on one that opens
   a popup itself. The close runs whatever closed the popup and lets go of what only it needed (the
   one-second tick): the guardrail `the_timer_popup_closing_drops_its_tick_and_sees_the_end` keeps
   that. `popup_needs_quick` in the module's row says whether the popup needs the `quick` module.

## 8. A verb on the socket, if it has one

`alpheus-launch --timer ...` reaches the daemon through the launcher's socket:

- `crates/alpheus-common/src/launcher_ipc/request.rs`: `Request::Timer(TimerVerb)`; its wire line
  (`alpheus-launcher/1 timer start <secs>`) in `launcher_ipc/encode.rs` and `launcher_ipc/decode.rs`;
  `launcher_ipc/verbs/timer.rs`: `TimerVerb` and its parser.
- `crates/alpheus-launch/src/args/parse.rs`: the flag (`"--timer" => ...`); `crates/alpheus-launch/src/args/timer.rs`:
  `timer_arg`, and `parse_timer_duration` reads `90s`, `25m`, `1h30m`; `crates/alpheus-launch/src/args/usage.rs`: the usage
  text.
- **The old-daemon exit.** A daemon from before the verb (or a word of it) answers an "unknown
  request" or "unknown word" error, and the client turns that into exit 3 (so a key bound to the
  verb can fall back) through one generic rule, `too_old` (in `crates/alpheus-launch/src/client/too_old.rs`): a new
  verb needs no row, only its name in `option_of`. Its tests:
  `an_unknown_request_exits_3_naming_the_option` and `an_unknown_word_exits_3_naming_the_option`
  (`crates/alpheus-launch/src/client/tests/too_old.rs`), and `an_old_daemon_refusing_a_verb_exits_3_after_one_request`
  (`crates/alpheus-launch/tests/client.rs`).
- `src/shell/socket/glue/mod.rs`: `Route::Timer` sends the request to `App::timer_verb`
  (`src/features/timer/app/controls.rs`), answered before the launcher's own guard. The reply is an error when the
  module is not in `modules` (a headless test, `timer_verbs_need_the_module`).
- The exhaustive match in the guardrail `adding_a_request_variant_must_update_this_exhaustive_match`
  (`tests/guardrails.rs`) fails until the new variant is listed (the timer is `"timer"`), so a verb
  cannot be added without a decision about how it is answered.
- A built-in entry in the Tools menu replays the verb (`BuiltinAction::Timer` in
  `src/features/tools/app/mod.rs`); add one if the verb is worth a menu entry.

## 9. The guardrails to join

[Guardrail](GLOSSARY.md#guardrail) tests read the source files and fail when a rule is broken. In
`tests/guardrails.rs` the timer appears in these:

- `nothing_resident_while_the_launcher_is_closed`: every place that builds a timer, thread, watch
  or keyboard is in a table with the reason it does not run at rest (despite its name it covers the
  whole daemon). The timer's line is `("features/timer/app/mod.rs", "Timer::", 2)`. One more timer in your
  module makes this test fail until you change the count, with a reason.
- `the_tray_spawns_no_thread`: the list of files that must start no thread, process or command
  (`NO_THREAD_NOR_COMMAND` in `crates/alpheus-daemon/tests/support/thread_lists.rs`) includes
  `"alpheus-timer/focus/"` and `"alpheus-timer/popup/"`; a new pure file, in the
  daemon or in a leaf crate, is added to it, and an entry that names no file fails (`unmatched_entries`).
- `the_timer_is_wired_through_one_path` and `the_timer_has_no_panicking_path`: a module's own rules
  (the model is assigned in three functions only; no `unwrap`, `expect` or `panic!` in production
  code). Write the same kind of test for a rule of yours: "this state changes in one place" is the
  most useful one.
- `adding_a_request_variant_must_update_this_exhaustive_match` (the verb, step 8).
- `every_click_on_a_full_bar_stays_on_the_allowlist`: if a click on your module can start a
  command, give `full_bar()` (in `tests/guardrails.rs`) the message that makes the module draw, so
  the test clicks it. The timer's clicks start no command (`timer_middle` is the daemon's own), so
  it is not there.

**The judge's rows.** `crates/alpheus-arch/` is a crate of tests that reads the whole workspace.
Its tables are not a contributor's to edit: say in the pull request which rows the change needs
(an agent asks the orchestrator). `cargo test -q -p alpheus-arch` names each one that is missing:

| What is new | The row | What the judge says without it |
|---|---|---|
| a bar module | `[modules]` in `classify.toml`: `rendered:` with a snapshot that draws it, `faked:` with a test that does (the timer's is `faked: the_timer_chip_by_look`), or `skip:` with a reason | `every_module_is_classified`: "module `<name>` has no row" |
| a request | `[requests]` in `classify.toml`: `golden:` or `skip:` | `every_request_is_classified`: "Request variant `<Name>` has no row" |
| a log line | its fixed words in `golden/words.txt` | `every_log_word_is_golden`: "log word `<words>` has no row" |
| a public name in `alpheus-vocab` | the snapshot of its API | `vocab_api_is_snapshotted` |
| a crate | its layer in `CRATES` (`tests/it/edges.rs`), and `MOVED` in `crates/alpheus-daemon/tests/support/files.rs` when it holds a feature's pure files | `every_crate_is_classified`; `the_graph_only_depends_down` names an edge that goes up |
| a file in a leaf or family crate | `NO_THREAD_NOR_COMMAND` (or `THREAD_OR_COMMAND_FILES` with its reason) | `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`: "`<file>` is in neither" list, or a panicking call "in `<file>`'s production code" |

A module added to an existing family crate also keeps `the_leaves_of_a_family_crate_name_no_sibling`:
it names no other module of its crate.

Some guardrails read your file's text for words that must not appear (`dpms`, `hyprctl`...), and
they read the comments too: do not write a forbidden token in a comment of a file they cover, say it
in words (STYLE, rule 6). The guardrails that read code instead — "this state changes in one
place", "this call comes first" — are given the file with its comments stripped, so a comment naming
a call proves nothing to them either way.

## 10. A headless test

`tests/headless_session.rs` and its modules in `tests/headless_session/` (one per feature, helpers in
`shared.rs`) run the real daemon on a headless Sway, a private D-Bus and fake
peers, in the isolated harness; those tests are `#[ignore]`d and run with `--ignored`. The timer's
are named `timer_*` (`timer::`), with a shared helper `timer_daemon`:

- `timer_a_click_opens_the_popup_and_enter_starts_a_countdown`: click the chip, press Enter, read
  the log line `timer: countdown started (10 min)`;
- `timer_verbs_need_the_module`, `timer_popup_verb_opens_and_closes_it`,
  `timer_survives_a_daemon_restart`, `timer_under_dnd_ends_without_bubble_or_sound`.

They read the daemon's log, never a real tool: the sound is `touch` on a private path. Never run
the daemon against your own session.

## 11. The memory test and the rest wake-up test

A module that costs memory or wakes the loop must prove it in `tests/memory.rs` or a module of `tests/memory/`, release builds
only (`require_release`):

- `timer_pss_idle_running_and_popup`: the idle chip's cost against the same bar without it, a
  running timer, the popup open, closed and cycled;
- `at_rest_no_wakeups_with_the_timer_idle_or_paused`: the loop sleeps (0 wake-ups in a 5 s window);
- `timer_running_wakes_about_once_a_minute` and `timer_popup_ticks_each_second_only_while_open`: the
  planned wake-ups, and no more.

Bound leaks on anonymous memory (`Anonymous:`), not on total PSS, which moves by hundreds of KB
between runs; print the PSS. The method, the command and the figures are in
[`measurements.md`](measurements.md). Record the measured cost there when the feature costs
anything.

## 12. The documents

- `docs/features/timer.md`: the feature's page, in the shape of its neighbours (what it does, how to
  use it, how to configure it, how it is built, the rules it keeps, what it costs). Add it to the
  list in [`features/README.md`](features/README.md).
- `docs/decisions.md`: one entry per choice that someone might later reverse (title, a few
  sentences, `Date`, `Source`). The timer's run from "The timer is drawn at rest" to the logging
  rules. Code comments point to these entries by title instead of citing a person or a document.
- `docs/comparison.md`: the row of the feature table, with its status.
- `docs/configuration.md`: the keys (step 5).
- `docs/cli.md`: the exit codes, if the verb adds one; the verb's own words go in the feature page
  (`features/timer.md`, "From a script or a key bind") and in `alpheus-launch --help`.

## 13. Before you open a pull request

- A test first, seen to fail; then the code; then a mutation that turns it red again (break the
  code, see red, restore): [`CONTRIBUTING.md`](../CONTRIBUTING.md) calls it proving the test bites,
  and the glossary [prove-it-bites](GLOSSARY.md#prove-it-bites).
- Tests never call a real `wpctl`, `nmcli`, `systemctl`...: use the injectable
  [executor](GLOSSARY.md#executor) and its fake (the timer's sound goes through it:
  `the_sound_spawns_its_argv_and_logs_no_command`).
- The test, format and lint commands are in [`CONTRIBUTING.md`](../CONTRIBUTING.md) ("Commands");
  run all of them.
- The release memory suite for anything resident, run against a base commit back to back.
- Links: `cited_paths_exist` (`crates/alpheus-common/tests/durability/`) checks every relative
  link and anchor of the documents, and every `docs/…` or `crates/…` path a comment cites; it
  runs with `cargo test --workspace`.
- English everywhere, anonymized fixtures, one logical change per commit.

## The checklist

| Step | The timer's file | Test or guardrail |
|---|---|---|
| model, `pub mod` | `crates/alpheus-timer/src/focus/`, `crates/alpheus-timer/src/lib.rs` | `crates/alpheus-timer/src/focus/tests/` |
| `Msg` and state | `crates/alpheus-bar/src/state/msg.rs`, `crates/alpheus-bar/src/state/bar.rs` | `a_timer_message_redraws_only_on_change` |
| `ModuleId` variant, `ALL` | `crates/alpheus-config/src/bar/module_id.rs` | `the_timer_module_sits_just_before_the_clock` |
| `GroupKind` | `crates/alpheus-surface/src/grid/group_kind.rs` | `the_timer_is_a_block_of_its_own_before_the_clock` |
| row in `MODULES`, `Needs`, `tab` | `crates/alpheus-bar/src/state/modules/table.rs` | `one_row_per_module_in_variant_order`, `names_are_the_bar_toml_spelling` |
| `REMOVAL` | `crates/alpheus-bar/src/layout/bar.rs` | `the_timer_is_a_block_of_its_own_before_the_clock` |
| segment | `crates/alpheus-bar/src/layout/segments/mod.rs` (`timer`) | `crates/alpheus-bar/src/layout/tests/segments.rs` |
| config keys | `crates/alpheus-config/src/panels/timer_config.rs` (`TimerConfig`) | `timer_defaults_and_bounds` |
| glue, its `App` field | `crates/alpheus-daemon/src/features/timer/app/mod.rs`, `crates/alpheus-daemon/src/wayland/app/mod.rs` | `crates/alpheus-daemon/src/features/timer/app/tests.rs` |
| clock tick, start | `crates/alpheus-daemon/src/features/timer/app/mod.rs` (`timer_check_clock`, `timer_load`) | `the_timer_is_wired_through_one_path` |
| middle click | `crates/alpheus-bar/src/input/actions/direct.rs` (`timer_middle`) | `crates/alpheus-bar/src/input/tests/direct.rs` |
| popup | `crates/alpheus-vocab/src/popup/module_popup.rs`, `crates/alpheus-timer/src/popup/timer_popup.rs`, `crates/alpheus-daemon/src/shell/popup/popup_body.rs`, `crates/alpheus-daemon/src/shell/popup/kinds.rs` | the compiler (exhaustive matches over `ModulePopup` and `PopupBody`), `the_module_popups_ask_the_host_and_the_table_is_gone` |
| verb | `crates/alpheus-common/src/launcher_ipc/request.rs`, `crates/alpheus-common/src/launcher_ipc/verbs/timer.rs`, `crates/alpheus-launch/src/args/parse.rs`, `crates/alpheus-daemon/src/shell/socket/glue/mod.rs` | `adding_a_request_variant_must_update_this_exhaustive_match`, `an_unknown_request_exits_3_naming_the_option` |
| guardrails | `crates/alpheus-daemon/tests/guardrails.rs`, the lists of `crates/alpheus-daemon/tests/support/` | the ones named in step 9 |
| ratchets, judge | `crates/alpheus-daemon/tests/ratchets.rs` (a new feature adds its one `App` field and nothing else on `App`); `crates/alpheus-arch/` (the rows of step 9) | `app_gets_no_new_field`, `app_gets_no_new_method`, `no_function_is_longer_than_its_ceiling`, `every_module_is_classified`, `every_log_word_is_golden` |
| headless | `crates/alpheus-daemon/tests/headless_session/timer.rs` | `timer::timer_a_click_opens_the_popup_and_enter_starts_a_countdown` |
| memory, rest | `crates/alpheus-daemon/tests/memory.rs` | `timer_pss_idle_running_and_popup`, `at_rest_no_wakeups_with_the_timer_idle_or_paused` |
| documents | `docs/features/timer.md`, `decisions.md`, `comparison.md`, `configuration.md` | `cited_paths_exist`, `the_living_documents_name_only_what_exists` |
