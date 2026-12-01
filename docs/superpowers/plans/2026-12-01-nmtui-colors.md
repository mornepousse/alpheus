# nmtui colors Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository, one `alpheus-implementer` takes the whole batch, then one `alpheus-reviewer` reviews it (`AGENTS.md`, Token economy).

**Goal:** every tool the control center launches gets a readable `NEWT_COLORS` palette in the terminal's own colors, unless the user set `NEWT_COLORS` or `NEWT_COLORS_FILE`.

**Architecture:** a constant and a pure decision function in `crates/alpheus-center/src/external_tools.rs` (environment lookup in, optional value out); `ProcessLauncher::run` asks it with `std::env::var_os` and sets the child's variable through `Command::env`. Nothing else changes: no file, no config key, no thread.

**Tech Stack:** Rust std (`std::process::Command`, `std::ffi::OsString`), the crate's existing unit tests.

**Spec:** `docs/superpowers/specs/2026-12-01-nmtui-colors-design.md`

**Branch:** `feat/nmtui-colors`, created from `main`. `main` carries an uncommitted `AGENTS.md` change and the untracked spec: they are the owner's, never staged by a task (the spec is committed once, by Task 3, by name).

## Global Constraints

- The palette, verbatim, as one string with no whitespace (entries joined by `;`):
  `root=white,default;window=white,default;border=blue,default;shadow=default,default;title=brightblue,default;button=white,gray;actbutton=black,blue;compactbutton=white,default;checkbox=white,default;actcheckbox=black,blue;entry=white,black;disentry=gray,default;label=white,default;listbox=white,default;actlistbox=black,blue;sellistbox=black,blue;actsellistbox=black,blue;textbox=white,default;acttextbox=black,blue;helpline=gray,default;roottext=gray,default;emptyscale=,black;fullscale=,blue`
- `NEWT_COLORS` set (even to an empty string) or `NEWT_COLORS_FILE` set → the child inherits the environment untouched.
- No new dependency, thread, file, config key or log line.
- Tests never run `nmtui` or any session tool: the pure function, `FakeLauncher`, or `sh` only.
- English everywhere in the repository; one logical change per commit, `type(scope): …`, trailers `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **The wiring, not only the function.** A pure function that is right but never called leaves nmtui blue. Task 2's `sh` test pins that the child sees the value the function decided.
2. **A user's own palette.** `NEWT_COLORS=""` exported to silence colors, or a `NEWT_COLORS_FILE`, must win; Task 1 pins both, the empty case explicitly.
3. **A typo in the constant.** newt drops a malformed entry silently; Task 1 checks every entry's shape and name against newt's 23 names, and the whitespace ban.
4. **Tests that depend on the developer's environment.** A test reading the real environment would pass or fail depending on whether the developer exports `NEWT_COLORS`; Task 1 passes a closure, Task 2 computes its expectation from the same environment it runs in.
5. **A custom `[quick] wifi_more` argv** (`["foot", "-e", "nmtui"]`) runs without the palette: not handled, documented in Task 3.

---

- [x] Lot 1 : palette, wiring, docs (Tasks 1 to 3)

  Done 2026-12-01 (676eed76, 04e823a3, d21b1f9f). Deviation: Task 2 reads the environment in `app/run.rs` (`launcher`, through `process_env`) and hands the decision to `ProcessLauncher`, because the guardrail `nothing_but_the_real_entry_point_reads_the_process_environment` forbids reads in `external_tools.rs`. Measured: stripped `alpheus` 2,094,080 bytes on both sides; PSS within 4 KB of main. Left: Task 3 Step 5, the owner's visual check.

### Task 1: the palette and the decision

**Files:**
- Modify: `crates/alpheus-center/src/external_tools.rs` (constant and function above `ProcessLauncher`, tests in the existing `mod tests`; module doc: one bullet saying the launcher adds the newt palette unless the user set one)

**Interfaces:**
- Produces:
  - `pub const NEWT_PALETTE: &str` (the Global Constraints string)
  - `pub fn newt_colors(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<&'static str>`: `Some(NEWT_PALETTE)` when `var("NEWT_COLORS")` and `var("NEWT_COLORS_FILE")` are both `None`, else `None`. Doc comment cites newt's rule (`newtInit` ignores the file whenever `NEWT_COLORS` is defined, even empty) and points to the spec's feature page.

- [ ] **Step 1: Write the failing tests** in `mod tests`:

```rust
fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
}

#[test]
fn the_palette_is_added_when_the_user_set_none() {
    assert_eq!(newt_colors(env(&[])), Some(NEWT_PALETTE));
    assert_eq!(newt_colors(env(&[("TERM", "foot")])), Some(NEWT_PALETTE));
}

#[test]
fn a_user_newt_colors_wins_even_empty() {
    assert_eq!(newt_colors(env(&[("NEWT_COLORS", "root=red,black")])), None);
    assert_eq!(newt_colors(env(&[("NEWT_COLORS", "")])), None);
}

#[test]
fn a_user_newt_colors_file_wins() {
    assert_eq!(newt_colors(env(&[("NEWT_COLORS_FILE", "/x")])), None);
}

#[test]
fn every_palette_entry_is_well_formed_and_known_to_newt() {
    const NAMES: [&str; 23] = ["root", "border", "window", "shadow", "title", "button",
        "actbutton", "checkbox", "actcheckbox", "entry", "label", "listbox", "actlistbox",
        "textbox", "acttextbox", "helpline", "roottext", "emptyscale", "fullscale",
        "disentry", "compactbutton", "actsellistbox", "sellistbox"];
    assert!(!NEWT_PALETTE.chars().any(|c| c.is_whitespace() || c == ':'));
    let entries: Vec<&str> = NEWT_PALETTE.split(';').collect();
    assert_eq!(entries.len(), NAMES.len());
    for e in entries {
        let (name, colors) = e.split_once('=').expect(e);
        assert!(NAMES.contains(&name), "{name}");
        let (fg, bg) = colors.split_once(',').expect(e);
        assert!(!bg.contains(','), "{e}");
        assert!(!(fg.is_empty() && bg.is_empty()), "{e}");
    }
}
```

- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-center external_tools 2>&1 | tail` — Expected: compile error, `newt_colors` / `NEWT_PALETTE` not found.

- [ ] **Step 3: Implement** `NEWT_PALETTE` and `newt_colors` as in Interfaces (`var(..).is_none()` on both names; no `to_str`, an empty value is still `Some`).

- [ ] **Step 4: Run** the same command — Expected: all `external_tools` tests pass.

- [ ] **Step 5: Prove the tests bite.** Each mutation, run, see the named test fail, revert: (a) check only `NEWT_COLORS` → `a_user_newt_colors_file_wins` fails; (b) treat an empty `NEWT_COLORS` as unset → `a_user_newt_colors_wins_even_empty` fails; (c) put a space after one `;` in the constant → `every_palette_entry_…` fails; (d) rename `sellistbox` to `selistbox` → same test fails.

- [ ] **Step 6: Commit** `feat(center): newt palette for the tools the control center opens` (stage `crates/alpheus-center/src/external_tools.rs` by name).

### Task 2: the launcher sets it

**Files:**
- Modify: `crates/alpheus-center/src/external_tools.rs` (`ProcessLauncher::run`, one test)

**Interfaces:**
- Consumes: `newt_colors`, `NEWT_PALETTE` (Task 1).

- [ ] **Step 1: Write the failing test** (real launcher, `sh` only; the expectation comes from the environment the test runs in, so a developer's own `NEWT_COLORS` does not break it):

```rust
#[test]
fn the_real_launcher_hands_the_palette_to_the_tool() {
    let expected = match newt_colors(|k| std::env::var_os(k)) {
        Some(p) => p.to_string(),
        None => std::env::var("NEWT_COLORS").unwrap_or_else(|_| "unset".into()),
    };
    let mut l = ProcessLauncher;
    let script = r#"[ "${NEWT_COLORS-unset}" = "$1" ]"#;
    assert_eq!(l.run(&["sh".into(), "-c".into(), script.into(), "sh".into(), expected]), Ok(()));
}
```

- [ ] **Step 2: Run** `nix develop -c cargo test -q -p alpheus-center the_real_launcher_hands 2>&1 | tail` — Expected (in an environment without the two variables): FAIL, `sh exited with an error`.

- [ ] **Step 3: Implement** in `ProcessLauncher::run`: build the `Command`, and when `newt_colors(|k| std::env::var_os(k))` is `Some(p)`, `.env("NEWT_COLORS", p)` before `.status()`. One comment line: only newt programs read it, the others ignore it.

- [ ] **Step 4: Run** `nix develop -c cargo test -q -p alpheus-center 2>&1 | tail` — Expected: all pass.

- [ ] **Step 5: Prove it bites:** remove the `.env(..)` call → the new test fails; restore.

- [ ] **Step 6: Commit** `feat(center): the launcher hands the newt palette to the tool`.

### Task 3: docs, changelog, checks

**Files:**
- Modify: `docs/features/control-center.md` (Network: a short paragraph after the Edit connections one, around line 447; `What it costs`, around line 522)
- Modify: `docs/features/quick-settings.md` (the `wifi_more` row, line 299, or the paragraph at line 79)
- Modify: `CHANGELOG.md` (new `## Unreleased` above `## [0.4.0]`)
- Add: `docs/superpowers/specs/2026-12-01-nmtui-colors-design.md` (already written, committed as is)

- [ ] **Step 1: Write the docs.** control-center.md: the tools open in the terminal's own colors (dark text on blue for what is active or selected), through `NEWT_COLORS`; a user's `NEWT_COLORS` (even empty) or `NEWT_COLORS_FILE` wins; only newt programs (nmtui, nmtui-edit) read it. Costs: a constant string, nothing while no tool is open. quick-settings.md: a custom `wifi_more` / `vpn_more` argv runs as given, without the palette (set `NEWT_COLORS` in it, e.g. `["env", "NEWT_COLORS=…", "foot", "-e", "nmtui"]`, or export it in the session). CHANGELOG: one `### Changed` entry linking the control-center page.

- [ ] **Step 2: Measure** per `docs/measurements.md`: the `alpheus` binary's size and its RSS at rest on the Network tab, release build, back to back against `main` in its own target directory. Expected: no change beyond noise; the figure goes in the cost line.

- [ ] **Step 3: Run the checks:** `nix develop -c cargo fmt --all --check`, `nix develop -c cargo clippy --workspace --all-targets -- -D warnings`, `nix develop -c cargo test -q --workspace 2>&1 | tail` — Expected: clean, all pass (guardrails included: no log line was added).

- [ ] **Step 4: Commit** `docs(center): newt palette, how to override it, the wifi_more caveat` — stage the three docs and the spec by name; read `git diff --cached` first (no `AGENTS.md`).

- [ ] **Step 5: Owner check (visual, by Mae):** open Network → Choose a network and Edit connections from the control center; the palette matches the one validated on foot.
