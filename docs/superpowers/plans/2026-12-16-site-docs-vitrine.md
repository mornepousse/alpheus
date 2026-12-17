# The site as a showcase with a living desktop and the docs: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository one `alpheus-implementer` takes a whole lot, then one `alpheus-reviewer` reviews it (`AGENTS.md`, "Token economy").

**Goal:** The site's home page opens on a living alpheus desktop the visitor can recolour and restyle, says plainly how the project is made, and every user doc is read on the site itself, fetched from GitHub at the release tag.

**Architecture:** Plain HTML and CSS pages under `site/`, plus a few ES modules served by the site (no build step, no CDN). Pure logic (link rewriting, slugs, Markdown rendering, theme line) lives in modules that `node --test` imports directly; the DOM glue is thin. The doc reader fetches `raw.githubusercontent.com/mornepousse/alpheus/<tag>/docs/<path>` for paths listed in one manifest file that also holds the version. The demo's preset colours are a generated block checked against `presets.rs` by a Rust test.

**Tech Stack:** HTML, CSS, JavaScript ES modules (no framework), `marked` vendored (ESM build), `node --test` (Node's built-in runner, no npm package), POSIX `sh` for `site/check.sh`, one Rust integration test in `alpheus-common`.

**Spec:** `docs/superpowers/specs/2026-12-16-site-docs-vitrine-design.md` (mockups beside it: home direction A, doc page layout 1).

**Branch / worktree:** `site/docs-vitrine` in `.worktrees/site-docs-vitrine`. Never `main`.

## Global Constraints

- Everything in the repository is English: pages, comments, commit messages.
- Nothing loaded from another host but the Markdown files and doc images from `raw.githubusercontent.com` at the pinned tag. Fonts and JS are served by the site. No CDN.
- No cookies, no storage (`localStorage`, `sessionStorage`), no tracking, no analytics.
- No animations: no `transition`, `animation`, `@keyframes`, scroll effect, parallax or hover motion. Content is replaced in place.
- The site's own pages use only the Ink tokens of `site/style.css`; only the demo desktop uses preset colours.
- The home page's JS: a few hundred lines at most; exactly one timer for the clock and one for the notification, both stopped while the tab is hidden.
- No marketing tone: words are those of the README and the docs; no slogans, no superlatives.
- No real data in the demo: no real names, tracks, SSIDs, devices.
- Only manifest paths are ever fetched: a `p` outside the manifest shows "no such page" and fetches nothing.
- Raw HTML in the Markdown is escaped, except `<br>` (any case, `<br>`, `<br/>`, `<br />`).
- Commits: one logical change each, `type(scope): …`, body says why, trailers `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and the session line. Stage files by name; read `git diff --cached` first.

## Review Focus

1. **Anchors between and within doc pages** (`configuration.md#style`, `#presets`, a heading repeated twice): the reader expects to land on the heading, as on GitHub. Pinned by `slug` tests in Task 4 (duplicates get `-1`, backticks and punctuation dropped) and by the same cases in `check.sh`'s slug (Task 6).
2. **A crafted address** (`docs.html?p=../../etc`, `?p=https://evil/x.md`, `?p=features/nope.md`, `?p=` empty): "no such page", no fetch. Pinned by `pageEntry` tests in Task 4.
3. **Relative links from a nested page** (`features/bar.md` linking `../configuration.md#bar`, `../../crates/…/mod.rs`, `../images/x.png`, `README.md`, `../decisions.md`): each goes to the right place (reader page, GitHub blob at the tag, raw image at the tag). Pinned by `rewriteHref` tests in Task 4.
4. **GitHub unreachable or the page missing at the tag**: a line saying so and a link to the file on GitHub, never a blank page or a stuck "loading". Pinned by the `failureHtml` test in Task 4 and checked by hand in Task 5 (offline in the browser's devtools).
5. **Light system with a dark-only preset** (`nord`, `dracula`, `phosphor`) and a **hidden tab**: the desktop shows the dark variant; no timer runs while hidden. Pinned by `variant` tests in Task 8; timers checked by hand in Task 9.

---

## File structure

| File | Responsibility |
|---|---|
| `site/docs.js` | The one place for `VERSION`, `TAG` and the manifest `GROUPS` (path and title of every page shown). Data only. |
| `site/reader.js` | Pure functions of the doc reader: page lookup, path resolution, link rewriting, slugs, Markdown to safe HTML, failure line. No DOM access at import. |
| `site/docs-page.js` | DOM glue of `docs.html`: read the address, fetch, render, ids, table of contents, navigation column, title. |
| `site/desktop-data.js` | Demo data: the generated `PRESETS` block, the `STYLES` the picker offers, the sample `NOTIFICATIONS`. Data only. |
| `site/desktop.js` | Pure helpers (`variant`, `themeLine`, `clockText`) and, when a document exists, the DOM glue of the home desktop. |
| `site/vendor/marked.esm.js`, `site/vendor/marked.LICENSE` | The vendored Markdown library and its licence. |
| `site/docs.html` | The reader page: menu, navigation column, page, table of contents, `<noscript>`. |
| `site/index.html` | Desktop, pickers, `theme.toml` line, honest statement, cost table, links. |
| `site/style.css` | Gains the reader's three columns and the desktop's look (styles as `data-style` rules). |
| `site/check.sh` | Gains: module scripts, JS hosts, manifest paths, `docs.html?p=` links and fragments, footer version, new budget, a docs-root argument. |
| `tests/site/*.test.mjs` | Node tests of `reader.js`, `desktop.js` and of `check.sh` (mutations on a copy). |
| `crates/alpheus-common/tests/site_demo.rs` | Golden test: `PRESETS` block equals `presets.rs`; every `STYLES` name is a `BarStyle`. |
| `.github/workflows/ci.yml`, `pages.yml` | Run the node tests beside `check.sh`. |
| `docs/releasing.md`, `CHANGELOG.md` | The release step for the site; the change noted. |

---

## Lot 1: foundation (check.sh accepts scripts, marked vendored, manifest)

- [x] Lot 1 : check.sh, marked, manifest, CI (0b9d97c5..5cb0999f). Owner's decisions: marked 18.4.2 ESM is 62 KB, its test limit is 64 KB; the text budget is 240 KB (167 KB used after Lot 1). Node 24 takes no directory: run `node --test tests/site/*.test.mjs`.

### Task 1: `check.sh` accepts the site's own module scripts, with a node test harness

**Files:**
- Modify: `site/check.sh`
- Create: `tests/site/check.test.mjs`
- Modify: `.github/workflows/ci.yml` (policy job), `.github/workflows/pages.yml` (deploy job)

**Interfaces:**
- Produces: `sh site/check.sh [dir] [docs]` — `docs` defaults to `$dir/../docs`; used by Tasks 3, 6, 12. Test helper `runCheck(mutate)` in `check.test.mjs`: copies `site/` to a `mkdtemp` dir, applies `mutate(dir)`, runs `sh site/check.sh <copy> <repo>/docs`, returns `{code, out}`.

- [ ] **Step 1: Write the failing tests** in `tests/site/check.test.mjs` (`node:test`, `node:assert/strict`, `node:child_process`, `node:fs`):
  - `the real site passes`: `runCheck(() => {})` → `code === 0`.
  - `a local module script passes`: add `site/x.js` (`export {}`) and `<script type="module" src="x.js"></script>` in `index.html`'s head → `code === 0`.
  - `an inline script fails`: insert `<script>1</script>` → `code === 1`, `out` matches `/inline script/`.
  - `a script from another host fails`: `<script type="module" src="https://cdn.example/x.js"></script>` → `code === 1`, `/external resource/`.
  - `a JS file naming another host fails`: `site/y.js` containing `fetch("https://example.com/a")` → `code === 1`, `/other host/`.
  - `a JS file naming the repository's hosts passes`: `site/y.js` with `"https://raw.githubusercontent.com/mornepousse/alpheus/"` and `"https://github.com/mornepousse/alpheus/blob/"` → `code === 0`.
- [ ] **Step 2: Run** `node --test tests/site/` → the script and JS-host tests FAIL (today every `<script` is refused and JS files are not read).
- [ ] **Step 3: Implement in `site/check.sh`:**
  - Replace the blanket `<script` refusal: a `<script` tag without ` src="` is `fault "$f: inline script"`; a `<script src>` goes through `check_ref` as a `resource` (so another host is already refused, a missing file already caught).
  - For every `*.js` outside `$dir/vendor/`: each `https?://[^"'\` )]*` it contains must start with `https://raw.githubusercontent.com/mornepousse/alpheus/` or `https://github.com/mornepousse/alpheus`; else `fault "$f: other host: $url"`.
  - Second argument `docs=${2:-$dir/../docs}` (used from Task 3).
  - `text_budget=$((180 * 1024))` (marked and the JS files; spec: "its size budget gains the JS files").
  - Update the header comment: it now says "no inline script, scripts only from the site".
- [ ] **Step 4: Run** `node --test tests/site/` → PASS; `sh site/check.sh` → `site: ok`.
- [ ] **Step 5: Mutation**: revert the inline-script branch to accept everything; the inline test must FAIL; restore.
- [ ] **Step 6: CI**: in `ci.yml`'s policy job, after "Site check", add a step `name: Site tests`, `run: node --test tests/site/*.test.mjs` (Node is preinstalled on `ubuntu-24.04`; no setup action). Same step in `pages.yml` before `configure-pages`. Update the ci.yml comment "no script" → "scripts only from the site".
- [ ] **Step 7: Commit** `ci(site): allow the site's own module scripts and test check.sh`.

### Task 2: vendor `marked`

**Files:**
- Create: `site/vendor/marked.esm.js`, `site/vendor/marked.LICENSE`
- Modify: `_typos.toml` (exclude `site/vendor/`)
- Test: `tests/site/marked.test.mjs`

**Interfaces:**
- Produces: `import { Marked } from "./vendor/marked.esm.js"` (path relative to `site/`).

- [ ] **Step 1: Write the failing test** `marked.test.mjs`: imports `../../site/vendor/marked.esm.js`; `new Marked().parse("| a |\n|---|\n| b |")` contains `<table>`; `parse("```toml\nx = 1\n```")` contains `<code class="language-toml">`; file size of `marked.esm.js` < 50 * 1024.
- [ ] **Step 2: Run** → FAIL (no file).
- [ ] **Step 3:** Download the latest `marked` release tarball from `https://registry.npmjs.org/marked/-/marked-<version>.tgz` into its own empty `mktemp -d` (untrusted download), take its ES-module build (the smallest `*.esm*.js` the package ships) and `LICENSE.md` as `marked.LICENSE`. If no ES-module build is under 50 KB, stop and report BLOCKED: the owner chooses between a larger budget and another library. We do not minify it ourselves. Record version and sha256 in the commit body.
- [ ] **Step 4: Run** the test → PASS; `sh site/check.sh` → ok (vendor is exempt from the host rule).
- [ ] **Step 5: Commit** `chore(site): vendor marked <version> for the doc reader`.

### Task 3: the manifest and the version, checked against `docs/`

**Files:**
- Create: `site/docs.js`
- Modify: `site/check.sh`
- Test: `tests/site/check.test.mjs`, `tests/site/manifest.test.mjs`

**Interfaces:**
- Produces (`site/docs.js`):
  ```js
  export const VERSION = "0.4.8";
  export const TAG = "v" + VERSION;
  export const GROUPS = [ { title: "Start", pages: [ { path: "install.md", title: "Install" }, … ] }, … ];
  ```
  Each page entry on one line, `{ path: "…", title: "…" }`, so `check.sh` can grep `path: "[^"]*"`.

- [ ] **Step 1: Write the failing tests.**
  - `manifest.test.mjs`: group titles in order are `["Start", "In the bar", "Panels and overlays", "Behind the scenes", "The control center", "Cost"]`; Start paths are `["install.md", "configuration.md", "cli.md", "compositors.md"]`; Cost paths `["measurements.md", "comparison.md"]`; every `docs/features/*.md` but `README.md` appears exactly once (read the folder with `fs.readdirSync`); no path contains `..` or starts with `/`; `TAG === "v" + VERSION`.
  - `check.test.mjs`: `a manifest path missing from docs fails`: append `{ path: "features/nope.md", title: "x" },` to a group in the copy → `code === 1`, `/manifest: missing: features\/nope.md/`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Write `site/docs.js`.** Groups and titles follow `docs/features/README.md` (link text without "The ", e.g. `{ path: "features/bar.md", title: "Bar" }` — keep the README's order). Start titles: Install, Configuration, Command line, Compositors. Cost: Measurements, Comparison. A one-line comment on top: "The docs shown are those of TAG; at each release change VERSION and list the pages that exist at the tag (docs/releasing.md)."
- [ ] **Step 4: Implement in `check.sh`:** for each `path: "X"` in `$dir/docs.js`, `[ -f "$docs/X" ] || fault "manifest: missing: X"`.
- [ ] **Step 5: Run** both tests → PASS; `sh site/check.sh` → ok. Mutation: comment out the new check, the missing-path test FAILS; restore.
- [ ] **Step 6: Commit** `feat(site): the docs manifest and the release it shows`.

---

## Lot 2: the doc reader

- [x] Lot 2 : reader.js, docs.html, check.sh doc links (73097c07..fb9d8872). docs-page.js was run by the reviewer under a fake DOM only: the browser checks of Task 5 Step 4 (anchor landing, TOC, offline failure line, narrow layout) are still to be done by hand. Only http, https, mailto links pass; other schemes become `#`.

### Task 4: `reader.js`, the reader's pure functions

**Files:**
- Create: `site/reader.js`
- Test: `tests/site/reader.test.mjs`

**Interfaces:**
- Consumes: `GROUPS`, `TAG` from `docs.js`; `Marked` from `vendor/marked.esm.js`.
- Produces (all exported):
  - `pageEntry(p: string|null) -> {path, title, group} | null` — exact match against the manifest only.
  - `resolve(fromPath: string, href: string) -> string` — repo-relative path (`fromPath` is under `docs/`, e.g. `docs/features/bar.md`), `..` and `.` collapsed; a path that climbs above the repo root returns `null`.
  - `rewriteHref(fromPath, href, tag) -> string` — the final URL of a link (rules below).
  - `rewriteSrc(fromPath, src, tag) -> string` — the final URL of an image.
  - `slugger() -> (text: string) => string` — GitHub-style slug with a per-page duplicate counter.
  - `render(md: string) -> string` — HTML; raw HTML escaped except `<br>`.
  - `rawUrl(tag, repoPath)`, `blobUrl(tag, repoPath)`.
  - `failureHtml(path, tag) -> string` — the failure line with the GitHub link.

- [ ] **Step 1: Write the failing tests** (`reader.test.mjs`, `TAG = "v0.4.8"`, `fromPath = "docs/features/bar.md"` unless said):
  - `pageEntry("features/bar.md").title === "Bar"`; `pageEntry("../../etc/passwd")`, `pageEntry("https://x/y.md")`, `pageEntry("features/nope.md")`, `pageEntry("")`, `pageEntry(null)` are all `null`.
  - `rewriteHref(f, "../configuration.md#style")` → `"docs.html?p=configuration.md#style"`.
  - `rewriteHref(f, "launcher.md")` → `"docs.html?p=features/launcher.md"`.
  - `rewriteHref(f, "README.md")` → `"docs.html"`; `rewriteHref("docs/cli.md", "features/README.md#in-the-bar")` → `"docs.html"`.
  - `rewriteHref(f, "../decisions.md#x")` → `"https://github.com/mornepousse/alpheus/blob/v0.4.8/docs/decisions.md#x"`.
  - `rewriteHref(f, "../../crates/alpheus-daemon/src/features/bar/mod.rs")` → `"https://github.com/mornepousse/alpheus/blob/v0.4.8/crates/alpheus-daemon/src/features/bar/mod.rs"`.
  - `rewriteHref(f, "#configuration")` → `"#configuration"`; `rewriteHref(f, "https://example.org/a")` unchanged; `rewriteHref(f, "mailto:a@b")` unchanged.
  - `rewriteHref(f, "../../../../etc")` → `"https://github.com/mornepousse/alpheus/tree/v0.4.8"` (a link that climbs out lands on the repository at the tag).
  - `rewriteSrc(f, "../images/bar.png")` → `"https://raw.githubusercontent.com/mornepousse/alpheus/v0.4.8/docs/images/bar.png"`; an `https://` src unchanged.
  - Slugs (one `slugger()`): `"Presets"` → `"presets"`; ``"`theme.toml`"`` → `"themetoml"`; `"Where the files are and when they are read"` → `"where-the-files-are-and-when-they-are-read"`; ``"`[bindings.<module>]`"`` → `"bindingsmodule"`; `"Tools, `[[tools.category]]`"` → `"tools-toolscategory"`; a second `"Presets"` → `"presets-1"`; a third → `"presets-2"`. Slugs are computed on the heading's rendered text (backticks gone, link text kept).
  - `render("a<br>b")` contains `<br>`; `render("x <script>alert(1)</script>")` contains `&lt;script&gt;` and no `<script`; `render("<img src=x onerror=y>")` has no `<img`; `render("| a |\n|---|\n| b<br>c |")` contains `<td>b<br>c</td>`.
  - `failureHtml("features/bar.md", TAG)` contains `blob/v0.4.8/docs/features/bar.md` and the words `could not be loaded`.
- [ ] **Step 2: Run** `node --test tests/site/reader.test.mjs` → FAIL.
- [ ] **Step 3: Implement `site/reader.js`.** `rewriteHref` rules, in order: `#…` and any `scheme:` unchanged; otherwise resolve against `fromPath`; climbing out → repository tree at the tag; resolved `docs/<X>.md` where `X` is a manifest path → `docs.html?p=X` plus the fragment; `docs/README.md`-less cases: `docs/features/README.md` → `docs.html` (fragment dropped: the index has no such ids); anything else → `blobUrl`. Slug: lowercase, drop every character that is not a Unicode letter, digit, space, `-` or `_` (`/[^\p{L}\p{N} _-]/gu`), spaces → `-`; duplicate counter as GitHub. `render`: `new Marked({ gfm: true })` with a renderer whose `html` returns the escaped token text, except tokens matching `/^<br\s*\/?>$/i` which pass as `<br>`. No import side effect touches `document`.
- [ ] **Step 4: Run** → PASS. **Mutation:** make `pageEntry` accept any path ending in `.md`; the crafted-address test FAILS; restore. Make `html` pass everything; the script test FAILS; restore.
- [ ] **Step 5: Commit** `feat(site): the doc reader's link, slug and rendering rules`.

### Task 5: `docs.html` and `docs-page.js`

**Files:**
- Create: `site/docs.html`, `site/docs-page.js`
- Modify: `site/style.css` (three-column reader layout)

**Interfaces:**
- Consumes: everything Task 4 exports; `GROUPS`, `TAG`, `VERSION`.
- Produces: the address form `docs.html?p=<path>#<slug>` used by Tasks 6, 12; `docs.html` with no `p` = the docs index.

- [ ] **Step 1: Write `docs.html`** on the pattern of `how-it-fits.html` (same head, skip link, footer): menu `alpheus · Features · Docs · Source` with Docs `aria-current="page"`; `<div class="layout reader">` holding `<nav class="docnav" aria-label="Documentation">` (empty, filled by JS), `<main id="main">` with `<h1>Documentation</h1>` and `<p id="status">`, `<nav class="toc" aria-labelledby="toc-h">` with `<h2 id="toc-h">On this page</h2><ol></ol>`; `<noscript><p>The documentation is read with JavaScript. Without it, read it on GitHub: <a href="https://github.com/mornepousse/alpheus/tree/v0.4.8/docs">docs at v0.4.8</a>.</p></noscript>`; `<script type="module" src="docs-page.js"></script>`.
- [ ] **Step 2: Implement `docs-page.js`:**
  - Draw the navigation column from `GROUPS` (a heading per group, a list of links `docs.html?p=…`), the current page `aria-current="page"`.
  - No `p`: the main column lists every group and its pages (the index); `<title>` "Documentation · alpheus".
  - `p` not in the manifest: `<h1>` "No such page", a link to the index; no fetch.
  - Otherwise: `status` = "Loading…"; `fetch(rawUrl(TAG, "docs/" + path))`; non-OK or network error → `status.innerHTML = failureHtml(path, TAG)`. On success: `render(md)` into the main column (replacing the placeholder `h1`), then: every `h1`–`h4` gets `id` from one `slugger()`; every `a[href]` → `rewriteHref`; every `img[src]` → `rewriteSrc`; the TOC lists the `h2` and `h3` (an `h3` nested under its `h2`); `document.title = first h1 text + " · alpheus docs"`; a line under the `h1`: "Docs of v0.4.8 · <a>edit on GitHub</a>" (`blobUrl`); if `location.hash` names an id, `scrollIntoView()` on it after rendering.
- [ ] **Step 3: CSS**: `.layout.reader` grid `14rem minmax(0, var(--measure)) var(--toc)`; under 860 px the nav column moves above the text and the TOC hides (as `.toc` does today). Current page in `.docnav` and active menu entry in `--accent`; `pre` gets a top border in `--accent` (the "code block headers" allowance). No transition.
- [ ] **Step 4: Check by hand** in a local server (`python3 -m http.server -d site` in a scratch shell; kill it by its PID afterwards): `?p=features/bar.md#configuration` lands on the heading; `?p=configuration.md` TOC complete; a link to `decisions.md` opens GitHub at the tag; `?p=../x` shows "No such page"; devtools offline → the failure line, not "Loading…". `sh site/check.sh` → ok; `node --test tests/site/*.test.mjs` → PASS.
- [ ] **Step 5: Commit** `feat(site): the doc reader page`.

### Task 6: `check.sh` checks the site's links into the reader

**Files:**
- Modify: `site/check.sh`
- Test: `tests/site/check.test.mjs`

**Interfaces:**
- Consumes: the manifest format of Task 3; the slug rules of Task 4 (ASCII subset is enough for `docs/`).

- [ ] **Step 1: Write the failing tests** in `check.test.mjs`, each adding one `<a>` to the copy's `index.html`:
  - `docs.html?p=configuration.md#style` → `code === 0`.
  - `docs.html?p=features/bar.md` → 0.
  - `docs.html?p=decisions.md` (not in the manifest) → 1, `/not in the manifest/`.
  - `docs.html?p=configuration.md#no-such-heading` → 1, `/no heading/`.
  - `docs.html?p=configuration.md#themetoml` → 0 (backticks and dot dropped, as in `reader.js`).
- [ ] **Step 2: Run** → the failing ones FAIL (today `has_id docs.html style` fails or the manifest is unchecked).
- [ ] **Step 3: Implement**: in `check_ref`, a ref starting `docs.html?p=` takes its own branch: `p` must be a manifest path (fault "not in the manifest"); a fragment must equal the slug of one `#`-heading line of `$docs/$p` (fault "no heading for …"). The slug in sh: strip leading `#`s and spaces, `[text](url)` → `text`, drop backticks, `tr 'A-Z' 'a-z'`, `tr -cd 'a-z0-9 _-'`, spaces → `-`. Duplicate suffixes: accept `X-N` when `X` is a slug of the page. `docs.html` without `?p=` keeps the normal path check.
- [ ] **Step 4: Run** → PASS. Mutation: drop the fragment check; `#no-such-heading` test FAILS; restore.
- [ ] **Step 5: Commit** `ci(site): check the links into the doc reader against the docs`.

---

## Lot 3: the living desktop and the home page

- [x] Lot 3 : desktop-data.js, desktop.js, index.html (e2b407a3..89ed7c79). `site_demo.rs` also pins the `#desk` CSS defaults to `ink`. Builder's choices: the compositor and three-programs paragraphs sit under a new heading "What it is used on" (owner to confirm the wording); on return to the tab only the clock refreshes; swatches show the current variant's accent; `og:image` still points at `images/bar.png`. Still to be done by hand in a browser (Task 9 Step 2): every swatch and style, light system with nord/dracula/phosphor, hidden tab and timers, JS off, narrow width.

### Task 7: the demo data, checked against `presets.rs`

**Files:**
- Create: `site/desktop-data.js`
- Create: `crates/alpheus-common/tests/site_demo.rs`

**Interfaces:**
- Produces (`desktop-data.js`):
  - `PRESETS`: array, in `presets::PRESETS` order, of `{ name, dark: V, light: V | null }`, `V` = `{ bar_bg, pill_bg, popup_bg, fg, fg_dim, accent, on_accent, red, orange, yellow, green, cyan, blue, purple }`, each `"#rrggbb"` lower case. Between the exact lines `// BEGIN presets (generated: crates/alpheus-common/tests/site_demo.rs prints it)` and `// END presets`, one preset per line.
  - `STYLES`: `["flat", "underline", "powerline", "floating", "islands", "notch"]` (six that look different).
  - `NOTIFICATIONS`: `[{ title, body }]`, 5 entries, sample text only: battery held at 80 %, timer done, Wi-Fi connected (no SSID: "Connected"), screenshot copied, update of the clipboard history… (builder's wording, no real data).

- [ ] **Step 1: Write the failing test** `site_demo.rs`:
  - `presets_block_matches_the_themes`: build the expected block from `alpheus_common::theme::presets::PRESETS` (format above, `format!("#{:02x}{:02x}{:02x}")`), read `env!("CARGO_MANIFEST_DIR")/../../site/desktop-data.js`, take the text between the BEGIN and END lines, `assert_eq!`; on mismatch the message prints the expected block whole, ready to paste.
  - `every_offered_style_is_a_bar_style`: extract the `STYLES` array's strings; each `BarStyle::from_name(s).is_some()`; the list is not empty.
- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-common --test site_demo` → FAIL (no file).
- [ ] **Step 3: Write `desktop-data.js`**, pasting the block the failing test prints.
- [ ] **Step 4: Run** → PASS. Mutation: change one hex digit of `ember`'s accent → FAIL; put `"capsule"` in `STYLES` → FAIL; restore both.
- [ ] **Step 5:** `nix develop -c cargo clippy -q -p alpheus-common --all-targets -- -D warnings`, `cargo fmt --check` on the file.
- [ ] **Step 6: Commit** `test(site): the demo's theme colours and styles follow the code`.

### Task 8: `desktop.js` and the desktop's look

**Files:**
- Create: `site/desktop.js`
- Modify: `site/style.css`
- Test: `tests/site/desktop.test.mjs`

**Interfaces:**
- Consumes: `PRESETS`, `STYLES`, `NOTIFICATIONS`.
- Produces: `variant(preset, light: boolean) -> V` (light and no light half → dark); `themeLine(name, style) -> string` = `theme = "<name>"\nstyle = "<style>"`; `clockText(date) -> "HH:MM:SS"`. When `document` exists, `desktop.js` looks for `#desk` and wires it (Task 9's markup).

- [ ] **Step 1: Write the failing tests** `desktop.test.mjs`: `variant(nord, true) === nord.dark`; `variant(ink, true) === ink.light`; `variant(ink, false) === ink.dark`; `themeLine("ember", "islands") === 'theme = "ember"\nstyle = "islands"'`; `clockText(new Date(2026, 0, 1, 9, 5, 7)) === "09:05:07"`; importing `desktop.js` under node does not throw (no `document`).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** DOM glue, run only if `#desk` exists:
  - Apply a variant by setting custom properties on `#desk` (`--d-bar`, `--d-pill`, `--d-popup`, `--d-fg`, `--d-dim`, `--d-accent`, `--d-on-accent`, `--d-red` … `--d-purple`); `matchMedia("(prefers-color-scheme: light)")` decides and its `change` re-applies.
  - Theme swatches: one `<button>` per preset (`aria-pressed`, `title` = name, background = its accent); style buttons, one per `STYLES` (`aria-pressed`, text = name); a click sets `#desk[data-style]` and the `theme.toml` line (`<pre><code id="desk-line">`). Start state: `ink`, `flat`.
  - Timers: `setInterval` 1 s writes `clockText(new Date())` into the clock cell; `setInterval` 6 s replaces the notification's title and body with the next entry and, every other tick, moves the active workspace among 1–3 (by changing which cell has the class). On `visibilitychange` hidden: `clearInterval` both; visible: update at once and start again. No other timer.
  - CSS in `style.css`, scoped under `#desk`: default custom properties = the Ink dark values (so no-JS shows Ink), Ink light under `prefers-color-scheme: light`; the bar as a flex row of cells; a wallpaper as a gradient of `--d-bar` → `--d-pill`; the notification in the corner. One rule set per offered style through `#desk[data-style="…"] .bar`, read from `docs/configuration.md#style` (flat: one line, dim dot separators; underline: groups underlined in their hue; powerline: two alternating tones with arrow ends; floating: one rounded band inset 6 px with a shadow; islands: groups in rounded blocks, transparent between; notch: clock in a tab centred, bands each side). No `transition`, `animation`, `@keyframes`.
- [ ] **Step 4: Run** → PASS; mutation: `variant` returns `preset.light` unconditionally → the nord test FAILS; restore.
- [ ] **Step 5: Commit** `feat(site): the living desktop's script and look`.

### Task 9: the home page

**Files:**
- Modify: `site/index.html`

**Interfaces:**
- Consumes: `desktop.js` (needs `#desk`, `.clock`, `.ws` cells, `.notif` with `.notif-title`/`.notif-body`, `#desk-themes`, `#desk-styles`, `#desk-line`).

- [ ] **Step 1: Rewrite `index.html`'s main** (head, skip link, footer kept), mockup A as the arrangement:
  - `<h1>alpheus</h1>` and the current lede, then `<div id="desk" data-style="flat" role="img" aria-label="A sample alpheus desktop: the bar with workspaces, a window title, media, volume, battery and the clock, and a notification">` containing the bar (module order of `images/bar.png`: workspaces 1 2 3, window title, media, volume, battery, clock at `09:41:00` in the HTML) and the wallpaper with the first notification. Sample data only.
  - Under it: the pickers (`<div id="desk-themes" aria-label="Theme">`, `<div id="desk-styles" aria-label="Bar style">`, empty, filled by JS; JS off they stay empty) and `<pre><code id="desk-line">theme = "ink"\nstyle = "flat"</code></pre>` with a one-line caption pointing at `docs.html?p=configuration.md#themetoml`.
  - The honest statement in `<aside class="honest">` (accent left bar, `--popup` background, as the mockup), text exactly:
    > alpheus is built with an LLM (Claude Code), directed by its author. It has no aim beyond daily use. The one thing I can prove about it: I run it every day, on my own computer.
  - Then today's "How this is built" paragraph unchanged, today's cost table and paragraph, "What it leaves to other tools", "Where to start" with Features, Docs, How it fits together, A day with it (Install becomes "Docs: install and configure", `docs.html?p=install.md`).
  - `<script type="module" src="desktop.js"></script>` in the head.
- [ ] **Step 2: Check by hand** (local server): swatches recolour, style buttons reshape, the line follows; light system → light halves, `nord` stays dark; switch tab away and back → clock jumps to the right time (timers were stopped, devtools Performance shows no timer firing while hidden); JS disabled → Ink desktop, clock `09:41:00`, no pickers. `sh site/check.sh` → ok.
- [ ] **Step 3: Commit** `feat(site): the home page opens on a living desktop and says how it is made`.

---

## Lot 4: the whole site points at the reader

- [x] Lot 4 : menu, reader links, one version, release step (ab16d579..49c0c29d). The site's version bump is its own step after the tag push (`chore(site): docs of vX.Y.Z`), so the live site never points at a missing tag. `check.sh` reads the release link in the `<footer>` only; pagers are labelled "Pages". Cards with several docs link the first: Password cards → polkit.md, Notifications and OSD → notifications.md. Still to be done by hand in a browser: dark mode on every page, clicking cards and a fragment link, the offline failure line, the `<noscript>` text, narrow widths (plus Lot 3's list).

- [x] Final branch review (64e64eef..HEAD): eight fixes, then three more from the fix round's review. Owner's decisions: `check.sh` and the manifest test read the docs at tag `v$VERSION` (`SITE_DOCS_DIR` overrides; CI checks out with `fetch-depth: 0`), so the manifest grows only at the release step; the home page's "honest" aside is gone, "How this is built" says it. Images load only from raw at the tag (resolved URL). On merge: `CHANGELOG.md` conflicts (keep main's `## Unreleased` heading, add this branch's lines); `docs/keys.md` joins the manifest at the next release. Still by hand in a browser: Lots 2 to 4's lists.

### Task 10: the menu on every page; `install.html` removed

**Files:**
- Modify: `site/a-day.html`, `site/features.html`, `site/how-it-fits.html`, `site/index.html`, `site/docs.html`
- Delete: `site/install.html`

- [ ] **Step 1: Write the failing test** in `check.test.mjs`: `every page has the menu`: for each `site/*.html`, the `<nav aria-label="Topics">` contains, in order, links `index.html` (text `alpheus`), `features.html`, `docs.html`, `https://github.com/mornepousse/alpheus` (text `Source`), and nothing else; and `site/install.html` does not exist.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3:** Set the menu on every page, `aria-current="page"` on its own entry; `git rm site/install.html`; every link to `install.html#x` → `docs.html?p=install.md#<matching heading slug>` (check the anchor exists in `docs/install.md`; if not, link the page without fragment).
- [ ] **Step 4: Run** → PASS; `sh site/check.sh` → ok.
- [ ] **Step 5: Commit** `feat(site): menu alpheus, Features, Docs, Source; install moves to the docs`.

### Task 11: the hand-written pages link into the reader

**Files:**
- Modify: `site/index.html`, `site/features.html`, `site/how-it-fits.html`, `site/a-day.html`
- Test: `tests/site/check.test.mjs`

- [ ] **Step 1: Write the failing test** `no page links a shown doc on GitHub`: in every `site/*.html`, no `href` matches `github.com/mornepousse/alpheus/blob/[^/]*/docs/X` for an `X` that is a manifest path.
- [ ] **Step 2: Run** → FAIL (the counted links).
- [ ] **Step 3:** Rewrite each such link to `docs.html?p=X` (fragment kept, checked by `check.sh`). Links to `ARCHITECTURE.md`, `decisions.md`, `tour.md`, `CONTRIBUTING.md`, `LICENSE`, releases and the wiki stay on GitHub. In `features.html`, each card's `href` becomes the feature's doc page (the section's own doc link says which: bar → `features/bar.md`, launcher and "Recent files and symbols" → `features/launcher.md`, notes, quick → `features/quick-settings.md`, notifications, voice, wifi → `features/network.md`, center → `features/control-center.md`, and so on for every card); the sections and screenshots below stay.
- [ ] **Step 4: Run** → PASS; `sh site/check.sh` → ok (fragments now checked against the docs).
- [ ] **Step 5: Commit** `feat(site): the pages read the docs on the site`.

### Task 12: one version for the whole site

**Files:**
- Modify: `site/check.sh`, every `site/*.html` footer
- Test: `tests/site/check.test.mjs`

- [ ] **Step 1: Write the failing test** `a footer with another version fails`: replace the copy's `index.html` footer version with `0.0.1` → `code === 1`, `/footer version/`. And `the real footers match docs.js` (the real-site test already covers it once implemented).
- [ ] **Step 2: Run** → FAIL (and the real site fails too: footers say 0.4.7).
- [ ] **Step 3:** `check.sh` reads `VERSION = "X"` from `docs.js` and requires each page's footer link to be `releases/tag/vX` with text `X`; update every footer to `0.4.8`; the `<noscript>` link of `docs.html` must name `tree/vX` too.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `ci(site): one release version across the site`.

### Task 13: release step, changelog, site comments

**Files:**
- Modify: `docs/releasing.md`, `CHANGELOG.md`, `site/style.css` (header comment), `site/check.sh` (header comment)

- [ ] **Step 1:** `docs/releasing.md`, in Steps before the commit step: "Update the site to the new version: `VERSION` in `site/docs.js`, the footers of `site/*.html` and the `<noscript>` link of `site/docs.html` (`site/check.sh` refuses a mismatch); add to the manifest the pages that exist at the tag, and a Features card for a new feature page."
- [ ] **Step 2:** `CHANGELOG.md` under `## [Unreleased]`: the site opens on a living desktop, reads the docs of the release on the site, says how it is built; `install.html` folded into the docs.
- [ ] **Step 3:** Header comments: `style.css` mentions the reader and the desktop (the demo is the one place preset colours appear); `check.sh` lists its new checks.
- [ ] **Step 4: Verify the whole branch**: `sh site/check.sh`, `node --test tests/site/*.test.mjs`, `nix develop -c cargo test -q -p alpheus-common --test site_demo`, `typos` if installed; every page by hand once in a local server, light and dark.
- [ ] **Step 5: Commit** `docs(site): the release step for the site's docs`.
