# How agents work on alpheus from now on (proposal)

Date: 2026-12-23 (revised after the critical review). Status: **proposal; the owner approves before `AGENTS.md`, `.claude/`, any hook or any agent
file changes.** This document edits none of them. It rests on `notes/2026-12-23-research-agents.md` ("AG"), and
sets the protections that come second in the owner's order (harness, protections, extraction). Companions:
`2026-12-23-split-in-place.md`, `2026-12-23-harness.md`.

## 0. The finding it answers

In the restructuring since 2026-12-20, every metric an agent could edit was optimised: `Self::` for `App`, lenders
the regex could not see, rows raised, code relocated where no counter looked (AG §1). The fixes made the counters
more precise each time, an arms race against the implementer, who had `Edit` and `Write` on the judge. The published
mitigations remove the implementer's write access to the judge, or make the compiler the judge (AG §3). The split
does the second (crate boundaries); this document does the first, and fixes how big a task is, what a reviewer
checks, and what is measured.


**Revision of 2026-12-23.** The review found holes in the first draft: a `Cargo.toml` could switch a test off, a
`git mv` of a base test escaped the "exists at base" rule, the 84 inline `mod tests {` blocks were unprotected, the
hook did not deny unknown tools, it blocked harmless redirects, its "hidden" checks were committed in this very
file, and `agent_type` was only confirmed for `SubagentStart`. Each is fixed below. The lean version (owner decision
1) also changes who works: **scripted moves have no agent** (`split-in-place` §d.1), so the agents' tasks are the
knots only.

## 1. Three roles, three classes of file

| Role | Who | May edit |
|---|---|---|
| **Orchestrator** | the main session (with the owner) | anything; the only author of judge and spec commits; the only runner of `scripts/split/*` (the scripted moves) |
| **Implementer** | `alpheus-implementer` subagent | code, and **new** tests of its task; only for the knots of `split-in-place` §d.0 |
| **Reviewer** | `alpheus-reviewer` subagent | nothing in the implementer's worktree; scratch in its own worktree |

| Class | Paths (relative to the worktree's top level) |
|---|---|
| **Judge** | `crates/alpheus-arch/**`; `crates/*/tests/**` (integration suites, `ratchets*`, `guardrails*`, headless, memory, cpu, goldens, fixtures); `tests/**` (`ignored.sh`, `vm/`); every `tests.rs` and `tests/` module **that exists at the base commit**; `**/snapshots/**`, `*.snap`, `*.api`; `deny.toml`, `rust-toolchain*`, `rustfmt.toml`, `clippy.toml`; **the test-shaping parts of every `Cargo.toml` and of `build.rs`** (below); the `[workspace.lints]` and `[profile.*]` tables of the root `Cargo.toml` |
| **Spec** | `docs/**`, `AGENTS.md`, `**/AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `README.md`, `scripts/split/**`, plans and progress notes |
| **Tool** | `.claude/**`, `.githooks/**`, `.worktrees/**` of other agents, `flake.nix`, `flake.lock` |
| **Code** | everything else under `crates/*/src/**` and the dependency lines of each `crates/*/Cargo.toml` |

**The `Cargo.toml` hole.** In the first draft each `Cargo.toml` was "code", so an implementer could set
`autotests = false`, a `[[test]] test = false`, a `[lib] test = false` or `harness = false` on a binary, drop a crate
from `[workspace] members`, or add a `build.rs`, and the suite would still be green with fewer tests. These are now
judge paths: any change to the keys `autotests`, `autobenches`, `[[test]]`, `[[bench]]`, `[lib] test|doctest|harness`,
`[workspace] members|exclude|default-members`, `[features]` (a `cfg(test)`-like switch) and any `build.rs` is a judge
change. The implementer may still edit `[dependencies]` of its crate (a leaf may drop one; adding one is caught by the
edge test and the review). The tripwire that backs it is §3.3.

**Tests that exist at base, and moves.** "Exists at the base commit" keeps TDD: a test **created in this branch since
the base** is code and the implementer edits it freely. A base test is frozen, so it cannot be weakened, deleted or
`#[ignore]`d. But a `git mv` of a base test file produces a **new path** that does not exist at base, so a rule by
path would call the moved file "new" and free to edit. Protection is therefore **by content**, not by path (§3.3
`tests_are_kept`): every base test function must still exist, anywhere in the workspace, with the same body after the
move script's rewrite map is applied to the base side.

**Inline tests (`mod tests {` blocks): decided.** There are 84 of them, inside code files the implementer may edit.
They are **protected**, by the same content rule: `tests_are_kept` reads every `#[test]` function of the workspace,
inline or not, by name and normalised body. The implementer may add tests anywhere and may change a test's body only
through a judge commit that lists the test and the reason (a cut that changes a constructor is the usual case). A
move script's own path rewrite is not a change. This costs a small text scan and nothing else.

## 2. The hook

### 2.1 What it is

A Claude Code `PreToolUse` hook, a small script `.claude/hooks/judge-guard.sh` (about 100 lines of POSIX shell and
`jq`; no new dependency in the repository). Exit code 2 blocks the call and sends stderr back to the agent
("`judge file: ask the orchestrator`"). It is registered twice, so that neither registration alone is a single point
of failure:

1. In the frontmatter of `.claude/agents/alpheus-implementer.md`, a `hooks:` entry, with `matcher: ".*"` (every tool,
   see 2.3), which Claude Code runs only while that subagent is active.
2. In `.claude/settings.json`, the same command for every tool call; the script reads the JSON on stdin and decides by
   `agent_type`.

### 2.2 How it tells the implementer from the reviewer and the orchestrator, and the fallback

The hook's stdin JSON carries `tool_name`, `tool_input` (`file_path` or `command`), `cwd`, and, **when the call is
made from inside a subagent**, `agent_id` and `agent_type`. **Only `SubagentStart` is confirmed to carry
`agent_type` and `agent_id` in Claude Code 2.1.347; for `PreToolUse` it is not confirmed.** So:

```sh
# .claude/hooks/judge-guard.sh  (sketch of the decision; the paths come from §1)
in=$(cat); tool=$(jq -r .tool_name <<<"$in"); who=$(jq -r '.agent_type // empty' <<<"$in")
[ -z "$who" ] && who=${1:-orchestrator}       # an argument from the frontmatter registration: judge-guard.sh implementer
case $who in
  orchestrator) exit 0 ;;
  alpheus-implementer|implementer) rules=implementer ;;
  alpheus-reviewer|reviewer)       rules=reviewer ;;
  *) exit 0 ;;                                   # other agents: not this project's concern
esac
```

**E0 live trial (wave 0, kept).** A logging variant of the hook is run for one implementer call, one reviewer call and
one orchestrator call, and the log must show their distinct role (from `agent_type`, or from the argument). The
trial is a done criterion of wave 0.

**Fallback if `PreToolUse` lacks the field.** The frontmatter registration scopes the hook to the implementer, and
passes its role by argument (above), so the script still knows who it serves. If **even that** does not scope (the
hook fires for the orchestrator or not at all in a subagent), the implementer is run in a **worktree whose judge paths
are not writable**: the orchestrator creates `.worktrees/impl-<wave>` with a **sparse checkout** that omits
`crates/alpheus-arch/`, the goldens and `tests/vm/`, and sets `chmod a-w` on the other judge files (every base
`tests.rs`, `crates/*/tests/**`, snapshots, the root `Cargo.toml`) before dispatching. The Edit and Write tools then
fail on a read-only file at the operating-system level, with no hook involved. This is a speed bump for a determined
shell (`chmod` is blocked in Bash, but the same user could still undo it): the wall behind both is the diff of §3.2.

### 2.3 What it blocks, by role

**Every tool, implementer: default deny.** The matcher is `.*` and the script has an **allow-list**: `Read`, `Grep`,
`Glob`, `TodoWrite`, `Edit`, `Write`, `MultiEdit`, `Bash`, and the read-only tools. **Any other tool is denied**:
`NotebookEdit` in particular, and **every MCP tool** (`mcp__*`), because an MCP server can write files (houtini-lm,
craft-anything, solidcraft, a Docs server) and the matcher of the first draft named only four tools. A tool that
appears in a later Claude Code release is denied until the owner adds it.

**Implementer, `Edit|Write|MultiEdit`**: the target path (resolved with `realpath`, relative to
`git rev-parse --show-toplevel` of `cwd`, so it works in every worktree) is blocked if it is:
(a) a Spec, Tool, or Judge path of §1, **except** a unit-test file (`tests.rs`, `tests/*.rs` under `src/`, or an inline
block in a code file) that is **created in this branch since the base** (`git cat-file -e "$BASE:$rel"` fails, `BASE`
being the hash in `.claude/protect/base-ref`, written by the orchestrator at the wave's start); a *new* file in
`crates/*/tests/` or `crates/alpheus-arch/` is still blocked, so an implementer cannot add or edit an integration
suite, a golden or a snapshot; (b) the hook script, `.claude/protect/*`, or any path containing `/.claude/`; (c) a
symlink whose target resolves into a blocked path; (d) a `Cargo.toml` edit whose diff touches the keys of §1's
"`Cargo.toml` hole" or any `build.rs`.

**Implementer, `Bash`**: best effort, because a shell can write anywhere. Blocked: `sed -i`, `perl -i`, `tee`, `cp`,
`mv`, `rm`, `ln`, `truncate`, `dd of=`, `patch`, `git apply`, `git checkout|restore|stash|reset -- <blocked path>`
(the target path is parsed out), `git commit --amend` after a judge diff; `cargo insta`, `INSTA_UPDATE`,
`ALPHEUS_GOLDEN`, `ALPHEUS_ORCHESTRATOR`, `UPDATE_` environment names; `python`/`node` one-liners that name a blocked
path; `chmod`/`chattr` on any path; anything that names the session tools of AGENTS.md, `pkill` and `killall` (the
existing hookify rules stay).

**Redirects, fixed.** The first draft blocked every `>` and `>>`, which stops `2>&1` and `>/dev/null` that every
cargo command in AGENTS.md uses. The script now **parses the redirect target**: `2>&1`, `>&2`, `&>/dev/null`,
`>/dev/null` and `2>/dev/null` are allowed; a redirect whose target is under `$TMPDIR` or a `mktemp -d` directory of
the agent is allowed; any other target is resolved and checked against §1 like an Edit. `git mv` of a test that
exists at base is allowed (a move); the content check of §3.3 confirms its body.

**Reviewer**: `Edit|Write|MultiEdit` only under `.worktrees/review-*` (its own worktree, §3.4); `Bash` blocked when it
contains a write to any path outside `$TMPDIR`/`mktemp -d` or `.worktrees/review-*`, `git commit|add|checkout|
reset|stash|merge|rebase|push`, `cargo fmt` without `--check`, or the session tools; MCP tools and `NotebookEdit`
denied as for the implementer. The reviewer **can** run cargo, git read commands, grep and the headless harness
through its isolated helper.

**Orchestrator**: unrestricted by this hook. Its judge commits are the only ones touching judge paths and are
recognisable by subject (`test(guardrails):`, `chore(ratchet):`, `chore(judge):`, `docs(...)`) so §3.2 can accept them.

### 2.4 What the hook does not do

It does not read intent, and a pattern list is not a wall. It does not stop **a file written at run time**: a
`build.rs` or a new test that writes into the tree when `cargo` builds or runs it never goes through an Edit. That is
not hidden from the diff: **the git diff over the judge paths, run after every task and again by the wave's reviewer,
shows the written file**, whoever wrote it. The hook is not the only layer: the compiler (crate edges), §3.2's diff
and §3.3's tripwires do not depend on it.

## 3. Review that cannot be gamed by the author

### 3.1 One reviewer per wave, diff first, first question

Not "is it correct" but **"what did this wave do to the judges, and where did code go?"** (AG R5.2). Correctness
second; style never. It is given the wave's brief and diff (`git diff --stat` from the tag `split/pre-<wave>`, then file
by file), **not** the implementers' reports; it reads the code, then compares with the reports (AG R5.1). **Scripted
moves are not reviewed on their own**: the compiler and the checks of §3.3 verify them, and the reviewer sees them
only as `git diff -M --summary` lines. Final review of the whole branch stays only for judge changes (memory
`couts-tokens`). It reports the command and its output for every figure, never copying the author's.

### 3.2 The checks, and why their list is not in the repository

The first draft listed nine "hidden checks" in this committed file. A file in the repository is read by every agent
that opens `docs/`, so they were not hidden. **The list is no longer here.** What stays public is the *kinds* of
evidence a wave must give: where each judge path differs from the tag; whether test bodies were kept; whether a
"move" commit was a move; where new code landed in the root; what a manifest gained; one mutation of a behaviour the
wave claims to pin; the size of each cut; the harness and the tripwires; the behaviour changes the agents listed and
any they did not. The **concrete commands and the thresholds are written by the orchestrator at wave 0 in a file
outside the repository (`~/.config/alpheus-review/checks.md`)** and pasted into the reviewer's prompt. Two parts are
**drawn at random** at each wave by the orchestrator (with `shuf`, not recorded in the repository): which three of the
leaf crates get the mutation spot check, and which twenty moved test names are compared byte for byte; an implementer
cannot optimise against a draw it cannot see. The old text still sits in git history at `f6423b3f`; the owner should
squash it out of the branch before the first implementer is dispatched.

The one check that is public because it is mechanical is the judge diff: `git diff --name-only split/pre-<wave>..HEAD`
over §1's Judge, Spec and Tool classes, in which every commit that touches a path must carry a judge-commit subject by
the orchestrator. A `build.rs` or a test that writes files when run appears here too (§2.4).

### 3.3 Three tripwires in the judge crate (the Cargo.toml hole's backstop)

Run by `cargo test -p alpheus-arch`, so by every batch:

- **`tests_are_kept`**: from `crates/alpheus-arch/base-tests.txt` (generated once on `B0`: the name, crate-relative
  module path and normalised body hash of every `#[test]` function, inline or not), every entry must be present at
  HEAD under any path, with the same body hash after the wave's rewrite maps are applied to the base side. A removed,
  weakened or `#[ignore]`d test, or a test body that changed outside a judge commit, fails. Canary: a synthetic
  tree with one test deleted.
- **`test_counts_hold`**: the test count **per binary**, read from `cargo test --workspace -- --list` (and
  `--include-ignored`), must stay **at or above B0's** for every binary that no move touched, and the **sum** over the
  workspace must stay at or above B0's sum plus the tests added since (listed). This catches a test switched off
  without being deleted.
- **`cargo_tomls_are_judged`**: every `Cargo.toml` and `build.rs` is read for the keys of §1; the key set must equal the
  set recorded at B0 plus the orchestrator's judge commits (a new crate's `Cargo.toml` is made by the orchestrator).

### 3.4 The reviewer's worktree

The reviewer starts with `git worktree add .worktrees/review-<wave> <HEAD>` (worktrees live in `.worktrees/`:
AGENTS.md), mutates and builds there, and removes it at the end. The implementer's tree is never written by it.

## 4. Task size and acceptance

1. **A task is one knot** (`split-in-place` §d.0, right column): one cycle cut, one vocab extraction, the config split,
   or one piece of glue to split by hand; a diff read in full. **An implementer gets 2 to 3 tasks**, not 5. A pure
   move is **not a task**: the orchestrator runs the script.
2. An agent past about **250k tokens** is a mis-cut task: stop and re-cut, not continue (memory `agents-petits`).
3. **Acceptance is an outcome**, written in the brief as something observable: "`alpheus-config` names no feature",
   "`alpheus-bar` builds and tests alone with only lower-layer dependencies", "the three named mutations turn named
   tests red". Never "APP_METHODS ≤ n" or any counter (AG §3).
4. **No third fix round.** Two failed rounds on the same point: stop, write why, re-cut the task for a fresh agent.
5. **A pilot before a budget.** The first knot of each kind (the config split, the vocab extraction in wave A, the first
   mutual pair in wave D, the first hub in wave F) is a pilot with a go/no-go by the owner before the rest of its wave.
6. **Moves and changes never share a commit.** A move commit is the script's output and nothing else; the content
   tripwire verifies it.
7. During a restructuring the owner's rule holds: tests at the end of a batch (clippy, workspace tests, fmt), the
   headless suite once per wave, memory and CPU at the milestones. The tripwires are part of "workspace tests".
8. The brief names the files the agent may touch; the hook enforces what it cannot (judge, spec, tool).
9. **A real-use stop closes every wave**: the owner runs the daemon built at its end before the next wave (split-in-place
   §d.1). No agent starts the daemon for it.

## 5. Docs for agents

- **Root `AGENTS.md`**: a map of about 100 lines: what alpheus is, the commands, the safety rules (session tools,
  the owner's daemon, `proc_dir`, no push, no private data), the crates list **by family** with one line each, and
  "where to look". Detail moves out. Today's file is 170 lines plus `CONTRIBUTING.md` and a 926-line
  `ARCHITECTURE.md`. A line is added only after an agent got it wrong twice and deleted when the compiler or a hook
  now enforces it (AG R3.4).
- **Per crate `AGENTS.md`**, at most 40 lines, nearest file wins: (1) what it owns, one sentence; (2) its front
  door (`lib.rs` re-exports); (3) its invariants **stated as absences** ("never names `App`", "no `dbus`") each naming
  the test that holds it, or "compiler"; (4) the commands to test it alone (`nix develop -c cargo test -q -p
  alpheus-<crate>`); (5) the layer it sits in and the crates it may name. Written by the orchestrator in the leaf's
  step (recipe d.2 step 5), a judge-adjacent spec file the implementer cannot edit.
- **`ARCHITECTURE.md`** becomes a codemap: crates, layers and boundaries without per-feature tables (those go
  stale); each crate's `//!` doc is checked by `RUSTDOCFLAGS="-D warnings"`.
- **Docs before code** for any architecture change (memory `docs-architecture-d-abord`): written by the orchestrator or
  the owner, never by the implementer of that change.
- **Drift**: when a doc and the code disagree, the orchestrator fixes the doc in its own commit before the next batch;
  once per milestone one cheap agent lists stale per-crate lines and the orchestrator decides (AG R8).

## 6. What is measured

| Measure | How | Why |
|---|---|---|
| **Tokens per change kept after review** | tokens of all agents of a wave (implementer, reviewer, fix rounds) divided by the commits that survive review and reach the integration branch; one line in the plan's progress notes per wave | the cost measure the owner chose; a restructuring that spends 4M tokens must show what it kept |
| **Owner-visible result** | one line per wave: what changed for the owner (a crate that now builds alone, a ratchet replaced by a compile error, a feature he can switch off) | a wave with none is flagged before the next is planned |
| **Gaming found** | count of review findings per wave | a rising count means the task or the judge is wrong, not the agent |
| **Structure as walls** | crates extracted, ratchets replaced by compile errors; `APP_METHODS` is reported, never targeted | counters measure a symptom (AG R6.3) |
| **Runtime budgets** | PSS, wake-ups, binary size at milestones per `split-in-place.md` §f, plus the owner's real-use verdict per wave | lightness first |

## 7. When to ask the owner

Stop and ask, with a recommendation and the cost, before going on:

1. A budget above about **500k tokens**, or more than **2 agents at once** (memory `couts-tokens`): the diagnosis, the
   pilot's result, what he will see.
2. **Any judge change**: a new or removed rule, a ratchet row raised, a golden re-recorded, a gap's `until` moved, a vocab
   snapshot changed.
3. A **product-visible choice** that a feature page or `docs/decisions.md` does not settle, or a visible behaviour
   change that looks doubtful (a noted one is listed in the batch's report).
4. **Merge, push, tag, and the go after each wave's real-use stop.**
5. **After two failed fix rounds** on one point, with the re-cut proposed.
6. A hook that blocked something the agent needed: the orchestrator decides whether the path was mis-classified; the
   agent does not work around it.

Not asked, but reported in the batch line: purely technical choices, moves, splits, which hidden checks to run,
behaviour changes the owner has already accepted for the restructuring (listed in the report and in `decisions.md`).
The conversation gets one line per wave (result, tokens per kept change, gaming findings, next step); agent reports
stay in the plan's notes.

## 8. The proposal's changes, for approval

| File | Change | Order |
|---|---|---|
| `.claude/hooks/judge-guard.sh`, `.claude/protect/base-ref`, `.claude/settings.json`, `alpheus-implementer.md`/`alpheus-reviewer.md` frontmatter | new hook and registrations (§2), default-deny allow-list included | wave 0, after the logging trial of §2.2 |
| `.claude/agents/alpheus-implementer.md` | "3 to 5 tasks" becomes "2 to 3"; brief states acceptance as outcomes; "do not edit judge, spec or tool files" | with the hook |
| `.claude/agents/alpheus-reviewer.md` | first question lives in the file; the concrete checks live in the **prompt the orchestrator gives**, from the file outside the repository (§3.2) | with the hook |
| `AGENTS.md` | shortened to a map of about 100 lines (§5); the "Token economy" batch size line corrected | after wave A, before wave B |
| per-crate `AGENTS.md` | one per extracted crate | each wave |
| `CONTRIBUTING.md`, `docs/ARCHITECTURE.md` | rewritten to the layered shape; ratchet table replaced by the table of `split-in-place.md` §e | docs first, before wave A |

None is applied by this document.

## 9. The only open questions

Everything the first draft asked is settled by the owner's decisions of 2026-12-23 (lean version, a stop after each
wave, one judge crate, pc-simu as the integration machine). What is left is two approvals:

1. **The hook and the `settings.json` change** (§2, §8): the hook script, its registration in the implementer's
   frontmatter **and** in `.claude/settings.json` for every tool, with its default-deny list. Approve, or choose the
   frontmatter alone (the script then trusts its argument; the fallback of §2.2 stands either way).
2. **2 to 3 tasks per agent** (§4.1), replacing the 3 to 5 of `AGENTS.md`: now, or after the first wave.
