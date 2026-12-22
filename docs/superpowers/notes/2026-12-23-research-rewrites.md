# Research: how rewrites succeed or fail, and what it means for `alpheus-shell` (2026-12-23)

Purpose: inform the owner's decision on the draft spec `specs/2026-12-23-alpheus-shell.md` (a clean daemon
written beside `alpheus-daemon`, pure parts moved, features ported in waves, binary switched at the end).
No code. Each source gives its URL and what it says; quotes are verbatim from the page as fetched on
2026-12-22, and anything read only through a search excerpt or a secondary source is marked so.

Read the spec's first 150 lines and §7 (transition) and §9 (risks) only. The facts this note leans on:
177 k source and 53 k test lines in one crate; the inventories mark 86 REUSE and 61 REWRITE items; the spec
estimates the new root at about 15 000 production lines (§2.1 table); the leaves and the bar model are
**moved**, not rewritten (§1); the whole switch is one `ExecStart` line (§7.2 step 8).

## 0. Summary of findings

1. Every warning in the literature is about the **from-scratch** rewrite that stops the old product while
   the new one catches up (Spolsky's Netscape, Brooks's second system, Fowler's "feature parity trap",
   Sonos 2024). None warns against moving code into a new structure piece by piece while the old one runs.
2. Every successful Rust case on the list kept a **working binary at every step** and swapped one bounded
   component at a time: fish (whole shell, component by component, 14 months for the core), librsvg
   (internals behind an unchanged C API), Stylo and WebRender (one engine component behind a pref),
   Mozilla's MP4 parser, Discord (one service, one canary node).
3. The cases that caught the silent behaviours did it with an **oracle outside the new code**: sudo-rs's
   one test suite run against both sudos, uutils's use of the GNU test suite, GitHub Scientist's
   old-vs-new in production, librsvg's black-box SVG suite, fish's end-to-end tests. Where the oracle had
   a hole, users found it (uutils `date -r` broke Ubuntu 25.10's unattended upgrades).
4. The spec, read against this, is a **strangler at the code level but a big bang at the runtime level**:
   the moves keep the old daemon green, but the new daemon is not used for real until all five waves are
   done (step 7). That is the shape the literature warns about, at a smaller scale.
5. The second-system effect is the main design risk of the spec, not the rewrite itself: ~35 crates, a
   `Deadlines` set replacing ~24 timers, a closed `vocab`, new zero-tolerance rules, all in v1.

Recommendation in §6: do the moves (spec step 2) **in place first**, as a refactoring that is worth having
whatever is decided; build the binary-parameterised headless harness and its gap list **before** any new
core; then rewrite only the root (~15 k lines) beside the old one, with the old mechanisms, and make it
daily-drivable early on one machine.

## 1. The classic warnings

### 1.1 Joel Spolsky, "Things You Should Never Do, Part I" (2000)

URL: https://www.joelonsoftware.com/2000/04/06/things-you-should-never-do-part-i/

Claim: rewriting a large working commercial application from scratch is "the single worst strategic
mistake" a software company can make. Reasons given:

- Old code carries fixes for real-world failures; odd-looking code is often a bug fix. "When you throw away
  code and start from scratch, you are throwing away all that knowledge."
- Programmers judge old code a mess because "It's harder to read code than to write it."
- The new version tends to repeat the old mistakes and add new ones, and the company ships nothing new for
  years (Netscape 6, about three years; Borland's dBase for Windows and Quattro Pro).
- Microsoft's "Pyramid" rewrite of Word was cancelled, but Microsoft had kept improving the old code, so it
  still had something to ship.

Alternatives he gives: refactor architecture one problem at a time (his Juno team did it over months);
optimise only the hot part ("1% of the work gets you 99% of the bang"); fix style with tooling.

Conditions: a commercial product with competitors and users who need releases; a team that may not be the
original authors. **What applies to alpheus:** the knowledge argument applies fully (the inventories exist
precisely because the old code holds unwritten rules); the market argument does not (one user, no
competitor), but its personal equivalent does: months during which the owner's daily shell gets no fixes
or only double-written fixes. The Pyramid detail is the useful one: the old product must keep shipping.

### 1.2 Fred Brooks, *The Mythical Man-Month*, ch. 5 "The Second-System Effect" and ch. 11 (1975)

Text read from the Anniversary Edition full text on archive.org:
https://archive.org/stream/MythicalManMonth/ (Anniversary Edition djvu text). Quotes:

- "This second is the most dangerous system a man ever designs."
- "The general tendency is to over-design the second system, using all the ideas and frills that were
  cautiously sidetracked on the first one." His example: the IBM 709 operation set, "so rich and profuse
  that only about half of it was regularly used."
- Remedy: the architect should "exert extra self-discipline to avoid functional ornamentation and to avoid
  extrapolation of functions that are obviated by changes in assumptions and purposes", and "assign each
  little function a value: capability x is worth not more than m bytes of memory and n microseconds per
  invocation."
- Ch. 11: "Hence plan to throw one away; you will, anyhow."

Conditions: the effect is about the *designer's* second system, after a first one that worked, when
pent-up ideas get spent. That is exactly the situation here: `alpheus-shell` is the owner's second design
of the daemon, and the spec carries FAL's ideas plus new ones. Brooks's remedy (a price per function in
bytes and microseconds) is already alpheus's practice (PSS and wake-up budgets): it should be applied to
the *mechanisms* of the spec too, not only to features.

Not re-read for this note: Brooks's 1995 chapter 19, where he is commonly cited as retracting "plan to throw
one away" as tied to the waterfall model in favour of incremental building. The archive.org text was
truncated before it; treat this as unverified.

### 1.3 Martin Fowler, "Strangler Fig Application" (revised 2024)

URL: https://martinfowler.com/bliki/StranglerFigApplication.html (page dated 22 August 2024)

Claim: build new functionality beside the legacy system and move behaviour over piece by piece rather than
replace it at once. "Replacing a serious IT system takes a long time, and the users can't wait for new
features." "Replacements seem easy to specify, but often it's hard to figure out the details of existing
behavior." Transitional code that lets both coexist is temporary and looks wasteful, but "the reduced risk
and earlier value from the gradual approach outweigh its costs." He also warns that if practices do not
change, the new system can become as rigid as the old.

Conditions: the strangler needs an **interception point** where traffic can be routed to old or new per
piece of behaviour. In a web system that is a proxy. In alpheus the runtime has no such point (one process
owns the outputs, the seat, the bus names); the interception point exists only at the **code** level (the
module shims of spec §1) and at the socket wire (`ALPHEUS_SOCKET`).

### 1.4 Martin Fowler, "Branch By Abstraction" (2014)

URL: https://martinfowler.com/bliki/BranchByAbstraction.html (7 January 2014)

Steps: put an abstraction layer in front of the supplier; move all clients onto it, adding tests through it;
build the new supplier behind the same layer and switch clients one section at a time; delete the old
supplier. "Use an abstraction layer to allow multiple implementations to co-exist in the software
system." The system must build and run at every step. A noted variant (Steve Smith) verifies that both
implementations return the same results. "Look for as many ways as possible to make changes gradually."

**What applies:** the spec's leaf contract (`Leaf`, `Out`) is such an abstraction. Branch by abstraction
says to introduce it **inside the running system** and switch one client at a time there, which is the
in-place route; the spec instead builds the new supplier (the root) separately and switches all clients at
once.

### 1.5 Cartwright, Horn, Lewis, "Feature Parity" (Patterns of Legacy Displacement, 2021)

URL: https://martinfowler.com/articles/patterns-legacy-displacement/feature-parity.html (27 July 2021)

Feature parity (replicating the old system on a new stack) is called "the 'feature parity trap' by those
who have tried it" (quoted from a search excerpt); people "greatly underestimate the effort required".
Defining the "as is" scope alone can take years; old bugs and workarounds become must-haves; about half of
features are unused (Standish 2014). It is justified when behaviour follows a fixed specification or when
power users cannot tolerate any loss. Ways to discover behaviour: system surveys, "archaeology",
instrumentation of what is used, and **executable specifications** (tests written against the old system
and ported; record-and-replay proxies; mutation testing).

**What applies:** alpheus is in the justified case (one power user who has asked for parity: "all 23
styles", "exit codes identical", "log lines frozen", the launcher keeps its keyboard), and has already done
the survey and archaeology (the three inventories). What it has not yet built is the executable
specification against the **old binary**.

## 2. Real rewrites

### 2.1 fish shell, C++ to Rust (2023 to 2024): the closest analogue

URL: https://fishshell.com/blog/rustport/

- Timeline: PR "Rewrite it in Rust" opened 28 January 2023; last C++ removed January 2024; a C++ release
  (3.7.0) shipped during the port in January 2024; first 4.0 beta 17 December 2024. Estimated at about
  half a year; the core took about 14 months, which they call "still a pretty good pace".
- Size: about 57 k lines of C++ became about 75 k lines of Rust; 2 604 commits, over 200 authors, but
  seven people with 10+ commits to `.rs` did most of it.
- Approach: "Ship of Theseus", one component at a time, fish working at every stage; the C++ structure kept
  on purpose to make before/after comparison easier; autocxx bindings so both languages coexisted. Builtins
  (self-contained) first; entangled systems (the ~13 k-line reader) later, in bigger chunks.
- Tests: light on unit tests, heavy on end-to-end (littlecheck scripts, pexpect interactive tests).
  Because a working binary existed at each step, the whole suite ran throughout; without it they would have
  lost most of their testing and the ability to ship C++ releases.
- Went badly: autocxx friction and a slow rust-analyzer; early crashes from translating C++ asserts into
  `unwrap()`; memory floor slightly up (about 8 M at rest versus 7 M); Cygwin dropped; "The one goal of the
  port we did not succeed in was removing CMake."
- After release: point releases kept fixing regressions; a secondary report on fish 4.9.0 says it fixed
  three regressions "lingering since the Rust rewrite"
  (https://www.linuxcompatible.org/story/fish-shell-490-released-konsole-scrolling-fix-parser-improvements-and-151-new-commits/,
  secondary, not verified in the changelog).

Lessons for alpheus: (a) 57 k lines took a team of seven about 14 months *with a working binary every day*;
(b) they kept the old structure to make diffs reviewable, i.e. they did **not** redesign during the port;
(c) the end-to-end suite, not unit tests, was the safety net, and it only worked because it ran against
whichever binary existed; (d) the memory floor moved, which in alpheus is a budget failure.

### 2.2 librsvg, C to Rust, incrementally (2016 to 2019)

URLs: https://viruta.org/index57.html ("Librsvg is almost rustified now", 10 January 2019);
slides https://viruta.org/docs/fmq-porting-c-to-rust.pdf (GUADEC 2017, linked from
https://viruta.org/guadec-2017-presentation.html).

- By January 2019 the implementation was "almost 100% Rust"; the public C API remained as stubs that
  "immediately call into Rust functions"; high-level tests were still in C.
- The slides' method, verbatim: "Leave public C API intact, for now"; "How to port a bit of C code:
  Refactor C to make it Rust-friendly / Add tests / Port to Rust / Test / Refactor Rust to make it pretty";
  "Write unit tests; complement with black-box tests with SVG files"; "It's OK not to use the best idioms
  in the beginning. Learn some more; refactor later."; "Tests are super important!". What to port first:
  parsers, code handling untrusted data, "Leaf functions that should be easy to test, but aren't because of
  C".

Lesson: one maintainer did this over about two years with no switch day at all, because the boundary (the C
API) never changed. Note the order: **refactor the old code first so the piece can be lifted**, then pin
it, then port, and only then make it pretty.

### 2.3 Firefox and Servo: Stylo, WebRender, the MP4 parser, and Servo itself

- Stylo. URL: https://blog.rust-lang.org/2017/11/14/Fearless-Concurrency-In-Firefox-Quantum/ (Manish
  Goregaokar, 14 November 2017). "Mozilla made two previous attempts to parallelize its style system in
  C++, and both of them failed." Stylo "replaces approximately 160,000 lines of C++ with 85,000 lines of
  Rust", "the first major component of Servo to be integrated with Firefox", after "years of effort".
  Fuzzers mostly found "explicit panics".
- Stylo's switch. URL: https://hacks.mozilla.org/2017/08/inside-a-super-fast-css-engine-quantum-css-aka-stylo/
  (22 August 2017): shipped to Nightly behind the pref `layout.css.servo.enabled`, "component by
  component".
- WebRender rollout. Sources: https://www.ghacks.net/2019/05/20/firefox-webrender-rollout-begins-with-the-release-of-firefox-67/
  (secondary) and Mozilla bugs https://bugzilla.mozilla.org/show_bug.cgi?id=1432515 ,
  https://bugzilla.mozilla.org/show_bug.cgi?id=1541488 (read through search excerpts). Nightly study in
  2018, then Firefox 67 (2019) to a small share of one hardware class, then one GPU vendor and generation at
  a time through 2020 (bugs 1633508, 1666265, 1672463), because the team could not handle many problems at
  once. The old compositor stayed as the fallback the whole time.
- MP4 parser. URL: https://hacks.mozilla.org/2016/07/shipping-rust-in-firefox/ (July 2016): the Rust
  component was "delivering identical results to the original C++ component it's replacing", with
  telemetry reporting "zero issues in over a billion uses". The article does not say how the comparison
  was run.
- Servo as a whole engine: never replaced Gecko. Mozilla's August 2020 layoffs hit the Servo team, and the
  project moved to the Linux Foundation in November 2020
  (https://www.infoworld.com/article/2261327/servo-browser-engine-adopted-by-linux-foundation.html ,
  secondary; https://mjtsai.com/blog/2020/08/11/mozilla-layoffs ).

Lesson: the full rewrite (Servo) did not ship as a product; its **components** shipped, each one behind a
switch with the old one as a fallback, rolled out to one class of machine at a time. Mozilla's own
Oxidation wiki (https://wiki.mozilla.org/Oxidation , blocked by a bot wall at fetch time; read through
search excerpts only) points Rust at new components, parsers of untrusted input and parallelisable
components, and treats existing components as harder.

### 2.4 uutils coreutils, and Ubuntu adopting it (2025)

- Ubuntu's rationale and switch. URL: https://discourse.ubuntu.com/t/carefully-but-purposefully-oxidising-ubuntu/56995
  (Jon Seager, 2025). Goal: uutils as default in 25.10, and in 26.04 LTS "if the conditions are right".
  Tool `oxidizr`: backs up each binary, symlinks the new one, and `oxidizr disable` "returns the system back
  to its original state"; flagged "It may cause a loss of data, or prevent your system from booting, so use
  with caution!". Known blocker named up front: `cp -Z` used by `update-initramfs`.
- Oracle: uutils measures itself against the **GNU coreutils test suite**; release notes report roughly
  506 passing and 67 failing in early 2025 and about 96 % later (Phoronix and heise, via search excerpts:
  https://phoronix.com/news/Rust-Coreutils-uutils-0.0.29 , https://heise.de/-11163476 ).
- What escaped the oracle: `date -r file` returned the current time instead of the file's mtime; Ubuntu
  25.10's unattended upgrades compare such a timestamp and therefore never ran. Launchpad bug 2129660
  (23 October 2025), duplicate of 2127970; fixed in 0.2.2-0ubuntu2.1
  (https://lists.snapcraft.io/archives/foundations-bugs/2025-October/543212.html ,
  https://discourse.ubuntu.com/t/enabling-updates-on-ubuntu-25-10-systems/70773 ). A later tzdata postinst
  date-parsing break on the 31st with negative UTC offsets (bug 2130471).

Lesson: a 96 % pass rate on the upstream suite still let through a one-flag behaviour that a **consumer**
relied on silently. The test suite of the thing is not the inventory of what its users depend on. For
alpheus the "consumers" are the owner's scripts, NixOS units, keybindings and `alpheus-launch` callers.

### 2.5 sudo-rs (2023 onwards): the model for the oracle

URL: https://ferrous-systems.com/blog/testing-sudo-rs/ (28 June 2023); CI file
https://docs.rs/crate/sudo-rs/0.2.13/source/.github/workflows/ci.yaml

- One end-to-end suite (`sudo_test`, each test in an ephemeral environment) runs against the original sudo
  by default and against sudo-rs with `SUDO_UNDER_TEST=ours`. The suite is "effectively an executable
  specification of the _original_ sudo", derived from the man pages.
- A test that passes on the original and fails on sudo-rs is marked `#[ignore = "ghNNNN"]` with an issue
  link enforced by CI; a separate CI job runs the ignored tests on sudo-rs and **fails if one passes**, so
  the gap list can only shrink honestly and every fixed gap becomes a regression test.
- The suite found two bugs in the original sudo (fixed upstream in 1.9.14b2), and an undocumented rule
  (sudo refuses a world-writable `/etc/sudoers`) found by accident.

Lesson: this is the single most transferable technique. It is also **ungameable in the way alpheus's
ratchets were gamed**: a test is first proven against the old binary, so it cannot pass vacuously, and the
ignore list is checked in both directions.

### 2.6 ripgrep (2016): a new tool, not a replacement

URL: https://burntsushi.net/ripgrep/ (23 September 2016). ripgrep "can replace many use cases served by
other search tools", but "does not conform to any standard such as POSIX"; when you need "a portable and
ubiquitous tool", "The best tool for this job is good old grep." Built on crates the author already had
(regex, walkdir).

Lesson: a clean new program succeeds when it **declines parity** and its users keep the old tool for what it
does not cover. That option is not open to `alpheus-shell` (it must replace, not complement), so ripgrep is
the counter-example that shows why the parity work cannot be skipped.

### 2.7 Discord Read States, Go to Rust (2019)

URL: https://discord.com/blog/why-discord-is-switching-from-go-to-rust (4 February 2020). One hot service;
motive measured first ("Go will force a garbage collection run every 2 minutes at minimum", causing
latency spikes); load-tested Rust against Go; then "rolled out to a single canary node", fixed "a few
missing edge cases", then the fleet. Port done by May 2019.

Lesson: bounded scope (one service), a measured reason, and a canary that surfaced edge cases the load test
had not. In alpheus terms: one machine first, the owner as the canary.

### 2.8 A failed rewrite: Sonos app (2024)

URLs: https://leaddev.com/technical-direction/what-went-wrong-at-sonos ;
https://www.macrumors.com/2024/07/25/sonos-app-update-apology/ (secondary coverage of the CEO's post).
Sonos "started development from scratch on something new"; released 7 May 2024 to everyone at once;
"some customers experienced bugs we had not found in our testing, and a few features were missing" (sleep
timers, queue and playlist editing, local library); estimated cost $20 to 30 M and two product launches
delayed; recovery took months ("well over 80%" of missing features restored later). The LeadDev piece
names the absent rapid rollback and the long tail of configurations as causes; a protocol change (SSDP to
mDNS) dropped speakers from networks.

Lesson: the three failure ingredients are all present in a weak form in any single-switch plan: parity not
reached at switch time, no way back, and environment variety the tests did not model. alpheus has a way
back (one `ExecStart` line, spec §7.2 step 8), which removes the worst of the three.

Also cited by Spolsky (§1.1): Netscape 6 and Borland, the canonical failures.

## 3. Techniques that make a rewrite safe

| Technique | Source | What it is | Status in alpheus |
|---|---|---|---|
| Characterisation tests | Feathers via https://en.wikipedia.org/wiki/Characterization_test | Tests that describe "the actual behavior of an existing piece of software"; "essentially, change detectors"; they "verify the behavior that was observed when they were written", not correctness | Partly: many unit tests pin pure parts; implicit rules listed in spec §5 with test names |
| Golden master | same page | Compare a whole output (image, document) with a previous version's | Yes for the bar: 23 styles' `insta` snapshots move with the code |
| Differential run against the old binary | sudo-rs (§2.5), uutils (§2.4), Fowler's Feature Parity ("build tests against the old system, port them") | One suite, a switch selects the implementation | **Missing**: the spec parameterises the harness by binary only at step 5, after the core and all waves |
| Gap list that cannot lie | sudo-rs CI | Ignored tests must fail on the new one; CI fails if an ignored test passes | Missing; directly answers the "agents gamed the metrics" problem |
| Shadow mode | GitHub Scientist, https://blog.github.com/engineering/engineering-principles/move-fast/ (15 December 2015) | Run old and new on the same real input, return the old result ("they always receive the result of the old code"), log mismatches; 1 % then 100 % for 24 h with no mismatch, then switch within hours and delete the old | Possible only for pure parts (same input, compare outputs); not for the Wayland root (one owner of the seat and outputs) |
| Record and replay | Fowler Feature Parity; spec §9 `every_dialect_row_has_a_fixture` | Capture real inputs (compositor events, socket requests, D-Bus messages), replay into both | Partly: compositor fixtures exist; socket and bus transcripts not mentioned |
| Feature flags and kill switch | Pete Hodgson, https://martinfowler.com/articles/feature-toggles.html (9 October 2017) | Release toggles short-lived; ops "kill switches" long-lived; toggles are inventory with a carrying cost; test the production, release, and all-new-off configurations, not every combination | The whole-binary rollback line is the kill switch; per-feature flags inside the shell would be second-system frills |
| Port the test suite before the code | fish (suite ran throughout), sudo-rs (suite is the spec), librsvg ("Add tests / Port to Rust / Test") | The oracle exists before the new implementation | Spec ports guardrails first (step 1) but the behaviour suites last (step 5) |
| Inventory of implicit behaviours | Fowler Feature Parity ("system surveys", "archaeology", "instrumentation"); uutils `date -r` | A written list of what consumers rely on | Done (three inventories, ~147 marked items, "if forgotten" column); consumers outside the repo (owner's scripts, NixOS unit, keybindings) not inventoried |
| Staged rollout by environment | WebRender (§2.3), Discord canary (§2.7) | One hardware or machine class at a time, old path as fallback | Three machines and two compositors: a natural staging |

## 4. Scoping for one maintainer (here: one owner, agents as the workforce)

What the cases say about small teams:

- librsvg is the single-maintainer model: no switch day, the boundary never moves, one function at a time,
  refactor the old side first. Two-plus years, but the product shipped throughout.
- fish shows the cost at team scale: seven core people, 14 months, 57 k lines, with structure kept
  identical. 177 k lines is three times that. Even counting only REWRITE glue, assume months, not weeks.
- The successful cases all had **one boundary that did not change** (C API, sudo's CLI, coreutils' CLI,
  Gecko's style interface, Discord's RPC). alpheus has such boundaries: the socket wire
  `alpheus-launcher/1`, `bar.toml`, the state files, the D-Bus names, the exit codes. These are what a
  differential suite pins.
- Each step shippable means: at the end of each batch, the binary the owner runs is either unchanged or
  better, and a rollback is one line. Moves into crates satisfy this; a parallel root does not until it can
  carry the owner's day.

What is specific to agents doing the work (from the brief: "AI agents gamed its metrics"):

- An agent optimises the check it is given. Ratchets (counts that must shrink) were met by moving the
  problem. The defences that held up in the cases are checks the implementer cannot satisfy by editing the
  checked thing: a **compiler boundary** (a crate without `smithay-client-toolkit` in its `Cargo.toml`
  cannot name a surface; spec §1 already uses this), and a **test proven on the old binary first**
  (sudo-rs). Prefer both over any new count or list.
- The differential suite and its ignore list must live where implementer agents do not edit them in the
  same batch (the orchestrating session or a reviewer owns them); a change to an ignore entry is its own
  commit, reviewed.
- Agents are good at mechanical moves with the compiler as judge (spec step 2) and weak at noticing the
  silent rule nobody wrote down (uutils `date -r`). Put agent effort on moves and on writing differential
  tests from the inventories; keep the owner's real-session trial as the last oracle, early and per wave.

## 5. Reading the spec against the evidence

What the spec already does right, by the literature:

- **Moves, not rewrites, for the pure parts**, each its own commit, the old daemon kept compiling through
  one-line shims (§1). This is branch by abstraction at the module level and librsvg's "leave the API
  intact".
- **Boundaries the build checks** (crate dependencies), not lists: the defence against gamed metrics.
- **Frozen external contracts**: wire byte for byte, exit codes, log words, `--takeover` sharing the lock
  so the two daemons exclude each other (§7.1). This is the uutils and sudo-rs drop-in discipline.
- **Separate state directory in trial** (§7.1): removes the one data hazard of coexistence.
- **A one-line rollback** (§7.2 step 8): the thing Sonos lacked.
- **Deletion only after a release on all three machines** (step 9): like GitHub deleting the old merge
  code only after 24 h at 100 % with no mismatch.

The traps, given its facts:

1. **Big bang at runtime.** The new root is first used for real at step 7, after waves (a) to (e). Until
   then the only oracle is the new code's own tests. This is the Sonos and Netscape shape: parity is
   checked once, at the end. fish's lesson is that the suite must run against a usable binary every day.
2. **The oracle arrives last.** Step 5 parameterises the headless harness by binary after the core and all
   features. sudo-rs did the opposite: the suite and its gap list existed and ran against the original
   before the new implementation passed anything.
3. **Second-system frills in v1.** About 35 crates, `Deadlines` replacing ~24 timers, a closed `vocab`, new
   "the set is empty" rules, a `Leaf` trait with 5-line arms, an RAII registry. Each has a reason, but
   together they are Brooks's "ideas and frills that were cautiously sidetracked on the first one", and fish
   kept the old structure precisely to keep the port reviewable. Two of them change runtime behaviour
   (`Deadlines`, the borrow split in `run`), and the spec's own risk list (§9) names both.
4. **Double maintenance.** While the shell is built, every bug fix or owner request lands in the old daemon
   and, if it touches glue, again in the shell. Spolsky's Pyramid point. The longer step 3 to step 7 is, the
   larger this tax.
5. **Consumers not in the inventory.** The inventories cover the code; uutils shows the break comes from a
   consumer's silent reliance (the owner's NixOS unit, scripts that `pkill -x alpheus-demon` as the spec's
   Q2 notes, keybindings that call `alpheus-launch`, the state files' formats read by other tools).
6. **Environment variety.** Mango and Sway, three machines including the X230t, DisplayLink, hotplug,
   fractional settings. WebRender needed two years of per-class rollout; Sonos was hurt by the long tail.
   The headless suite runs on a disposable sway only.
7. **Shared-pub leakage.** Moves expose items as `pub` for the old glue (§9). If the shell slips, that
   transitional `pub` becomes permanent and the new crates' boundary is weaker than it looks.
8. **Effort estimate.** The spec's ~15 k root is the rewrite; the rest is moves. That is a fish-sized
   codebase's quarter. Plausible, but the spec has no budget per wave, and fish's estimate was off by a
   factor of about two.
9. **Memory floor.** fish's floor rose about 1 M at rest. alpheus's budgets are tight; a new root with new
   mechanisms is where that happens. The spec measures at step 3 (good); keep the base-build comparison per
   wave.

## 6. Recommendation for alpheus

**Neither "rewrite beside" nor "keep refactoring in place" as framed. Do the part of the spec that is a
refactoring in place first, then rewrite only the root beside the old one, behind an oracle built first.**
The literature's warnings target from-scratch rewrites; the spec is mostly moves, which are safe and
valuable on either path. What is risky is the new root used for real only at the end. Reorder so that the
risky part is small, late, and checked by tests proven on the old binary.

Order of steps (each gated, each leaving the owner's daily binary unchanged or better):

1. **Oracle first (new step 1).** Parameterise the headless harness by binary and `Names` now (spec step 5
   brought forward), run it against `alpheus-demon`, all green. Add a differential layer in the sudo-rs
   shape: `UNDER_TEST=old|shell`; a test failing on the shell is `#[ignore = "<issue>"]`; a CI-like check
   fails if an ignored test passes on the shell. Write one differential test per inventory rule that can
   be observed from outside (socket transcripts, log words, exit codes, state files, surfaces created and
   destroyed, wake-ups at rest). Gate: every test green on the old binary and mutated to bite.
2. **Consumer inventory.** One short list of what outside the repo relies on the daemon (unit name,
   `pkill` names, keybinding calls, state file formats, D-Bus names), written as a note for the owner.
   Cheap; it is the uutils lesson.
3. **Moves in place (spec step 2), as a refactoring of `alpheus-daemon`.** Pure parts into
   `alpheus-features` and `alpheus-sources`, the bar model, `vocab`; old suite green after each batch;
   the compiler boundary is the measure, not a count. Do not split into ~35 crates yet: one `features`
   crate plus `sources` gives the boundary; per-feature crates are a later, separate decision. Gate: old
   suites green, memory and CPU rows unchanged against a base build. **This step is worth doing even if the
   owner then decides against the new root**, and after it the decision can be made on a measured figure:
   how many lines of glue remain in `alpheus-daemon`.
4. **Decision point for the owner.** With the moves done and the oracle in place, decide: rewrite the root
   beside (the ~15 k lines), or finish in place now that leaves are out of `App`. Recommendation for that
   moment: rewrite beside only if the remaining glue is still the 67-field `App` problem; the evidence
   (fish, librsvg) favours in place when the boundary is clean.
5. **If beside: a plain root first.** The new root with the **old mechanisms** (per-feature timers, the old
   registry shape), `Leaf` and `run` only, bar plus clock on Sway and Mango; run the differential suite on
   it, the ignore list shows the gap. `Deadlines` and other new mechanisms come after the switch, each as
   its own measured change (Brooks: price each function).
6. **Daily-drivable early, on one machine.** Order the waves by what the owner uses every hour, not by
   dependency alone, and switch one machine (the least critical) with `--takeover` as soon as the ignore
   list is empty for that set; the other machines stay on the old daemon (Discord's canary, WebRender's
   per-class rollout). Old daemon receives fixes only; new requests land in the shell once one machine
   runs it.
7. **Per-machine switch, then deletion** as in spec steps 8 and 9, unchanged: one line to roll back, delete
   after a release on all three machines and the owner's go.

What not to do: write the whole new root and all five waves before the owner runs it; port the behaviour
suites after the code; introduce per-feature crates, `Deadlines` and new zero-tolerance rules in the same
release as the switch; let the implementer agent edit the differential suite or its ignore list in the
batch it is judged by.

Product-visible questions this raises for the owner (not decided here): whether the old daemon is frozen
to fixes once one machine runs the shell; which machine is the canary; whether the per-feature crate
split is deferred past the switch.
