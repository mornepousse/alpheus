# Splitting alpheus into four repositories

Status: design, approved in principle by the owner on 2026-12-29; this page is the spec the plan
follows. Base: main at fd8f7d3be (0.4.11).

## Why

alpheus is one Cargo workspace of 35 crates with one judge (`crates/alpheus-arch`), one CI and one
docs tree. The judge ties every living document to the code, so a change in one product touches the
docs, tables and tests of all of them: since 2026-12-26 one commit in three touched the docs or the
judge. The owner judged that going on this way is a flight forward. The split gives each product
its own repository, docs, judge and CI; what crosses a repository boundary is either a pinned Cargo
dependency or a run-time contract written down in one place. These are products, not plugins: no
dynamic loading, no new process.

## The owner's decisions (2026-12-29)

**Revised the same day, after three outside critiques:** only steps 1 to 3 are done now: the four
products are separated inside the present repository (each with its group of crates, its judge
rows, its CI job and its docs). Separate repositories (steps 4 to 7) wait for a decision after a
few weeks, taken on a measure: do changes stay inside one product? The critiques found that a core
change would cost about 12 steps and 4 CI runs across repositories, that the center would receive
core twice when pins drift (it builds core directly and through alpheus-ipc), that the sway harness
would be copied, and that publishing repositories cannot be undone. The repository keeps the name
`alpheus` (its site and 53 links); the product folders inside it are named `shell`, `control`,
`guard` and `core`. Everything below about separate repositories describes the option kept for
that later decision.

The first decisions:


- Four separate Git repositories, one per product.
- Names say what each holds: `alpheus-shell` (the present repository, renamed: it keeps its
  history, tags and site; GitHub redirects the old address), `alpheus-control` (the control
  center), `alpheus-guard` (the lock, polkit, keyring, pinentry and Wi-Fi cards), `alpheus-core`
  (the shared foundation). The owner renames the repository on GitHub.
- Program names do not change (`alpheus` is still the control center, `alpheus-demon` the bar):
  they are contracts.
- The three new repositories keep the history of their files, extracted with `git filter-repo`.
- One site, the shell's: it shows the shell's docs and links to the other repositories' docs.
- A last joint release v0.4.12 before the split; then independent versions: foundation starts at
  0.1.0, the three products continue at 0.5.0.

Technical choices (the orchestrator's):

- Binary names are unchanged: they are contracts (C9 to C11, D-Bus service files, a locker's
  `comm`, the owner's idle daemon configuration).
- The shell–center protocol becomes a crate `alpheus-ipc` owned by the shell (the daemon is its
  server). In the foundation, every new verb would be a foundation release.
- `alpheus-wifi-qr` goes to prompts and is found on the `PATH`, with the lookup beside the running
  program kept as a fallback.
- The session VM test goes to prompts (8 of its 11 steps are the lock or polkit).
- Each repository has its own copy of the judge, trimmed to its crates; a shared engine only if the
  copies drift.

## Crates per repository

| Repository | Crates | Lines (with tests) |
|---|---|---|
| alpheus-shell | alpheus-daemon (bin `alpheus-demon`), alpheus-launch, alpheus-launcher, alpheus-launcher-kit, alpheus-bar, alpheus-quick, alpheus-sources, alpheus-sources-dbus, alpheus-session-bus, alpheus-compositor, alpheus-config, alpheus-vocab, alpheus-status, alpheus-notes, alpheus-captures, alpheus-notify, alpheus-shield, alpheus-displays, alpheus-timer, alpheus-popups, alpheus-settings, alpheus-arch, new alpheus-ipc | ~240k |
| alpheus-control | alpheus (bin), alpheus-center | ~33k |
| alpheus-guard | alpheus-lock, alpheus-polkit, alpheus-polkit-prompt, alpheus-keyring-prompt, alpheus-pinentry, alpheus-wifi-qr, alpheus-card | ~19k |
| alpheus-core | alpheus-common (cut down), alpheus-base, alpheus-paint, alpheus-surface | ~16k after the cut |

Boundary crates:

- alpheus-config and alpheus-vocab are named by shell crates only.
- alpheus-card is named by the prompts only; the daemon names it in tests that move to prompts.
- alpheus-launch depends on alpheus-common only and is the socket's client: shell.
- The center links alpheus-common and nothing else; base, paint and surface are not its.

## What the foundation keeps

alpheus-common is cut by who uses each module.

- **Stays (~9.8k), used by two or three products:** `exec`, `theme` (with `mode_file`), `secret`,
  `files`, `paths`, `process`, `text`, `local_time`, the test-only `temp_path`, and `config::font`
  (the `[font]` reader paint, the card, the lock and polkit-prompt use).
- **To alpheus-ipc, in the shell (~10k), the shell–center contract:** `launcher_ipc`, `wire`,
  `center_control`, `settings` keys, `dnd` choices, `backends::daemon`; the shared readers and file
  formats `displays`, `radios` (with `quick_argv`), `backends::{sound, bluetooth, network}`,
  `backends::power::session_commands`, `config::power_menu`, `config::terminals`,
  `diagnostics::query::preset`.
- **To the center (~6.8k):** `config::center` (config.toml), `diagnostics` but `query`, and the
  rest of `backends` (airplane, battery, brightness, diagnostics, the displays, notifications,
  settings and shield clients, energy, keyboard light, night light, portal, env).
- **Stay in core because both sides use them** (found by `use` sites, not names; moving them
  creates cycles): `backends::{error, result}` (the readers in alpheus-ipc and the center's
  backends), `config::toggle_state` (the center's energy and power backends and alpheus-config),
  `config::toml_errors` (`session_commands` and alpheus-config).
- `crates/alpheus-daemon/tests/wiki.rs:3` reads `config::center::Config` to check the wiki's
  config.toml examples: that test moves to the control group.
  The center's re-exports of these modules become plain modules.
- **To prompts:** `polkit_request`, as a module of alpheus-polkit or a small crate.
- **To the shell's alpheus-config:** `retired`.

The foundation then holds no protocol: it changes when the executor, the theme or the drawing
change, not when a verb is added. `the_foundation_carries_no_display_dependency` stays with it.

## How the repositories consume each other

- Cargo git dependencies pinned by tag; Cargo.lock holds the revision. Foundation depends on
  nothing; shell and prompts on foundation; the center on foundation and on the shell's
  alpheus-ipc. No cycle.
- A foundation change: a pull request, its CI and a tag in foundation, then `cargo update -p
  alpheus-common` and CI in each product. A product may stay on an older tag; this is safe while
  the theme and font file formats stay backward compatible (C5, C8).
- Local work across repositories uses a path override outside the repositories, never committed.
- Nix: each flake keeps today's package builder, with `cargoLock.outputHashes` for the git
  dependencies. The font directory the paint crate needs at build time is copied into the shell's
  and the prompts' flakes. The foundation's flake has a dev shell and checks, no packages.
- The owner's NixOS flake goes from one input to three, each following its nixpkgs: `alpheus-shell`
  (`alpheus-demon`, `alpheus-launch`), `alpheus-control` (`alpheus`), `alpheus-guard`
  (`alpheus-lock`, `alpheus-polkit`, `alpheus-pinentry`, `alpheus-keyring-prompt`,
  `alpheus-wifi-qr`). No umbrella flake: it would tie the products together again.

## Run-time contracts

Written once, in `docs/contracts.md` of the shell repository; every other repository links to it.

| # | Contract | Owner | Rule |
|---|---|---|---|
| C1 | The socket `$XDG_RUNTIME_DIR/alpheus-launcher.sock`, header `alpheus-launcher/1 <verb>` | shell (alpheus-ipc) | `/1` changes only on a break; a new verb meets the "older" refusal on an old daemon |
| C2 | Reply bodies: battery, night light, shield devices, displays | shell | with C1 |
| C3 | The managed center window: per-token control socket and lock file | shell (alpheus-ipc) | with C1 |
| C4 | The settings keys; `settings set/check/reset`; the state `settings.toml` | shell | with C1 |
| C5 | bar.toml `[quick]` and `[power]` read by the center; `[font]` read by the lock and cards | shell (schema), foundation (`[font]` reader) | readers ignore other tables; these keys are never renamed without a deprecation period |
| C6 | launcher.toml's terminal commands, read by the center | shell (alpheus-ipc) | as C5 |
| C7 | displays.toml profiles, written by the center, read by the daemon | shell (alpheus-ipc) | an invalid file is refused, never overwritten |
| C8 | theme.toml and colours, the state `[theme]`, the run-time mode file | foundation | backward compatible only |
| C9 | The binary `alpheus-lock`, started by name | prompts | name frozen |
| C10 | The binary `alpheus-wifi-qr [--uuid U]` | prompts | name and arguments frozen; found on the `PATH` |
| C11 | A locker recognised by its process name (the timer's shutdown countdown) | prompts names it, shell lists it | name frozen |
| C12 | The center opened on a diagnostics preset (the `center` verb) | shell (alpheus-ipc) | with C1 |
| C13 | Folder names `~/.config/alpheus/`, `$XDG_RUNTIME_DIR/alpheus/`, the state folder | foundation | frozen |
| C14 | The build-time font folder the paint crate reads | foundation documents it, each flake sets it | — |

alpheus-ipc ships golden fixtures (request and reply bytes, a sample displays.toml, bar.toml's
`[quick]` and `[power]`); the center runs them at its pinned tag, so a protocol change shows when
the center moves to a new tag, not at run time. The shell's CI may also build the center's last tag
against the shell's head.

## Tests that span products

- The prompts' tests in `crates/alpheus-daemon/tests` (keyring, pinentry, polkit and wifi-qr:
  headless, memory, private bus, guardrails; ~3.2k lines) and their harness helpers move to
  prompts, in a test-only crate; their eleven sibling builds become builds of the same repository.
- The headless sway harness is copied: in full in the shell, trimmed in prompts. The center needs
  no sway.
- `guardrails_center.rs` and `guardrails_secret.rs` stay in the shell (they check daemon files).
- The ratchet lists are split by product; `crates/alpheus-common/tests/boundaries.rs` is split by
  repository's Cargo.lock.
- The judge: one copy per repository. The shell keeps the rules, the vocabulary snapshot, tidy and
  edges; the others keep edges, living documents, tidy and the crate pages. Each gets a new row: no
  crate names a crate of another product except foundation (and alpheus-ipc in the center).
- `tests/vm` goes to prompts, with the shell and the center as flake inputs that follow the host's.
- `tests/site`, `site/` and the Pages workflow stay in the shell.
- Each repository gets its own CI; the headless and private-bus jobs run in the shell and prompts.
- Each repository gets the same session hooks (the judge guard that refuses to start a program on
  the owner's session).

## Docs

- `docs/features/`: `lock.md`, `polkit.md`, `keyring-prompt.md` and a new `wifi-qr.md` (cut from
  `network.md`) to prompts; `control-center.md` to the center; `settings.md` splits into the verbs
  (shell) and the tab (center); `themes.md`'s file formats to foundation, the reload stays in the
  shell; the rest stays in the shell.
- `decisions.md`: each section goes where its subject lives, with its date and title (about 19
  sections to prompts, 12 to the center, a few to foundation).
- `configuration.md`: bar.toml, launcher.toml and displays.toml stay; config.toml and the center's
  command line go to the center; theme.toml to foundation.
- `cli.md`, `ARCHITECTURE.md`, `install.md`: one per repository. STYLE.md, CONTRIBUTING.md and
  GLOSSARY.md are copied and trimmed; the foundation's STYLE.md is the reference.
- The released CHANGELOG sections stay in the shell's history; each new repository starts with
  "Split from alpheus v0.4.12".
- Each crate's AGENTS.md and MAP.md go with the crate.

## History

- The shell keeps the present repository (renamed `alpheus-shell`), history and tags; the split is
  ordinary commits that delete the moved crates. The flake URL `github:mornepousse/alpheus` follows
  GitHub's redirect, but the owner's flake input is updated to the new name; the Pages site's
  address changes with the repository's name (Pages does not redirect), so the rename is done at
  step 7 together with the site's new address.
- The new repositories are filtered with `git filter-repo`. The path list must hold every earlier
  path of their files: crates were cut in place in waves, so the old paths are collected with
  `git log --name-status -M` first, or the history before a move is lost. The monorepo's tags are
  not carried.

## Migration, with a safe point after each step

No contract C1 to C14 changes between steps 1 and 7.

0. **Release v0.4.12** from the present repository, once the clean-up branch is merged. Safe
   point: a release the owner's machine runs; the site's check is green again.
1. **Cut alpheus-common in place:** create `crates/alpheus-ipc`, move the center, polkit and shell
   modules, one green commit per module, the judge tables in the same commit. Nothing visible
   changes.
2. **Make the remaining cross-product links run-time only, in place:** wifi-qr on the `PATH`; the
   prompts' tests out of `alpheus-daemon/tests`; the ratchet lists and `boundaries.rs` split; the
   daemon's dev-dependencies on keyring-prompt and the card gone.
3. **Prove the cut in the monorepo:** a judge rule for the four product groups, and a CI matrix in
   which each group builds and tests with its own crates only. If this fails, the split is not
   ready.
4. **Extract foundation**, tag 0.1.0; the monorepo switches its four foundation crates to the git
   dependency.
5. **Extract prompts.** The owner switches the lock, polkit, pinentry, keyring prompt and wifi-qr
   to the `alpheus-guard` input, runs the VM test, then a real lock. Rollback: the input back.
6. **Extract the center.** The owner switches the center's input. An old daemon still answers: C1
   does not change.
7. **The shell repository:** delete the moved crates, trim the docs and the site, tag 0.5.0.

The owner's machine runs `alpheus-demon` throughout; steps 5 and 6 change only other binaries, and
step 7 rebuilds the daemon from the same code. The keyring's D-Bus service files and the polkit
unit get new store paths at step 5: applied by `nixos-rebuild switch`, never by hand.

## Risks

- A contract breaks silently (a schema the center still reads the old way): the golden fixtures,
  `docs/contracts.md`, and the optional cross-build job.
- Copied code (the test harness, the judge, the flake builder, CI files, STYLE.md): accepted until
  two copies drift for real.
- Two foundation tags in use at once: safe only while C8 and C13 stay backward compatible; a format
  change needs a compatibility period.
- History lost across in-place moves if the path list misses an old path.
- A center feature that needs a daemon change takes two releases: the visible cost of separate
  repositories; an old daemon already answers with the "older" refusal.
- Without the prompts package, the center's Share row and the Tools item hide themselves, as the
  center already does when the binary is missing.

## For the later decision on separate repositories

The critiques of 2026-12-29 leave these conditions, to settle before step 4 if it ever comes:

- The center must receive core once: either alpheus-ipc names no core type in its public items (a
  judge rule), or the center pins core at exactly the shell tag's pin, checked by `cargo tree -d`
  in its CI.
- Nix: `cargoLock.allowBuiltinFetchGit = true` rather than one `outputHashes` entry per pin; the
  font folder exported once by core's flake (`lib.fontDir`), not copied.
- The sway harness and the CI setup become a test-support crate and reusable workflows in core,
  never copies (the harness carries the kill logic of the 2026-11-26 incident).
- History: a file-level `--paths-from-file` built with `git log --follow` from each file at the
  tip, `--prune-empty`, tags dropped, a README line pointing to the older history.
- At step 5 the lock is switched alone first, with a real lock and unlock, before polkit and the
  keyring prompt.
- Steps 4 to 7 run back to back: once core is a git dependency, each core edit costs a tag.

