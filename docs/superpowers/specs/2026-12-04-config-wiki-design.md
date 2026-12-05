# Configuration wiki: design

Date: 2026-12-04. Status: draft, awaiting the owner's approval.

## Intent

alpheus is public and its configuration is fully documented in `docs/configuration.md`: every key,
default and bound, section by section (1083 lines). That page answers "what does key X do?". It does
not answer the question a newcomer arrives with: "I want my bar to do Y; what do I write?".

The wiki fills that gap: **recipes by use case, with concrete examples, for new users**, published
on the repository's **GitHub Wiki** (already enabled, empty today). It does not replace
`configuration.md`; every recipe links to the reference for the full list of keys.

## Goals

- A newcomer can go from an empty `~/.config/alpheus/` to a configuration that fits them by
  following recipes, copying working examples.
- Every TOML example on the wiki is **proved to load** by the real loader in `cargo test`, so that a
  renamed or removed key breaks the build in the commit that renames it, never a user's bar.
- The wiki is published automatically from the repository; nobody maintains two copies.

## Non-goals

- Not a second reference: no exhaustive key tables on the wiki. `configuration.md` stays the single
  reference and is not changed by this work (except, at most, a link to the wiki).
- No generation of pages from `config.rs`.
- No editing on github.com: the wiki's web editor is not a source (see Constraints).
- No translation: the wiki is in English, like the rest of the repository.

## Anti-goals

- An example on the wiki that does not load. Because `bar.toml`, `launcher.toml`, `config.toml` and
  `displays.toml` reject unknown keys, a stale key makes the **whole file** fall back to defaults with
  only a warning on stderr; the newcomer, who copied it, sees "nothing works" and no reason why.
- Recipes that drift into marketing or restate the README. Same tone as the docs: plain, factual
  (`docs/STYLE.md`).
- Anything in a recipe that would be private data (real SSIDs, device names, app names beyond
  generic well-known examples): same rule as fixtures.

## Constraints

- The GitHub Wiki is a separate git repository (`mornepousse/alpheus.wiki.git`), invisible to CI and
  tests. Hence the sources live in the main repository and are pushed to the wiki.
- A publication overwrites the wiki: an edit made on github.com is lost at the next publication.
  The wiki's Home page says so, with a link to the sources.
- The wiki repository exists only after a first page has been created on github.com. **One-time
  manual step for the owner** before the first publication.
- Lightness rules do not apply at runtime (nothing ships in the binaries), but the test adds no new
  dependency: it uses the crates' own loaders.

## Approaches

Considered:

- **A. Sources in the repository, published by CI (chosen by the owner).** Pages in `docs/wiki/`,
  examples as real TOML files tested by a Rust test, a workflow pushing `docs/wiki/` to the wiki on
  each change on `main`. Examples cannot rot; review goes through pull requests. Cost: no editing on
  github.com, and a token that can write to the wiki.
- **B. Wiki written directly on github.com.** Free editing, no CI. Rejected: nothing checks the
  examples, which is exactly the anti-goal.
- **C. Tested examples in the repository, wiki linking to them.** Rejected: the GitHub Wiki cannot
  include a file from the repository, so the reader gets links instead of the example in front of
  them.

## Design

### Layout

```
docs/wiki/
  Home.md                 # what the wiki is, the recipe list, "edit in the repository" notice
  _Sidebar.md             # the recipe list, shown on every page
  Getting-started.md
  Choosing-modules.md
  Theme.md
  Plugging-in-your-tools.md
  Notifications.md
  Launcher.md
  Your-compositor.md
  Power-menu-and-hooks.md
  examples/
    <recipe>-<variant>.<file>.toml   # e.g. minimal-bar.bar.toml, wallpaper-colours.theme.toml
```

File names follow GitHub Wiki conventions (`Home.md`, `_Sidebar.md`, a page per file, hyphens for
spaces). The second extension of an example names the configuration file it is
(`bar`, `launcher`, `theme`, `config`), which tells the test which loader to use.

### The recipes

Each page answers one situation a newcomer arrives with. Shape of a page: the situation in one or two
sentences, one or more examples (each a complete, copyable file or a clearly delimited section of
one), what to do to apply it (restart the daemon, nothing for the theme...), what to check when it
does not work, and a link to the matching section of `configuration.md`.

1. **Getting started**: where the files go (`$XDG_CONFIG_HOME/alpheus/`), which file is read when
   (`bar.toml` at the daemon's start, theme live, `launcher.toml` at each open, `config.toml` at the
   control center's start), how to restart `alpheus-demon`, where warnings go, and the
   "one typo discards the whole file" trap.
2. **Choosing modules**: a minimal bar for a modest machine, reordering, adding `keyboard`; the rule
   that a `modules` list of your own must name every module you want.
3. **Theme**: a preset, the wallpaper's colours (matugen), light/dark mode, the bar's opacity.
4. **Plugging in your tools**: your terminal, mixer and network tool instead of the defaults
   (`open_tab`, `wifi_more`, `vpn_more`, `mixer`, `[bindings.*]`).
5. **Notifications**: muting or dropping one app (`[[notifications.rules]]`), do not disturb.
6. **Launcher**: terminal command, mode prefixes, command sources.
7. **Your compositor**: the external commands (`[workspaces] command`, launcher's `focus`, `wm-set`)
   per compositor, pointing at `docs/compositors.md` for the table of calls.
8. **Power menu and hooks**: `[[power.entry]]` rows of your own, `[hooks]`.

### The examples test

A test (integration test of `alpheus-daemon`, which depends on `alpheus-common`) walks
`docs/wiki/examples/`, and for each file:

- picks the loader from the second extension: `bar` → `BarConfig::load`, `launcher` →
  `LauncherConfig::load`, `theme` → `alpheus_common::theme::settings::parse_settings`, `config` →
  `alpheus_common::config::Config::load`;
- asserts **no warning** (`None` / empty `Vec`): for the strict files that means the file was
  accepted; for the lenient `theme.toml` it means no key was ignored;
- fails on a file with an unknown second extension, so that a misnamed example is not silently
  skipped;
- fails if the directory holds no example (the walk itself is proved to run).

A second check keeps pages and examples in step: every TOML block in a page is the content of an
example file, and every example file appears in a page. Mechanism left to the builder (see below);
what matters is that a TOML block typed directly into a page, untested, fails the build.

Only fenced blocks tagged `toml` are paired and tested; shell lines and compositor snippets (sway,
mango...) in other fences are free, untested, and kept short. (Designer's call.)

The loaders check keys, types and bounds, not whether a named command or path exists (checked in
`config.rs`, `launcher/config.rs`, `theme/settings.rs`): an example may name `foot`, `wiremix` or
`matugen` and still load without a warning on a machine that lacks them. (Checked by the designer.)

Mutation to prove it bites: rename a key in one example, the test fails; edit a TOML block in a page
without the file, the second check fails.

### Publication

A workflow `.github/workflows/wiki.yml`, modelled on `pages.yml`:

- on push to `main` touching `docs/wiki/**` or the workflow, and `workflow_dispatch`;
- runs the examples test first (a broken example is never published), then clones
  `alpheus.wiki.git`, replaces its content with `docs/wiki/` (pages and `examples/` excluded or kept,
  builder's call), commits with a fixed message and pushes;
- one run at a time (`concurrency`), pinned action versions, `persist-credentials: false` on the
  main checkout, like the other workflows.

### Links

- Wiki pages link to each other by page name, and to the repository's files (`configuration.md`,
  `compositors.md`) by absolute URL on `main`
  (`https://github.com/mornepousse/alpheus/blob/main/docs/...`): the wiki cannot resolve relative
  paths into the main repository. (Designer's call.)
- README and the site's "configuration" paragraph gain one line pointing at the wiki for recipes,
  keeping `configuration.md` as the reference. (Site text follows the man-page tone, no marketing.)

## Left to the builder

- How the page/example pairing is enforced: examples inlined into pages by a small generation step
  (with a test that the committed pages are up to date), or pages holding the blocks and the test
  extracting and comparing them. Pick the simpler one; no new dependency.
- Whether `GITHUB_TOKEN` with `contents: write` can push to the wiki repository; if not, say so and
  stop: a deploy key or personal token is the owner's to create.
- Whether `displays.toml` gets an example
  at all (it is written by the Displays tab; probably not).
- The exact wording of each recipe, within the shape above.

## Owner's one-time steps

- Create a first page on the repository's Wiki tab so that `alpheus.wiki.git` exists.
- If `GITHUB_TOKEN` cannot push to the wiki: create the credential the workflow will use.
