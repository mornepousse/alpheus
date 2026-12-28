# One prefix for every symbol: the symbol picker — design

Date: 2026-12-15. Status: draft for the owner. Source: the prior-art notes
`.superpowers/sdd/symbols/prior-art.md` (other pickers, data sizes, licences). Choices the owner
did not state are marked **(my call)**.

## Intent

The launcher's `:` finds an emoji by its English name (1,906 rows, `launcher/emoji/table.rs`).
People also want an arrow, `€`, `≠`, `λ`, a box-drawing line or a Nerd Font icon for a bar or a
prompt, and they search in French as often as in English (`cœur`, `flèche`). Today they open GNOME
Characters or a web page. The owner wants all of it behind the one prefix the launcher already has,
with no cost while `:` is not typed.

## Goals

1. `:` searches emoji, Unicode symbols and Nerd Font glyphs together, in English and French.
2. The bare `:` lists the recent symbols first, from the launcher's existing frecency history.
3. Nerd Font glyphs only when a Nerd Font is configured, ranked after emoji and Unicode, and only if
   the licence of their names allows redistribution.
4. A glyph the fonts lack is shown as missing, never hidden.
5. Enter copies as today; typing at the cursor is an opt-in command.

## Non-goals

- Every Unicode character, CJK, scripts, Math Alphanumerics, kaomoji, Font Awesome outside Nerd Fonts.
- User-supplied symbol files (`symbols.ron`, `*.additional.csv`): a later lead if asked.
- Typing through a Wayland protocol in the daemon (`zwp_virtual_keyboard_v1`): an external command does it.
- A tone picker, multi-select, categories, a grid view.

## Anti-goals

- Any resident cost while `:` is unused: no allocation, no thread, no table read at start or open.
- A symbol, a query or a keyword in a log line (`AGENTS.md`'s rule; the history file is user data).
- A loosened guardrail. One behaviour test changes on purpose: see "History" below.

## Behaviour

**One prefix (owner's choice).** `:arrow`, `:euro`, `:cœur`, `:coeur`, `:nf battery` all search the
three sets at once. `prefix.rs`'s `Prefix::Emoji` becomes `Prefix::Symbol` and its hint
`type a symbol name` **(my call)**; the Tools menu's `emoji` built-in still opens `:`.

**The bare `:` (owner's choice).** Up to `rows` symbols picked before, frecency first; with none,
the hint line. A symbol leaves the list if a table update removed it (no error).

**The sets.**

- *Emoji:* today's rows (Unicode 16.0, fully qualified, no tone variants), now with CLDR
  `annotations` keywords and the CLDR `tts` short name in both languages (owner's choice: en + fr).
  The English name stays emoji-test.txt's, as today **(my call:** one source per language, no churn
  in today's names**)**; the French name and both keyword lists come from CLDR.
- *Unicode symbols (my call: the everyday set, about 1,300 rows):* General Punctuation, Superscripts
  and Subscripts, Currency, Letterlike, Number Forms, Arrows, Mathematical Operators, Box Drawing,
  Block Elements, Geometric Shapes, Miscellaneous Symbols, Dingbats, Greek and Coptic, Latin-1's
  symbols (U+00A1–00BF, `×`, `÷`), plus every non-emoji character CLDR annotates (549, most already
  in those blocks). **Why not the 4,537-row curated set:** its extra 3,200 rows are Latin Extended
  letters (typed with a compose key, not searched), Math Alphanumerics (a thousand
  `mathematical bold italic capital a` that flood any one-letter query) and Misc Technical/Arrows-B
  rows few fonts carry; 3.4 times the data for rows nobody types a name for. A code point already
  in the emoji table is not repeated (the emoji row wins). Names: UnicodeData.txt's, lowercased;
  French name and keywords only where CLDR has them (English name otherwise).
- *Nerd Font glyphs (owner's choice, conditional):* the whole `glyphnames.json` of a pinned 3.x
  release, aliases sharing a code point deduplicated (10,995 → about 10,675). The searched text is
  the full id (`nf-md-heart`, split on `-` and `_` into words), so `:nf heart` or `:md heart`
  narrows to them **(my call:** no sub-prefix, and the md set kept: most bar icons are md, and a
  partial set would confuse more than its 160 KB cost**)**.

**When Nerd glyphs are on (my call).** When `[font] family` or any `[font] fallback` name contains
`Nerd Font`, case-insensitive (it covers `JetBrainsMono Nerd Font Mono`, `Symbols Nerd Font
Mono`). The family counts as well as the fallback: the default family is itself a Nerd Font and
already draws these glyphs, so a fallback-only rule would hide them from the default install. No
probe glyph: it would load faces at configuration time, and the missing-glyph mark below already
covers a font whose name lies. With no Nerd Font the Nerd table is never walked (its pages are
never touched).

**Licence gate (owner's choice).** Before any Nerd code, the builder reads the licence that covers
`glyphnames.json` itself (repository LICENSE, the file's history, the generating script). If it is
not clearly redistributable, with a notice alpheus can carry in NOTICE, **the Nerd part is dropped
from this delivery**: no table, no font check, no doc line; everything else ships. It is not
replaced by a download at run time **(my call)**.

**Ranking (my call).** Needle and searched text are both folded (below). Each row has a name and a
keyword list per language. Tiers, first to last:

1. *Name prefix:* every needle word is the prefix of a word of the name (either language).
2. *Keyword prefix:* every needle word is the prefix of a keyword (either language).
3. *Fuzzy:* the launcher's nucleo pattern matches the name, else the keywords.

Inside a tier: the matcher's score bucket (`SCORE_BUCKET`, as apps), then frecency, then set (emoji,
Unicode), then table order. Nerd rows come after every emoji and Unicode row, whatever their tier
(owner's choice), ordered the same way among themselves. At most `rows`. Prefix tiers first because
an exact keyword (`:lol` → 😂) must beat a weak subsequence of a long name, which nucleo alone does
not guarantee.

**Accent folding (my call).** One `fold` function: NFD through `unicode-normalization` (already a
dependency), combining marks dropped, then `œ`→`oe`, `æ`→`ae`, `ß`→`ss` (no decomposition gives
those), lowercase, and the curly apostrophes made straight. Keywords are never shown, so the
generator stores them already folded (no raw copy), without a repeat or a keyword equal to the name;
the name carries a folded copy only where it differs from the shown name. A keystroke folds the
needle once and allocates nothing per row. Nucleo then
runs with `Normalization::Never`. `:cœur`, `:coeur` and `:COEUR` match alike; the launcher page's
"an accented needle matches literally" no longer holds for `:` and is corrected.

**The row (my call).** The glyph in a fixed two-cell box, as emoji rows are drawn, then the name in
the language that matched (English on a tie or a fuzzy match on both), and, dimmed at the right,
`U+2192` for a Unicode or Nerd row (`U+F0001` and the set, `md`, for Nerd).

**Missing glyph (owner's choice: mark, not filter).** For each *visible* row only, the view asks the
font stack whether every code point of the symbol has a glyph in the family or a fallback (the
`.notdef` test `alpheus-paint/src/fonts.rs` already makes to mask a missing glyph). If not, the
glyph box stays empty as the masking does today, the row is drawn in the dim role, and the code point
shows even for an emoji row (its first code point, then `…`). The row stays selectable: the target
app may have the font. About `rows` lookups per frame, never a table pass.

**Keys.**

- `Enter` copies the symbol through `copy` (unchanged, owner's choice); `copy = []` copies nothing.
- `Ctrl+Enter` copies the shown name (unchanged), the Nerd id for a Nerd row (`nf-md-heart`, what a
  config wants) **(my call)**.
- `Shift+Enter` types the symbol through `type` when it is set; otherwise it does what Enter does
  **(my call:** Enter stays copy as the owner asked; a second key keeps both reachable**)**.

**Typing (my call).** A new `launcher.toml` key `type`, an argv, default `[]` (off), same
validation as `copy` (non-blank program, `[]` allowed). The symbol goes on its stdin, as `copy`'s
text does (`type = ["wtype", "-"]`). The box closes first and the command is spawned after the
close, through the executor; the daemon arms no timer: a user who needs a delay puts it in the
argv (wtype's own sleep). Docs say: works where the compositor offers virtual-keyboard (Mango,
Sway), not on GNOME or KWin; some Electron apps mishandle wtype's keymap, and copy remains.

**Skin tones (my call: a key, not rows).** `launcher.toml` `skin_tone = "none"` (default) |
`"light"` | `"medium-light"` | `"medium"` | `"medium-dark"` | `"dark"`. At copy or type time, an
emoji whose table row is flagged tone-capable (one bit, from `emoji-data.txt`'s
`Emoji_Modifier_Base`, about 130 rows) gets U+1F3FB…1F3FF right after its single modifier base,
replacing a following U+FE0F (UTS #51). Sequences with two people stay neutral. The row shows the
neutral glyph; the history records the neutral form. Zero extra rows.

**History (owner's choice: reuse frecency).** A picked symbol is recorded as `sym:<symbol>` (the
neutral string) in the existing `launcher-history`, through `run.rs`'s `remember`, with the same
bound and eviction as every other entry **(my call:** the symbol, not a table offset, so a
regenerated table keeps the history**)**. Nothing new is stored, nothing logged. The test
`emoji_are_never_recorded` (`launcher/run/tests.rs`) is replaced, by the owner's choice, by one that
proves the record holds the symbol id and no typed text. It is a behaviour test, not a guardrail;
the reviewer checks the swap is the only loosening.

## Construction

- `launcher/emoji/` moves to `launcher/symbols/` and `Source::Emoji` becomes `Source::Symbol` in one
  commit with no other change (a move is its own commit).
- Tables (my call: five statics, one file each, all `&'static str` in `.rodata`): `emoji` (shown
  name, folded keywords, folded name where it differs, tone bit), `emoji_fr`, `unicode`, `unicode_fr` (CLDR-covered only),
  `nerd`. A row is a byte offset into its table plus a set tag. The French tables are separate so
  that an English-only scan path could skip them later; today every query walks all four.
- Generators: like today's, one `#[ignore]`d regenerate test per table, reading a downloaded file
  named by an environment variable and refusing it unless its sha256 matches the one given, which
  goes into the header with the source URL and version **(my call:** the existing pattern, not a
  new script language in the repository**)**. Sources pinned together: UnicodeData.txt and
  emoji-data.txt at the emoji table's Unicode version, the CLDR release built on that Unicode
  version (`cldr-annotations-full`, `annotations/en`, `annotations/fr`), Nerd Fonts by release tag.
  The Nerd header carries the version, and the test refuses a file whose ids are `nf-mdi-*` (pre-3.0
  code points).
- The ranker gains `rank_symbols(text, limit, nerd)`, replacing `rank_emoji`; recents come from
  `History` filtered on `sym:` in one pass over the tables for the bare `:`.
- Font check: a pure question on `alpheus-paint`'s font stack, "does every char of this string have a
  glyph", called by the launcher's view for its visible rows; tests give a fake answer.
- No new crate, thread, timer or descriptor; `nothing_resident_while_the_launcher_is_closed` holds.

## Tests the builder must write

- Tables: well formed, sorted as generated, no duplicate code point across emoji, Unicode and Nerd,
  every French row's symbol present in its English table, headers carry URL, version, sha256 and
  the licence notice (as `the_table_keeps_its_licence_notice`), `at` reads line starts only.
- Fold: `cœur`/`coeur`/`COEUR`, `ÉTÉ`/`ete`, `straße`/`strasse`, an already-folded string unchanged.
- Ranking: name prefix before keyword prefix before fuzzy (`:lol`), French and English both found
  (`:fleche`, `:arrow`), Nerd after every emoji/Unicode hit even on a better score, Nerd absent
  without a Nerd Font, `:nf heart` reaches Nerd rows, ties by frecency then set then order, `rows` cap.
- Nerd detection: family alone, fallback alone, case, `[]`, a non-Nerd family.
- Recents: bare `:` frecency order, a vanished symbol skipped, the hint when empty.
- Activation, with `FakeExecutor`, never a real `wl-copy` or `wtype`: Enter copies on stdin,
  Ctrl+Enter the name or Nerd id, Shift+Enter types with `type` set and copies without, the close
  comes before the spawn, `copy = []`. Skin tone: a single-base emoji gets the modifier and loses
  FE0F, a two-person one and a non-base stay neutral, the history keeps the neutral form.
- History: `sym:` ids recorded, under `ID_MAX`, and no query text in the file.
- Missing glyph: the view marks and shows the code point for a fake-missing row, and asks the font
  check only for visible rows (counted).
- Each test mutated once to prove it bites (`CONTRIBUTING.md`).

## Cost

Expected binary growth (stripped), from the prior-art sizes: emoji keywords en about +90 KB, French
names and keywords about +100 KB, the Unicode set and its French part about +70 KB, the tone bits
under 1 KB, Nerd about +245 KB: **about +0.26 MB without Nerd, about +0.5 MB with it** (on 8.8 MB).
All file-backed and clean: no PSS until `:` is typed.

Measured as `docs/measurements.md` says, release, back to back against `main` in its own target
directory, three runs, recorded in `measurements.md` and the launcher page: the stripped binary;
`startup_pss_per_source` (must equal main within noise); `launcher_prefixes_pss_open_and_closed`
with `:fleche` typed, without and with a Nerd Font configured (expected: the touched table pages,
up to about 0.3 / 0.55 MB file-backed, plus today's box), and once closed (anonymous within today's
+32…+49 KB). Plus the time to rank one keystroke over every table, release, on the build machine and
on the X230t, with a budget of 4 ms on the X230t **(my call)**.

## Docs to update

- `docs/features/launcher.md`: the `:` paragraph (sets, languages, Nerd condition, folding, missing
  glyphs, recents), the keys table (`Shift+Enter`), configuration, "How it is built", "What it costs".
- `docs/configuration.md`: `type` and `skin_tone` in `launcher.toml`; under `[font]`, that a
  `Nerd Font` name turns the Nerd glyphs on.
- `NOTICE`: one paragraph per source (UnicodeData.txt, emoji-data.txt, CLDR annotations: all
  Unicode License v3, already reproduced) and, only if it ships, the Nerd Fonts licence text.
- `CHANGELOG.md`: an *Added* entry under Unreleased with the measured cost.
- `docs/decisions.md`: "A picked symbol is recorded in the history" (why the old rule changed).

## Left to the builder

- The licence check of `glyphnames.json`, first, and the drop rule above if it fails.
- The exact Unicode, CLDR and Nerd Fonts versions, pinned together; whether to bump emoji to the
  version CLDR's latest release matches (all tables move together or none).
- The table line format (separators, how the folded text and tone bit are stored), within the
  "folded text only where it differs" rule.
- Whether wtype reads stdin as `-` in the nixpkgs version; if not, the docs give the argv form that
  works and the symbol goes as the last argument instead.
- The font-check interface in `alpheus-paint` (a method on the font stack or a shaped-glyph scan).
- Batch order: the move; tables and fold; ranking and recents; keys, type and tone; missing glyph;
  Nerd last (it can be dropped without touching the rest); measurements and docs.

## Settled after the builder check (my calls)

- **The rename and the guardrails.** `guardrails.rs` names `launcher/emoji.rs`, `launcher/emoji/` and
  `Source::Emoji`. The move commit renames those paths and that variant in the guardrail lists and
  matches, and nothing else: a rename keeps every check as strict as before, so it is not a
  loosening. Any change to what a guardrail asserts goes in its own commit.
- **Shift+Enter.** A new `Key::ShiftEnter` variant in `keys.rs` (with its translation test); the
  other popups map it like Enter, as today. The copy guardrail (the symbol reaches its program on
  stdin, never in argv, one call per activation) is extended to the `type` call with the same rule.
- **Missing glyphs.** The check ignores U+FE0F, U+FE0E, U+200D, the skin-tone modifiers and the tag
  characters, and tests the remaining code points of the row against the family and the fallbacks.
  A row is marked only when one of those has no glyph.
- **Nerd glyphs on or off** is decided from the `[font]` configuration the launcher already holds,
  at each launcher open; a `[font]` change while the box is open takes effect at the next open.
- **Emoji and Unicode overlap** is judged on the base code point: a Unicode row is left out when an
  emoji row is that code point alone (with or without U+FE0F). ❤ is listed once, as an emoji.
- **Order with the launcher files spec.** This spec lands second, after the pure move
  `launcher/` → `features/launcher/` (with `launcher/config.rs` split into `config/`); its two keys
  (`type`, `skin_tone`) go in `config/symbols.rs`. Ctrl+C on a symbol row copies, like Enter; the
  Ctrl+K action list of a symbol row is built by the launcher files spec.

### Answered by the owner (2026-12-15): emoji popularity

The owner wanted a popularity rank for emoji (so `:heart` and `:coeur` put ❤️ first with no history), but no source has a clear redistribution licence: Unicode's "Frequency of Emoji Use 2019" is website content under the Unicode Terms of Use (no redistribution without written permission), and the CC BY-SA 4.0 Emoji Sentiment Ranking would put ShareAlike on alpheus's MIT tables. Decision: ask the Unicode Consortium for written permission first; until it is granted, no popularity rank ships and the order stays tier, score bucket, frecency, shorter name, set, table order. If permission comes, the rank goes after frecency and before the shorter name, bucketed from the 18 groups, emoji past Unicode 12 and Unicode-set rows unranked.

### Answered by the owner (2026-12-15): Nerd aliases kept; short NF names recognised

- The Nerd ids that deduplication drops (378 before the overlap with the other sets; for example
  `nf-fa-bathtub`, `nf-fa-euro`, `nf-fa-dollar_sign`, `nf-dev-amazonwebservices`) are kept as aliases of
  the row that wins: one row per code point, its shortest id shown and copied by `Ctrl+Enter`, the
  others stored folded in its keywords, so `:nf bathtub` and `:nf euro` find their rows.
- The Nerd glyphs are also offered when the family or a fallback has `NF`, `NFM` or `NFP` as a whole word
  (`JetBrainsMono NF`, `JetBrainsMono NFM`), in any case; `NFL Sans` does not count.
