# Tidying a crate

The recipe an orchestrator hands to each agent that tidies a crate, so that no brief restates it.
`alpheus-bar` was tidied first (2026-12-23) and is the worked example. The rules themselves are in
[`docs/STYLE.md`](STYLE.md) ("A tidied crate", "When to cut a file"): that section is the text,
this page is the way there.

## What a tidied crate is

A crate named in `TIDY` (`crates/alpheus-arch/tests/it/tidy.rs`) is held to these rules, with no
list of offenders. Each guard reads top-level lines that start at the margin.

- **Constants first.** Every module-level `const` and `static` of a production file comes before
  its first `fn` or `impl`: `constants_come_first`.
- **Types before functions.** No `struct`, `enum`, `union`, `trait` or `type` after the first free
  `fn` of a file; an `impl` is not a function here: `types_come_before_functions`.
- **One public type per file.** At most one `pub` type per production file; a private or
  restricted helper type may stay: `a_file_holds_one_public_type`.
- **No folder for one module and its tests.** A folder that holds only `mod.rs` and `tests.rs` or
  a `tests/` folder is a file of its role's folder: `no_folder_holds_only_a_module_and_its_tests`.
- **A tree by role.** `src/` holds at most 4 `.rs` files directly; the others sit in folders named
  for what they do: `the_source_root_is_a_short_list`.
- **A role's `mod.rs` is a list.** The `mod.rs` of a folder directly under `src/` holds its `//!`
  doc, attributes, `mod` and `use` lines, and no item: `a_role_folder_s_module_file_is_a_list`.
  A deeper folder's `mod.rs` may hold its folder's main type.
- **Tests in each role's `tests/` folder**, one file per file tested. That folder's `mod.rs` is a
  list (`no_tests_module_list_holds_a_test`) and its parent declares it `#[cfg(test)] mod tests;`
  (`every_tests_folder_is_declared_under_cfg_test`, in
  `crates/alpheus-arch/tests/it/test_folders.rs`).
- **A `MAP.md` beside the crate's `AGENTS.md`**: every production file once, at its path, with the
  first sentence of its `//!` header, 90 characters at most (`the_map_lists_every_file`,
  `the_map_says_what_the_file_says`, in `crates/alpheus-arch/tests/it/map.rs`). Held for the
  crates of `MAPPED`, a subset of `TIDY` (`every_mapped_crate_is_tidied`).

What no guard checks, and review does:

- a file is named after its public type, and its `//!` sentence starts with that name;
- data (a table, the glyphs, a plain struct) is apart from the mechanics that read it;
- the choice of roles and their names, and which role a file belongs to;
- a function sits in the file of the type it serves: read its body, not its name.

## What it looks like

Before (`dfc814b2d`), `crates/alpheus-bar/src` declared 18 modules side by side in `lib.rs`: 11
files and 7 folders. Four folders held only a `mod.rs` and a `tests.rs`, two more a `mod.rs` and
two test files. The clicks' `mod.rs` was 447 lines and declared five public types, three of them
(`Action`, `Bound`, `Wheel`) among its functions.

After: six role folders (`state`, `layout`, `input`, `paint`, `widgets`, `launch`), `lib.rs` alone
in `src/`, and `crates/alpheus-bar/MAP.md`, which is read before any source. Its `input/` part:

```
input/              What the pointer does on the bar: buttons, wheel, clicks, the zone, tooltips.
  button.rs         `Button`, a pointer's button on the bar or over a popup.
  pointer.rs        Where a pointer is on a bar, in the band's own coordinates.
  popup_pointer.rs  `PopupPointer`, what a pointer does over an open popup.
  tooltips.rs       The one-line text shown when the pointer rests on a module.
  wheel.rs          `Wheel`, scroll events added up into notches.
  actions/
    mod.rs          `Action`, a click or a wheel turn turned into a command.
    bound.rs        `Bound`, what a button the user bound does.
    click.rs        What a click at a position reaches: the zone, its module, its action.
    direct.rs       The clicks the daemon answers itself, starting no command.
    run.rs          A command started through the executor, without waiting for it.
  tests/            One test file per file above.
```

## The procedure, in batches

Each batch is small enough for one agent and ends green and committed. The order is the one that
worked on the bar.

**a. Survey, by script, read-only.** From the repository's root, with the crate's name:

```sh
c=alpheus-quick; s=crates/$c/src
prod() { find "$s" -name '*.rs' ! -path '*/tests/*' ! -path '*/testing/*' \
  ! -name tests.rs ! -name '*_tests.rs' ! -name testing.rs | sort; }
# 1. files flat in src/ (the guard allows 4)
find "$s" -maxdepth 1 -name '*.rs' | sort
# 2. folders that hold only a module and its tests
find "$s" -mindepth 1 -type d ! -name tests ! -name snapshots ! -path '*/tests/*' | sort |
  while read -r d; do [ -f "$d/mod.rs" ] &&
    [ -z "$(ls "$d" | grep -vxE 'mod\.rs|tests\.rs|tests|snapshots')" ] && echo "$d"; done
# 3. a type after a function
prod | xargs awk 'FNR == 1 { f = 0 }
  { l = $0; sub(/^pub(\([^)]*\))? +/, "", l) }
  l ~ /^((const|async|unsafe|extern( "[^"]*")?) +)*fn / { f = 1 }
  f && l ~ /^(struct|enum|union|trait|type) / { print FILENAME ":" FNR ": " $0 }'
# 4. files with more than one pub type (file:count)
prod | xargs grep -cE '^pub (struct|enum|union|trait|type) ' | awk -F: '$2 > 1'
# 5. mod.rs files that hold items (file:count)
prod | grep '/mod\.rs$' | xargs grep -cE \
  '^(pub(\([^)]*\))? +)?(fn|impl|struct|enum|const|static|trait|type) ' | awk -F: '$2 > 0'
# 6. files over 400 lines
prod | xargs wc -l | awk '$1 > 400 && $2 != "total"'
```

On `alpheus-quick` (2026-12-23) they print: 1 flat file (`lib.rs`); 3 folders of one module and
its tests (the battery, the shield and the VPN, under `model`); 12 types after a function in 6
files; 8 files with more than one `pub` type; 6 `mod.rs` files holding items; 5 files over 400
lines. On `alpheus-bar` only the three deeper `mod.rs` files (allowed) and one file of 403 lines
are left. The script reads `#[cfg(test)]` items as production; the judge does not.

**b. The tree by role, proposed to the owner before any move.** The choice of roles is his. A role
is named for what the code does (`state`, `layout`, `input`, `paint`), never by kind: no `enums`,
`types`, `utils` or `others` folder. The proposal is the future `MAP.md` without its texts: every
file at its new path, and the files to be cut marked.

**c. Moves into the tree.** `git mv` alone in a first commit, the `mod` lines and the paths in the
next; tests go to each role's `tests/` folder, snapshots follow them. Then the judge's rows and
the living documents that name the old paths.

**d. Cuts by type.** One public type per file with its `impl` and its functions; constants, then
types, to the top of each file; data in its own file (`state/modules/table.rs`,
`layout/segments/glyphs.rs`). A role's `mod.rs` that holds logic gives it to a named file. A few
files per commit, one subject each.

**e. `//!` first sentences, then `MAP.md`: later, in a pass of its own; the crate then joins
`MAPPED`** (`crates/alpheus-arch/tests/it/map.rs`). Each file's first sentence says what the file
holds and starts with the public type's name; the map is made of these sentences, not written
apart. Until then a new file still gets a short `//!` line.

**f. The crate's name in `TIDY`, last**, when every guard passes with the name added. The same
commit updates the list at the end of this page.

**g. The heavy suites on the build machine** (workspace tests, clippy, fmt, the headless suite),
then the owner's go for the merge.

## Rules of a move

- **Cut the text, never retype it.** A moved function is the same bytes at a new place.
- **No behaviour change, no signature change.** One found on the way is noted for a later commit.
- **No `pub use` to keep an old path alive.** Every caller in the workspace names the new path.
- **Visibility is never widened to `pub`.** What a sibling or a test now needs is `pub(super)` or
  `pub(in crate::<role>)`.
- **Same test bodies, same count.** A test's body changes only where it names a path; the crate's
  `passed` and `ignored` counts are the same before and after, and the report gives them.
- **Snapshots are renamed with `git mv`, never accepted.** A new `.snap` file means a body or a
  module path was not followed.
- **The rewrite map gets its pairs.** `crates/alpheus-arch/base-tests.txt` holds, for every test
  of the base, its name and the hash of its body. `tests_are_kept`
  (`crates/alpheus-arch/tests/it/keep.rs`) hashes each test of the tree twice, as written and with
  the `old => new` pairs of `crates/alpheus-arch/rewrites/` undone in the files a `[prefix]` line
  scopes them to, and a base line is met by a test of that name with either hash. So a path that
  changed in a base test's body is one pair in the crate's map (the bar's is
  `crates/alpheus-arch/rewrites/bar-tree.map`), a reviewed hand edit is a pair with its reason in
  `crates/alpheus-arch/rewrites/judge-edits.map`, and no line of `base-tests.txt` changes.
- **A guard's list keeps covering every piece.** A list that named a file names each file cut
  from it (the lists of `crates/alpheus-daemon/tests/support/`, the guardrails' own lists).
- **Never raise a ceiling or loosen a rule** to make a move pass: stop and ask.
- **A move is its own commit**; so is a rename.
- **Judge and spec files are the orchestrator's** ([`CONTRIBUTING.md`](../CONTRIBUTING.md),
  "Files and who may edit them"): the maps, `TIDY`, the guards' lists, the documents. An
  implementer says which rows and pairs its moves need, and does not work around the hook.

## Traps met on the first crate

- **The judge is run after the last commit of a batch.** `2e59cadad` replaced an inline predicate
  in six base guards, so their bodies no longer hashed to the base; the four pairs that keep them
  came one commit later (`e4fed72d0`). Run `cargo test -q -p alpheus-arch` on the final tree.
- **A file dropped from a guard's row when its folder became a file.** The battery's chip became
  `layout/battery.rs` and left a row that took folders only; no guard list had to name it any
  more until `c3440255b` let a row name one file.
- **Guards that read a `tests/` folder as production.** Test files moved into `tests/` folders
  were measured against the production ceiling and their lines read as log lines. One predicate,
  `is_test_file` (`crates/alpheus-daemon/tests/support/files.rs`), now tells a test file for
  every guard (`9c13b063b`, `2e59cadad`), and `every_tests_folder_is_declared_under_cfg_test`
  keeps production code out of such a folder. A guard with a predicate of its own is checked.
- **A role's `mod.rs` that held the whole painter.** `paint/mod.rs` was the painter itself; it
  became `crates/alpheus-bar/src/paint/painter.rs` (`feacd428a`). Look at every `mod.rs` in the
  survey, not only at the flat files.
- **Functions placed by their name.** Five questions sat in `bound.rs` and served `Bound` in
  nothing; two functions of `run.rs` started nothing. Reading them gave
  `input/actions/direct.rs` and `input/actions/click.rs` (`e4a0e92c9`).
- **Intermediate commits are not green one by one.** `8a75663c2` is the renames alone and does
  not build; `9803558fa` makes the tree build again. Only the end of a batch is tested, as
  [`AGENTS.md`](../AGENTS.md) allows ("During a restructuring"); do not bisect inside a batch.

## Machine and safety rules

Those of [`AGENTS.md`](../AGENTS.md) ("Commands", "Rules for agents") hold. The three that matter
most here:

- one local compilation at a time, with `-j 8` and `nice -n 19`: `cargo check`, the judge, the
  crate's own tests;
- the workspace tests, the headless, memory and `cpu` suites and `cargo doc` on the build
  machine only;
- never start an alpheus program, never call a session tool.

## Where each crate stands

Updated in the commit that adds a crate to `TIDY`. The order is the one proposed: the bar's
mid-size neighbours, the other mid-size crates, the small ones several per batch, then the four
large ones, one at a time. `alpheus-arch` is the judge and has no production code.

<!-- Production lines, rounded to the hundred: for each crate,
     find crates/<name>/src -name '*.rs' ! -path '*/tests/*' ! -path '*/testing/*' ! -name tests.rs
       ! -name '*_tests.rs' ! -name testing.rs | xargs cat | wc -l -->

- `alpheus-bar` (5900): tidied.
- `alpheus-quick` (5800): tidied; its map is to write (`MAPPED`).
- `alpheus-sources` (4500): tidied; its map is to write (`MAPPED`).
- `alpheus-compositor` (3800): tidied; its map is to write (`MAPPED`).
- `alpheus-config` (3700): tidied; its map is to write (`MAPPED`).
- `alpheus-sources-dbus` (6300): tidied; its map is to write (`MAPPED`).
- `alpheus-session-bus` (5500): tidied; its map is to write (`MAPPED`).
- `alpheus-launcher-kit` (4000): tidied; its map is to write (`MAPPED`).
- `alpheus-lock` (4500): tidied; its map is to write (`MAPPED`).
- `alpheus-status` (2400): tidied; its map is to write (`MAPPED`).
- `alpheus-notify` (1900): tidied; its map is to write (`MAPPED`).
- `alpheus-surface` (1900): tidied; its map is to write (`MAPPED`).
- `alpheus-captures` (1800): tidied; its map is to write (`MAPPED`).
- `alpheus-notes` (2200): tidied; its map is to write (`MAPPED`).
- `alpheus-card` (1700): tidied; its map is to write (`MAPPED`).
- `alpheus-shield` (1600): tidied; its map is to write (`MAPPED`).
- `alpheus-base` (1600): tidied; its map is to write (`MAPPED`).
- `alpheus-paint` (1500): tidied; its map is to write (`MAPPED`).
- `alpheus-popups` (1400): tidied; its map is to write (`MAPPED`).
- `alpheus-timer` (1500): tidied; its map is to write (`MAPPED`).
- `alpheus-displays` (1000): tidied; its map is to write (`MAPPED`).
- `alpheus-polkit` (800): tidied; its map is to write (`MAPPED`).
- `alpheus-vocab` (500): tidied; its map is to write (`MAPPED`).
- `alpheus` (200): tidied; its map is to write (`MAPPED`).
- `alpheus-keyring-prompt` (1800): tidied; its map is to write (`MAPPED`).
- `alpheus-polkit-prompt` (900): tidied; its map is to write (`MAPPED`).
- `alpheus-pinentry` (900): tidied; its map is to write (`MAPPED`).
- `alpheus-launch` (900): tidied; its map is to write (`MAPPED`).
- `alpheus-wifi-qr` (600): tidied; its map is to write (`MAPPED`).
- `alpheus-settings` (600): tidied; its map is to write (`MAPPED`).
- `alpheus-launcher` (11200): tidied; its map is to write (`MAPPED`).
- `alpheus-center` (18000): tidied; its map is to write (`MAPPED`).
- `alpheus-common` (19400): tidied; its map is to write (`MAPPED`).
- `alpheus-daemon` (32200): tidied; its map is to write (`MAPPED`).
