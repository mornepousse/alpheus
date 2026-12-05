# Configuration wiki Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository execution goes by batch (`AGENTS.md`, "Token economy"): one `alpheus-implementer` per batch, one `alpheus-reviewer` per batch.

**Goal:** Recipe pages for newcomers in `docs/wiki/`, every TOML block proved to load by the real loaders in `cargo test`, published to the GitHub Wiki by a workflow on `main`.

**Architecture:** Pages hold their TOML blocks; each block is also an example file in `docs/wiki/examples/`. One integration test of `alpheus-daemon` loads every example with the loader its second extension names, checks that every `toml` block of a page is exactly one example file and every example appears in a page, and that the pages' links resolve. A workflow runs that test, then copies the pages (not `examples/`) into `alpheus.wiki.git` and pushes.

**Tech Stack:** Rust integration test (std only, no new dependency), Markdown (GitHub Wiki conventions), GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-04-config-wiki-design.md`

**Branch / worktree:** `docs/config-wiki` in `.worktrees/config-wiki`.

## Global Constraints

- Everything is English; tone of `docs/STYLE.md`: plain, factual, no marketing, no restating the README.
- No new dependency (the test uses the crates' own loaders and `std`).
- No private data in examples: no real SSIDs, device names, profile names; only generic, well-known program names (`foot`, `wiremix`, `nmtui`, `matugen`, `firefox`…).
- `docs/configuration.md` is not changed (at most a link to the wiki; this plan adds none).
- No exhaustive key tables on the wiki: every page links to the matching section of `configuration.md` for the full list.
- Links into the main repository are absolute: `https://github.com/mornepousse/alpheus/blob/main/docs/<file>`. Links between wiki pages use the page name (`[Theme](Theme)`).
- Only fences opened with exactly ```` ```toml ```` are paired and tested; shell and compositor snippets go in other fences (`sh`, `text`…), short.
- File names: GitHub Wiki conventions (`Home.md`, `_Sidebar.md`, hyphens for spaces); examples `<recipe>-<variant>.<file>.toml`, `<file>` one of `bar`, `launcher`, `theme`, `config`.
- No `displays.toml` example (builder's call settled here: the Displays tab writes it).
- Workflow: pinned action versions identical to `ci.yml`/`pages.yml`, `persist-credentials: false` on the main checkout, `concurrency` with `cancel-in-progress: false`.
- Commits: `type(scope): …`, one task per commit, attribution trailers of the session.

## Review Focus

1. **A TOML block that escapes pairing by its fence tag** (```` ```TOML ````, ```` ```toml  ```` with trailing spaces, ```` ```toml title ````): a reader still copies it, so it must still be checked. → Task 2's `fence_tags_are_exact` fails on any fence whose tag, lower-cased and trimmed, starts with `toml` but is not exactly `toml`.
2. **A link to a wiki page that does not exist** (a renamed page, a typo in `_Sidebar.md`): the newcomer lands on GitHub's "create this page" screen. → Task 3's `wiki_links_resolve`.
3. **A link into the repository to a moved or misspelled file** (`docs/compositor.md`): a 404 from the wiki. → same test, `https://github.com/mornepousse/alpheus/blob/main/` links must name an existing file.
4. **A stray file in `examples/`** (`notes.md`, a subdirectory, `foo.toml` with no second extension): silently skipped means silently untested. → Task 1's walk fails on anything that is not a regular `*.<known>.toml` file.
5. **A launcher example the loader accepts but trims** (more rows than a bound, cut with a note in `LauncherConfig::notes`): `load` returns `None`, yet the user does not get what they copied. → Task 1 asserts `notes.is_empty()` for launcher examples, via `from_text`.

---

## File structure

```
crates/alpheus-daemon/tests/wiki.rs     # the whole check: examples load, pages ↔ examples, links
docs/wiki/
  Home.md  _Sidebar.md  Getting-started.md  Choosing-modules.md  Theme.md
  Plugging-in-your-tools.md  Notifications.md  Launcher.md  Your-compositor.md
  Power-menu-and-hooks.md
  examples/<recipe>-<variant>.<file>.toml
.github/workflows/wiki.yml
README.md, site/index.html              # one line each pointing at the wiki
```

One test file: the three checks share the walk of `docs/wiki/` (`env!("CARGO_MANIFEST_DIR")/../../docs/wiki`; the flake's `src = ./.` keeps `docs/` in the build).

## Shape of every recipe page (Tasks 3–10)

Situation in one or two sentences; the example(s), each a ```` ```toml ```` block whose first line is a comment naming the file it goes in (`# ~/.config/alpheus/bar.toml`); how to apply it (restart `alpheus-demon` / nothing for the theme / next launcher open / restart the control center); "If it does not work" (where the warning goes, the one-typo trap for strict files); "Reference:" link to the `configuration.md` section. Each page task ends with: write the example files, write the page with the blocks copied byte for byte, run `cargo test -q -p alpheus-daemon --test wiki` (PASS), commit page + examples together.

The keys of each recipe are in `docs/configuration.md` (sections given per task). Pick values that exercise the situation; the test decides whether they load.

---

- [x] Lot 1 : the check and the first page (Tasks 1–3)

### Task 1: Examples load with their loader

**Files:**
- Create: `crates/alpheus-daemon/tests/wiki.rs`
- Create: `docs/wiki/examples/getting-started-first.bar.toml` (a few commented top-level keys, e.g. `height`, `[clock]`; full content is Task 3's to settle, this one only has to load)

**Interfaces:**
- Produces (private to `wiki.rs`, used by Tasks 2–3):
  - `fn wiki_dir() -> PathBuf`
  - `fn examples() -> Vec<(String /* file name */, String /* content */)>` — sorted by name; panics on a non-regular file, a subdirectory, or a name not matching `*.{bar,launcher,theme,config}.toml`.
  - `fn second_extension(name: &str) -> &str` — `"minimal-bar.bar.toml"` → `"bar"`.
  - `fn warnings_of(kind: &str, path: &Path) -> Result<Vec<String>, String>` — `Err` for an unknown kind.
- Consumes: `alpheus_daemon::config::BarConfig::load`, `alpheus_daemon::launcher::config::LauncherConfig::{load, from_text}` (and its `notes`), `alpheus_common::theme::settings::parse_settings`, `alpheus_common::config::Config::load`.

- [x] **Step 1: Write the failing tests**

```rust
#[test]
fn every_example_loads_without_a_warning() {
    let list = examples();
    assert!(!list.is_empty(), "docs/wiki/examples/ holds no example");
    for (name, _) in &list {
        let kind = second_extension(name);            // "bar", "launcher", …
        let w = warnings_of(kind, &wiki_dir().join("examples").join(name)).unwrap();
        assert!(w.is_empty(), "{name}: {w:?}");
    }
}

#[test]
fn an_unknown_second_extension_is_refused() {
    assert!(warnings_of("displays", Path::new("x")).is_err());
    assert!(warnings_of("toml", Path::new("x")).is_err());
}
```

`warnings_of`: `bar` → `BarConfig::load(p).1` into a Vec; `launcher` → `load(p).1` plus, when the file parses, `from_text(&text).notes`; `theme` → `parse_settings(&read(p)).1`; `config` → `Config::load(p).1`.

- [x] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-daemon --test wiki` — FAIL (no `wiki.rs` functions / no examples dir).
- [x] **Step 3: Implement** the helpers above and the example file.
- [x] **Step 4: Run** the same command — PASS.
- [x] **Step 5: Prove it bites** (not committed): rename a key in the example (`height` → `heigth`) → FAIL naming the file; add `docs/wiki/examples/stray.toml` → panic naming it; empty the directory → "holds no example". Restore.
- [x] **Step 6: Commit** `test(wiki): load every wiki example with its configuration loader`.

### Task 2: Pages and examples stay paired

**Files:**
- Modify: `crates/alpheus-daemon/tests/wiki.rs`
- Create: `docs/wiki/Getting-started.md` (stub: a title and the Task 1 example in a ```` ```toml ```` block; Task 3 writes the page)

**Interfaces:**
- Produces: `fn pages() -> Vec<(String /* page file */, String /* text */)>` (the `*.md` of `docs/wiki/`, sorted); `fn toml_blocks(text: &str) -> Vec<String>` (contents of fences opened by a line that is exactly ```` ```toml ````, up to the closing ```` ``` ```` line, each ending with `\n`).
- Consumes: `examples()`, `wiki_dir()` from Task 1.

- [x] **Step 1: Write the failing tests**

```rust
#[test]
fn every_toml_block_is_an_example_and_every_example_is_shown() {
    // block ↔ file by exact content (examples' trailing newline normalised to one).
    // Failure names the page and the first line of an orphan block, or the unshown example file.
}

#[test]
fn fence_tags_are_exact() {
    // any fence opener whose tag, trimmed and lower-cased, starts with "toml" must be exactly "toml".
}

#[test]
fn toml_blocks_reads_only_toml_fences() {
    let t = "a\n```toml\nx = 1\n```\n```sh\ny\n```\n```toml\n[s]\nk = 2\n```\n";
    assert_eq!(toml_blocks(t), vec!["x = 1\n".to_string(), "[s]\nk = 2\n".to_string()]);
}
```

- [x] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-daemon --test wiki` — FAIL.
- [x] **Step 3: Implement** `pages`, `toml_blocks` and the two checks; write the stub page.
- [x] **Step 4: Run** — PASS.
- [x] **Step 5: Prove it bites:** change one character of the page's block → orphan-block failure; add a second example shown nowhere → unshown-example failure; retag a fence ```` ```TOML ```` → `fence_tags_are_exact` fails. Restore.
- [x] **Step 6: Commit** `test(wiki): pair every TOML block of the wiki with a tested example`.

### Task 3: Home, sidebar, Getting started, and the links check

**Files:**
- Create: `docs/wiki/Home.md`, `docs/wiki/_Sidebar.md`
- Modify: `docs/wiki/Getting-started.md`, `docs/wiki/examples/getting-started-first.bar.toml`
- Modify: `crates/alpheus-daemon/tests/wiki.rs`

**Interfaces:** Produces `#[test] fn wiki_links_resolve()`; consumes `pages()`, `wiki_dir()`.

- [x] **Step 1: Write the failing test** `wiki_links_resolve`: for every Markdown link `](target)` in every page — skip `#…` anchors and `http(s)://` targets outside the repository; a target starting `https://github.com/mornepousse/alpheus/blob/main/` must name an existing file of the repository (path up to any `#`); any other target must be an existing page (`<target without #…>.md` in `docs/wiki/`). Plus a unit test of the link extractor on `"[a](Theme) [b](https://x.org) [c](Home#top)"` → `["Theme", "https://x.org", "Home#top"]`.
- [x] **Step 2: Run** — FAIL (the link extractor does not exist yet). Implement it and `wiki_links_resolve`; run — PASS. `Home.md` and `_Sidebar.md` (next steps) list only the pages that exist at this point (Getting started); later tasks add their line.
- [x] **Step 3: Write `Home.md`:** what the wiki is (recipes by use case; `configuration.md` stays the reference, absolute link), the recipe list, and the notice: "This wiki is published from `docs/wiki/` in the repository; an edit made here is overwritten at the next publication. Edit the files there." with the absolute link to `https://github.com/mornepousse/alpheus/tree/main/docs/wiki`. `_Sidebar.md`: the recipe list only.
- [x] **Step 4: Write `Getting-started.md`** (spec recipe 1): where the files go, which file is read when (bar.toml at daemon start, theme live, launcher.toml at each open, config.toml at control-center start), restarting `alpheus-demon` (the one-instance rule; `kill` then start), where warnings go, and the "one typo discards the whole file" trap. Source: `configuration.md` § "Where the files are and when they are read" (lines 18–66). Finalise the example (a small, commented `bar.toml`).
- [x] **Step 5: Run** `nix develop -c cargo test -q -p alpheus-daemon --test wiki` — PASS. Prove it bites: a sidebar link `[X](No-such-page)` and a link to `…/blob/main/docs/nope.md` each fail. Restore.
- [x] **Step 6: Commit** `docs(wiki): add the Home page, the sidebar and Getting started`.

---

- [x] Lot 2 : recipes for the bar and the theme (Tasks 4–7)

Each task: examples + page + a line in `Home.md` and `_Sidebar.md`; run the wiki test; commit `docs(wiki): add the <page> recipe`.

### Task 4: Choosing modules

**Files:** `docs/wiki/Choosing-modules.md`; `examples/choosing-modules-minimal.bar.toml` (a short `modules` list for a modest machine), `examples/choosing-modules-keyboard.bar.toml` (the defaults plus `keyboard`, reordered).
**Says:** a `modules` list of your own must name every module you want (absent modules are gone); an unknown module name discards the whole file. Reference: `configuration.md` § `bar.toml` › Top level (line 73).

### Task 5: Theme

**Files:** `docs/wiki/Theme.md`; `examples/theme-preset.theme.toml`, `examples/theme-wallpaper.theme.toml` (wallpaper colours), `examples/theme-light.theme.toml` (`mode`), `examples/theme-opacity.theme.toml` (`style = "ghost"` with `opacity`).
**Says:** applied live, no restart; theme.toml is lenient (a bad key is ignored with a warning, the rest applies); matugen setup is only pointed at (absolute link to `configuration.md` § Wallpaper colours), not copied: its templates are matugen's files, not alpheus's. Reference: § `theme.toml` (line 797).

### Task 6: Plugging in your tools

**Files:** `docs/wiki/Plugging-in-your-tools.md`; `examples/tools-open-tab.bar.toml` (`[actions] open_tab` with a terminal running `alpheus --tab {tab}`), `examples/tools-quick-panel.bar.toml` (`[quick] wifi_more`, `vpn_more`, `mixer`), `examples/tools-bindings.bar.toml` (one `[bindings.<module>]`), `examples/tools-control-center.config.toml` (config.toml's tool commands).
**Says:** a command is an argv list, never a shell (`["sh", "-c", "…"]` when one is wanted); `[]` hides a row. Reference: § `[actions]`, `[bindings.<module>]`, `[quick]` (lines 116, 123, 275), § `config.toml` (line 990).

### Task 7: Notifications

**Files:** `docs/wiki/Notifications.md`; `examples/notifications-rules.bar.toml` (two `[[notifications.rules]]`: mute one app, drop another, generic app names), `examples/notifications-dnd.bar.toml` (do not disturb as configured in `[notifications]`).
**Says:** first matching rule wins, at most 32. Reference: § `[notifications]` (line 240).

---

- [x] Lot 3 : launcher, compositor, power (Tasks 8–10)

Same per-task routine as Lot 2.

### Task 8: Launcher

**Files:** `docs/wiki/Launcher.md`; `examples/launcher-terminal.launcher.toml` (`terminal`), `examples/launcher-prefixes.launcher.toml` (`[prefixes]`), `examples/launcher-sources.launcher.toml` (one `[[sources]]`).
**Says:** read at each open, nothing to restart. Reference: § `launcher.toml` (lines 596–650).

### Task 9: Your compositor

**Files:** `docs/wiki/Your-compositor.md`; `examples/compositor-workspaces.bar.toml` (`[workspaces] command`), `examples/compositor-focus.launcher.toml` (`focus` with `{window}`).
**Says:** `wm-set` is an external script alpheus does not ship; what each command must do, per compositor, is in the table of `compositors.md` (absolute link, not copied). Compositor-side snippets, if any, in a non-`toml` fence and short. Reference: `compositors.md#external-commands`, § `[workspaces]` (line 110).

### Task 10: Power menu and hooks

**Files:** `docs/wiki/Power-menu-and-hooks.md`; `examples/power-entries.bar.toml` (one or two `[[power.entry]]` rows), `examples/power-hooks.bar.toml` (`[hooks]`).
**Says:** at most 8 rows of your own, after the fixed ones; what a row may never run (the reference's list). Reference: § `[power]`, `[hooks]` (lines 305, 406).

---

- [ ] Lot 4 : links and publication (Tasks 11–12)

### Task 11: README and site point at the wiki

**Files:** `README.md` (next to line 150, "Every key, its default and its bounds"), `site/index.html` (next to line 147).
- [ ] Add one line each: recipes by use case are on the wiki (`https://github.com/mornepousse/alpheus/wiki`); `configuration.md` stays the reference. Site: man-page tone, no marketing.
- [ ] Run `sh site/check.sh` — passes.
- [ ] Commit `docs: point the README and the site at the configuration wiki`.

### Task 12: Publication workflow

**Files:** Create `.github/workflows/wiki.yml`.

- Triggers: `push` on `main` with `paths: ["docs/wiki/**", "crates/alpheus-daemon/tests/wiki.rs", ".github/workflows/wiki.yml"]`; `workflow_dispatch`.
- `permissions: contents: write`; `concurrency: { group: wiki, cancel-in-progress: false }`.
- Steps: `actions/checkout@v7.0.1` (`persist-credentials: false`); system packages `pkg-config libdbus-1-dev libxkbcommon-dev libpam0g-dev` (comment: linked by the daemon / alpheus-lock, as in `ci.yml`); `dtolnay/rust-toolchain@stable`; `Swatinem/rust-cache@v2.9.3`; `cargo test -q -p alpheus-daemon --test wiki`; then publish:

```sh
set -eu
wiki="$RUNNER_TEMP/wiki"
auth="AUTHORIZATION: basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 -w0)"
git -c http.extraheader="$auth" clone --depth 1 "https://github.com/${GITHUB_REPOSITORY}.wiki.git" "$wiki"
find "$wiki" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
cp docs/wiki/*.md "$wiki"/
cd "$wiki"
git add -A
git diff --cached --quiet && exit 0
git -c user.name="github-actions[bot]" -c user.email="41898282+github-actions[bot]@users.noreply.github.com" \
  commit -q -m "Publish docs/wiki from ${GITHUB_SHA}"
git -c http.extraheader="$auth" push -q origin HEAD
```
with `env: GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}`. `examples/` is not published: the pages carry every block.

- [ ] Validate the YAML locally (`python3 -I -c 'import yaml,sys; yaml.safe_load(open(sys.argv[1]))' .github/workflows/wiki.yml`, or `actionlint` if in the dev shell).
- [ ] Commit `ci(wiki): publish docs/wiki to the GitHub Wiki on main`.
- [ ] Note for the owner in the final report: (1) create a first page on the Wiki tab so `alpheus.wiki.git` exists; (2) whether `GITHUB_TOKEN` with `contents: write` can push to the wiki is only known on the first run on `main`; if it is refused, the owner creates a fine-grained token (contents: write on this repository) as secret `WIKI_TOKEN` and the `env` line becomes `${{ secrets.WIKI_TOKEN }}`.

---

## After the last batch

Whole-branch review in a dedicated session; full `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`; merge only on the owner's go.
