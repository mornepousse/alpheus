# The launcher moves to `features/`, then one prefix for every symbol — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy").

**Goal:** First move the launcher, unchanged, to `crates/alpheus-daemon/src/features/launcher/`. Then make its `:` prefix search emoji, everyday Unicode symbols and (if the licence allows) Nerd Font glyphs together, in English and French, with recents, skin tones, opt-in typing and a mark on glyphs the fonts lack.

**Architecture:** Lot 1 is a pure move on its own branch. After that, `launcher/emoji/` becomes `launcher/symbols/`. That folder holds five generated tables: `.txt` data pulled into `.rodata` by `include_str!`, each behind an `.rs` wrapper that carries the header. It also holds one `fold`, a line reader, the tier logic of the ranking, and the tone rule. The `Ranker` gains `rank_symbols`. The model records each pick as `sym:<symbol>` through `run.rs`'s `remember`. A new `Done::Type` makes the glue close the box first and then hand the symbol to `type` on stdin. The view asks a `GlyphCheck`, which is the paint crate's `Fonts` in production and a fake in tests, about the visible rows only.

**Tech Stack:** Rust, nucleo-matcher (`Normalization::Never` on folded text), unicode-normalization (already a dependency), serde_json (the CLDR and Nerd generators, in tests only), `sha2` as a dev-dependency (already a workspace dependency, so no new crate in `Cargo.lock`), insta, `FakeExecutor`.

**Spec:** `docs/superpowers/specs/2026-12-15-symbol-picker-design.md`. Its last section, "Settled after the builder check", overrides the text above it. Also read the last section of `docs/superpowers/specs/2026-12-15-launcher-files-design.md` for the order: move, then symbols, then files.

**Branches.** Lot 1: `refactor/launcher-features` in `.worktrees/launcher-move`, cut from `main` once the owner has merged `docs/next-leads`. The owner merges it. Lots 2 to 8: `feat/symbol-picker` in `.worktrees/symbol-picker`, cut from `main` after that merge. Never push; merging and pushing are the owner's calls.

**Paths.** After Lot 1, `launcher/…` below means `crates/alpheus-daemon/src/features/launcher/…`. A guardrail names it `features/launcher/…`, relative to `src/`.

## Global Constraints

- One prefix. `:` searches every set at once. `Prefix::Emoji` becomes `Prefix::Symbol`, with the hint `type a symbol name`. The Tools menu's `emoji` built-in still opens `:`.
- "Any resident cost while `:` is unused: no allocation, no thread, no table read at start or open." `nothing_resident_while_the_launcher_is_closed` holds. No new crate, thread, timer or descriptor.
- "A symbol, a query or a keyword in a log line" is forbidden. A log line is a fixed word.
- No guardrail is loosened. The one behaviour test swapped on purpose is `emoji_are_never_recorded`. A rename of a path or variant in a guardrail list is not a loosening. A change to what a guardrail asserts goes in its own commit.
- Lot 1 is moves only: no behaviour change, and a move commit changes nothing else (`CONTRIBUTING.md`, "When code is tidied", "A move keeps the guardrails").
- Sets: emoji (Unicode 16.0, fully qualified, no tone variants, emoji-test.txt's English names) with CLDR keywords in English and French. Unicode symbols: the blocks the spec lists, plus Latin-1's U+00A1–00BF, `×` and `÷`, plus every non-emoji character CLDR annotates. Names come from UnicodeData.txt, lowercased. Nerd: all of `glyphnames.json` at a pinned 3.x release, with aliases deduplicated.
- Nerd glyphs are shown only when `[font] family` or any `[font] fallback` contains `Nerd Font`, case-insensitive. This is decided at each open. They rank after every emoji and Unicode row. They ship only if the licence check of Task 1 passes, and are never downloaded at run time.
- Folding: NFD, combining marks dropped, `œ`→`oe`, `æ`→`ae`, `ß`→`ss`, lowercase, curly apostrophes made straight. The table stores the keywords already folded and the folded name only where it differs. Nucleo runs with `Normalization::Never`.
- Ranking tiers: name prefix, then keyword prefix, then fuzzy. Inside a tier: score bucket (`SCORE_BUCKET`), then frecency, then set (emoji, Unicode, Nerd), then table order. At most `rows`.
- A glyph the fonts lack is marked: dim, with its code point shown. It is never hidden. Only visible rows are checked. The check ignores U+FE0F, U+FE0E, U+200D, U+1F3FB–1F3FF and the tag characters U+E0020–E007F.
- Keys: `Enter` copies through `copy` (on stdin), and `copy = []` copies nothing. `Ctrl+Enter` copies the shown name, or the Nerd id for a Nerd row. `Shift+Enter` types through `type` when that is set, and otherwise does what Enter does. `Ctrl+C` on a symbol row does what Enter does.
- `type`: an argv, default `[]`, validated like `copy`. The symbol goes on its stdin. The box closes first, then the executor spawns the command. No timer.
- `skin_tone`: one of `"none"` (the default), `"light"`, `"medium-light"`, `"medium"`, `"medium-dark"`, `"dark"`. It applies at copy or type time to tone-capable rows. U+FE0F after the base is dropped. Two-person sequences stay neutral, and the history records the neutral form.
- History: a pick is `sym:<neutral symbol>` in `launcher-history`, through `remember`, with the same bound and eviction as every other entry. Nothing else is stored.
- Generators are `#[ignore]`d tests. Each reads a downloaded file named by an environment variable and refuses it unless its sha256 matches. The URL, version, sha256 and licence notice go in the header.
- Ratchets (`crates/alpheus-daemon/tests/ratchets.rs`): no new `App` field or method. A listed long function only shrinks; new logic goes in named helpers. A production file has at most 800 lines and a test file at most 1,500.
- Tests use `FakeExecutor` and never a real `wl-copy` or `wtype`. Every new test is mutated once to prove it bites (`CONTRIBUTING.md`).
- Budget: ranking one keystroke over every table takes at most 4 ms on the X230t.
- Every commit ends with the two trailers:
  ```
  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_01CeSMKfiqsLPmD3wrStEErL
  ```

## Decisions taken here (technical, or a gap in the spec)

1. **Tables are `.txt` files pulled in with `include_str!` from an `.rs` wrapper.** The wrapper holds the generated header and one `pub(in …) const X: &str = include_str!("x.txt");`. Each is still one `&'static str` in `.rodata`. Why: a 10,000-line `.rs` would need a new `size_ceiling.rs` entry, and those entries only go down. The `.txt` files join `_typos.toml`'s `extend-exclude` as generated data, like the snapshots.
2. **The French tables are aligned line for line with their English table.** A row CLDR does not cover is `symbol\t\t\t\n`. The ranking then walks both tables in lockstep, with no lookup. This adds a few KB over "CLDR-covered only" and no data.
3. **CLDR `annotationsDerived` (en, fr) is a source too (gap).** Without it, flags, professions and families get no French name and no keyword. It comes from the same CLDR release, under the same licence.
4. **Fuzzy matching is used only when no row of any set reached a prefix tier (gap, product-visible: the owner confirms it when reviewing this plan).** Otherwise, under the `rows` cap, emoji fuzzy hits such as "heart o**n f**ire" for `nf` would push the Nerd rows of `:nf heart` out of the list. That would break the owner's rule that Nerd rows come after every emoji and Unicode row, and the spec's own test.
5. **Every pick is recorded:** Enter, Ctrl+C, Ctrl+Enter, Shift+Enter.
6. **`Key::CtrlC` is added here**, because the settled section says Ctrl+C on a symbol row copies. On any other row it does nothing until the files spec gives it a meaning. Shift on Ctrl letters stays ignored.
7. **The tone bit is set only when a row has exactly one Emoji_Modifier_Base and it is the row's first code point.** The generator prints how many rows it left neutral for that reason.
8. **The Unicode set drops general categories Cc, Cf, Cn, Co, Cs, Mn, Me, Zl and Zp.** A lone control or format character (a bidi override, the soft hyphen), line or paragraph separator, or combining mark is neither drawable nor searchable. The spaces (`Zs`) stay as rows.
9. **The launcher's submodules stay `pub` after the move.** Narrowing about 60 files to re-exports is not a move, and it would touch every integration test import. It is left for a later piece of real work.
10. **Versions:** Unicode 16.0 everywhere (no emoji bump, so today's names do not churn); CLDR at its latest release built on Unicode 16.0 (the builder confirms which in CLDR's release notes); Nerd Fonts v3.5.1 (the one the prior art measured).
11. **wtype and `-`:** Task 12 runs `wtype -h` in the dev shell (it types nothing) to confirm that wtype reads stdin as `-`. If it does not, stop and ask the owner. The spec's fallback would put the symbol in argv, which the extended guardrail forbids.
12. **The Nerd flag reaches the model as `Launcher::nerd: bool`.** It is set in `launcher_open_apps`, which is listed at 74 lines. The 8-line `ScanEnv` comment inside it moves to its doc comment, so the function does not grow.

## Review Focus

1. **Uppercase ligatures in a needle.** `:CŒUR` and `:STRAẞE` must fold like `cœur` and `straße`, so lowercase before replacing (Task 3, `fold_uppercase_ligatures`).
2. **A needle that folds to nothing.** `:´`, `:-` and `: ` must list what the bare `:` lists, with no panic and no fuzzy flood (Task 8, `a_needle_that_folds_to_nothing_lists_the_recents`).
3. **Shift+Enter with `type` set to a program missing from `$PATH`.** The box says `wtype: program not found` and stays open. Nothing is recorded or spawned (Task 12, `type_with_a_missing_program_says_so_and_stays_open`).
4. **A narrow symbol beside a wide one.** `→` (one cell) and `😀` (two cells) must start their names in the same column (Task 9, `narrow_and_wide_symbols_keep_one_name_column`).
5. **A Nerd recent when no Nerd Font is configured.** It is skipped from the bare `:`, never shown, and causes no panic (Task 17, `a_nerd_recent_without_a_nerd_font_is_skipped`).

---

## Lot overview

- [x] Lot 1 : the launcher moves to `features/launcher/`, `config.rs` splits into `config/` — moves only (Tasks M1-M4)
- [x] Lot 2 : the Nerd licence check, `emoji` renamed `symbols`, `fold` (Tasks 1-3)
- [x] Lot 3 : the tables and their generators: reader, emoji en/fr, Unicode en/fr (Tasks 4-6)
- [x] Lot 4 : ranking, recents and history, the row (Tasks 7-9)
- [x] Lot 5 : `type` and `skin_tone`, Shift+Enter and Ctrl+C, typing after the close, tones (Tasks 10-13)
- [x] Lot 6 : the missing-glyph mark (Tasks 14-15)
- [ ] Lot 7 : Nerd glyphs, only if Task 1 passed (Tasks 16-17)
- [ ] Lot 8 : measurements on pc-simu and the X230t, the launcher page, the changelog (Tasks 18-20)

The order follows the spec's "Left to the builder", except that the licence check comes first (Lot 2). Lot 7 can be dropped without touching the others.

## File map (after Lot 1)

| File | Holds |
|---|---|
| `launcher/config.rs` | `LauncherConfig`, `Raw`, `load`, `from_text`, `config_path`, the bounds; gains `type_argv`, `skin_tone` (Task 10) |
| `launcher/config/sources.rs` | `SourceConfig`, `check_sources`, `MAX_SOURCES`, `NAME_MAX`, `LINE_MAX`, `LINE_PLACEHOLDER` (moved, M2) |
| `launcher/config/prefixes.rs` | `Prefixes` (moved, M2); `check_prefixes` (extracted, Task 10) |
| `launcher/config/symbols.rs` | `SkinTone`, `check_type` (Task 10) |
| `launcher/config/tests.rs` | `config.rs`'s inline tests, moved out (M2) |
| `launcher/symbols.rs` | `Set`, `Row`, `Line`, `rows`, `line`, `line_fr`, `nerd_on`; re-exports `fold` |
| `launcher/symbols/fold.rs` | `fold` |
| `launcher/symbols/line.rs` | `parse`, `lines`, `at`: the reader of one table |
| `launcher/symbols/rank.rs`, `rank/tests.rs` | `words`, `Tier`, `tier_of`, `rank`: the ranking over given tables (pure) |
| `launcher/symbols/tone.rs` | `with_tone` |
| `launcher/symbols/tables.rs` | declares the five wrappers; `#[cfg(test)] mod tests;` |
| `launcher/symbols/tables/{emoji,emoji_fr,unicode,unicode_fr,nerd}.{rs,txt}` | the generated wrappers and data |
| `launcher/symbols/tables/tests.rs`, `tables/tests/{pinned,emoji,unicode,nerd}.rs` | the sha256 helper, the generators, the table checks |
| `crates/alpheus-paint/src/fonts.rs` | `Fonts::has_glyphs` (Task 14) |

---

## Lot 1: the launcher moves to `features/launcher/` (moves only)

The model is the notes move (`docs/superpowers/plans/2026-12-14-notes-marks.md`, Tasks M1–M3), and the battery's (`git log --oneline 569c189c^2 --not 569c189c^1`).

### Task M1: The folder moves

**Files:** `git mv crates/alpheus-daemon/src/launcher crates/alpheus-daemon/src/features/launcher`. `lib.rs`: drop `pub mod launcher;`. `features/mod.rs`: add `pub mod launcher;`, in alphabetical order. Every `crate::launcher::` in `src/` becomes `crate::features::launcher::`, and that includes the ten `pub(in crate::launcher::…)`. Every `alpheus_daemon::launcher::` in `tests/` becomes `alpheus_daemon::features::launcher::` (`guardrails.rs`, `wiki.rs`, `launcher_socket.rs`). Also:
- `tests/guardrails.rs`: every `"launcher/…"` name, `starts_with("launcher/…")` prefix and folder (`NO_THREAD_NOR_COMMAND`, `THREAD_OR_COMMAND_FILES`, the folder string at the old line 1802 `"… launcher/tools features/battery"`, the prefix and calculator lists, `captures_file("launcher/tools/app.rs")`, the log-format table at the old line 5601) becomes `features/launcher/…`. No list loses a file.
- `tests/launcher_one_drawing.rs`: `src/launcher/view`, and the searched text `"pub(in crate::launcher::view) fn drawn("`.
- `tests/ratchets/long_functions.rs`: its 23 entries. `tests/ratchets.rs`: the comment that names `launcher/model/rank.rs`. `APP_FIELDS` goes from 73 to 71, because `tools` and `processes` are now typed `crate::features::launcher::…` (the `launcher` field keeps its imported type, so it is still counted).
- `tests/size_ceiling.rs`: three paths.
- `launcher/emoji/tests.rs`: the generator's output path and its header line `launcher::emoji::tests::…` become `features::launcher::emoji::…`. `launcher/emoji/table.rs`'s header gets the same line, so the generator still reproduces the file exactly.
- The insta snapshots: `git mv` each `alpheus_daemon__launcher__…snap` to `alpheus_daemon__features__launcher__…snap` (19 files under `view/snapshots/` and `view/panel/launcher/snapshots/`) and update the `source:` line in each header.
- `NOTICE`: the emoji table's path.
- `support/files.rs`' self-test uses invented `src/launcher/tools` names. They are not real paths, so they stay.

- [ ] **Step 1:** On the base, `nix develop -c cargo test -q -p alpheus-daemon --test guardrails --test ratchets --test size_ceiling 2>&1 | tail` → PASS. Write down the counts.
- [ ] **Step 2:** Move and re-path. `nix develop -c cargo test -q -p alpheus-daemon 2>&1 | tail` → PASS, with no `.snap.new` left (`git status --short | grep snap.new` is empty). Then `--test guardrails --test ratchets --test size_ceiling --test launcher_one_drawing --test wiki` → PASS. A guard that searches for a file by name must find every launcher file (no `.expect(` fires).
- [ ] **Step 3:** Prove the guards bite on the new paths, one at a time, restoring after each. `std::thread::spawn(|| ())` in `features/launcher/tools/catalog.rs` turns the no-thread guard red. `.unwrap()` in `features/launcher/prefix.rs` turns `the_launcher_prefixes_have_no_panicking_path_and_log_nothing` red. One line added to `launcher_outcome_inner` turns `no_function_is_longer_than_its_ceiling` red.
- [ ] **Step 4:** `nix develop -c cargo clippy --workspace --all-targets -- -D warnings` and `RUSTDOCFLAGS="-D warnings" nix develop -c cargo doc --workspace --no-deps --document-private-items` → clean. `nix develop -c cargo test -q -p alpheus-common --test durability` → PASS. Commit `refactor(launcher): the launcher moves to features/launcher`.

### Task M2: `config.rs` splits into a folder

**Files:** `launcher/config.rs` stays the module's root. New files: `config/sources.rs` (`SourceConfig`, `check_sources`, which becomes `pub(super)`, and the four `pub const`s it uses), `config/prefixes.rs` (`Prefixes` and its `Default`), and `config/tests.rs` (the whole inline `mod tests`, moved out as `#[cfg(test)] mod tests;`). `config.rs` re-exports `pub use sources::{SourceConfig, MAX_SOURCES, NAME_MAX, LINE_MAX, LINE_PLACEHOLDER}; pub use prefixes::Prefixes;`, so every existing path (`launcher::config::SourceConfig`, `super::config::{HISTORY_MAX, LINE_MAX, NAME_MAX}`) still compiles. `from_text`, `with_line`, `unquoted` and `has_scheme` stay, unchanged. Whole items move; no function body changes.

- [ ] **Step 1:** Move. `cargo test -q -p alpheus-daemon config` → the same number of tests pass as before (count them). `--test ratchets` → PASS: the `from_text` entry is unchanged at 102.
- [ ] **Step 2:** `clippy` → clean. Commit `refactor(launcher): its configuration becomes a folder`.

### Task M3: Short headers

**Files:** the `//!` header of each moved production `.rs` file whose header runs over three lines. There are 27 today: count them with `awk` over `features/launcher` as `docs/STYLE.md` rule 6 says. Anything a long header held that still matters goes to `docs/features/launcher.md` ("How it is built"), `docs/features/tools-menu.md` or `docs/decisions.md`, as the battery's `4393029a` did. Never write a word a guardrail forbids (`thread::`, `spawn(`, `.unwrap()`) in a header (STYLE.md, rule 6's warning).

- [ ] **Step 1:** Rewrite the headers. Run `cargo test -q -p alpheus-daemon --test guardrails` → PASS, then `durability` → PASS. Commit `docs(launcher): the moved files take the short header`.

### Task M4: The docs follow, and the move is measured

**Files:** `docs/ARCHITECTURE.md`: the "Where each feature stands" rows become Launcher → `features/launcher/`, moved yes, and Tools menu → `features/launcher/tools/`, moved yes; the module map's `launcher/` lines change too. `docs/features/launcher.md:149`, `docs/features/tools-menu.md:336`, `docs/configuration.md:6`, and every other path that `grep -rn "launcher/" docs --include=*.md | grep -v "superpowers\|history"` finds in `docs/adding-a-module.md`, `STYLE.md`, `GLOSSARY.md`, `decisions.md`, `features/{timer,quick-settings,shield,wallpaper}.md` and `tour.md`. `docs/measurements.md`: one row under "Latest delivery".

- [ ] **Step 1:** Update the paths. Run `durability` → PASS. Run `typos` on the touched docs. Commit `docs: the launcher's folder in the architecture`.
- [ ] **Step 2 (deferred to Lot 8, 2026-12-15: the move changed no code; its measurement runs with the symbol picker's, against the same base):** Measure on pc-simu, the way Lot 8 says (remote worktrees, own target directories, `flock -o /tmp/alpheus-memory.lock`, `nice -n 19`). Compare the stripped `alpheus-demon` size in bytes with the base, then run `startup_tray::startup_pss_per_source` in 3 alternated pairings with `--exact`. Expected: equal within noise. Write the row the way the battery move's row is written, and commit it as `docs(measurements): the launcher's move`.

---

## Lot 2: licence, rename, fold

### Task 1: The licence of Nerd Fonts' glyph names

**Files:**
- Create: `docs/superpowers/notes/2026-12-15-nerd-glyphnames-licence.md`

- [ ] **Step 1:** In a `mktemp -d`, fetch Nerd Fonts v3.5.1's `LICENSE`, `glyphnames.json`, the history of that file (`git clone --filter=blob:none --no-checkout` of the repository, then `git log --follow -- glyphnames.json`), and the script that generates it (find it from that history). Read what covers `glyphnames.json` itself: the repository's licence, any licence line in the file or the script, and the licences of the icon sets whose names it carries.
- [ ] **Step 2:** Write the note. Quote each licence text that matters, with its URL and commit, and give one conclusion: **ships**, meaning MIT-like terms with a notice alpheus can carry in `NOTICE` (quote that notice), or **dropped**. If the answer is not clearly yes, it is dropped (the spec's rule). Commit `docs(symbols): the licence of Nerd Fonts' glyph names`.
- [ ] **Step 3:** Put the conclusion first in the lot's report. If it is **dropped**, the orchestrator tells the owner at the end of the lot and skips Lot 7, and nothing below mentions Nerd.

### Task 2: `emoji` becomes `symbols` (a rename)

**Files:** `git mv launcher/emoji.rs launcher/symbols.rs` and `git mv launcher/emoji launcher/symbols`. `launcher.rs`'s `pub mod emoji;` becomes `pub mod symbols;`. Rename `Source::Emoji` → `Source::Symbol` (`matching.rs`), `Prefix::Emoji` → `Prefix::Symbol` (`prefix.rs`), `Identity::Emoji` → `Identity::Symbol` (`model.rs`), and every use. The hint text, `rank_emoji` and `BuiltinAction::Emoji` stay as they are. The generator's path and the table header follow. `guardrails.rs`: `"features/launcher/emoji.rs"`, `"features/launcher/emoji/"` and the prefixes list with its `assert_listed` folder become `symbols`, and the two `Source::Emoji(_)` matches become `Source::Symbol(_)`. `size_ceiling.rs` and `NOTICE` take the new path.

- [ ] **Step 1:** Rename. `cargo test -q -p alpheus-daemon` and `--test guardrails --test size_ceiling` → PASS. Mutation: `.unwrap()` in `symbols.rs` → the prefixes guard goes red; restore.
- [ ] **Step 2:** Commit `refactor(launcher): the emoji module becomes symbols`. Then, in a second commit, change the paths and names in `docs/features/launcher.md` ("How it is built") and `docs/ARCHITECTURE.md`: `docs(launcher): the symbols folder`.

### Task 3: One fold

**Files:**
- Create: `launcher/symbols/fold.rs` (tests inline, at the foot)
- Modify: `launcher/symbols.rs` (`mod fold; pub use fold::fold;`); `tests/guardrails.rs`, where `"features/launcher/symbols/fold.rs"` joins the prefixes guard's list

**Interfaces:**
- Produces: `pub fn fold(text: &str) -> String`, which does NFD (`unicode_normalization::UnicodeNormalization::nfd`), drops `char`s in the combining-mark categories (`unicode_normalization::char::is_combining_mark`), lowercases, and then replaces `œ`→`oe`, `æ`→`ae`, `ß`→`ss`. Lowercasing comes before the replacements, so `Œ` and `ẞ` are caught (Review Focus 1).

- [ ] **Step 1: Write the failing tests:**
  - `fold_matches_the_spec`: `fold("cœur") == "coeur"`, `fold("coeur") == "coeur"`, `fold("COEUR") == "coeur"`, `fold("ÉTÉ") == "ete"`, `fold("straße") == "strasse"`, `fold("flèche droite") == "fleche droite"`, `fold("Æsir") == "aesir"`.
  - `fold_uppercase_ligatures`: `fold("CŒUR") == "coeur"`, `fold("STRAẞE") == "strasse"`.
  - `folded_text_is_unchanged`: for `"rightwards arrow"`, `"nf md heart"` and `"a|b c"`, `fold(x) == x`.
- [ ] **Step 2:** `cargo test -q -p alpheus-daemon symbols::fold` → FAIL (no function).
- [ ] **Step 3:** Implement. → PASS. Mutations: drop the lowercase step (`COEUR` turns red); move it after the replacements (`CŒUR` turns red).
- [ ] **Step 4:** Commit `feat(symbols): one fold for needles and tables`.

---

## Lot 3: the tables

### Task 4: The line format, the reader, the sha256 check

**Files:**
- Create: `launcher/symbols/line.rs` (tests inline); `launcher/symbols/tables.rs`; `launcher/symbols/tables/tests.rs` (`mod pinned;`); `launcher/symbols/tables/tests/pinned.rs`
- Modify: `launcher/symbols.rs`; `crates/alpheus-daemon/Cargo.toml` (`[dev-dependencies] sha2.workspace = true`); `tests/guardrails.rs` (`line.rs` and `tables.rs` join the prefixes guard's list; the folder stays under `NO_THREAD_NOR_COMMAND`)

**Interfaces:**
- Line format, one row per line. English: `symbol\tname\tkeywords\tfolded\tflags\n`. French: `symbol\tname\tkeywords\tfolded\n`. `keywords` are stored already folded (they are never shown), joined by `|`, without an empty one, a repeat or one equal to the folded name. `folded` is `fold(name)`, empty when that equals `name`. `flags` is `t` for tone-capable, otherwise empty. No field holds `\t` or `\n`, and only `keywords` holds `|`.
- Produces, in `symbols.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] pub enum Set { Emoji, Unicode, Nerd }`. The derive order is the ranking order. `Nerd` is added only in Lot 7.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct Row { pub set: Set, pub en: u32, pub fr: u32, pub french: bool }`. `en` and `fr` are the byte offsets of the row's lines; `french` says whether the French name was the one that matched.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)] pub struct Line<'a> { pub symbol: &'a str, pub name: &'a str, pub keywords: &'a str, pub folded: &'a str, pub tone: bool }`, and `impl Line<'_> { pub fn search(&self) -> (&str, &str) }`, which returns the folded name (`name` when `folded` is empty) and the keywords, which are already folded.
  - `pub fn rows(set: Set) -> impl Iterator<Item = (Row, Line<'static>, Line<'static>)>`: the English and French lines in lockstep. A set without a French table yields `Line::default()`.
  - `pub fn line(row: Row) -> Option<Line<'static>>`, `pub fn line_fr(row: Row) -> Option<Line<'static>>`.
- In `line.rs`: `pub(super) fn parse(line: &str) -> Option<Line<'_>>` (both widths), `pub(super) fn lines(table: &'static str) -> impl Iterator<Item = (u32, Line<'static>)>`, `pub(super) fn at(table: &'static str, offset: u32) -> Option<Line<'static>>` (`None` unless `offset` starts a line).
- In `tables/tests/pinned.rs`: `pub(super) fn pinned(var: &str) -> (String, String)`. It reads the file named by `ALPHEUS_<var>`, computes its sha256 with `sha2`, panics with `"<var>: sha256 <got>, expected <given>"` unless that equals `ALPHEUS_<var>_SHA256`, and returns `(text, sha)`.

- [ ] **Step 1: Write the failing tests:**
  - `line.rs`: `parse_reads_both_widths` (an English line with the `t` flag gives `tone: true`; a French 4-field line gives `tone: false`; 3 fields give `None`; an empty `symbol` gives `None`); `search_prefers_the_folded_text` (`"→\tflèche droite\tfleche|direction\tfleche droite\t"` → `("fleche droite", "fleche|direction")`); `at_reads_line_starts_only` (offset 0 and the second line's start → `Some`; offset 1 and an offset past the end → `None`).
  - `pinned.rs`: `a_file_whose_sha256_differs_is_refused` (a temp file, a wrong sha → the panic, through `std::panic::catch_unwind`); `a_matching_file_is_read` (sha from `sha2` of the same bytes). These two are not `#[ignore]`d.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement. Keep today's `entries()`/`at()` callers (ranker, `choose.rs`, the view) compiling on the old emoji table until Task 5 replaces it. → PASS. Mutations: accept an offset not preceded by `\n` (`at_reads_line_starts_only` goes red); compare the sha in lowercase on one side only (red).
- [ ] **Step 4:** Commit `feat(symbols): one line format and its reader`.

### Task 5: The emoji tables, English and French

**Files:**
- Create: `launcher/symbols/tables/{emoji,emoji_fr}.{rs,txt}`; `tables/tests/emoji.rs`
- Delete: `launcher/symbols/table.rs`, and the old generator and checks in `launcher/symbols/tests.rs` (their checks move to `tables/tests/emoji.rs`)
- Modify: `symbols.rs` (callers go through `rows(Set::Emoji)` and `line`; `Source::Symbol(usize)` keeps an `en` offset until Task 7); `tests/size_ceiling.rs` (the `table.rs` entry goes); `tests/guardrails.rs` (the prefixes list names the two wrappers instead of `table.rs`); `_typos.toml` (`"crates/alpheus-daemon/src/features/launcher/symbols/tables/*.txt"` under `extend-exclude`, with a comment saying it is generated Unicode and CLDR data); `tests/ignored.sh` (its comment says "the `regenerate_the_*` generators"); `NOTICE` (one paragraph each for emoji-data.txt and the CLDR annotations, both under the Unicode License v3 already reproduced, with the tables' paths)

**Interfaces:**
- Generator: `#[test] #[ignore = "regenerates the emoji tables from downloaded Unicode and CLDR files"] fn regenerate_the_emoji_tables()`. Its sources, through `pinned`: `EMOJI_TEST` (emoji-test.txt 16.0), `EMOJI_DATA` (emoji-data.txt 16.0), `CLDR_EN`, `CLDR_FR` (`cldr-annotations-full/annotations/{en,fr}/annotations.json`) and `CLDR_DERIVED_EN`, `CLDR_DERIVED_FR` (`cldr-annotations-derived-full/annotationsDerived/{en,fr}/annotations.json`), all from one CLDR release built on Unicode 16.0.
- Rows: today's rows and English names, in emoji-test.txt's order. English keywords come from CLDR `default`. The French name comes from CLDR fr `tts`, with English keywords; French keywords come from fr `default`. CLDR is looked up by the symbol, and when that misses, by the symbol without U+FE0F. The tone bit follows Decision 7.
- Each wrapper's header: every source URL with its version and sha256, the generator's path, `Do not edit by hand.`, the data's copyright line, and the Unicode License v3 paragraph that today's `table.rs` carries.

- [ ] **Step 1: Write the failing checks** in `tables/tests/emoji.rs`:
  - `the_emoji_tables_are_well_formed`: every English line parses with 5 fields. There are 1,906 rows. Symbols are unique. The French table has as many lines, each with the same symbol at the same index.
  - `the_emoji_tables_keep_their_licence_notice`: each wrapper contains `Unicode License v3`, `sha256 `, `https://` and `Do not edit by hand.`.
  - `keywords_and_french_names_are_there`: the 😀 row's English name is `grinning face`; its French name is not empty; its keywords contain `face`; `cœur rouge` is the French name of the row `❤️`.
  - `the_tone_bit_follows_the_modifier_base`: `👍` and `☝️` are `t`; `😀` and `🧑‍🤝‍🧑` are not.
- [ ] **Step 2:** Run → FAIL (no tables).
- [ ] **Step 3:** In a `mktemp -d`, download the six sources and take their `sha256sum`. Write the generator and run it once: `ALPHEUS_EMOJI_TEST=… ALPHEUS_EMOJI_TEST_SHA256=… … nix develop -c cargo test -q -p alpheus-daemon -- --ignored --exact features::launcher::symbols::tables::tests::emoji::regenerate_the_emoji_tables`. Run it a second time and check that `git diff` is empty: the generator reproduces its output.
- [ ] **Step 4:** `cargo test -q -p alpheus-daemon` → PASS. Every existing emoji test (`:grinning face`, the copy guardrail) still passes. Mutation: clear the tone bit in the generator's output for `👍` (the tone check goes red).
- [ ] **Step 5:** Commit `feat(symbols): emoji with CLDR keywords and French names`.

### Task 6: The Unicode tables

**Files:**
- Create: `launcher/symbols/tables/{unicode,unicode_fr}.{rs,txt}`; `tables/tests/unicode.rs`
- Modify: `NOTICE` (UnicodeData.txt); the prefixes guard's list (the two wrappers)

**Interfaces:**
- Generator `regenerate_the_unicode_tables`. Sources: `UNICODE_DATA` (UnicodeData.txt 16.0), `CLDR_EN`, `CLDR_FR`, and the emoji table, read through `rows(Set::Emoji)` to leave out any code point that is an emoji row alone, with or without U+FE0F. The rows are the spec's blocks plus U+00A1–00BF, U+00D7, U+00F7 and the non-emoji characters CLDR annotates, minus Decision 8's categories, in code point order. The name is UnicodeData's, lowercased; the French name and keywords come only where CLDR has them.

- [ ] **Step 1: Write the failing checks:**
  - `the_unicode_tables_are_well_formed`: 5 and 4 fields, aligned as in Task 5. Code points strictly ascend. The row count is printed.
  - `no_code_point_is_in_two_sets`: no Unicode row's symbol equals an emoji row's symbol, with or without U+FE0F. `❤` is in the emoji table only.
  - `the_unicode_tables_keep_their_licence_notice`.
  - `everyday_symbols_are_there`: `€` (`euro sign`), `→` (`rightwards arrow`, French name containing `flèche`), `≠`, `λ`, `─` and `×`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Download, generate, regenerate once more, and check the diff is empty. → PASS. Mutation: keep the emoji overlap (`no_code_point_is_in_two_sets` goes red).
- [ ] **Step 4:** Commit `feat(symbols): everyday Unicode symbols, English and French`.

---

## Lot 4: ranking, recents, history, the row

### Task 7: `rank_symbols`

**Files:**
- Create: `launcher/symbols/rank.rs`, `launcher/symbols/rank/tests.rs`
- Modify: `launcher/matching.rs` (`Source::Symbol(Row)`); `launcher/matching/ranker.rs` (`rank_symbols` replaces `rank_emoji`); `launcher/model.rs` (`Identity::Symbol(Row)`); `launcher/model/rank.rs` (the `Prefix::Symbol` arm); `launcher/prefix.rs` (hint `type a symbol name`, with its test); `launcher/model/choose.rs` and `view/panel/launcher.rs` (they read `line(row)`); `tests/guardrails.rs` (`"features/launcher/symbols/rank.rs"` joins the prefixes guard's list)

**Interfaces:**
- `rank.rs` (pure, tested on fixture tables):
  - `pub(super) fn words(text: &str) -> impl Iterator<Item = &str>`: splits on every char that is not alphanumeric.
  - `#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] pub(super) enum Tier { Name, Keyword, Fuzzy }`.
  - `pub(super) fn prefix_tier(needle: &[&str], name: &str, keywords: &str) -> Option<Tier>`: `Name` when every needle word is the prefix of a word of `name`, otherwise `Keyword` when every needle word is the prefix of a word of `keywords`.
  - `pub struct Table { pub set: Set, pub en: &'static str, pub fr: &'static str }`. Fixture tables in tests are `&'static str` literals.
  - `pub fn rank(matcher: &mut Matcher, needle: &str, tables: &[Table], limit: usize, frecency: &HashMap<&str, u32>) -> Vec<Hit>`. It folds the needle once and splits it with `words`; an empty word list returns an empty `Vec` (the caller lists recents). It walks each table in lockstep and takes, per row, the better of English and French (English on a tie). A row with no prefix tier keeps its best fuzzy score, matched with nucleo `Pattern::parse(needle, CaseMatching::Ignore, Normalization::Never)` against the folded name, then the folded keywords. Fuzzy rows are kept only when no row reached a prefix tier (Decision 4). Sort key: `(tier, Reverse(score / SCORE_BUCKET), Reverse(frecency), name length, set, en)`, the score of a Name row gaining one bucket when the first word of the name starts with the needle (`euro sign` before `globe showing europe`), the name length being the matched name's bytes (the tighter match; `not equal to` before `not asymptotically equal to`); Task 17 puts `set == Nerd` in front of it. `frecency` is keyed by the symbol.
- `ranker.rs`: `pub fn rank_symbols(&mut self, text: &str, limit: usize, frecency: &HashMap<&str, u32>) -> Vec<Hit>`, which calls `rank` with the static tables.

- [ ] **Step 1: Write the failing tests** in `rank/tests.rs`, on fixture tables:
  - `name_prefix_before_keyword_prefix_before_fuzzy`: `lollipop` (name prefix of `lol`) comes before `😂` (keyword `lol`). The order is checked on a table where no prefix row exists and `lotus leaf` matches fuzzily.
  - `a_prefix_hit_keeps_fuzzy_rows_out`: `lotus leaf` is absent when `lollipop` matches.
  - `french_and_english_are_both_found`: `fleche` and `arrow` both find `→`. The `fleche` hit has `french: true`, the `arrow` hit `false`, and a tie between English and French is `false`.
  - `ties_go_by_frecency_then_set_then_order`: two equal-score rows across `Emoji` and `Unicode`, without frecency, give emoji first; with `frecency["→"] = 100`, the Unicode row comes first; two equal rows of one set keep table order.
  - `at_most_limit`: 30 matching rows with `limit = 10` give 10.
  - `real_tables_find_everyday_symbols` (through `Ranker::rank_symbols`): `euro` has `€` in its first 3 hits, `coeur` has `❤️`, and `COEUR` gives the same hits as `coeur`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. `model/rank.rs` builds the frecency map with `History::symbol_frecency` (Task 8), or an empty map until then. → PASS.
- [ ] **Step 4:** Mutations, each red and then restored: Keyword before Name; English loses ties; the fuzzy rows kept beside prefix rows.
- [ ] **Step 5:** Commit `feat(symbols): rank symbols by name, keyword, then fuzzy`.

### Task 8: Recents and the history

**Files:**
- Modify: `launcher/history.rs` (+ `history/tests.rs`); `launcher/model.rs` (`Activation::Copy { text, record: Option<String> }`); `launcher/run.rs` (`perform` records a `Copy` that carries a `record`); `launcher/run/tests.rs` (`emoji_are_never_recorded` is replaced); `launcher/model/rank.rs` (the bare `:`); `docs/decisions.md`

**Interfaces:**
- `history.rs`: `pub fn symbol_key(symbol: &str) -> String`, which returns `"sym:<symbol>"`. `impl History { pub fn symbol_frecency(&self, now: u64) -> HashMap<&str, u32> }`, keyed by the symbol with the prefix stripped. The `//!` header lists `"sym:<symbol>"` among the ids.
- The bare `:` (or a needle with no words): `rank_symbols` returns the rows whose symbol is in `symbol_frecency`, from one pass over the tables, frecency first, at most `limit`. A symbol no table holds is skipped.
- A symbol row's activation (`choose.rs`) is `Activation::Copy { text, record: Some(symbol_key(neutral)) }`. The calculator's is `record: None`, and unchanged.

- [ ] **Step 1: Write the failing tests:**
  - `history/tests.rs`: `symbol_frecency_reads_only_sym_entries`; `a_symbol_id_fits_under_id_max` (the longest emoji row's `symbol_key`, `len() <= ID_MAX`).
  - `run/tests.rs`: `a_picked_symbol_is_recorded_by_its_symbol_only` replaces `emoji_are_never_recorded`, keeping its setup. Enter on `:grinning face`, then `perform`. The fake copies `"\u{1f600}"` on stdin. The history file reads `"<now>\t1\tsym:\u{1f600}\n"` exactly; it contains neither `grinning` nor `face`. Ctrl+Enter on the same row records the same id. The commit body says the swap is the owner's choice, and that it is the only loosening.
  - `model/rank` tests: `the_bare_colon_lists_recent_symbols_by_frecency` (`sym:€` count 5 and `sym:😀` count 1 at the same `last`, so `€` comes first); `a_vanished_symbol_is_skipped` (`sym:\u{E000}` is not listed); `the_bare_colon_without_recents_shows_the_hint` (no results, and the hint is `type a symbol name`); `a_needle_that_folds_to_nothing_lists_the_recents` (`:´`, `:-` and `: ` list what `:` lists).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. → PASS. Mutations: drop the `remember` call for `Copy` (the history test goes red); record `query` instead of the symbol (red).
- [ ] **Step 4:** `docs/decisions.md`: add the entry "A picked symbol is recorded in the history", dated 2026-12-15 and in the file's shape. Why: frecency for the bare `:`. What is stored: the symbol only, never the query. Source: `a_picked_symbol_is_recorded_by_its_symbol_only`. Commit `feat(symbols): picked symbols are recent symbols`.

### Task 9: The row

**Files:**
- Modify: `launcher/view/panel/launcher.rs`. The `Source::Symbol` arm of `item` moves into a new `fn symbol_item(l: &Launcher, row: Row) -> (Cow<'_, str>, Option<Cow<'_, str>>, Option<Cow<'_, str>>)` (name, description, note), so `item` shrinks; lower its entry in `tests/ratchets/long_functions.rs`. The card's `Source::Symbol` arm reads `line(row)`, and `card` does not grow.
- Modify: `launcher/model/choose.rs`: Ctrl+Enter copies the shown name (French when `row.french`).
- Test: `launcher/view/panel/launcher/tests.rs`

**Interfaces:**
- The name is `"{symbol}  {shown name}"` for a width-2 symbol and `"{symbol}   {shown name}"` for a width-1 symbol (`unicode-width`), so names start in one column. The description is `emoji` or `symbol`. The note is `U+2192` for a Unicode row and `None` for an emoji row.

- [ ] **Step 1: Write the failing tests:** `a_symbol_row_shows_the_language_that_matched` (with `:fleche`, the first row's name contains `flèche` and its note starts `U+`; with `:arrow`, the first row's name contains `arrow`); `narrow_and_wide_symbols_keep_one_name_column` (the name of `→` and of `😀` starts in the same cell of the drawn grid); `ctrl_enter_copies_the_shown_name` (with `:fleche`, Ctrl+Enter gives `Copy { text }` with `text` containing `flèche`).
- [ ] **Step 2:** FAIL → implement → PASS. Run `cargo insta test` only if a snapshot changes; check that any snapshot change is wanted. Mutation: always show the English name (red).
- [ ] **Step 3:** Commit `feat(symbols): a symbol row in the language that matched`.

---

## Lot 5: keys, typing, tones

### Task 10: `type` and `skin_tone`

**Files:**
- Modify: `launcher/config/prefixes.rs` and `launcher/config.rs`. **First, in its own commit**, the prefixes' checks (from `for (key, prefix) in [("prefixes.commands", …` to the end of the ambiguity loop) leave `from_text` as `pub(super) fn check_prefixes(p: &mut Prefixes, text: &str, notes: &mut Vec<String>) -> Result<(), String>`, with the same order and the same messages. `from_text`'s entry in `long_functions.rs` goes down. Commit `refactor(launcher): the prefixes' checks leave from_text`.
- Create: `launcher/config/symbols.rs`
- Modify: `config.rs` (`Raw` and `LauncherConfig` gain `#[serde(rename = "type")] type_argv: Vec<String>` and `skin_tone: SkinTone`); `config/tests.rs`; `docs/configuration.md` (`launcher.toml`: `type` and `skin_tone`, with defaults; the example `type = ["wtype", "-"]`, and the note that it works where the compositor offers virtual-keyboard (Mango, Sway), not on GNOME or KWin, and that copy remains); the `//!` example block of `config.rs`

**Interfaces:**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)] #[serde(rename_all = "kebab-case")] pub enum SkinTone { #[default] None, Light, MediumLight, Medium, MediumDark, Dark }` with `pub fn modifier(self) -> Option<char>` (U+1F3FB…U+1F3FF).
- `pub(super) fn check_type(argv: &[String]) -> Result<(), String>`. Error: `type: empty program (expected: ["program", "argument", …], or [] to type nothing)`.

- [ ] **Step 1: Failing tests** in `config/tests.rs`: `type_defaults_to_nothing_and_takes_an_argv` (absent → `[]`; `["wtype", "-"]` is kept; `[""]` gives the error above); `skin_tone_reads_each_value` (the six values; `"tan"` is refused with an error naming `skin_tone`).
- [ ] **Step 2:** FAIL → implement → PASS. `--test wiki` → PASS (the docs' example parses). Mutation: accept `[""]` (red).
- [ ] **Step 3:** Commit `feat(launcher): type and skin_tone in launcher.toml`.

### Task 11: `Shift+Enter` and `Ctrl+C`

**Files:**
- Modify: `crates/alpheus-daemon/src/keys.rs` (`Key::ShiftEnter`, `Key::CtrlC`, with translation tests); `popup.rs` (`popup_key_of` maps `ShiftEnter` to `Enter`); `launcher/model/keys.rs` (on a row that is not a symbol, `ShiftEnter` acts as `Enter` and `CtrlC` does nothing); any other exhaustive `match` the compiler finds (an arm that does what `Enter` did, or nothing for `CtrlC`)

**Interfaces:**
- `translate`: Shift+Return or Shift+KP_Enter without Ctrl gives `ShiftEnter`. Ctrl+c or Ctrl+C (Shift tolerated, as for the other Ctrl letters) gives `CtrlC`. Ctrl+Shift+Return stays `CtrlEnter`.

- [ ] **Step 1: Failing tests:** in `keys.rs`, `shift_enter_and_ctrl_c_translate` (with the three cases above, and Ctrl joining the Ctrl-letter table's loop); in `popup.rs`, `a_popup_reads_shift_enter_as_enter`; in the launcher's key tests, `shift_enter_on_an_app_row_opens_it_as_enter_does` and `ctrl_c_on_an_app_row_does_nothing`.
- [ ] **Step 2:** FAIL → implement → PASS. Mutation: drop the popup mapping (red).
- [ ] **Step 3:** Commit `feat(keys): Shift+Enter and Ctrl+C reach the launcher`.

### Task 12: Typing after the close

**Files:**
- Modify: `launcher/model.rs` (`Activation::Type { text: String, record: String }`); `launcher/model/choose.rs`; `launcher/run.rs` (`Done::Type { argv: Vec<String>, text: String }`, and `pub(crate) fn type_text(exec: &dyn Executor, argv: &[String], text: &str)`); `launcher/surface.rs`. **First, in its own commit**, shrink `launcher_outcome_inner` by at least the new arm's lines without a new `impl App` method. The `ScriptOwner::Client` branch of the `Done::Reply` arm becomes a method of `OpenLauncher` or a free function of `surface.rs`. Lower its ratchet entry. Commit `refactor(launcher): the client's reply leaves launcher_outcome_inner`. Then the arm `Ok(Done::Type { argv, text }) => { self.launcher_close(CloseReason::Activated); run::type_text(self.exec.as_ref(), &argv, &text); }`.
- Modify: `tests/guardrails.rs`, in its own commit `test(guardrails): the type call keeps the copy rule`. The copy guardrail's emoji block gains Shift+Enter with `type = ["wtype", "-"]`: `type_text` makes one call, the program alone, with the symbol on its input, and the argv equals `type` unchanged (`ArgvSpy`). The "Copy is reached only from …" sweep also asserts that `Type` is reached only from a `Source::Symbol` hit. A new `the_box_closes_before_the_symbol_is_typed` reads the `Done::Type` arm of `surface.rs` (`production_code_without_comments`) and asserts `launcher_close(` comes before `type_text(`.

**Interfaces:**
- On a symbol row: `Enter` and `CtrlC` give `Copy { text: <symbol with tone>, record: Some(sym id) }`. `CtrlEnter` gives `Copy { text: <shown name>, record: Some(sym id) }`. `ShiftEnter` with `type` set gives `Type { text, record }`, and without `type` it does what `Enter` does.
- `perform(Type)`: if `type`'s program is missing from `path_dirs`, it returns `Err(failure(prog, NotFound))` and records nothing. Otherwise it calls `remember`, then returns `Ok(Done::Type { argv: config.type_argv.clone(), text })`. Nothing is spawned in `perform`.
- `type_text`: `exec.spawn_with_input(prog, args, &[text.as_bytes()])`. On error it logs `launcher: symbol not typed`, a fixed phrase.

- [ ] **Step 1:** In the dev shell, run `wtype -h` and confirm `-` reads stdin (Decision 11). If it does not, stop and ask the owner.
- [ ] **Step 2: Failing tests** (`run/tests.rs` and the launcher's key tests): `shift_enter_types_with_type_set` (`perform` makes no fake call and returns `Done::Type { argv: ["wtype","-"], text: "€" }`; then `type_text` makes the call `wtype` with input `€`); `shift_enter_without_type_copies`; `ctrl_c_on_a_symbol_row_copies_as_enter_does`; `copy_empty_copies_nothing_from_a_symbol_row` (no `Activate`); `type_with_a_missing_program_says_so_and_stays_open` (`Err("wtype: program not found")`, and no history file).
- [ ] **Step 3:** FAIL → implement → PASS, guardrails included. Mutations: `type_text` before `launcher_close` (the order guard goes red); the symbol appended to argv (the copy guard goes red).
- [ ] **Step 4:** Commit `feat(symbols): Shift+Enter types the symbol after the box closes`.

### Task 13: Skin tones

**Files:**
- Create: `launcher/symbols/tone.rs` (tests inline)
- Modify: `launcher/model/choose.rs` (the copied or typed text is `with_tone`; the record is the neutral symbol); `tests/guardrails.rs` (`"features/launcher/symbols/tone.rs"` joins the prefixes guard's list)

**Interfaces:**
- `pub fn with_tone(symbol: &str, tone_capable: bool, tone: SkinTone) -> Cow<'_, str>`. When `tone_capable` is true and `tone.modifier()` is `Some(m)`, it inserts `m` after the first `char` and drops a U+FE0F that directly follows it. Otherwise it returns `Borrowed`.

- [ ] **Step 1: Failing tests:** `a_single_base_gets_the_modifier` (`with_tone("👍", true, Medium) == "👍🏽"`); `fe0f_after_the_base_is_dropped` (`with_tone("☝️", true, Dark) == "☝🏿"`); `neutral_rows_stay_neutral` (`🧑‍🤝‍🧑` and `😀` with `false`, and any row with `SkinTone::None`, come back unchanged); `the_history_keeps_the_neutral_form` (in `run/tests.rs`, `skin_tone = "medium"`, Enter on `:thumbs up`: the copy input is `👍🏽` and the history id is `sym:👍`).
- [ ] **Step 2:** FAIL → implement → PASS. Mutation: keep the U+FE0F (red).
- [ ] **Step 3:** Commit `feat(symbols): the skin tone applies at copy and type time`.

---

## Lot 6: the missing-glyph mark

### Task 14: `Fonts::has_glyphs`

**Files:**
- Modify: `crates/alpheus-paint/src/fonts.rs` and its tests (the fonts its existing tests already load)

**Interfaces:**
- `pub fn has_glyphs(&mut self, text: &str) -> bool`: true when every `char` of `text`, apart from U+FE0F, U+FE0E, U+200D, U+1F3FB–1F3FF and U+E0020–E007F, gives a non-empty `self.shaped(ch, false)`. It uses the existing `shapes` memo, so no new cache.

- [ ] **Step 1: Failing tests:** `has_glyphs_sees_a_missing_character` (`"a"` is true; `"\u{10FFFD}"` is false); `ignorable_code_points_are_not_checked` (`"a\u{FE0F}\u{200D}\u{1F3FD}\u{E0067}"` is true).
- [ ] **Step 2:** FAIL → implement → PASS (`cargo test -q -p alpheus-paint`). Mutation: drop the ignore list (red).
- [ ] **Step 3:** Commit `feat(paint): ask whether the fonts draw every character of a text`.

> **Note from Lot 4's review (for this task and the view).** The name gap of Task 9 is computed from the summed `text_width` of the symbol's code points. A symbol that renders two cells wide but sums to one (❤️ is U+2764 plus U+FE0F, a keycap, a ZWJ sequence such as 👨‍👩‍👧) therefore gets the width-1 gap and its name starts one cell early next to a true width-2 emoji. The fix, if wanted, is a width rule for emoji rows (a row of the emoji set is width 2 unless it is a single narrow code point). It is cosmetic and not done in Lot 5.

### Task 15: The view marks a missing glyph

**Files:**
- Modify: `launcher/view.rs` (`pub trait GlyphCheck { fn has_glyphs(&mut self, text: &str) -> bool; }`; `pub fn render_with(l: &Launcher, b: &BoxLayout, glyphs: &mut dyn GlyphCheck) -> Boxed`; `render(l, b)` keeps its signature and calls `render_with` with a check that answers true); `view/panel.rs` and `view/panel/launcher.rs` (`sheet`, `item` and `symbol_item` take `glyphs`; `render_sheet` and `item` must not grow, so pass it through the existing helpers or a field of `Sheet`); `launcher/surface.rs` (`impl GlyphCheck for crate::painter::Fonts`, whose `has_glyphs` calls the paint crate's; the draw at the old line 546 calls `view::render_with(&open.model, &open.layout, fonts)`)

**Interfaces:**
- A symbol row whose check is false: `name_style = Style::MUTED`. The Unicode set keeps the spaces (`Zs`, Decision 8), which draw nothing: `has_glyphs` must answer true for a space row (a blank glyph is not a missing one), or the row is not marked. The note shows the code point even for an emoji row: the first code point, followed by ` …` when the symbol has more. The glyph is left to the existing masking.

- [ ] **Step 1: Failing tests** (`view/panel/launcher/tests.rs`, with a fake `GlyphCheck` that counts its calls and answers from a set): `a_missing_glyph_is_marked_and_shows_its_code_point` (with `😀` missing: the row is drawn `MUTED` and its note is `U+1F600`; with `👩‍💻` missing, the note is `U+1F469 …`); `only_visible_rows_are_checked` (`:a`, many hits, `rows = 10`: the count is at most the page's rows); `the_row_stays_selectable` (Enter on a marked row still copies).
- [ ] **Step 2:** FAIL → implement → PASS. Mutation: check every result instead of the page (the count test goes red).
- [ ] **Step 3:** Commit `feat(symbols): a glyph the fonts lack is marked, not hidden`.

---

## Lot 7: Nerd glyphs (only if Task 1 concluded "ships")

### Task 16: The Nerd table

**Files:**
- Create: `launcher/symbols/tables/nerd.{rs,txt}`, `tables/tests/nerd.rs`
- Modify: `symbols.rs` (`Set::Nerd`, with `rows(Set::Nerd)` yielding no French line); `NOTICE` (the licence text Task 1 quoted); the prefixes guard's list

**Interfaces:**
- `pub(super) fn nerd_rows(json: &str) -> Result<String, String>` in `tables/tests/nerd.rs`. It refuses any id starting `nf-mdi-` (`"pre-3.0 glyph names"`), deduplicates by code point (the shortest id wins, ties alphabetical), and orders by code point. A line is `symbol\tnf-md-heart\t\tnf md heart\t\n`.
- Generator `regenerate_the_nerd_table` (source `NERD_GLYPHNAMES`; the header carries `Nerd Fonts v3.5.1`, the URL, the sha256 and the licence notice).

- [ ] **Step 1: Failing tests:** `a_pre_3_glyph_file_is_refused` (`nerd_rows(r#"{"nf-mdi-heart":{"char":"","code":"f2d1"}}"#)` is an `Err`; not ignored); `aliases_are_deduplicated` (two ids on one code point give one line); `the_nerd_table_is_well_formed` (ids start `nf-`, code points strictly ascend, none is in the emoji or Unicode table, the row count is printed); `the_nerd_table_keeps_its_licence_notice`.
- [ ] **Step 2:** FAIL → download, generate, regenerate, and check the diff is empty → PASS. Mutation: drop the dedup (red).
- [ ] **Step 3:** Commit `feat(symbols): Nerd Font glyph names`.

### Task 17: Nerd rows in the list

**Files:**
- Modify: `symbols.rs` (`pub fn nerd_on(font: &FontConfig) -> bool`); `launcher/model.rs` (`pub nerd: bool`, default false); `launcher/host.rs` (`launcher_open_apps` sets `model.nerd = nerd_on(&self.bar.config.font)`, paid for as Decision 12 says); `symbols/rank.rs` and `matching/ranker.rs` (`rank_symbols(text, limit, nerd, frecency)`: the Nerd table is walked only when `nerd` is true, for searches and recents alike); `choose.rs` (Ctrl+Enter on a Nerd row copies its id); `view/panel/launcher.rs` (note `U+F0001 md`, where `md` is the id's second segment; description `nerd font`); `docs/configuration.md` (`[font]`: a `Nerd Font` name turns the Nerd glyphs on)

- [ ] **Step 1: Failing tests:** `nerd_detection` (`JetBrainsMono Nerd Font Mono` alone; a non-Nerd family with fallback `Symbols Nerd Font Mono`; `jetbrainsmono nerd font` in lowercase; fallback `[]` with a non-Nerd family → false; `Noto Sans` → false); on fixture tables, `nerd_rows_come_after_every_emoji_and_unicode_row` (a Nerd name-prefix hit ranks after a Unicode fuzzy hit), `nerd_absent_without_a_nerd_font` and `nf_heart_reaches_nerd_rows` (`:nf heart` with the real tables and `nerd` on: the first hit is a Nerd row whose id contains `heart`); `ctrl_enter_on_a_nerd_row_copies_its_id`; `a_nerd_recent_without_a_nerd_font_is_skipped`.
- [ ] **Step 2:** FAIL → implement → PASS. Mutations: rank Nerd by tier with the others (red); walk the Nerd table with `nerd` off (red).
- [ ] **Step 3:** Commit `feat(symbols): Nerd glyphs when a Nerd Font is configured`.

---

## Lot 8: measurements and docs

Tasks 18 and 19 go to a dedicated measuring implementer. Budget: about 2 hours and 150k tokens, a report every 30 minutes. Task 20 goes to a second small implementer once the figures are in. One reviewer reviews the lot.

**How to measure on pc-simu (both tasks).** Push `feat/symbol-picker` to the `pc-simu` remote; never push `main` there. Before anything else, check over ssh, read-only, who holds `/tmp/alpheus-memory.lock` and whether any `fake-record` or `sleep` is left over; report what you find and kill nothing you did not start. Then create `~/projets/alpheus/.worktrees/symbols-tip` (the branch) and `.worktrees/symbols-base` (the merge base with `main`), each with its own target directory, and never work in the main checkout. Run every suite as `flock -o /tmp/alpheus-memory.lock nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon …`, in 3 alternated pairings, base then tip. A total-PSS failure is rerun alone three times with `--exact`. Remove both remote worktrees at the end.

### Task 18: Memory and binary

**Files:**
- Modify: `crates/alpheus-daemon/tests/memory/small_features.rs`. `typed_box_pss` gains `bar_toml: Option<&str>`, and the existing callers pass `None`. A new `#[ignore]`d `launcher_symbols_pss_with_and_without_nerd` types `:fleche` twice. The first run uses a bar.toml with `[font] family = "DejaVu Sans Mono"` and `fallback = []`; the second uses the default family, which is a Nerd Font. Both use `BoxBounds { warm_up: None, open: 1536, again: 256 }`, today's prefix bounds. A failing bound is reported to the owner, never raised.
- Modify: `docs/measurements.md` (a section "The symbol picker (2026-12-…)": base, tip, method, figures)

- [ ] **Step 1:** Write the new test and run it once on the tip → PASS, or a reported failure.
- [ ] **Step 2:** Measure each pair: the stripped `alpheus-demon` in bytes (`strip -o $tmp/x target/release/alpheus-demon; stat -c %s`), `startup_tray::startup_pss_per_source` (must equal the base within noise), `small_features::launcher_prefixes_pss_open_and_closed`, and `small_features::launcher_symbols_pss_with_and_without_nerd` (tip only). Also `nothing_resident_while_the_launcher_is_closed` and the `cpu` suite's `launcher::launcher_emoji_typing_cpu` (the burst against `SPIKE`).
- [ ] **Step 3:** Write the section, with `Pss_File` and `Pss_Anon` apart wherever the harness prints them. Expected: about +0.26 MB of binary without Nerd and about +0.5 MB with it; no PSS change at start; the open costs the touched table pages. Commit `docs(measurements): the symbol picker`.

### Task 19: The time to rank one keystroke

**Files:**
- Create: `crates/alpheus-daemon/tests/cpu/symbols.rs` (`mod symbols;` in `tests/cpu.rs`)

**Interfaces:**
- `#[test] #[ignore = "release timing"] fn ranking_one_symbol_keystroke()`, which starts with `require_release`. For every prefix of `fleche`, plus `arrow`, `nf heart` and `c`, it times `Ranker::rank_symbols` with `nerd` on (or off without Lot 7) and `rows = 10` over 21 runs, and takes the median. It prints `cpu symbols: worst keystroke X ms` and asserts the worst median is at most `4 ms / X230T_FACTOR` (from `tests/common/cpu.rs`).

- [ ] **Step 1:** Write the test. Run it on pc-simu (3 runs) → PASS. Mutation: a `std::thread::sleep(2 ms)` in `rank` (red); restore.
- [ ] **Step 2:** On the X230t (`mae@192.168.1.20`): build the test binary on pc-simu (`cargo test --release --test cpu --no-run`, then take the printed path) and copy it over. If it does not start for a missing store path, `nix copy --to ssh://mae@192.168.1.20` the dev shell's closure and try again. Run `<bin> --ignored --exact symbols::ranking_one_symbol_keystroke --nocapture` 3 times, with nothing of the owner's session touched. Budget: 4 ms. Over it: report to the owner, and change nothing.
- [ ] **Step 3:** Add the figures to the Task 18 section. Commit `test(cpu): one symbol keystroke fits the X230t budget`.

### Task 20: The launcher page and the changelog

**Files:**
- Modify: `docs/features/launcher.md`: the `:` paragraph (the sets, both languages, the Nerd condition, folding, missing glyphs, recents; drop "an accented needle matches literally" for `:`), the keys table (`Shift+Enter`, `Ctrl+C` on a symbol row), "Configuration", "How it is built" (the `symbols/` files, the tables, the generators and how to rerun them), and "What it costs" (Task 18 and 19's figures)
- Modify: `CHANGELOG.md` (an *Added* entry under Unreleased, with the measured cost)

- **Notes carried from the earlier lots (for the page):**
  - The missing-glyph sentence of the `:` paragraph (spec line ~204): a symbol the fonts lack is dimmed and shows its code point (the first one, then ` …` when it has more drawn code points), never hidden; only the visible rows are checked.
  - `GlyphCheck` is implemented for `Fonts` in `view.rs` (`surface.rs` is at its size ceiling). The check is per code point: a ZWJ sequence or a flag whose pieces exist but whose ligature does not is not marked. Say so in the page.
  - Nerd glyph names ship under Nerd Fonts' MIT licence (notice in NOTICE); only the id and the code point are stored. The generator is `regenerate_the_nerd_table`.

- [ ] **Step 1:** Write. Run `durability` → PASS, `typos` → clean, and `--test wiki` → PASS. Commit `docs(launcher): the symbol picker`.

---

## Self-review notes

- Spec coverage: the intent and goals are covered by Lots 3–7; history by Task 8; keys by Tasks 11–12; typing by Task 12; tones by Task 13; the missing glyph by Lot 6; the licence gate by Task 1 and Lot 7; construction by Tasks 2 and 4–7; every test the spec lists has a named test above; cost by Lot 8; docs by Tasks 8, 10, 17, 20, and NOTICE in Tasks 5, 6 and 16. The settled section's items are covered as follows: the rename and guardrails in Task 2; Shift+Enter and the guardrail extension in Tasks 11–12; the ignored code points in Task 14; Nerd at each open in Task 17; the overlap on base code points in Task 6; the order and `config/symbols.rs` in Lot 1 and Task 10; Ctrl+C in Task 12. The Ctrl+K list is the launcher-files plan's.
- Names used across tasks: `Set`, `Row`, `Line`, `rows`, `line`, `line_fr` (Task 4); `fold` (Task 3); `rank`, `Table`, `Tier` (Task 7); `rank_symbols` (Task 7, which gains `nerd` in Task 17); `symbol_key`, `symbol_frecency` (Task 8); `Activation::Copy { text, record }` (Task 8) and `Activation::Type` (Task 12); `Done::Type`, `type_text` (Task 12); `SkinTone`, `check_type` (Task 10); `with_tone` (Task 13); `has_glyphs` (Task 14); `GlyphCheck`, `render_with` (Task 15); `nerd_on`, `Launcher::nerd` (Task 17).
