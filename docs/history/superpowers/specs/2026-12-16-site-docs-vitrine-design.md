# The site: a showcase with a living desktop and the whole user documentation

Date: 2026-12-16. Branch: `site/docs-vitrine`. Status: design, for the owner's review.

Mockups shown to the owner, beside this file: `2026-12-16-site-docs-vitrine-home-mockup.html`
(the three home directions; **A, "Un faux bureau", is the one chosen**) and
`2026-12-16-site-docs-vitrine-docs-mockup.html` (the doc page; **1, the navigation column, is the
one chosen**). They fix the arrangement, not the pixels.

## Intent

The site (`site/`, published on GitHub Pages) was reworked into a technical documentation site
today (`88966b13`, `a6661f06`). The owner finds it dull, and every page sends the reader to GitHub
as soon as they want the detail: 79 links point at `github.com/.../blob/main/docs/...`.

What the owner wants, in his words: a small showcase site "that makes you want to use it", in the
image of the project: simple, interactive, with life on it, but no animations. All the
documentation needed to configure alpheus yourself is on the site, read there, without leaving
it. And the site says plainly that the project was made with LLMs, that it has no aim beyond
daily use, and that the one thing its author can prove is that he uses it every day on his own
computer.

## Goals

- The home page opens on a **living alpheus desktop** drawn in the page: the bar on top, a
  wallpaper, a notification that comes and goes. Content changes; nothing moves.
- The visitor can **handle** it: pick a theme, pick a bar style, and the desktop follows.
- The **user documentation** (the Markdown of `docs/`) is shown on the site, inside the site's own
  layout, with a navigation column; the reader never needs GitHub to configure alpheus.
- An **honest statement**, set apart on the home page, not in small print.

## Non-goals

- Internal documentation (`ARCHITECTURE.md`, `decisions.md`, `history/`, `superpowers/`,
  `SCOPE.md`, `STYLE.md`, `GLOSSARY.md`, `tour.md`, `releasing.md`, `adding-a-module.md`) is not shown on the
  site; the GitHub link stays for contributors.
- No search box, no comments, no analytics, no account.
- The wiki (`docs/wiki/`) is not brought in: it is published on GitHub's wiki and stays there.

## Anti-goals (failure even if it works)

- Marketing tone: slogans, superlatives, "blazing fast". The site seduces by showing the product,
  and the words stay those of the README and the docs.
- Animations: no slide, fade, scroll effect, parallax, hover motion. Content is refreshed in place,
  the way the real bar refreshes.
- Catppuccin as the site's look. The site's own colours stay Ink (dark, and Ink light when the
  system asks for light).
- A site whose docs describe options the installed version does not have.

## Decisions taken with the owner

1. **The no-JavaScript rule is lifted** for the site (owner: "on casse la règle"). JavaScript is
   used for the living desktop, the theme and style pickers, and the Markdown reader.
2. **Life = options 1 + 2**: content that refreshes without motion (clock, notifications,
   workspace) and things to handle (theme, bar style, a `bar.toml` line).
3. **The Markdown is read in the browser, fetched from GitHub** at the time of the visit
   (`raw.githubusercontent.com`), not converted or copied at publication.
4. **The docs are those of the latest release tag**, not `main`: the version is written in one
   place of the site and changed at each release, so the docs match what people install.
5. **Home page: direction A, "a fake desktop"** (chosen over "the menu is the bar" and "a sandbox";
   the sandbox's editable `bar.toml` line is folded into the desktop).
6. **Doc pages: a navigation column** on the left (all pages, grouped), the page in the middle, its
   table of contents on the right (chosen over a card index).
7. **The menu becomes `alpheus · Features · Docs · Source`.** `install.html` is removed (its
   content is `install.md`, under Docs). "How it fits together" and "A day with it" stay as pages,
   linked from the home page, out of the menu. Features keeps its card grid; each card leads to the
   feature's full doc page on the site.

## Approaches considered for the Markdown

- **A. Convert at publication** (pandoc or a small Rust converter in the Pages workflow): pages
  fast, work without JavaScript, indexable, links checkable by `check.sh`; costs a build step and
  a local preview script. Not chosen.
- **B. A Markdown reader in the browser, fetching from GitHub**: no build step, the docs follow a
  release without republishing anything but the version; costs a blank moment while loading,
  nothing without JavaScript, no search engine indexing, no pre-publication link check of the
  docs. **Chosen by the owner.**
- **C. Rewrite the docs as HTML by hand**: two texts that drift apart. Ruled out.

## The design

### Pages and menu

| Page | Content |
|------|---------|
| `index.html` | The living desktop, the honest statement, the cost figures (from today's home page), links to Features, Docs, How it fits, A day. |
| `features.html` | Today's card grid and screenshots; each card links to `docs.html?p=features/<name>.md`. |
| `docs.html` | The Markdown reader: navigation column, page, table of contents. |
| `how-it-fits.html`, `a-day.html` | Kept as they are; their GitHub doc links are pointed at `docs.html`. |
| `install.html` | Removed. |

The menu on every page: `alpheus · Features · Docs · Source` (Source goes to the repository).
Every link the hand-written pages make into `docs/*.md` (the 79 counted today, the user docs among
them) is pointed at `docs.html?p=...`; links to internal docs, `LICENSE`, releases and the wiki
stay on GitHub.

### The living desktop (home page)

A desktop drawn in HTML and CSS at the top of the home page, from the alpheus look (not a
screenshot):

- **The bar**: workspaces, a window title, media, volume, battery, the clock, built from the same
  module order as `images/bar.png`, with sample data only (no real names, tracks, SSIDs).
- **The clock ticks** every second; the active workspace changes now and then; **a notification**
  takes its place in the corner, its text replaced every few seconds from a short fixed list
  (battery held at 80 %, a timer, Wi-Fi connected…). Replaced, never slid or faded.
- **The wallpaper**: a plain gradient in the theme's colours (alpheus draws its own wallpaper).
- **Under the desktop**: the theme picker (one swatch per preset; clicking recolours the desktop),
  the bar style picker (a few of the 23 styles: the desktop's bar changes shape), and one line of
  `theme.toml` that shows what the visitor picked (`theme = "ember"`, `style = "islands"`), so
  the picker teaches the real keys (`docs/configuration.md`). The line is **read-only**: it reflects
  the pickers, the visitor does not type in it (builder's call, keeps the JS small).
- **Light and dark**: the desktop follows the system's setting, as the site does: a preset's light
  variant when the system asks for light and the preset has one, its dark one otherwise. No mode
  control in the picker (builder's call).
- With JavaScript off, the desktop shows in Ink, static, the clock at a fixed time.

### The honest statement (home page)

A block of its own, right under the desktop, with the accent bar of the mockup. The text (in
English, the owner checks the wording at review):

> alpheus is built with an LLM (Claude Code), directed by its author. It has no aim beyond daily
> use. The one thing I can prove about it: I run it every day, on my own computer.

Today's "How this is built" paragraph (tests first, guardrails, budgets) follows it, unchanged.

### The doc reader (`docs.html`)

- **Address**: `docs.html?p=<path under docs/>`, for example `docs.html?p=features/bar.md`;
  a heading anchor in the hash (`#configuration`). No `p` opens the docs index (the Start group).
- **The list of pages** is written once in the site (a small JS or JSON manifest), grouped:
  *Start* (`install.md`, `configuration.md`, `cli.md`, `compositors.md`), then the groups of
  `docs/features/README.md` (In the bar, Panels and overlays, Behind the scenes, The control
  center), then *Cost* (`measurements.md`, `comparison.md`: the home page and How it fits cite
  them; builder's call).
- **The manifest and the version live together** (one file, e.g. `site/docs.js`) and change
  together at release: the manifest lists the pages that exist **at the tag**. A feature page that
  lands on `main` before a release joins the manifest, and its Features card, at the next release
  (builder's call). The navigation column is drawn from it, the current page highlighted. Only paths in
  this list are fetched: a `p` outside it shows "no such page" (no arbitrary fetch from the URL).
- **Fetching**: `https://raw.githubusercontent.com/mornepousse/alpheus/<tag>/docs/<path>`, where
  `<tag>` is the release version, written in one place of the site (the docs file above). The
  page shows "docs of v0.4.8" and an "edit on GitHub" link to the same file.
- **Rendering**: a small Markdown library (CommonMark with GitHub tables and fenced code), its
  file **served by the site itself**, never from a CDN, with its licence beside it. The library is
  the builder's choice (marked or markdown-it); size under ~50 KB minified.
- **Raw HTML in the Markdown** is not rendered as HTML (the docs are trusted, but the reader stays
  safe if a page ever carries some), except `<br>`, which the docs use inside table cells
  (`notifications.md`) and is let through (builder's call).
- **Links rewritten after rendering**:
  - to another `.md` in the list → `docs.html?p=...` (anchor kept);
  - to another `.md` not in the list, to code (`../../crates/...`), or to any other repository file
    → `https://github.com/mornepousse/alpheus/blob/<tag>/<resolved path>`;
  - images (`../images/...`) → `raw.githubusercontent.com/.../<tag>/<resolved path>`;
  - external links unchanged.
- **Table of contents**: built from the page's `##` and `###` headings, each heading given an id in
  GitHub's slug style, so the anchors the docs already use between pages (`configuration.md#style`)
  still land.
- **Loading and failure**: a short "loading" line while the fetch runs; on failure (offline, GitHub
  down, page missing at the tag) a line saying so and a link to the file on GitHub.
- **Without JavaScript**: a `<noscript>` line sending the reader to the docs on GitHub at the tag.
- **Title**: the page's `<title>` becomes the Markdown's first heading.

### Look: less dull

Within Ink and the existing tokens: the living desktop is the main change. The builder may raise
the accent's presence (active menu entry, current page in the navigation column, code block
headers), but no new colours outside the Ink tokens on the site's own pages (the desktop demo uses
the presets' colours, that is its purpose).

### `site/check.sh`

- It accepts `<script src>` pointing at a file of the site; it still refuses an inline script
  from another host and any `<script src>` from another host.
- It checks that every path of the docs manifest exists in `docs/` of the checked-out tree (the
  tree is `main`, a superset of the tag's docs, so a renamed or removed page is caught).
- It keeps every other check; its size budget gains the JS files.
- The fetch target (`raw.githubusercontent.com`) lives in JavaScript, not in an HTML attribute,
  so the "no external resource" check of attributes is unchanged.

### Release

`docs/releasing.md` gains one step: update the version and the manifest in the site's docs file
at the tag, and the Features cards of new pages. Until it
is updated, the site keeps showing the previous release's docs, which still match a released
version.

## Constraints

- Everything in the repository is English (pages, comments, commit messages).
- Nothing loaded from another host but the Markdown files and doc images from
  `raw.githubusercontent.com` at the pinned tag. Fonts and JS are served by the site.
- No cookies, no storage, no tracking.
- The home page stays light: the desktop is HTML and CSS plus a few hundred lines of JS at most;
  one timer for the clock, one for the notification, both stopped when the tab is hidden.
- Screenshots stay those of `site/images/` (sample data, anonymised).

## Left to the builder

- The Markdown library, among marked and markdown-it, by size and table support.
- Which bar styles the picker offers (a handful that look different from each other).
- The exact sample notifications, within the fixed list's spirit (no real data).
- The manifest's format (JS or JSON).
- The desktop's exact proportions, within mockup A.
