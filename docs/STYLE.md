# House style

This page says how alpheus's code is written, so that someone who reads Rust with difficulty can
still find a feature, read it and change it. The test for every rule is one question: can a
programmer who knows another language, with no AI assistant, find this, read it and change it?

What a chord means on every surface is one page, [`keys.md`](keys.md); new keys follow it.

Each rule has a real example from alpheus. Where the code does not follow a rule yet, the example
says so: the code is tidied when real work touches it, not in a sweep
([`ARCHITECTURE.md`](ARCHITECTURE.md), "When code is tidied").

## What is checked

- Every ratchet below reads the production code of **every crate** (`crates/*/src`), and a listed
  figure only goes down; a new offender fails. They live in `crates/alpheus-daemon/tests/ratchets.rs`
  and `ratchets/`:
  - Rule 1: constants first and the inline test module last (`file_order.rs`).
  - Rule 2: functions of 60 lines at most (`long_functions.rs`) and at most 4 blocks deep (`nesting.rs`).
  - Rule 3: one important type per file (`type_files.rs`); no function or file named for nothing
    (`names.rs`).
  - Rule 4: non-private struct fields, and bare `pub` items (methods included) in a feature's files
    other than `mod.rs` (`visibility.rs`). A type whose fields must stay public is an exception with
    its reason, in a table of its own.
  - Rule 5: at most 12 source files in a folder (`folder_width.rs`, beside the daemon root's
    `ROOT_FILES`).
  - Rule 8: inline tests of at most 80 lines a file (`inline_tests.rs`); no file beside a folder
    that holds its tests (`test_layout.rs`), no `#[path]` on a module (`module_paths.rs`), a
    `#[test]` only in the places rule 8 names (`test_places.rs`).
- The rules of a tidied crate ("A tidied crate", below) by the judge,
  `crates/alpheus-arch/tests/it/tidy.rs`, over the crates of its `TIDY` table.
- The shape of the daemon (`App`'s fields and methods, public submodules, deep paths and two-way
  dependencies between features) by `crates/alpheus-daemon/tests/ratchets.rs` and `ratchets/`;
  each figure only goes down.
- Rule 5's ceilings (800 lines, 1 500 for tests) by `crates/alpheus-daemon/tests/size_ceiling.rs`,
  over every crate.
- The guards read each file's top level and its functions; shapes they do not see (a type or an
  item inside an inline non-test module, traits and unions for the type count, tuple-struct fields)
  are named in each guard's header. A fake gated by `cfg(any(test, ..))` is test code to them.
- What no count can see stays in review: that the one type's file is named after it, that data and
  its methods are not split over two files, that a name says what a thing does, rules 6 and 7 and
  the kept rules.

Existing comments follow these rules when their function is touched, not before.

## The rules

### 1. One order in every file

The `//!` header, then `use` and `mod`, constants and statics, types each followed by its `impl`,
functions, tests. A private helper used by one function may follow that function. Constants are at
the top, before any function or `impl`, and the inline test module, when there is one, is the last
item (`file_order.rs`). Why: a reader looks for the constants where the file begins and for the
tests where it ends.

Before, `timer/mod.rs` today: the `pub mod` lines come last, after the functions. After: they sit
with the `use` lines, and the file reads top down.

```rust
//! (the header)

use crate::config::{TimerConfig, TimerIdle};
use shutdown::Shutdown;

pub mod app;
pub mod popup;

const SAVED_AHEAD_MS: u64 = 25 * 3_600_000;

pub enum Timer { /* ... */ }
impl Timer { /* ... */ }

fn believable_end(end: u64, now: u64) -> Option<u64> { /* ... */ }
```

### 2. Short functions

Most functions are under 40 lines, and none is over 60. A longer one becomes a list of named
steps. A plain table, one `match` or one array whose arms are data, is the exception, and is listed
with its reason (`TABLES` in `long_functions.rs`: path, name, lines, why).

A function also nests at most **4 blocks** deep: statements of the body are level 0, an `if`'s
inside is level 1, and so on to 4. The count is the brace depth at the start of each line, below
the body: what a reader sees as indentation. A `match` is one level and the block of one of its
arms is the next; a closure or struct literal that opens and closes on one line adds nothing, and
neither do parentheses or a method chain. A line that begins with `}` sits at its opener's
depth. Why: past four levels the reader holds the whole stack of conditions in mind to know where
a line runs. The cure is the same as for length: extract a named step (`nesting.rs` says so when
it fails).

Before: `paint_bar` in `paint/painter.rs` is 95 lines of passes one after the other, and sits in the
ratchet's list. After: `App::timer_do` (`timer/app/mod.rs`) is the one path of every change, and each
step has a name.

```rust
let (before, end, after) = change_step(self.timer.model, c, &self.timer.lengths, unix_ms());
if let Some(end) = end {
    self.timer.model = before;
    self.timer.save();
    log(end_line(end));
    self.timer_end(end);
}
```

### 3. A type that matters has its own file, named after it

No `utils.rs`, no `helpers.rs`: a helper goes with what it helps, or has a file named for its
subject.

One important type, one file: a struct or enum with an `impl`, or more than 15 lines, has its own
file named after it, **with its impl**. A small type may share the module's `types.rs`; never the
data in `types.rs` and its methods elsewhere. Why: you open the file named for the type and find
it whole, the data and what acts on it, without reading the logic that uses it (the building
blocks apart from the mechanics). The ratchet counts the important types a file declares; it
cannot tell if the one type is in the file named for it, so that stays a review rule. A name says
what a thing is or does: no `helper`, `utils`, `misc` or `do_` in a function, file, folder, struct,
enum or trait name (`names.rs`); a name that is a real domain term (polkit's
`polkit-agent-helper-1`) is an exception with its reason.

Before: `system.rs` holds the sound, Bluetooth, link and battery types of the daemon, one after
the other. After: `crates/alpheus-timer/src/model/shutdown/mod.rs` holds `Shutdown`, its steps and its choices, and nothing
else.

### 4. The least visibility that compiles

Private first, then `pub(super)`, `pub(crate)`, `pub`. A field is private unless something outside
the type reads it (`pub(crate)` and `pub(super)` fields count as not private), and a feature's file
other than `mod.rs` has no bare `pub` item, methods included (`visibility.rs`). Why: what is private can change without searching the workspace. In a feature, `mod.rs` re-exports what
others need and the submodules stay private.

Before, `timer/mod.rs` today: `pub fn minutes_text`, `pub fn clock_text` and `pub fn length_text`
are `pub`, though no file outside `timer/` calls them. After: plain `fn`; the timer's own
submodules (`app.rs`, `popup.rs`) still reach them, as a child module sees what its parent keeps
private.

```rust
pub fn minutes_text(minutes: u64) -> String { /* ... */ }
fn minutes_text(minutes: u64) -> String { /* ... */ }
```

In `timer/app/mod.rs`, `timer_check_clock` is `pub(crate)` because `startup/mod.rs` calls it, and
`timer_chip`, which only the timer's own code calls, is private.

### 5. File size

Past 500 lines, or 250 with types of its own, a file becomes a folder of the same name. The tested
ceilings stay: 800 lines, and 1 500 for a test file. A folder holds at most 12 source files: past
that its files are grouped by subject into subfolders, not left flat.

Before: `quick/app/mod.rs` has 1 019 lines and is listed in `size_ceiling.rs`. After: the launcher's
panel drawing is `crates/alpheus-launcher/src/view/panel/mod.rs` for what the cards share, and one file per card in the
folder `crates/alpheus-launcher/src/view/panel/` (`launcher.rs`, `layout.rs`, `tools.rs`).

### 6. A short header

Every `.rs` file starts with a `//!` header: one to three lines saying what the file is, then
`Never:` and `See:` when there is something to say. A test file needs one line on what it tests.

Before, `quick/app/mod.rs` today: thirty lines of what it holds, where it is filled from and when its
timer is armed. After:

```rust
//! The quick settings panel's wiring: opens it, feeds it, carries out what it asks.
//!
//! Never: a Wi-Fi password in a command's arguments, a VPN name in a log, a panic.
//! See: docs/features/quick-settings.md
```

What the long header held that is not a `Never:` goes to the feature page or to
`docs/decisions.md`. It is not lost.

A warning that stays: the guardrail tests that forbid a word outright (`thread::`, `spawn(`,
`.unwrap()`) read a file's text, comments included. Do not write those exact strings in a comment
of a file they cover; say it in words ("starts a thread"). The tests that read code instead (what
calls what, which function owns a line, what a log line carries) strip the comments first
(`production_code_without_comments`), so a comment there is harmless and a call named in a comment
satisfies no check. A few tests do both. The safe habit: keep a forbidden token out of every
comment.

### 7. A comment says why, when the code cannot show it

A comment gives the reason: a limit, an order that matters, a choice that looks arbitrary. It does
not explain what the Rust form means, and it does not repeat the line it sits on.

Before, `timer/mod.rs` today:

```rust
// The text split on spaces. Each pattern below matches a list of exactly that many fields,
// the first ones being fixed words; anything of another shape reaches the last arm, `_`.
// `?` after a call that gives None ends the function with None: the text is refused.
```

After:

```rust
// Anything of another shape is refused.
```

An odd number or a guard keeps its reason:

```rust
// The time left is cut to the total: a wall clock set backwards would otherwise make
// it look longer than the countdown itself.
```

When the reason is a settled decision, the comment names its entry in `docs/decisions.md` by
title instead of citing a person or a document ("ruling: ...", "decision 17").

A comment never narrates history or cites a work file: not "was", "used to", "now removed", not a
task, a lot, a plan or a spec. The reason a thing is as it is stays; the story of how it got there
is in git and in `docs/history/` (`crates/alpheus-common/tests/durability/` fails on the common
forms).

### 8. Tests in a file of their own

An inline `#[cfg(test)] mod tests { … }` holds at most **80 lines** in a production file (summed
over its inline test modules). Past that, they move out, in one of three shapes (the layout of
[`ARCHITECTURE.md`](ARCHITECTURE.md), "Inside a feature"):

- a `tests.rs` inside a **folder module**, beside its `mod.rs`, tests that folder; a subject of its
  own is `<subject>_tests.rs` in that folder, declared from its `mod.rs`; a big suite is a
  `tests/` folder inside it;
- a **file module** (`<name>.rs`) whose tests outgrow the foot of the file becomes a folder
  (`<name>/mod.rs`, `<name>/tests.rs`), or its tests are `<name>_tests.rs` beside it, declared from the parent's
  `mod.rs` (they then reach what the module shares with its parent, `pub(super)`, not what it keeps private);
- never a file `<name>.rs` **and** a folder `<name>/` holding its tests (`quick/app/mod.rs` and
  `quick/app/tests.rs`), and no `#[path]` on a module, test or not.

A `#[test]` sits only in those places: a module named `tests` at the foot of a file, a `tests.rs`,
a `*_tests.rs`, a file under a `tests/` folder.

**Decision (2026-12-21): `mod.rs` everywhere.** A module with children is a folder with a
`mod.rs` (as rustc and zed lay out theirs), never `<name>.rs` beside `<name>/`; the lint
`clippy::self_named_module_files` is `deny` in `[workspace.lints.clippy]` (Lot 1b of the
architecture plan moved the 251 files). One style; and the tests beside a `mod.rs` are
unambiguous: `tests.rs` there tests that folder. `test_layout.rs`'s list is empty, and
`module_paths.rs` lists one `#[path]` (`crates/alpheus-sources-dbus/src/dbus/mod.rs`, which shares a file with the
integration tests).

Why: whoever reads the code, a person or a model, should not pay for 400 lines of tests to read
100 of code; the tests are opened when they are the point. A folder named like a file suggests
code, so a reader who opens `app/` looking for the app's parts finds tests there and loses the
thread. The inline module, when it stays, is the last item of the file. `ratchets/inline_tests.rs`
counts the first, `ratchets/test_layout.rs` the second and third.
## A tidied crate

A crate that has been tidied is held to six rules more, with no list of offenders (the owner's
rules of 2026-12-23). `TIDY` in `crates/alpheus-arch/tests/it/tidy.rs` names these crates; the
table only grows, one crate per tidying batch.

- **Constants at the top.** In a production file every module-level `const` and `static` comes
  before the first module-level `fn` or `impl` (`constants_come_first`): rule 1, with no exception
  but a `const _` assertion after its type.
- **Types before functions.** No module-level `struct`, `enum`, `union`, `trait` or `type` alias
  comes after the first free `fn` of a file (`types_come_before_functions`). An `impl` is not a
  function here: a type, its `impl`, then a second small type is still "types at the top". A type
  found below a function is moved up, or the file is cut.
- **One public type per file.** A production file declares at most one `pub` type, and the file is
  named after it, even when the type is small (`a_file_holds_one_public_type`). A helper type that
  is private or restricted (`pub(super)`, `pub(crate)`, `pub(in ..)`) may stay at the top of the
  file it serves.
- **No folder for one module and its tests.** A folder that holds only `mod.rs` and `tests.rs` or
  a `tests/` folder is a file of its role's folder (`no_folder_holds_only_a_module_and_its_tests`);
  this replaces rule 8's `<name>/mod.rs` and `<name>/tests.rs` there.
- **A tree by role.** `src/` holds at most 4 `.rs` files directly, the others sit in folders named
  for what they do (`the_source_root_is_a_short_list`). A folder's tests are in its `tests/`
  folder, one file per file tested, and that folder's `mod.rs` is a list of modules
  (`no_tests_module_list_holds_a_test`).
- **A role folder's `mod.rs` is a list.** The `mod.rs` of a folder directly under `src/` holds its
  `//!` doc, attributes and `mod` and `use` lines, and no item of its own
  (`a_role_folder_s_module_file_is_a_list`). A deeper folder's `mod.rs` may hold its folder's main
  type and functions.

A tidied crate has a `MAP.md` beside its `AGENTS.md`: a tree of its production files, one line
each, read before any source. A file's line is the first sentence of its `//!` header, so that
sentence is short (90 characters at most), says what the file holds and starts with the public
type's name where the file has one. A new file gets its `//!` first sentence and its line in the
crate's `MAP.md`; a folder directly under `src/` has its `mod.rs`'s sentence on its own line
(`the_map_lists_every_file`, `the_map_says_what_the_file_says`, in
`crates/alpheus-arch/tests/it/map.rs`). The map is written in a pass of its own, after the tidying: the two
guards hold the crates of `MAPPED`, a table of that file whose names are all in `TIDY`.

When to cut a file: it holds one public type, with its `impl` and the functions that serve it, and
is named after that type, even when the type is small. It is cut as soon as a second public type
arrives, with or without functions of its own: each public type takes its functions to the file
named after it. A helper type that is private or restricted may stay at the top of the file it
serves. Data (a table, the constants, a plain struct) stays apart from the mechanics that read it.

How to tidy a crate: [`docs/tidying-a-crate.md`](tidying-a-crate.md).

## The rules that stay

**Plain forms over clever ones, when both compile to the same thing.** Early returns, `match` and
`let ... else` are preferred over long chains of `Option` or `Result` methods. A chain is fine when
it is short and its meaning is obvious; when a reader has to unwind it, write the `match`.

Before:

```rust
let round = u8::try_from(round).ok().filter(|r| (1..=ROUNDS_MAX).contains(r))?;
```

After:

```rust
let Ok(round) = u8::try_from(round) else { return None };
if !(1..=ROUNDS_MAX).contains(&round) {
    return None;
}
```

A closure that names a step becomes a named function. A check asked in two places becomes one
method (`Timer::paused_now`, which the chip and the popup both call).

Before:

```rust
let ahead = |end: u64| (end <= now.saturating_add(SAVED_AHEAD_MS)).then_some(end);
```

After:

```rust
/// A running end read from the state file, if it is believable: at most `SAVED_AHEAD_MS` after
/// `now`. An end in the past is fine; one far in the future cannot be ours.
fn believable_end(end: u64, now: u64) -> Option<u64> {
    if end <= now.saturating_add(SAVED_AHEAD_MS) { Some(end) } else { None }
}
```

**Names are long, plain and descriptive.** No abbreviation beyond the project's glossary. A helper
is named for what it means.

Before (the timer's test helpers when they were first written):

```rust
fn pomo(end: u64, phase: Phase, round: u8) -> Timer { ... }
fn chip(t: Timer, now: u64) -> Option<(char, Option<&'static str>, ChipLook)> { ... }
```

After (`crates/alpheus-timer/src/model/tests.rs`):

```rust
/// A Pomodoro phase that is running and ends at `end`.
fn running_pomodoro(end: u64, phase: Phase, round: u8) -> Timer { ... }
/// What the chip shows at `now`: its glyph, text and look.
fn chip_parts(t: Timer, now: u64) -> Option<(char, Option<&'static str>, ChipLook)> { ... }
```

**Tests have names that are sentences of behaviour, one behaviour each.** A failure reads as a
sentence, not as `texts`. Tests use fakes (`FakeExecutor`), never a real session tool.

From `crates/alpheus-timer/src/model/tests.rs`:

```rust
fn minutes_clock_and_length_texts_read_as_written()
```

A test cited by another document (memory and headless tests are cited with `--exact`) is never
renamed in a tidy-up commit.

Where a file's tests sit is in [`ARCHITECTURE.md`](ARCHITECTURE.md), "Inside a feature".

**Words.** The key is `Esc`, in prose, tables and tests, never `Escape`. English is Oxford spelling:
`colour`, but `-ize` (`recognize`, `normalize`, `anonymized`), never `-ise`. Quoted code keeps its
own spelling: a test or identifier is cited as written, and is not renamed to match.

**Closed sets are enums, not traits.** `Change`, `End` and `Phase` are enums, so every place that
handles them is a `match` the compiler checks is complete.

**No `unwrap`, `expect` or `panic!` outside a documented invariant or a test.** For the timer a
guardrail (`the_timer_has_no_panicking_path`) fails the build if one appears.

**No new macro or generic abstraction without a reason written in the commit.**

**Every `unsafe` block says why it is sound.**

**The decisions file.** `docs/decisions.md` holds settled decisions, newest last. An entry has
this shape:

```
### <the decision, as a short sentence>

One or two sentences: what is decided, and why.

Date: <YYYY-MM-DD> · Source: <the tests or code that pin it>
```

Wording is neutral ("decision", never a person's name). When code depends on a decision that would
look arbitrary on its own, the comment names the entry by its title, and the entry names its source.
