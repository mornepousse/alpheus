# The launcher finds files: recent files, actions, query history, Quick Look — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy").

> **Runs after the symbol picker.** This plan starts once the symbol picker branch
> (`docs/superpowers/specs/2026-12-15-symbol-picker-design.md`) has merged into `main`. That branch
> moved `launcher/` to `features/launcher/`, split `launcher/config.rs` into
> `features/launcher/config/`, renamed `launcher/emoji` to `features/launcher/symbols`,
> `Source::Emoji` to `Source::Symbol`, `Prefix::Emoji` to `Prefix::Symbol`, and added
> `Key::ShiftEnter` and `config/symbols.rs`. **Every path below is written against that layout**
> (`crates/alpheus-daemon/src/features/launcher/...`, shortened to `launcher/...` in this plan only
> where the crate prefix is obvious; `keys.rs` stays at the daemon's root). This plan contains no
> move of the launcher itself. Task 0 checks that the move has landed.

**Goal:** The app launcher (Mod+Space) lists GTK's recent files and folders, gives a file row and a
symbol row a `Ctrl+K` action list, keeps an opt-in history of acted-on searches behind `Ctrl+R`, and
shows a Quick Look of an existing freedesktop thumbnail or the head of a text file. None of it costs
anything while the box is closed.

**Architecture:** The scan thread reads `recently-used.xbel` (a hand scanner, `files/xbel.rs`),
`/proc/self/mountinfo` (`files/mounts.rs`) and stats each local entry (`files/recent.rs`), then delivers the
entries inside the existing `Catalog`. The model gains `Source::File`, `Mode::Files`, an action list
built from one function shared with the card (`actions.rs`), a recall list for the query history
(`queries.rs`), and a preview state (`files/preview.rs`, `files/md5.rs`). The loop-side glue moves out of
`surface.rs` first (two move commits), then grows in `activate.rs` and `draw.rs`. Open folder is
`gdbus` started as a watched child; its pidfd is watched only until it ends.

**Tech Stack:** Rust; the `png` crate already in the tree (the wallpaper's bounded decode); nucleo
(the ranker); calloop `Generic` for the pidfd; `FakeExecutor` with `watch_ok` and `FakeChild::end`.
No new dependency: MD5 and the XML scan are written by hand.

**Spec:** `docs/superpowers/specs/2026-12-15-launcher-files-design.md`. Its last section, "Settled
after the builder check", overrides the earlier text: the Ctrl+K list exists for file and symbol rows
only in this delivery; Ctrl+Shift+C is the one Shift-aware Ctrl letter; files in All match by name
prefix or word prefix only; the `stat` runs on the scan thread, never on the loop.

## Global Constraints

- `launcher.toml`: `recent_files` 0 to 2000, default 500 (0: no read, no Files tab, no prefix, no
  file row); `query_history` 0 to 200, default 0 (0: the file is never read nor written);
  `prefixes.files` default `"~"` (`""` turns the jump off); `[[file_actions]]` at most 9, `name` 1
  to 32 characters and unique, `run` an argv with no shell in which `{path}`, `{uri}`, `{name}`, `{dir}`
  count only as a whole element; an entry with none of them is refused. A wrong value is an error
  naming the key.
- The new keys live in `features/launcher/config/files.rs`, never in `config/mod.rs`.
- Recent files are read at each open of `Origin::Apps` only (not dmenu, script, calculator,
  clipboard, Tools, kill list). No watch, no index, no cache between opens.
- `file://` hrefs only, host empty or `localhost`. Paths are at most 4096 bytes, hrefs at most
  12288 bytes, and the file is read only if it is at most 4 MiB. Order: the later of `modified` and
  `visited`, newest first, duplicates kept once, the newest `recent_files` kept.
- A network or FUSE path (by `/proc/self/mountinfo`) is never stat'ed and never read for a text head.
  Its thumbnail, which is local, still shows.
- Files never enter `launcher-history`. The query history is
  `$XDG_STATE_HOME/alpheus/launcher-queries`, mode 0600, one query per line, written atomically, never
  kept between opens.
- In All: at most 3 file rows, after the third regular result (at the end when there are fewer),
  only for a query of 2 characters or more that matches the file name by prefix or word prefix,
  never with a prefixed query (`? : " $`).
- Thumbnails: `$XDG_CACHE_HOME/thumbnails/large/<md5 of href>.png`, then `normal/`. The href is
  hashed as written. A stale `Thumb::MTime` is refused. The caps are a 2 MiB file and 512 × 512 /
  1 MiB decoded, checked before any allocation. JPEG is never decoded. The text head is 4 KiB.
- Fixed log words only: `"launcher files: unreadable"`, `"launcher files: too large"`,
  `"launcher queries: unwritable"`, `"launcher files: folder fallback failed"`. No path, file name,
  query, file text or thumbnail name in a log, a fixture or `launcher-history`.
- No new `App` field, thread, timer or socket. One exception, the owner's, 2026-12-16: Quick Look's loader, one short-lived thread behind its running flag (`docs/decisions.md`, "Quick Look loads off the loop"). `App`'s method count does not rise
  (`tests/ratchets.rs` `APP_METHODS`): new loop-side glue is free functions `fn f(app: &mut App, …)`.
  `surface.rs` gains no line (`tests/size_ceiling.rs` holds it at 877, only downward).
- Production files ≤ 800 lines, test files ≤ 1 500 (`launcher/view/tests.rs` is at 1 462: new view
  tests go in a new file). No function over 60 lines unless listed in `tests/ratchets.rs`.
- Tests never read the owner's `recently-used.xbel` or thumbnails, and never call `gdbus`,
  `xdg-open` or `wl-copy`: they use temporary `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME`
  directories, `FakeExecutor`, and invented paths (`/home/user/Documents/report.pdf`).
- Every commit ends with:
  ```
  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_01CeSMKfiqsLPmD3wrStEErL
  ```

## Review Focus

1. **A path holding `'`, a space, `#`, `%` or non-ASCII, sent to `ShowItems`.** GLib may leave `'`
   unescaped in hrefs, so the href put inside the GVariant text `"['<uri>']"` would break the array.
   The ShowItems URI is re-encoded from the path (Task 10,
   `show_items_uri_is_reencoded_and_holds_no_quote`). The href is used as is only for the thumbnail
   hash.
2. **A non-UTF-8 file name in the xbel.** The executor takes `&str`. Such an entry is dropped by the
   scanner, never lossily converted, so a file is never opened under a wrong name (Task 2,
   `a_non_utf8_path_is_dropped`).
3. **Alt+1 on an AZERTY keyboard.** The keysym there is `ampersand`, not `1`. `Alt(n)` is told by the
   key's position (evdev `KEY_1` … `KEY_9`), not by its keysym (Task 7, `alt_digits_follow_the_key_position`).
4. **Files mode before the catalog arrives, and an empty xbel.** Before the catalog, the list says
   `scanning…`. Once the catalog is there with no files, it says `no recent files`. A selection made
   before the catalog's arrival is kept by identity (Task 4, `files_mode_says_scanning_then_no_recent_files`).
5. **A long multibyte parent folder on the second line.** The middle cut counts characters, never
   bytes, so it never panics on a boundary (Task 6, `the_parent_line_cuts_by_characters`).

---

## Lot overview

- [x] Lot 0 : preflight, the symbol picker has landed (Task 0)
- [x] Lot 1 : the keys, the xbel scanner, the mount table, the read on the scan thread (Tasks 1-3)
- [x] Lot 2 : the Files mode, files in All, the file rows and card (Tasks 4-6)
- [x] Lot 3 : the new keys, the action list, the file activations (Tasks 7-9)
- [x] Lot 4 : Open folder, the query history (Tasks 10-12)
- [x] Lot 5 : Quick Look (Tasks 13-15)
- [x] Lot 6 : docs, guardrails, measurements (Tasks 16-17)

The order follows the spec's batch order: xbel and the Files mode; actions and file actions; query
history; Quick Look. The two moves out of `surface.rs` (Tasks 10 and 15) come right before the code
that needs them, each in its own commit.

## File map

All under `crates/alpheus-daemon/src/features/launcher/` unless stated.

| File | Holds |
|---|---|
| `config/files.rs` | `FilesConfig`, `FileActionConfig`, `FilesConfig::checked`, the bounds |
| `files/mod.rs` | `RecentFile`, `FileKind`, `FileFacts`, `name()`, `parent()`, re-exports |
| `files/xbel.rs` | `parse`, `iso8601`, `file_href_to_path`: pure, bytes in, bookmarks out |
| `files/mounts.rs` | `Mounts::parse`, `Mounts::is_remote`, `remote_type`: pure |
| `files/recent.rs` | `RecentPlan`, `read`: the scan thread's bounded read, mounts, stats, the two log words |
| `files/rank.rs` | `Ranker::rank_files`, `word_prefix_match`, `mix_into_all` |
| `files/show.rs` | `ShowItems`, `ShowRun`, `start`, `ended`: Open folder through `gdbus`, its fallback |
| `files/md5.rs` | `md5`: RFC 1321 |
| `files/preview.rs` | `PreviewEnv`, `PreviewContent`, `Thumb`, `load`: thumbnail, text head |
| `actions.rs` | `RowAction`, `ActionRow`, `row_actions`: the one list the card and Ctrl+K read |
| `queries.rs` | `Queries`: load, `keeps`, record, forget, save |
| `model/files.rs` | the model's Ctrl+K, Ctrl+R, Ctrl+Space, Alt+n and file-row keys |
| `activate.rs` | `launcher_outcome` and its inner match, moved from `surface.rs` (Task 10), then grown |
| `draw.rs` | `launcher_draw`, moved from `surface.rs` (Task 15), then the preview's blit |
| `view/panel/files.rs` | a file row, a file card, the action list's sheet, the preview pane |
| `crates/alpheus-paint/src/pixels.rs` | `blit_scaled` (new primitive) |
| `crates/alpheus-daemon/src/keys.rs` | the new `Key` variants and their translation |

Each `x.rs` keeps its tests in `x/tests.rs` (`docs/ARCHITECTURE.md`, "Inside a feature").

---

## Lot 0: preflight

### Task 0: The symbol picker has landed

- [ ] **Step 1:** `git log --oneline main | head -40` shows the symbol picker merge. Check that these paths
  exist: `crates/alpheus-daemon/src/features/launcher/{model.rs,run.rs,matching.rs,scan.rs,surface.rs,history.rs,prefix.rs}`,
  `features/launcher/config/` (with `symbols.rs`), and `features/launcher/symbols/`.
- [ ] **Step 2:** `grep -rn "Source::Symbol\|Prefix::Symbol\|ShiftEnter" crates/alpheus-daemon/src | head` finds all three.
  Then read the symbol picker's names that Task 8 uses: the `type` key's field on `LauncherConfig`,
  the activation that types (`Activation::Type`, or whatever that plan called it), and the symbol
  table's accessor (`symbols::at`, or its successor).
- [ ] **Step 3:** If a path or a name differs from this plan, adapt the names, never the behaviour. Write
  the actual names in a "Progress notes" section at the end of this file, and commit it alone:
  `docs(plan): launcher files, names after the symbol picker`.

---

## Lot 1: keys, xbel, mounts, the scan

### Task 1: The keys of `launcher.toml`

**Files:**
- Create: `features/launcher/config/files.rs`, `config/files/tests.rs`
- Modify: `config/mod.rs` (or wherever the split put `Raw` and `LauncherConfig`): `Raw` gains
  `recent_files: usize = 500`, `query_history: usize = 0`, `file_actions: Vec<FileActionConfig> = []`;
  `LauncherConfig` gains `pub files: FilesConfig`; `Prefixes` gains `pub files: String` (default
  `"~"`); the `//!` key list gains the four keys.

**Interfaces:**
- Produces:
  - `pub const RECENT_MAX: usize = 2_000; pub const QUERIES_MAX: usize = 200; pub const FILE_ACTIONS_MAX: usize = 9;`
  - `pub const PLACEHOLDERS: [&str; 4] = ["{path}", "{uri}", "{name}", "{dir}"];`
  - `#[derive(Debug, Clone, PartialEq, Eq, Deserialize)] #[serde(deny_unknown_fields)] pub struct FileActionConfig { pub name: String, pub run: Vec<String> }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct FilesConfig { pub recent_files: usize, pub query_history: usize, pub actions: Vec<FileActionConfig> }`
    (`Default`: 500, 0, empty).
  - `impl FilesConfig { pub fn checked(recent_files: usize, query_history: usize, actions: Vec<FileActionConfig>) -> Result<FilesConfig, String>; pub fn on(&self) -> bool /* recent_files > 0 */ }`
- `prefixes.files` takes the rules of `prefixes.tools`. It may be `""`, must not start with a space,
  and none may be a prefix of another. **(Settled here; the spec says only "follows the rules".)** A
  default `~` that clashes with a user's own prefix gives way with a note, as the default `/` does. An
  explicit one that clashes is refused.

- [ ] **Step 1: Write the failing tests** (`config/files/tests.rs`):
  - `defaults`: `LauncherConfig::from_text("")` → `files == FilesConfig { recent_files: 500, query_history: 0, actions: vec![] }`, `prefixes.files == "~"`.
  - `the_spec_example_parses`: the spec's TOML block → one action `"Send to phone"` with its argv.
  - `errors_name_the_key`: a table. Each input gives exactly this error:
    - `recent_files = 2001` → `"recent_files 2001 out of range 0 to 2000"`
    - `query_history = 201` → `"query_history 201 out of range 0 to 200"`
    - ten `[[file_actions]]` → `"file_actions: 10 configured, at most 9"`
    - `name = ""` → `"file_actions[0].name must be 1 to 32 characters"`
    - the same name twice → `"file_actions[1].name \"A\" is used twice"`
    - `run = []` → `"file_actions[0].run empty (expected: [\"program\", \"argument\", …])"`
    - `run = ["x", "--to", "phone"]` → `"file_actions[0].run must hold {path}, {uri}, {name} or {dir} as a whole argument"`
    - `run = ["x", "--file={path}"]` → the same error (a placeholder inside an argument)
    - `run = ["{path}"]` → `"file_actions[0].run[0] (the program) must not be a placeholder"`
    - `[prefixes] files = " ~"` → `"prefixes.files starts with a space"`
    - `[prefixes] commands = "~"` with no `files` key → `prefixes.files == ""`, and a note naming `prefixes.files = ""`
    - `[prefixes] commands = "~"` with `files = "~"` → an error naming both keys
  - `zero_turns_files_off`: `recent_files = 0` → `!files.on()`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon launcher::config | tail` → FAIL.
- [ ] **Step 3:** Implement `FilesConfig::checked` in `config/files.rs`, and call it from `from_text`. Extend
  the prefix clash and leading-space checks to `files`, the way `tools` is handled.
- [ ] **Step 4:** Run the tests → PASS. Mutate one bound (`2_000` → `2_001`) and see `errors_name_the_key` fail, then restore.
- [ ] **Step 5:** Commit `feat(launcher): recent_files, query_history, prefixes.files and file_actions keys`.

### Task 2: The xbel scanner

**Files:**
- Create: `features/launcher/files/mod.rs`, `files/xbel.rs`, `files/xbel/tests.rs`, `files/xbel/fixture.xbel` (synthetic, invented paths)
- Modify: `features/launcher/mod.rs` (`pub mod files;`)

**Interfaces:**
- Produces in `xbel.rs`:
  - `pub const MAX_XBEL: u64 = 4 * 1024 * 1024; pub const MAX_PATH: usize = 4096; pub const MAX_HREF: usize = 3 * MAX_PATH;`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Bookmark { pub href: String, pub path: String, pub recency: i64, pub folder: bool, pub mime: Option<String> }`
  - `pub fn parse(bytes: &[u8], limit: usize) -> Vec<Bookmark>`: newest first, a path kept once (its newest), at most `limit`.
  - `pub fn iso8601(s: &str) -> Option<i64>`: `YYYY-MM-DDTHH:MM:SS[.f]Z` to Unix seconds. Days from
    civil by Howard Hinnant's algorithm. A fraction is ignored. Anything else gives `None`.
  - `pub fn file_href_to_path(href: &str) -> Option<String>`: `file://` plus an empty or
    `localhost` host only. Percent-decoded. `None` for a relative path, a NUL, a non-UTF-8 result or
    more than `MAX_PATH` bytes.
  - `fn unescape(s: &str) -> Option<Cow<str>>`: `&amp; &lt; &gt; &quot; &apos; &#N; &#xN;`. An
    unknown entity, or a code point that is not a scalar value, gives `None`.
- Scanner rule: find each `<bookmark` start. Read its attributes up to the first `>` in any order
  (`href`, `modified`, `visited`, quoted with `"` or `'`). Then, up to `</bookmark>`, take the first
  `<mime:mime-type type=…>`. `folder` = mime `inode/directory`. A missing `href`, or one over
  `MAX_HREF`, drops the element. A missing date counts as 0. An element with no `</bookmark>`
  (truncated) is still read, from its attributes alone. No slice by range: `get(..)`, `find`,
  `split_once`.
- Produces in `files/mod.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum FileKind { File, Folder }`
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct FileFacts { pub size: u64, pub mtime: i64 }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct RecentFile { pub path: String, pub href: String, pub recency: i64, pub kind: FileKind, pub mime: Option<String>, pub remote: bool, pub missing: bool, pub facts: Option<FileFacts> }`
  - `impl RecentFile { pub fn name(&self) -> &str; pub fn parent(&self) -> &str }`. `name` of
    `/` is `/`. `parent` of `/a` is `/`.

- [ ] **Step 1: Write the failing tests** (`xbel/tests.rs`, over the fixture). The fixture holds
  `/home/user/Documents/report.pdf`, a folder `/home/user/Projects`, an `sftp://` href, a
  `recent:///` href, `file://otherhost/x`, `file://localhost/home/user/a%20b.txt`, a name with
  `&amp;` and `&#x263A;`, a duplicate of `report.pdf` with an older date, attributes in the order
  `visited modified href`, and a truncated last element.
  - `reads_the_local_entries_newest_first`: the exact `Vec<Bookmark>`: paths, order, `folder`, mime.
  - `drops_remote_and_foreign_hrefs`: no `sftp`, `recent:` or `otherhost` entry.
  - `a_non_utf8_path_is_dropped` (Review Focus 2): `file:///home/user/%FF.txt` → no entry.
  - `bounds`: `limit` 2 keeps the 2 newest; a 4097-byte path and a 12289-byte href are dropped.
  - `iso8601_table`: `"1970-01-01T00:00:00Z"` → 0, `"2026-12-15T10:20:30.123456Z"` → 1797330030,
    `"2000-02-29T00:00:00Z"` → 951782400, and `"2026-13-01T00:00:00Z"`, `""`, `"2026-12-15"` → `None`.
  - `mutations_never_panic`: 4 000 mutations of the fixture, deterministic (a xorshift seeded with
    1). Each one flips, deletes or duplicates one byte at a position from the seed. `parse` returns
    without a panic, and every entry has an absolute path of at most `MAX_PATH` bytes.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon launcher::files::xbel | tail` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run the tests → PASS. Mutate: drop the host check and see `drops_remote_and_foreign_hrefs` fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): a hand scanner for recently-used.xbel`.

### Task 3: The mount table and the read on the scan thread

**Files:**
- Create: `files/mounts.rs`, `files/mounts/tests.rs`, `files/recent.rs`, `files/recent/tests.rs`
- Modify: `features/launcher/scan.rs`: `ScanEnv` gains `pub recent: Option<RecentPlan>` (always
  `None` from `from_env`); `Catalog` gains `pub files: Vec<RecentFile>`; `scan()` fills `files`
  from `env.recent` after the apps and `$PATH`. Also modify `features/launcher/host.rs`:
  `launcher_open_apps` sets `env.recent` when `config.files.on()`.
- Modify: `crates/alpheus-daemon/tests/guardrails.rs`: a new
  `the_launcher_files_pure_parts_have_no_panicking_path_and_log_nothing` over `files/xbel.rs` and
  `files/mounts.rs`, on the model of `the_launcher_prefixes_have_no_panicking_path_and_log_nothing`.
  It also uses `panicking_index`. A second test, `the_launcher_files_log_fixed_words`, checks that
  every log statement of `files/recent.rs` is one of the fixed words (`log_statements`).

**Interfaces:**
- Produces in `mounts.rs`:
  - `pub fn remote_type(fstype: &str) -> bool`: `nfs`, `nfs4`, `cifs`, `smb3`, `smbfs`, `ncpfs`,
    `9p`, `ceph`, `glusterfs`, `lustre`, `afs`, `davfs`, `fuse`, and every `fuse.*` (not
    `fuseblk`, which is local). The builder checks this list against util-linux's and records it in
    the file's header.
  - `pub struct Mounts(Vec<(String, bool)>)`, `pub fn parse(text: &str) -> Mounts`. The mount point
    is the 5th field, with `\040 \011 \012 \134` unescaped. The type is the first field after ` - `.
    A malformed line is skipped.
  - `impl Mounts { pub fn is_remote(&self, path: &str) -> bool }`: the longest mount point that is a
    prefix of `path` on a component boundary decides.
- Produces in `recent.rs`:
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct RecentPlan { pub xbel: PathBuf, pub mountinfo: PathBuf, pub limit: usize }`
  - `impl RecentPlan { pub fn from_env(var: impl Fn(&str) -> Option<OsString>, limit: usize) -> Option<RecentPlan> }`:
    `$XDG_DATA_HOME` (absolute) or `$HOME/.local/share`, then `recently-used.xbel`;
    `/proc/self/mountinfo`. `None` when `limit == 0` or no base directory is known.
  - `pub enum Stat { Present(FileFacts), Missing }`
  - `pub fn read(plan: &RecentPlan, stat: &dyn Fn(&Path) -> Stat) -> Vec<RecentFile>`. The xbel is
    opened, `metadata().len() > MAX_XBEL` logs `"launcher files: too large"` and gives `[]`. It is read
    through `take(MAX_XBEL)`. An absent file gives `[]` with no log. Any other error logs
    `"launcher files: unreadable"`. The buffer is dropped before the function returns. A remote
    entry is never passed to `stat`. The real `stat` is `std::fs::metadata` (follows links: a link to a
    folder is a folder).

- [ ] **Step 1: Write the failing tests:**
  - `mounts/tests.rs`, `parses_points_and_types`: a synthetic mountinfo with `/`, `/home`,
    `/mnt/my\040share` (cifs) and `/run/user/1000/gvfs` (fuse.gvfsd-fuse) →
    `is_remote("/mnt/my share/a")`, `is_remote("/run/user/1000/gvfs/x")`, `!is_remote("/home/user/a")`,
    `!is_remote("/mnt/my sharex")`.
  - `mounts/tests.rs`, `remote_types`: the table above true; `ext4`, `btrfs`, `tmpfs`, `fuseblk` false.
  - `recent/tests.rs`, `reads_marks_and_stats` (temp `XDG_DATA_HOME`, a fake mountinfo with
    `/mnt/nas` as `nfs4`, a recording `stat` closure): it gets 3 entries; the `/mnt/nas/...` one
    has `remote == true` and was never passed to `stat`; a `Missing` one has `missing == true`;
    the facts are copied.
  - `recent/tests.rs`, `a_file_over_4_mib_is_not_read`: a sparse 4 MiB + 1 file → `[]`.
  - `recent/tests.rs`, `absent_is_empty`.
  - `scan/tests.rs`, `the_catalog_carries_the_files_only_with_a_plan`: `scan(&env)` with `recent: None` → `files.is_empty()`; with a plan → the entries.
  - The two guardrails.
- [ ] **Step 2:** Run `cargo test -q -p alpheus-daemon launcher::files launcher::scan` and `--test guardrails` → FAIL.
- [ ] **Step 3:** Implement. In `launcher_open_apps`, set `env.recent = RecentPlan::from_env(|k| std::env::var_os(k), config.files.recent_files)` only when `config.files.on()`.
- [ ] **Step 4:** Run the tests → PASS. Mutate: stat the remote entries too, and see `reads_marks_and_stats` fail. Restore.
- [ ] **Step 5:** Two commits: `feat(launcher): the mount table marks network and FUSE paths`, then
  `feat(launcher): recent files read on the scan thread`.

---

## Lot 2: the Files mode, files in All, the rows

### Task 4: `Source::File`, `Mode::Files` and the `~` jump

**Files:**
- Create: `files/rank.rs`, `files/rank/tests.rs`
- Modify:
  - `matching.rs`: `Source::File(usize)`. `Mode::Files` with label `"Files"`. `Mode::CYCLE` becomes
    `[Mode; 5]`, ending with `Files`. `pub fn cycle(files: bool) -> &'static [Mode]` gives the
    first 4 without files. `next(self, cycle: &[Mode])` and `previous(self, cycle: &[Mode])` replace
    the argument-less pair.
  - `matching/ranker.rs`: `score` becomes `pub(crate)`.
  - `model.rs`: `Identity::File(String)` (the path). `pub fn files_on(&self) -> bool` is
    `origin == Origin::Apps && config.files.on()`. `pub fn cycle(&self) -> &'static [Mode]`.
  - `model/keys.rs`: `take_prefix` jumps to `Mode::Files` on `prefixes.files` when `files_on()`.
    Tab and BackTab step `self.cycle()`.
  - `model/rank.rs`: in `Mode::Files`, the results are `ranker.rank_files(query, files)`, and
    `refresh_marks` reads a file's `name()`.
  - `view/panel/launcher.rs`: the tabs and `Click::Tab` read `l.cycle()`.
  - `tests/guardrails.rs`: the two `for mode in Mode::CYCLE` loops now include Files. Nothing else changes in this task.

**Interfaces:**
- Produces: `impl Ranker { pub fn rank_files(&mut self, text: &str, files: &[RecentFile]) -> Vec<Hit> }`.
  A blank text gives every file in list order (newest first) with score 0, at most `MAX_RESULTS`.
  Otherwise it is nucleo's `score` on `name()`, best first, ties by index (so by recency), and
  `frecency` is always 0.

- [ ] **Step 1: Write the failing tests** (`files/rank/tests.rs` and `model/files/tests.rs`):
  - `files_mode_empty_lists_newest_first`, `files_mode_typed_ranks_the_name`: with `report.pdf`,
    `notes.txt` and `reports` (a folder), `rep` gives the two `rep…` rows. A path match alone
    (`/home/user/rep/x.txt` for `rep`) does not count.
  - `tab_reaches_files_only_when_on`: with `recent_files = 0`, Tab from Commands goes to All, and
    `~` stays text. With files on, Tab reaches Files and `~` jumps into it. Backspace on the empty
    query goes back to All.
  - `files_mode_says_scanning_then_no_recent_files` (Review Focus 4): Files before `set_catalog`
    shows the empty line `scanning…`. After a catalog with no files it shows `no recent files`. A
    selection on `notes.txt` survives a `set_catalog` that reorders the files (`Identity::File`).
  - `files_never_reach_other_origins`: `for_script`, `for_calc`, `for_clipboard` and `for_tools` have
    no Files tab and no `~` jump, even with `recent_files = 500`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. The empty line goes in `empty()` (`view/panel/launcher.rs`).
- [ ] **Step 4:** `cargo test -q -p alpheus-daemon launcher` and `--test guardrails` → PASS. Mutate: make
  `files_on` ignore `origin` and see `files_never_reach_other_origins` fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): the Files mode and its ~ prefix`.

### Task 5: Files in All

**Files:**
- Modify: `files/rank.rs`, `model/rank.rs` (after `self.ranker.rank(&q)` in All, and only when no prefix split happened), tests in `files/rank/tests.rs`

**Interfaces:**
- Produces:
  - `pub fn word_prefix_match(name: &str, needle: &str) -> bool`. Both sides are folded to
    lowercase. The name's words are its runs of alphanumeric characters. Every whitespace-separated
    word of `needle` must be a prefix of the whole name or of one of its words. A blank needle is
    false.
  - `pub fn mix_into_all(results: &mut Vec<Hit>, files: &[RecentFile], query: &str)`. It does
    nothing when `query.trim().chars().count() < 2`. Otherwise it takes the first 3 files in list
    order that pass `word_prefix_match(name(), query)` and inserts them at index
    `min(3, results.len())`. The calculator row, when present, stays first: it is not one of the
    "regular" results, so the files go after the third regular result.

- [ ] **Step 1: Write the failing tests:**
  - `word_prefix_table`: `("Annual-Report 2024.pdf", "rep")` true; `("annual report", "an rep")` true; `("prepare.txt", "rep")` false (fuzzy only); `("Été.txt", "été")` true; `("x", " ")` false.
  - `all_mode_puts_three_files_after_the_third_result`: 5 apps match `re`, 4 files do →
    `[app, app, app, file, file, file, app, app]`. With 1 app → `[app, file, file, file]`.
  - `no_file_on_an_empty_or_one_char_or_prefixed_query`: `""`, `"r"`, `"?re"`, `":re"`, `"$re"` → no `Source::File`.
  - `recent_files_zero_shows_no_file_row`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate `< 2` into `< 1`. Restore.
- [ ] **Step 5:** Commit `feat(launcher): up to three recent files in All, by name prefix`.

### Task 6: The file row and its card

**Files:**
- Create: `view/panel/files.rs`, `view/panel/files/tests.rs`
- Modify: `view/panel/launcher.rs`: `item` and `card` delegate `Source::File` to `files.rs`, and
  `tint` gives `Source::File` → `Tint::Hue(Hue::Cyan)`. Also modify `icons.rs`:
  `FILE_ICON = '\u{f0224}'` (md-file-outline) and `FOLDER_ICON = '\u{f024b}'` (md-folder).

**Interfaces:**
- Produces:
  - `pub(in crate::features::launcher::view) fn file_item(l: &Launcher, index: usize, file: usize) -> Item<'_>`
  - `pub(in crate::features::launcher::view) fn file_card(l: &Launcher, file: usize) -> Option<Card<'_>>`
  - `pub fn parent_line(parent: &str, home: Option<&str>, width: usize) -> Cow<'_, str>`: the home
    is shown as `~`, and a line over `width` characters is cut in the middle with `…`, counting
    characters.
- The row: the tile (file or folder glyph, by `kind`), the name with the marks, and the parent line
  as its description. A missing file has its name in `Style::MUTED` and the note `missing`. The card
  shows the kind (`file` or `folder`), and from `facts`, the size and the modified date (`YYYY-MM-DD HH:MM`, local time through
  `clock::LocalTime::from_epoch`). Its actions come later, in Task 8. Home is `$HOME`, read once
  per open into the model (`Launcher.home: Option<String>`, set in `launcher_open_apps`).

- [ ] **Step 1: Write the failing tests:**
  - `the_parent_line_cuts_by_characters` (Review Focus 5): `"/home/user/Документы/очень-длинная-папка"` at width 16 → 16 characters with one `…`, no panic. Home → `~/…`. `/` → `/`.
  - `a_file_row_snapshot`, `a_missing_file_row_snapshot`, `a_folder_card_snapshot`: insta
    snapshots of the sheet for invented files. Accept them only after reading them.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS (insta: review every new `.snap`).
- [ ] **Step 5:** Commit `feat(launcher): file and folder rows, their card`.

---

## Lot 3: keys, the action list, file activations

### Task 7: The new keys

**Files:**
- Modify: `crates/alpheus-daemon/src/keys.rs` and its tests. `Key` gains `CtrlK`, `CtrlC`,
  `CtrlShiftC`, `CtrlSpace`, `CtrlR` and `Alt(u8)` (1 to 9). `translate` gains a parameter
  `code: u32`, the key's raw evdev code. `surface.rs`'s one call passes `event.raw_code` in place,
  with no line added. The exhaustive matches over `Key` elsewhere (other popups, `model/keys.rs`)
  map the new keys to what they do today for an unknown key: nothing.

**Interfaces:**
- Produces: `pub fn translate(sym: Keysym, utf8: Option<&str>, mods: Mods, code: u32) -> Option<Key>`.
  - Ctrl alone (Alt and Logo off): `k`/`K` → `CtrlK`, `r`/`R` → `CtrlR`, `space` → `CtrlSpace`.
    `c`/`C` → `CtrlShiftC` when Shift is held, else `CtrlC`. Every other Ctrl letter keeps
    ignoring Shift.
  - Alt alone (Ctrl and Logo off): evdev `KEY_1` (2) … `KEY_9` (10) → `Alt(1)` … `Alt(9)`, whatever
    the keysym. The builder checks whether SCTK's `raw_code` is the evdev code or the xkb code
    (evdev + 8), and pins it in a test comment.

- [ ] **Step 1: Write the failing tests** (`keys.rs` tests):
  - `the_new_ctrl_keys`: a table with Shift off and on for K, R and Space. `Ctrl+c` → `CtrlC`, `Ctrl+Shift+C` → `CtrlShiftC`.
  - `alt_digits_follow_the_key_position` (Review Focus 3): keysym `ampersand` with code `KEY_1` → `Alt(1)`. Keysym `9` with code `KEY_9` → `Alt(9)`. `KEY_0` → `None`. Alt+Ctrl+1 → `None`.
  - Replace the line `Ctrl+Space: unbound`. It now gives `Some(Key::CtrlSpace)`.
  - Keep the existing Shift tolerance test for `n p u w` unchanged.
- [ ] **Step 2:** Run `cargo test -q -p alpheus-daemon keys` → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS, and `cargo test -q -p alpheus-daemon --test size_ceiling` → PASS (no line added to `surface.rs`).
- [ ] **Step 5:** Commit `feat(keys): Ctrl+K, Ctrl+C, Ctrl+Shift+C, Ctrl+Space, Ctrl+R and Alt+1…9`.

### Task 8: One list of actions for the card and Ctrl+K

**Files:**
- Create: `features/launcher/actions.rs`, `actions/tests.rs`, `model/files.rs`, `model/files/tests.rs`
- Modify:
  - `model.rs`: `Launcher` gains `action_list: Option<ActionList>` (`ActionList { source: Source, picked: usize }`).
  - `model/keys.rs`: `apply` first calls `self.apply_files(k)` (in `model/files.rs`), which returns `Some(Outcome)` when it took the key.
  - `view/panel/launcher.rs`: the card of `Source::File` and `Source::Symbol` fills `c.actions`
    from `row_actions`. The sheet shows the action list while it is open. The hints gain
    `(&["Ctrl", "K"], "Actions")` on file and symbol rows.
  - `view/panel/files.rs`: `fn action_sheet(l: &Launcher, list: &ActionList) -> Sheet<'_>`. There is one item per action, with its
    label, and its keys as the right note (`Trail::note`, e.g. `Ctrl ⏎`).

**Interfaces:**
- Produces in `actions.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum RowAction { Open, OpenFolder, CopyPath, CopyName, Preview, User(u8), SymbolCopy, SymbolCopyName, SymbolType }`
  - `pub struct ActionRow<'a> { pub action: RowAction, pub label: Cow<'a, str>, pub keys: &'static [&'static str] }`
  - `pub fn row_actions<'a>(l: &'a Launcher, source: Source) -> Vec<ActionRow<'a>>`. It is empty for
    every source but `File` and `Symbol`.
    - File, in order: `Open` `["⏎"]` and `Open folder` `["Ctrl", "⏎"]` (Open is hidden when `open`
      is empty); `Copy path` `["Ctrl", "C"]` and `Copy name` `["Ctrl", "Shift", "C"]` (both hidden
      when `copy` is empty); `Preview` `["Ctrl", "Space"]`; then each `[[file_actions]]` entry `n`,
      labelled with its name, with keys `["Alt", "1"]` … `["Alt", "9"]`.
    - Symbol: `Copy` `["⏎"]` (also `Ctrl+C`); `Copy name` `["Ctrl", "⏎"]`; `Type` `["Shift", "⏎"]`
      only when the `type` key is set. Copy and Copy name are hidden when `copy` is empty.
  - `pub fn key_action(k: Key, source: Source, l: &Launcher) -> Option<RowAction>`: the action the
    key runs on that row directly, read from the same list.
- Produces in `model/files.rs` (`impl Launcher`):
  - `pub fn run_action(&mut self, a: RowAction) -> Outcome`. On a missing file, `Open`,
    `OpenFolder` and `Preview` set the message `"the file is gone"` and give `Redraw`. The other
    file actions give `Activate(Activation::File { index, action })` (Task 9). `Preview` gives
    `self.toggle_preview()` (Task 14; until then it gives `Nothing`). The symbol actions give the
    activations the symbol picker already produces for Enter, Ctrl+Enter and Shift+Enter.
  - Keys, while the list is open: `Up`/`Down`/`CtrlP`/`CtrlN` pick (no wrap). `Enter` runs the
    picked action and closes the list. `Escape` or `CtrlK` close the list and keep the query. A
    row's own shortcut runs its action. Any other key gives `Nothing`, and a typed character does
    not reach the query. A refilter or a selection change closes the list.
  - Keys on a file or symbol row with the list closed: `CtrlK` opens the list (picked 0). The other
    shortcuts run their action. `Enter` and `CtrlEnter` on a file row are `Open` and `OpenFolder`.
    `CtrlK` on any other row gives `Nothing`.
  - `Delete` and `←` `→` keep their meaning on other rows.

- [ ] **Step 1: Write the failing tests:**
  - `the_list_equals_the_card`: for a file row, a folder row, a missing file, a symbol row with and
    without `type`, and with `copy = []`, `open = []`, the card's `(label, keys joined)` pairs equal
    `row_actions`'.
  - `file_actions_in_order_with_alt_keys`: two `[[file_actions]]` → labels end with `"Send to phone"`, `"Print"` and keys `Alt 1`, `Alt 2`.
  - `ctrl_k_opens_picks_runs_and_closes`: Ctrl+K, Down, Enter on a file row → `Activate(File { action: OpenFolder })`. Esc → list closed, query intact. Typing `x` while open → `Nothing`, query unchanged.
  - `keys_work_without_the_list`: Ctrl+C on a file row → `CopyPath`. Alt+1 → `User(0)`. Ctrl+C on a symbol row → the symbol's copy. Ctrl+K on an app row → `Nothing`.
  - `a_missing_file_says_it_is_gone`: Open, OpenFolder and Preview → message `the file is gone`, box open. Copy path still activates.
  - `the_footer_names_ctrl_k_on_file_and_symbol_rows_only`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. Keep each function under 60 lines. **Step 4:** Run `cargo test -q -p alpheus-daemon launcher` → PASS. Mutate: drop `Preview` from the card only, and see `the_list_equals_the_card` fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): the Ctrl+K action list of file and symbol rows`.

### Task 9: The file activations

**Files:**
- Modify: `model.rs` (`Activation::File { index: usize, action: FileAction }`), `run.rs` (argv
  builders and the `perform` arm), `run/files_tests.rs` (new; declared from `run.rs`), and
  `tests/guardrails.rs` (`every_launcher_activation_stays_on_the_allowlist` grows the file rows).

**Interfaces:**
- Produces:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum FileAction { Open, OpenFolder, CopyPath, CopyName, User(usize) }`
  - `pub fn user_argv(run: &[String], file: &RecentFile) -> Vec<String>`: `{path}` is the path,
    `{uri}` is `path_uri(path)` (Task 10), `{name}` is `name()`, `{dir}` is `parent()`. Each fills a
    whole element through `captures::tools::fill`.
  - `perform` on `Activation::File`:
    - `Open` → `launch(ctx, open ++ [path])` (in a scope).
    - `CopyPath` and `CopyName` → the `copy` program with the text on its stdin (the arm of `Activation::Copy`, factored).
    - `User(n)` → `launch(ctx, user_argv(..))`.
    - `OpenFolder` → until Task 10, the fallback alone: `launch(ctx, open ++ [parent])`. Task 10 replaces it with `Done::ShowFolder`.
    - All of them give `Done::Close` and never call `remember`.
- `Done` gains `ShowFolder(ShowItems)` in Task 10, not here.

- [ ] **Step 1: Write the failing tests** (`run/files_tests.rs`, `FakeExecutor`, stubs on a temp `$PATH`):
  - `open_runs_in_a_scope`: exact line `systemd-run --user --scope --quiet --collect -- xdg-open /home/user/Documents/report.pdf`.
  - `copy_goes_on_stdin_never_argv`: `fake.inputs()` == `[("wl-copy", b"/home/user/Documents/report.pdf")]`. No call line holds the path.
  - `a_user_action_gets_one_argument`: `{path}` = `/tmp/x; rm -rf ~` → the call's argv has it as
    one element. Checked through the fake's recorded argv vector, not its joined line.
  - `files_never_enter_launcher_history`: temp `history_path`, then Open, Copy path and a user action →
    the file holds no line containing `/`, and no line other than the existing `sym:` and app ids.
  - Guardrail: the allowlist reaches Open (scoped and detached), a user action, and Copy on stdin.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon launcher::run` and `--test guardrails` → PASS. Mutate: pass the path in argv for Copy, and see `copy_goes_on_stdin_never_argv` fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): open, copy and the user's actions on a file row`.

---

## Lot 4: Open folder, query history

### Task 10: Open folder through `ShowItems`

**Files:**
- Move first, in its own commit: `launcher_outcome` and `launcher_outcome_inner` go from
  `surface.rs` to a new `features/launcher/activate.rs` (`impl App`, the same two methods, so
  `APP_METHODS` is unchanged). Lower `surface.rs`'s entry in `tests/size_ceiling.rs`, and rename the
  path in `tests/ratchets.rs`'s long-function list if the inner function is listed there. Commit
  `refactor(launcher): move the outcome glue out of surface.rs`.
- Create: `files/show.rs`, `files/show/tests.rs`
- Modify: `run.rs` (`Done::ShowFolder`), `activate.rs` (the arm: close the box, then `files::show::start(self, items)`), and
  `launcher/tools/app.rs`: `ToolsApp` gains `pub(crate) show: Option<ShowRun>`. This is the
  launcher's glue that outlives the box: it already replays built-ins after a close. It is not a new
  `App` field. Modify also `tests/guardrails.rs`: `nothing_resident_while_the_launcher_is_closed`
  gains `("features/launcher/files/show.rs", "Generic::new", 1)` with the reason "Open folder's
  `gdbus` pidfd: only until that `gdbus` ends (2 s timeout), removed with its answer".

**Interfaces:**
- Produces in `show.rs`:
  - `pub fn path_uri(path: &str) -> String`: `file://` plus the path, with every byte percent-encoded
    except `A-Z a-z 0-9 - . _ ~ /`. So the result never holds a quote, a space or `%` unencoded.
  - `pub struct ShowItems { pub gdbus: Vec<String>, pub fallback: Option<Vec<String>> }`. `gdbus` is
    exactly `["gdbus", "call", "--session", "--dest", "org.freedesktop.FileManager1", "--object-path",
    "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems",
    "['<path_uri>']", "", "--timeout", "2"]`. `fallback` is `open ++ [parent]` wrapped by
    `wrap(spawner, …)`, or `None` when `open` is empty. A folder row shows its own URI (selected in
    its parent), and its fallback opens the parent.
  - `pub fn show_items(file: &RecentFile, config: &LauncherConfig, spawner: Spawner) -> ShowItems`
  - `pub struct ShowRun { child: Box<dyn Watched>, watch: Option<RegistrationToken>, fallback: Option<Vec<String>> }`
  - `pub(crate) fn start(app: &mut App, items: ShowItems)`. A run still pending is dropped first
    (its watch removed, its child killed). `exec.spawn_watched("gdbus", …, None)`, then the pidfd is
    inserted with `Generic::new(fd, READ, Level)`, whose callback calls `ended(app)`. A spawn error,
    or no `exit_fd`, runs the fallback at once.
  - `fn ended(app: &mut App) -> PostAction`. `try_exit()` with `Some(Some(0))` is done. Any other
    end runs the fallback through `exec.spawn`; a failure logs
    `"launcher files: folder fallback failed"`. The answer is `PostAction::Remove`.
  - In `perform`: when `gdbus` is not on `ctx.path_dirs`, the fallback is launched at once (`Done::Close`). With `open` empty too, the result is `Err("gdbus: program not found")`.
- The builder reads `gdbus`'s source or man page to confirm that it exits non-zero on
  `ServiceUnknown` and on its own timeout. They write what they find in the `show.rs` header and in
  `docs/decisions.md` (Task 16).

- [ ] **Step 1: Write the failing tests** (`show/tests.rs`, `FakeExecutor` with `watch_ok("gdbus", …)`, the child ended with `FakeChild::end`):
  - `show_items_uri_is_reencoded_and_holds_no_quote` (Review Focus 1): the path
    `/home/user/it's a #1 100%/Été.txt` → `"['file:///home/user/it%27s%20a%20%231%20100%25/%C3%89t%C3%A9.txt']"`.
  - `the_exact_gdbus_line`: the fake's `children()[0].line()`.
  - `exit_0_runs_no_fallback`; `exit_1_runs_the_fallback`: `xdg-open /home/user/Documents` (scoped). A signal end (`None`) also runs it.
  - `no_gdbus_on_path_opens_the_parent_at_once`: no watched child, one spawn.
  - `a_second_open_folder_replaces_the_first`: the first child is `killed()`.
  - Guardrail: the resident row, and the allowlist reaching the `gdbus` line and the fallback.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon launcher` and `--test guardrails --test ratchets --test size_ceiling` → PASS. Mutate: fall back on exit 0 too, and see `exit_0_runs_no_fallback` fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): Open folder shows the file in the file manager`.

### Task 11: The query history, pure

**Files:**
- Create: `features/launcher/queries.rs`, `queries/tests.rs`

**Interfaces:**
- Produces:
  - `pub const FILE_NAME: &str = "launcher-queries"; pub const QUERY_MAX: usize = 256;`
  - `pub struct Queries { rows: Vec<String>, limit: usize }`
  - `impl Queries { pub fn load(path: &Path, limit: usize) -> Queries; pub fn rows(&self) -> &[String]; pub fn record(&mut self, q: &str); pub fn forget(&mut self, q: &str); pub fn save(&self, path: &Path) -> io::Result<()> }`.
    `load` returns empty when `limit == 0`, without opening the file. It reads at most
    `limit × (QUERY_MAX + 1)` bytes and skips lines over `QUERY_MAX` or holding a control character.
    `record` puts the query on top, removes an older copy and drops the oldest past `limit`. `save`
    follows `History::save` (directory 0700, temporary file 0600, rename, stale temporaries
    removed). With `limit == 0` it is `Ok(())` and touches nothing.
  - `pub fn keeps(query: &str, mode: Mode, by_prefix: bool, origin: Origin, source: Option<Source>, activation: &Activation, prefixed: bool) -> bool`.
    True only when all hold: `origin == Apps`; `mode` is one of All, Apps, Windows, Commands, Files;
    not `by_prefix`; not `prefixed`; the query is not empty, does not start with a space, and is at
    most `QUERY_MAX` bytes; the activation is not `Shell`, `Choose`, `Clip` or `Tool`; and the
    selected row's `source` is not `Source::Calc`. The source is read, not the activation, because
    the calculator and a symbol both copy through `Activation::Copy`. (The calculator rule is
    settled here: the spec excludes the calculator's mode, and its row in All is excluded the same
    way.)

- [ ] **Step 1: Write the failing tests:**
  - `keeps_table`: one row per rule of the spec, kept and never kept: `"firefox"` in All on an App → true; `" firefox"`; `"?cats"` (prefixed); Commands mode entered by `>` (`by_prefix`); a `Shell` activation; a 257-byte query; `Origin::Other` (dmenu, script, `--password`); a `Tool`; a Files-mode query → true.
  - `record_dedupes_and_bounds`: limit 3, record a b c a d → `[d, a, c]`.
  - `off_creates_no_file`: limit 0, then `record` and `save` in a temp `XDG_STATE_HOME` → the directory stays empty.
  - `saved_0600_and_atomic`: the mode is 0600, and no `.tmp-` file is left.
  - `load_skips_long_and_control_lines`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate: drop the `by_prefix` condition, and see `keeps_table` fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): the opt-in query history, load, keep rules and atomic save`.

### Task 12: Ctrl+R and the record at activation

**Files:**
- Modify:
  - `model.rs`: `Launcher` gains `pub queries_path: Option<PathBuf>`, set in `launcher_open_apps`
    only when `query_history > 0` (`$XDG_STATE_HOME/alpheus/launcher-queries`, next to
    `history_path_for`). It also gains `recall: Option<Recall>` (`Recall { rows: Vec<String>, back: Mode, query_before: String }`).
  - `model/files.rs`: the Ctrl+R keys.
  - `model.rs` `Outcome` gains `Recall` (load the rows) and `ForgetQuery(String)`.
  - `activate.rs`: the arms. `Recall` → `Queries::load` then `model.open_recall(rows)`.
    `ForgetQuery(q)` → load, `forget`, `save`. A save error logs `"launcher queries: unwritable"`.
  - `run.rs` `perform`: after a successful activation, when `keeps(...)` holds and
    `l.queries_path` is `Some`, load, `record` and save, at the place `remember` runs (the same
    error word). This covers Enter, Ctrl+Enter, a shortcut and the action list, since all of them go
    through `perform`.
  - `view/panel/files.rs`: the "Recent searches" sheet. Its title is the crumb, its rows are the
    filtered queries, and its footer is `⏎ Use`, `Del Forget`, `Esc Back`.

**Interfaces:**
- Produces (`impl Launcher`): `pub fn open_recall(&mut self, rows: Vec<String>)`. Keys while
  recalling: typing filters (case-insensitive substring). `Enter` puts the row into `query`, goes
  back to `back` and refilters, and runs nothing. `Delete` gives `ForgetQuery(row)` and drops the row.
  `Escape` or `CtrlR` go back and restore `query_before`. `CtrlR` with `queries_path == None` sets
  the message `"search history is off"`.

- [ ] **Step 1: Write the failing tests:**
  - `ctrl_r_off_says_so`.
  - `ctrl_r_fill_delete_back`: rows `[firefox, report]`, then type `rep`, Enter → query `report`, mode back to All, no activation. Delete gives `ForgetQuery("report")`. Esc restores the earlier query.
  - `an_acted_query_is_recorded_and_an_esc_closed_one_is_not` (`run/files_tests.rs`, temp `XDG_STATE_HOME`): type `fire`, Enter on an app → the file holds `fire`. A new open, type `secret`, Esc → the file is unchanged.
  - `dmenu_and_password_queries_never_reach_disk`.
  - `launcher_history_still_holds_ids_only`: after file and app activations, no `launcher-history` line holds a `/`, apart from the ids the earlier features already write.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-daemon launcher` and `--test guardrails` → PASS. Mutate: record on Esc, and see the test fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): Ctrl+R recalls the searches that led somewhere`.

---

## Lot 5: Quick Look

### Task 13: MD5

**Files:**
- Create: `files/md5.rs`, `files/md5/tests.rs`

**Interfaces:**
- Produces: `pub fn md5(bytes: &[u8]) -> [u8; 16]` and `pub fn hex(d: &[u8; 16]) -> String` (lowercase).
  It follows RFC 1321 (the 64 sine constants, the four rounds, little-endian length padding), uses
  no `unsafe`, and does wrapping additions.

- [ ] **Step 1: Write the failing test** `rfc1321_vectors`: the seven vectors of RFC 1321 §A.5 (`""` → `d41d8cd98f00b204e9800998ecf8427e` … the 80-digit string → `57edf4a22be3c955ac49da2e2107b67a`). Add `a_thumbnail_name`: `hex(md5(b"file:///home/user/a%20b.png")) == "8636bc335304df3227efbc80fd88d481"` (computed with `md5sum`).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate one constant and see the test fail. Restore. Add `files/md5.rs` to the pure-parts guardrail of Task 3.
- [ ] **Step 5:** Commit `feat(launcher): MD5 for thumbnail names`.

### Task 14: The preview, loaded and toggled

**Files:**
- Create: `files/preview.rs`, `files/preview/tests.rs`
- Modify:
  - `model.rs`: `Launcher` gains `preview: Option<PreviewState>`. `PreviewState { on: bool, loaded: Option<(String, PreviewContent)> }` is keyed by path. It is dropped on its toggle and with the box.
  - `model/files.rs`: `Ctrl+Space`, `Escape` while it is on.
  - `activate.rs`: after every outcome, `files::preview::sync(open)`. It loads when the model asks.

**Interfaces:**
- Produces in `preview.rs`:
  - `pub const MAX_THUMB_FILE: u64 = 2 * 1024 * 1024; pub const MAX_SIDE: u32 = 512; pub const MAX_DECODED: usize = 1024 * 1024; pub const TEXT_HEAD: usize = 4096;`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Thumb { pub width: u32, pub height: u32, pub rgba: Vec<u8> }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum PreviewContent { Thumb(Thumb), Text(String), Nothing }`
  - `pub struct PreviewEnv { pub cache_home: PathBuf }` with `from_env(var)`: `$XDG_CACHE_HOME`, or `$HOME/.cache`.
  - `pub fn load(file: &RecentFile, env: &PreviewEnv) -> PreviewContent`. In order:
    1. `large/<hex(md5(href))>.png`, then `normal/`, each through `decode_thumb`.
    2. A local, not missing, non-folder file whose MIME type is `text/*`, `application/json`,
       `application/xml`, `application/x-shellscript`, `application/toml` or `application/x-toml`:
       its first `TEXT_HEAD` bytes. These are refused when they hold a NUL, or when they are not
       UTF-8 up to the last whole character (`Utf8Error::error_len() == None` keeps `valid_up_to`).
       Tabs become 4 spaces.
    3. Otherwise `Nothing`.
  - `fn decode_thumb(path: &Path, file_mtime: Option<i64>) -> Option<Thumb>`. The file is at most
    `MAX_THUMB_FILE` bytes. It is decoded with `png::Decoder::new_with_limits(…, Limits { bytes: MAX_DECODED })`.
    After `read_info`, the header must be at most `MAX_SIDE` on each side, checked before `next_frame`'s buffer is allocated. Then
    `Thumb::MTime` is read from the text chunks: it must be present and equal `file_mtime`, and a
    remote file (`facts == None`) skips the comparison. **(Settled: a missing `Thumb::MTime` is
    refused, since the freedesktop spec requires it.)** The output is RGBA8, gray and palette expanded.
  - `pub fn sync(model: &mut Launcher, env: &PreviewEnv)`: when `model.preview_wants()` names a file
    whose path differs from the loaded one, it calls `load` and `set_preview`. It also logs and
    measures nothing.
- Produces (`impl Launcher`): `pub fn toggle_preview(&mut self) -> Outcome`, `pub fn preview_wants(&self) -> Option<usize>`,
  `pub fn set_preview(&mut self, path: String, c: PreviewContent)`, `pub fn preview(&self) -> Option<&PreviewContent>`.
  While the preview is on, it follows the selection. A row that is not a file shows the card.

- [ ] **Step 1: Write the failing tests** (`preview/tests.rs`, temp `XDG_CACHE_HOME`, synthetic PNGs written by the `png` encoder in the test):
  - `large_before_normal`: both present → the 256 px one.
  - `the_hash_of_the_href_as_written`: href `file:///home/user/a%20b.png` → the thumbnail at that hash is found.
  - `stale_and_unmarked_are_refused`: an `MTime` differing from `facts.mtime` → `Nothing`. No `MTime` → `Nothing`.
  - `a_1024_px_thumbnail_is_refused_before_allocation`: `Nothing`. The header-only file holds no IDAT, so the refusal is proven to come from the header.
  - `text_head_table`: UTF-8 text → `Text`. A NUL → `Nothing`. Invalid UTF-8 in the middle → `Nothing`. A head cut inside `é` → `Text` without it. A remote text file → `Nothing`. A folder → `Nothing`.
  - `ctrl_space_toggles_and_follows`: on, Down to another file → `preview_wants()` names it. Down to an app → the card. Esc → off, and the box stays open.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate: compare the mtime with `!=` inverted, and see `stale_and_unmarked_are_refused` fail. Restore.
- [ ] **Step 5:** Commit `feat(launcher): Quick Look loads an existing thumbnail or a text head`.

### Task 15: The preview pane, drawn

**Files:**
- Move first, in its own commit: `launcher_draw` goes from `surface.rs` to a new
  `features/launcher/draw.rs`, unchanged. Lower `surface.rs` in `tests/size_ceiling.rs`. Commit
  `refactor(launcher): move the box's draw out of surface.rs`.
- Modify:
  - `crates/alpheus-paint/src/pixels.rs`: `blit_scaled`.
  - `view/panel/files.rs`: `fn preview_card(l, file) -> Card`. The title is the file name. A
    `Text` content gives its lines in `Style::NORMAL`, as many as fit. `Nothing` gives
    `no preview` and the facts. A `Thumb` gives the title only and leaves the pane's rows blank.
    Also `pub fn preview_cells(l: &Launcher, b: &BoxLayout) -> Option<(u16, u16, u16, u16)>`, the
    pane's cells under the title.
  - `draw.rs`: after `paint_boxed`, when `model.preview()` is a `Thumb`, it converts `preview_cells`
    to pixels (`cell_edge` and `row_height`) and calls `blit_scaled`.

**Interfaces:**
- Produces: `pub fn blit_scaled(px: &mut [u8], width: u32, height: u32, area: (u32, u32, u32, u32), src: (u32, u32, &[u8]), under: Rgb)`.
  The image is scaled to fit `area` with its aspect kept, never up, and centred. A box filter
  averages each destination pixel's source rectangle; that is the builder's call from the spec, and
  they say so in the commit body. The alpha is blended over `under`. It writes nothing outside
  `area` and the buffer, and it panics on no input (a short `src` draws nothing).

- [ ] **Step 1: Write the failing tests:**
  - `alpheus-paint` `blit_scales_down_never_up`: a 4×4 red source into a 2×2 area → 4 red pixels. Into an 8×8 area → a 4×4 centred block, with the border untouched.
  - `blit_blends_alpha_and_clips`: a half-transparent pixel over `under`. An area past the buffer's edge writes nothing out of bounds.
  - `blit_refuses_a_short_source`.
  - `view/panel/files/tests.rs`: `a_text_preview_snapshot` and `a_thumbnail_preview_snapshot` (the grid part). A pixel test `the_thumbnail_lands_in_the_pane`: render the box with a synthetic 2×2 thumbnail, then read the pixel at the pane's centre.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -q -p alpheus-paint` and `-p alpheus-daemon launcher`, plus `--test size_ceiling --test ratchets` → PASS. Review every `.snap`.
- [ ] **Step 5:** Commit `feat(launcher): the Quick Look pane, a scaled thumbnail or a text head`.

---

## Lot 6: docs, guardrails, measurements

### Task 16: Docs

**Files:**
- Modify:
  - `docs/features/launcher.md`: what it does (recent files, the Files mode and `~`, the action list, the query history, Quick Look); the keys table (`Ctrl+K`, `Ctrl+C`, `Ctrl+Shift+C`, `Ctrl+Space`, `Ctrl+R`, `Alt+1…9`, and what `Enter` and `Ctrl+Enter` mean on a file row); configuration; how it is built; the rules its tests enforce; cost. Also a note that `{name}` may start with `-`, so a user action should put `--` before it when its program reads options.
  - `docs/configuration.md`: `recent_files`, `query_history`, `prefixes.files`, `[[file_actions]]`, checked against `config/files.rs`.
  - `docs/ARCHITECTURE.md`: the launcher's description, its row in "Where each feature stands", the resident table (the `gdbus` pidfd), and the scan thread's row (it now reads the xbel).
  - `docs/decisions.md`: "Recent files are read at each open, never indexed" and "The query history is opt-in and kept apart from the frecency", with what `gdbus` does on `ServiceUnknown` and timeout (Task 10).
  - `CHANGELOG.md` under *Unreleased*. `docs/cli.md`: unchanged.
- [ ] **Step 1:** Write the docs. Every key and default must match `config/files.rs`. **Step 2:** `RUSTDOCFLAGS="-D warnings" nix develop -c cargo doc --workspace --no-deps --document-private-items` → clean.
- [ ] **Step 3:** Commit `docs(launcher): recent files, actions, query history and Quick Look`.

### Task 17: Memory tests and measurements

**Files:**
- Create: `crates/alpheus-daemon/tests/memory/launcher_files.rs` (declared in `tests/memory.rs`), and its fixtures, written at run time: a synthetic 500-entry xbel (`/home/user/Documents/report-<n>.pdf`) in a temp `XDG_DATA_HOME`, and a 256 px thumbnail in a temp `XDG_CACHE_HOME` for `report-1.pdf`'s href.
- Modify: `docs/measurements.md` (a section "Launcher files (2026-12-…)") and the module list in "How to run".

- [ ] **Step 1:** Write `launcher_files_pss_open_and_closed`. It types `~report` and measures open over closed, then closed again over the warm-up. Write `launcher_preview_pss_open_and_closed`: the preview shown, then closed. Make `launcher_open_latency_under_20ms` and `launcher_open_close_cycles_no_growth` run with the xbel present (one parameter of the existing helper, not a copy of the test). `at_rest_no_wakeups_after_launcher_files` covers a few file opens, an Open folder (with `gdbus` a stub that exits 1 in the harness's `$PATH`) and a preview.
- [ ] **Step 2:** On pc-simu, in a remote worktree (never the main checkout there), build `main` and the branch in separate target directories. Run each test three times back to back, at `nice -n 19` under `flock -o /tmp/alpheus-memory.lock`:
  `nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1 --exact <path>`.
  The tests are `startup_tray::startup_pss_per_source` and `startup_tray::pss_under_budget_and_stable`
  (both must equal `main`), the four above, and `startup_tray::launcher_open_latency_under_20ms`.
  Record the deltas only. A test that fails once is rerun alone three times; only a repeated failure counts.
- [ ] **Step 3:** Measure the thumbnail decode on the X230t (release binary built on pc-simu, `docs/measurements.md` "X230t factor"). Over 5 ms, move the decode to a short-lived thread is out of scope here: stop and ask the owner.
- [ ] **Step 4:** Run the full set: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and the headless suite (`--test headless_session -- --include-ignored`, `nice -n 19`). All must be green. Then check with `pgrep` that nothing of yours remains.
- [ ] **Step 5:** Commit `test(launcher): the files and preview memory figures`.

---

## Settled in this plan (the spec left them open)

- `prefixes.files` defaults and clashes like `prefixes.tools` (Task 1).
- Non-UTF-8 paths are dropped (Task 2).
- `Alt+n` goes by key position (Task 7).
- The ShowItems URI is re-encoded from the path, never the href (Task 10).
- `ShowRun` lives on `ToolsApp`, the launcher's after-close glue, because it must outlive the box
  and no `App` field may be added (Task 10).
- A calculator copy and a Tools row keep no query (Task 11).
- A thumbnail without `Thumb::MTime` is refused (Task 14).
- New loop-side glue is written as free functions, so that `APP_METHODS` does not rise.

## Progress notes

Task 0, checked against `main` at acf4dfd1 (the symbol picker, the notepad's tabs and the network
extras have landed). Names and paths that differ from the plan, adapted without changing behaviour:

- Module files are `foo.rs` beside a `foo/` folder, never `foo/mod.rs` (the launcher's own layout). So
  `files/mod.rs` is `features/launcher/files.rs`, and `config/files.rs` is declared from
  `config.rs` (`mod files;`), which is where `Raw`, `LauncherConfig` and `from_text` live (there is no
  `config/mod.rs`). Tests stay in `x/tests.rs`.
- `Prefixes` and `check_prefixes` live in `config/prefixes.rs`; the `files` prefix is added there.
- The launcher guardrails sit in `crates/alpheus-daemon/tests/guardrails_launcher.rs` (the prefix one
  is `the_launcher_prefixes_have_no_panicking_path_and_log_nothing`, with `assert_listed`,
  `production_code`, `panicking_index` from `tests/support/`), not in `guardrails.rs` (at its
  ceiling). The two new files guardrails go there. `log_statements` is not shared in `support/`: it is
  private to each guardrail file (`guardrails_auto.rs`, `guardrails_network.rs`), so the launcher file
  gets its own copy of the same scanner.
- The symbol picker's names for Task 8: the key's field is `LauncherConfig::type_argv` (TOML key
  `type`), the typing activation is `Activation::Type { text, record }` (performed as `Done::Type`),
  the table side is `features/launcher/symbols.rs` (`symbols::rows`, `line`, `shown`, `Row`), the keys
  are `Key::ShiftEnter` (`keys.rs`), `Source::Symbol`, `Prefix::Symbol`.
- Owner's answers (spec, last sections) override: recent files only, on by default
  (`recent_files = 500`, `0` turns them off), read only when the launcher opens.


Lot 2, after the review of Lots 0-1 (changes the later tasks must follow):

- The recent files are not in `Catalog`. The scan thread delivers them as their own mail,
  `Mail::Files(generation, files)`, after the catalog and after the sources (the files are read last), so the app list never
  waits on the xbel or a `stat`. The model holds them in `Launcher.recent: Option<Vec<RecentFile>>`
  (`None` while scanning), set by `set_recent`; `Source::File(i)` indexes into it, and every later
  task that reads `catalog.files` reads `recent` instead. `ScanEnv.recent` stays; `spawn_scan` and
  `spawn_with` take a third closure for the files. The glue (`start_scan`, `launcher_scan_mail`,
  `launcher_files`) is in `features/launcher/host/scan_mail.rs`, free functions, no new `App` method.
- `Stat` has a third case, `Unknown` (neither missing nor given facts). A mount table that cannot be
  read, or was cut at 8 MiB, holds every entry as remote. A path is resolved link by link before any
  `stat`, each component checked against the mount table first.
- The file row and card are `view/panel/files.rs` (`file_item`, `file_card`, `parent_line`,
  `size_text`); `Launcher.home` is `$HOME`, set in `apps_open_model`. The grid already cleans control
  and bidi characters of every text it writes, so a file name needs no sanitiser of its own.
- Files in All is `files/rank.rs` (`word_prefix_match`, `mix_into_all`), called from
  `rows_around_the_ranking` in `model/rank.rs`.

Lot 3 review, left for Task 16 (docs): a `{name}` or `{path}` argument of a user file action can begin
with `-` (a file called `-rf`), so `docs/features/launcher.md` tells users whose program takes options
to put `--` before the placeholders. Lot 4: the query history reads and writes through `state_file`
(`.launcher-queries.<pid>` temporary, not the `History::save` name), and the Recall sheet keeps the
launcher's own query untouched under it (no `back`/`query_before` fields: Esc just drops the sheet).

Lot 5 fix round, left for Task 16 (docs): turning `query_history` back to 0 does not delete the file.
With the key at 0 the file is never opened, read or written, so the old `launcher-queries` stays on
disk unread; the docs (`docs/features/launcher.md`, `docs/configuration.md`) say so and tell the user
to remove `$XDG_STATE_HOME/alpheus/launcher-queries` by hand to forget it. A query starting with any
launcher prefix (built in or configured, on or off) is never recorded, and a history file that exists
but cannot be read is left alone, never replaced by one row.
