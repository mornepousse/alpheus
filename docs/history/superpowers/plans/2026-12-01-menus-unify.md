# Two families of menus Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Batches follow `AGENTS.md`'s "Token economy": one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot.

**Goal:** Short gestures drawn natively in one look (the launcher takes the command panel), deep tools in one daemon-managed terminal window (the control center joins them, `alpheus-surface` goes).

**Architecture:** The wire gets one verb, `center`, that any door sends to the daemon. The daemon keeps one managed terminal (its `Watched` child, a pidfd on the loop, no timer) and on each press starts, focuses or closes it, or forwards a tab/tool switch on a small per-window control socket that the managed `alpheus` serves once per turn. `alpheus` without a TTY becomes a client of that verb. The launcher's modes become sources of the command panel through one data type (`Sheet`) that the panel draws; the list view is deleted. Order: building blocks (Lot 1), the daemon's window (Lot 2), `alpheus` in the window (Lot 3), the doors (Lot 4), the launcher (Lots 5–6), the removal and the measurements (Lot 7).

**Tech Stack:** Rust workspace; smithay-client-toolkit / calloop / cosmic-text (daemon); ratatui + crossterm (`alpheus-center`); std + libc only in `alpheus-common`'s wire and `alpheus-launch`.

**Spec:** `docs/superpowers/specs/2026-12-01-menus-unify-design.md`

**Branch and worktree:** `docs/menus-unify` holds the spec and this plan; execution runs on `feat/menus-unify`, branched from it, worktree `.worktrees/menus` (rename the branch there, never touch `main`). Base for every measurement: `main` at `8b447fee`.

## Global Constraints

- `CONTRIBUTING.md` and `AGENTS.md` in full: tests first, each mutated once to prove it bites (the mutation named in the commit body), `FakeExecutor`, no real session tool, no real bus, guardrails never loosened.
- Production `.rs` ≤ 800 lines, test file ≤ 1 500 (`crates/alpheus-daemon/tests/size_ceiling.rs`); a listed file's entry only goes down.
- One logical change per commit; a move or rename is its own commit and changes nothing else.
- Logs are fixed words: no command line, no tool name, no tab content, no socket path, no token (spec "Constraints"). Each new log line is pinned by its feature's guardrail test in `crates/alpheus-daemon/tests/guardrails.rs` (a new test for the new feature `center`, never an edit loosening an existing one).
- Nothing resident while closed: the managed window costs the daemon one `Option<Managed>` (child handle, loop token, control token), no thread, no timer, no polling (spec "Anti-goals"). The launcher keeps "nothing stays resident while it is closed".
- The daemon never focuses, closes or signals a window or process it did not start; closing is a signal to the PID it spawned (its own process group), never a pattern, never an app id alone (spec "Calls left to the builder", "Closing").
- An unknown terminal (not in the known table) still opens the window: it may lose the app id or the theme, never the function (spec "Anti-goals").
- The managed terminal outlives the bar: started through `systemd-run --user --scope` when the user manager exists (the launcher's `Spawner`), with `spawn_watched_free` (no PDEATHSIG).
- The app id is the fixed word `alpheus`.
- A command the user set (`[quick] wifi_more`, `vpn_more`, `mixer`, `[actions] open_tab`) is still run as given; only the defaults change to the managed window.
- Every part is measured back to back against `main` (`docs/measurements.md`): the daemon resident, the launcher open on the panel view, `alpheus` in the terminal against the old `alpheus-surface` box.
- Heavy suites (headless, memory, `nix build`, `nix flake check`) run on pc-simu over ssh at `nice -n 19`, in a remote worktree `~/projets/alpheus/.worktrees/<name>` removed after, memory suites under `flock /tmp/alpheus-memory.lock`. No push to GitHub from there; no session started there.
- Never run `alpheus`, `alpheus-demon` or a terminal on the owner's session. The managed window's real behaviour is tested only in the isolated headless sway (Task 7).

## Technical choices made by this plan (the spec left them to the builder)

- **Verb:** `alpheus-launch --center [TAB] [--preset SLUG | --tool NAME]`; wire header `center[ <tab>[ preset=<slug>| tool=<name>]]`. `alpheus-common` checks only the word shape (ASCII `a-z0-9-`, 1–24 bytes); `alpheus` checks the meaning.
- **Which window is ours:** while our child runs, the toplevel whose app id is `alpheus` (`Toplevel::class`); with our child gone, no window is ours. No window list (no compositor state) → each press opens a new window, nothing is focused or closed (spec).
- **Control channel:** per window, named by a token the daemon picks before spawning (`<pid of daemon>-<counter>`): `$XDG_RUNTIME_DIR/alpheus/center-<token>.sock` (served by `alpheus --managed <token>`) and `center-<token>.busy` (flock held by `alpheus` while a child tool runs). No adoption after a daemon restart is possible: a new daemon never knows an old token. The daemon removes both files of its token when its child ends. `instance.rs`'s single-instance lock is not kept: only the managed `alpheus` serves, a hand-run one in a real terminal never does.
- **Busy probe:** the daemon tries `flock(LOCK_SH|LOCK_NB)` on the `.busy` file at the press (one open and one flock, no polling); the kernel frees it if `alpheus` dies.
- **A request while a tool runs:** the window comes to the front; the `show` line is still written and waits in the socket until the tool ends, then is applied (the spec's "the switch waits"). Noted for the owner's review of this plan.
- **Return from a child tool:** interactive TUIs (`Mixer`, `Network`, `Connections`, `Bluetooth`) come back at once; a unit action always waits for Enter (`terminal_hold`'s role, now inline). `terminal_hold` stays as a launcher key: the Tools menu's diagnostics tools (nmap scans, USB events) still use it (they are Tools-menu actions, not control-center ones; out of this spec).
- **`[actions] open_tab`:** default becomes `[]`, meaning "the managed window"; a set value is run as given.
- **Launcher `rows`:** kept, as a cap on the number of results listed (no longer the box's size); recorded in `docs/decisions.md`.

## Review Focus

1. **footclient / single-instance terminals.** The started process exits at once; expected: the daemon forgets it, the next press opens a new window, nothing is focused or closed, no error toast. → Task 5, `a_child_that_ends_at_once_is_forgotten`.
2. **A window the user opened with the same app id while ours is closed.** Expected: never focused nor closed. → Task 5, `no_child_no_window_is_ours`.
3. **A reflex press while `nmtui` runs in the focused window.** Expected: nothing closes; the window stays. → Task 5, `a_busy_focused_window_is_not_closed`.
4. **`alpheus` with no daemon (bar not running) and no TTY.** Expected: it opens the terminal itself, on the asked tab. → Task 8, `no_daemon_starts_the_terminal_itself`.
5. **A launcher variant with no description (dmenu of plain lines, `--password`).** Expected: one-line rows, no tab strip, no empty card, the password never drawn nor kept. → Task 16, `dmenu_rows_are_one_line_and_have_no_card`, `password_draws_bullets_only`.

---

## - [x] Lot 1 : building blocks (wire, terminal argv, terminate, control channel)

### Task 1: the `center` verb on the wire and in `alpheus-launch`

**Files:**
- Modify: `crates/alpheus-common/src/launcher_ipc.rs` (enum `Request`), `launcher_ipc/verbs.rs`, `launcher_ipc/decode.rs`, `launcher_ipc/tests.rs`
- Modify: `crates/alpheus-launch/src/lib.rs` (`Invocation`, `parse_args`, `request_of`, usage text), `crates/alpheus-launch/src/tests.rs`
- Modify: `docs/cli.md`

**Interfaces:**
- Produces (`alpheus_common::launcher_ipc`):
  - `pub struct CenterAsk { pub tab: Option<String>, pub then: Option<CenterThen> }`
  - `pub enum CenterThen { Preset(String), Tool(String) }`
  - `pub fn center_word_ok(w: &str) -> bool` (ASCII `a-z0-9-`, 1..=24 bytes)
  - `Request::Center(CenterAsk)`, answered `Reply::Done`
- Produces (`alpheus_launch`): `Invocation::Center(CenterAsk)`

- [ ] **Step 1: Failing tests** in `launcher_ipc/tests.rs`: `center_round_trips` over `center`, `center sound`, `center diagnostics preset=boot`, `center network tool=network` (encode then decode equals the input); `center_refuses_bad_words`: `center Sound`, `center a b c`, `center sound tool=`, a 25-byte word, `center preset=boot` (a `then` without a tab) → `IpcError::Malformed`. In `alpheus-launch/src/tests.rs`: `center_parses` (`--center` → `CenterAsk{tab:None,then:None}`; `--center network --tool network`; `--center diagnostics --preset boot`), `center_options_need_center` (`--tool network` alone → Err containing `only goes with --center`), `preset_and_tool_do_not_go_together`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-common launcher_ipc && nix develop -c cargo test -q -p alpheus-launch` → FAIL (no `Center`).
- [ ] **Step 3:** Implement. `--center` takes an optional next word as tab, like `--quick` takes its word (only when `center_word_ok`). `--preset`/`--tool` take one value each.
- [ ] **Step 4:** Same commands → PASS. Mutate `center_word_ok` to accept upper case: `center_refuses_bad_words` fails.
- [ ] **Step 5:** `docs/cli.md`: the verb, its words, exit codes (3: daemon unreachable or too old). Commit `feat(ipc): a center verb asks the daemon for the managed window`.

### Task 2: the terminal's argv for the managed window

**Files:**
- Modify: `crates/alpheus-common/src/config/terminals.rs` (+ its tests)

**Interfaces:**
- Produces:
  - `pub const APP_ID: &str = "alpheus";`
  - `pub struct TermColors { pub background: Rgb, pub foreground: Rgb, pub selection: Rgb }`
  - `pub fn window_argv(terminal: &[String], colors: Option<&TermColors>, command: &[String]) -> Vec<String>` — `terminal[0]`, then the known emulator's app-id and colour options, then `terminal[1..]`, then `command`.

- [ ] **Step 1: Failing tests:** `foot_gets_app_id_and_colors`: `window_argv(&["foot","-e"], Some(&c), &["alpheus","--managed","7-1"])` == `["foot","--app-id=alpheus","-o","colors.background=1e1e2e","-o","colors.foreground=cdd6f4","-o","colors.selection-background=45475a","-e","alpheus","--managed","7-1"]` (hex lower case, no `#`). `kitty_and_alacritty_get_their_class`: `kitty` → `--class` `alpheus` after argv[0]; `alacritty` → `--class` `alpheus`; neither gets colours. `the_program_is_known_by_its_file_name`: `/usr/bin/foot` behaves as `foot`. `an_unknown_terminal_is_left_as_is`: `["wezterm","start","--"]` → `["wezterm","start","--","alpheus",…]` unchanged.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-common terminals` → FAIL.
- [ ] **Step 3:** Implement with a small table `(file name, app-id args, takes colours)`; `footclient` is **not** in the table (it shares one process: docs ask for `foot`).
- [ ] **Step 4:** PASS. Mutate the table lookup to compare the full path: `the_program_is_known_by_its_file_name` fails.
- [ ] **Step 5:** Commit `feat(common): the managed window's terminal argv, app id and colours per emulator`.

### Task 3: `Watched::terminate`

**Files:**
- Modify: `crates/alpheus-common/src/exec.rs` (trait `Watched`), `exec/system.rs`, `exec/fake.rs`, `exec/tests.rs`; `crates/alpheus-daemon/src/nonblocking.rs` if it wraps `Watched`.

**Interfaces:**
- Produces: `fn terminate(&mut self) -> bool;` on `Watched` — SIGTERM to the program's own process group through its pidfd-held pid; false when it has ended (nothing sent). Fake: records `"terminate"` in its log and answers per its scripted state.

- [ ] **Step 1: Failing tests** in `exec/tests.rs`: `terminate_ends_a_free_child` (spawn `sleep 30` with `spawn_watched_free`, `terminate()` == true, `wait_exit(2 s)` == `Some(None)`); `terminate_after_the_end_sends_nothing` (`sh -c true`, wait, `terminate()` == false). Fake: `fake_watched_records_terminate`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-common exec` → FAIL.
- [ ] **Step 3:** Implement beside `interrupt` (same group rule, SIGTERM).
- [ ] **Step 4:** PASS. Mutate SIGTERM to SIGCONT: `terminate_ends_a_free_child` fails.
- [ ] **Step 5:** Commit `feat(exec): a watched program can be asked to end`.

### Task 4: the control channel in `alpheus-common`

**Files:**
- Create: `crates/alpheus-common/src/center_control.rs` and `center_control/tests.rs`, built from the serving half of `crates/alpheus-surface/src/instance.rs` (`peer_is`, `read_line`, `serve`, `READ_WAIT`, `SERVE_BUDGET`, `MAX_LINE`, and their tests). Not a move: `alpheus-surface` keeps its own `instance.rs` (lock, `claim`, `Toggle`) untouched until Lot 7 deletes the crate; the short-lived duplicate is named in the commit body.
- Modify: `crates/alpheus-common/src/lib.rs`, `crates/alpheus-common/Cargo.toml` only if `libc` is not already a dependency (it is used by `fallback.rs`: check, add nothing).

**Interfaces:**
- Produces (`alpheus_common::center_control`):
  - `pub fn dir() -> PathBuf` (`$XDG_RUNTIME_DIR/alpheus`, 0700)
  - `pub fn socket_path(dir: &Path, token: &str) -> PathBuf` (`center-<token>.sock`), `pub fn busy_path(dir: &Path, token: &str) -> PathBuf` (`center-<token>.busy`)
  - `pub fn token_ok(t: &str) -> bool` (digits and one `-`, ≤ 24 bytes)
  - `pub struct Show { pub tab: String, pub then: Option<CenterThen> }` (reuses Task 1's `CenterThen`); `pub fn encode(s: &Show) -> String` (`show <tab>[ preset=<p>| tool=<t>]\n`), `pub fn decode(line: &str) -> Option<Show>`
  - `pub struct Server` (owns listener and socket path; removes the file on drop): `pub fn bind(dir: &Path, token: &str) -> io::Result<Server>`, `pub fn serve(&self, out: &mut Vec<Show>)` (the moved `serve`: uid check, `READ_WAIT`, `SERVE_BUDGET`)
  - `pub struct Busy` (holds `flock(LOCK_EX)` on the busy file while alive): `pub fn hold(dir: &Path, token: &str) -> io::Result<Busy>`
  - `pub fn is_busy(dir: &Path, token: &str) -> bool` (`LOCK_SH|LOCK_NB` fails with `EWOULDBLOCK`)
  - `pub fn send(dir: &Path, token: &str, s: &Show) -> bool` — a `SOCK_NONBLOCK` socket through libc: a full backlog (`EAGAIN`) or no listener is `false`, never a wait.

- [ ] **Step 1: Failing tests:** `show_round_trips`, `show_refuses_long_or_odd_lines` (the cases of `instance/tests.rs`'s decode tests, in `Show`'s words), `send_reaches_a_bound_server`, `send_to_nobody_is_false_at_once` (returns in < 50 ms with no file), `a_held_busy_is_seen_and_freed_on_drop`, `server_drop_removes_its_socket`, `a_peer_of_another_uid_is_not_served` (from `instance/tests.rs`), `a_bad_token_names_no_path` (`token_ok("../x")` false).
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-common center_control` → FAIL.
- [ ] **Step 3:** Implement. `send` builds its socket with `libc::socket(AF_UNIX, SOCK_STREAM|SOCK_NONBLOCK|SOCK_CLOEXEC, 0)` and `connect`; one `write` of the line.
- [ ] **Step 4:** PASS. Mutate `send` to a blocking `UnixStream::connect` with a frozen server whose backlog is full (test `send_never_waits_on_a_full_backlog`, listener bound with backlog 1 and never accepted, three connects): the test times out at 1 s and fails.
- [ ] **Step 5:** Commit `feat(common): a per-window control socket and busy lock for the managed window`.

**Lot 1 notes (done 2026-12-01, `5fa5c1e0..a90464b3`, reviewed once, fixes applied):**
- foot gets `colors-dark.*` (owner's choice: `[colors]` is deprecated in foot 1.27 and warns in the window); the docs of the managed window (Task 13's note, Lot 7's pages) say a foot that knows `[colors-dark]` is needed for the theme.
- `center_word_ok` refuses a leading `-`. `center_control::Server::listener()` exists for the loop; `Server` drops its socket only if the path is still its inode; `Busy::hold` keeps the directory 0700 and never removes its file (the daemon removes both files).
- The fake counts terminations: `FakeChild::terminates()` (no `"terminate"` log line).
- Until Lot 2, a `center` request reaches the launcher host and is answered `Error("not a launcher request")` (client exit 2).

## - [x] Lot 2 : the daemon manages the window

### Task 5: `center::Managed`, the press as a pure decision

**Files:**
- Create: `crates/alpheus-daemon/src/center/mod.rs`, `center/tests.rs`
- Modify: `crates/alpheus-daemon/src/main.rs` or `lib.rs` (`mod center;`)

**Interfaces:**
- Consumes: `CenterAsk` (Task 1), `compositor::CompositorState`/`Toplevel` (existing; `class` is the app id), `terminals::APP_ID` (Task 2).
- Produces:
  - `pub struct Seen<'a> { pub ours_alive: bool, pub compositor: Option<&'a CompositorState>, pub busy: bool }`
  - `pub enum Step { Start, Focus { selector: String }, FocusAndShow { selector: String }, Close, Nothing }`
  - `pub fn press(ask: &CenterAsk, seen: &Seen) -> Step`
  - `pub fn managed_argv(ask: &CenterAsk, token: &str) -> Vec<String>` — `["alpheus","--managed",token]` then `--tab <t>`, then `--preset <p>` or `--tool <t>`.

Decision table (each row a test, names as given):

| ours_alive | window of app id `alpheus` | focused | busy | ask has a tab | Step | test |
|---|---|---|---|---|---|---|
| false | any | any | any | any | `Start` | `no_child_no_window_is_ours` |
| true | none (state None or no match) | – | – | any | `Start` | `no_window_list_opens_a_new_window` |
| true | yes | false | any | no | `Focus` | `an_unfocused_window_comes_to_the_front` |
| true | yes | true | false | no | `Close` | `a_focused_window_closes` |
| true | yes | true | true | no | `Nothing` | `a_busy_focused_window_is_not_closed` |
| true | yes | any | any | yes | `FocusAndShow` | `a_door_asking_for_a_tab_switches_it` |

Plus `managed_argv_carries_the_ask` and `a_child_that_ends_at_once_is_forgotten` (Task 6 owns its glue half; here: `ours_alive: false` after a start → `Start` again).

- [ ] **Step 1:** Write the tests above (`CompositorState` built in the test with two toplevels, one `alpheus` one `firefox`; the focused one is `CompositorState::window` / `Toplevel::focused`).
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon center::` → FAIL.
- [ ] **Step 3:** Implement `press` and `managed_argv`.
- [ ] **Step 4:** PASS. Mutate the busy guard away: `a_busy_focused_window_is_not_closed` fails.
- [ ] **Step 5:** Commit `feat(center): the managed window's press decided from what is seen`.

### Task 6: the daemon's glue — route, start, watch, focus, close, forward

**Files:**
- Create: `crates/alpheus-daemon/src/center/app.rs` (the `impl App` half, as `timer/app.rs` is)
- Modify: `crates/alpheus-daemon/src/launcher/socket_glue.rs` (`Request::Center` → `Route::Center`), `launcher/host.rs` (the request list it matches), the `App` struct (one field `center: Option<Managed>`), `crates/alpheus-daemon/tests/guardrails.rs` (new test `center_logs_only_fixed_words`)
- Modify: `docs/features/control-center.md` (the managed window: doors, press rules), `docs/compositors.md` (ready-made floating rules for Mango and Sway on app id `alpheus`; "use a terminal that runs one process per window: `foot`, not `footclient`")

**Interfaces:**
- Consumes: Tasks 2–5; `launcher::run::{Spawner, spawner, wrap}`; the `focus` template of `launcher.toml` (`run::focus_argv`); the daemon's current `Roles` for `TermColors` (`background` = `popup_bg`, `foreground` = `fg`, `selection` = `selection`).
- Produces: `pub struct Managed { child: Box<dyn Watched>, watch: RegistrationToken, token: String }`; `fn center_request(&mut self, ask: CenterAsk) -> Reply`; `fn center_ended(&mut self) -> PostAction`.

Behaviour per `Step`: `Start` → token `"<daemon pid>-<counter>"`, argv = `wrap(spawner, window_argv(terminal, colors, managed_argv(ask, token)))`, `exec.spawn_watched_free`, the exit fd on the loop as `timer/app.rs::shutdown_watch` does; a previous `Managed` whose window was not found is released (`Watched::release`), not killed. `Focus` → `focus_argv(focus, selector)` spawned. `FocusAndShow` → focus, then `center_control::send(dir, token, Show{…})`; a `false` is logged `center: switch not delivered`. `Close` → `child.terminate()`. Child end → watch removed, `center_control` files of the token removed, `Managed` dropped. Reply `Done` in every case; a spawn failure is `Reply::Error("the terminal could not start")`.

Log words (all of them): `center: opened`, `center: focused`, `center: closed`, `center: ended`, `center: busy`, `center: switch not delivered`, `center: terminal not started`, `center: not watched`.

- [ ] **Step 1: Failing tests** (`center/tests.rs`, `FakeExecutor` with a scripted watched child): `a_first_press_spawns_the_scoped_terminal` (argv begins `systemd-run --user --scope --quiet --collect -- foot --app-id=alpheus`, ends `alpheus --managed <token>`); `a_second_press_on_the_focused_window_terminates_our_child` (`FakeChild::terminates() == 1`, the fake counts terminations since Lot 1; the spawn log never has `pkill`/`kill`/the app id as an argument); `a_door_focuses_then_writes_show` (a bound `center_control::Server` in a temp dir receives `show network tool=network`); `the_end_removes_the_token_files`; `a_child_that_ends_at_once_is_forgotten` (child scripted to exit; next press spawns again, no `terminate`); `center_logs_only_fixed_words` in `guardrails.rs` (the log lines of `center/` are among the list above, as the other features' tests do).
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon center` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS; `nix develop -c cargo clippy --workspace --all-targets -- -D warnings`. Mutate `Close` to call `release()`: `a_second_press_on_the_focused_window_terminates_our_child` fails.
- [ ] **Step 5:** Commit `feat(center): the daemon starts, focuses, closes and switches its terminal window`.

### Task 7: the managed window in the headless session

**Files:**
- Modify: `crates/alpheus-daemon/tests/headless_session.rs` (or its module dir), `tests/common` only if a helper is missing.

- [ ] **Step 1: Failing `#[ignore]` test** `center_opens_focuses_and_closes_one_window`: in the isolated sway, `launcher.toml` `terminal = ["foot", "-e"]` and `focus` set to the harness's swaymsg selector; a stub `alpheus` on the test `PATH` (a shell script that `exec sleep 300`); `alpheus-launch --center` → within 3 s sway's tree has one window with `app_id` `alpheus`; second `--center` (it is focused) → gone within 3 s; third → one window again. Then a stub `footclient`-like terminal that exits at once: two presses, no error, no window kept, the daemon still answers. `pgrep` after: nothing of the test remains.
  The harness needs `foot` on its `PATH`: if the dev shell lacks it, add it to the flake's dev shell only (never a runtime dependency) and say so in the commit body.
- [ ] **Step 2:** On pc-simu: `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored center_` → FAIL before Task 6 is merged in the run's tree (check by reverting the route locally), PASS after.
- [ ] **Step 3:** Commit `test(center): the managed window in a headless sway`.

**Lot 2 notes (done 2026-12-01, `aff334c4..5e12d18f`, reviewed once, fixes applied):**
- Owner's go (2026-12-01) on two allowlist entries in `tests/guardrails.rs`: `spawn_watched_free` in `center/run.rs` (the terminal outlives the bar), and the pidfd `Generic` of `center/app.rs` in `nothing_resident_while_the_launcher_is_closed`'s reviewed list. `tests/guardrails_center.rs` holds the feature's own guardrails (fixed log words, one `.terminate()` in `run.rs`, no kill, pattern or `/proc`).
- Owner's decision A: a window is ours when its pid is our terminal's (`Toplevel.pid` from sway, Hyprland, niri and Mango); the app id alone only when the compositor gives no pid (the restart case documented). `Watched::pid()` added in `alpheus-common`.
- A terminal whose window is not found is retired (bounded at 4), keeps its pidfd watch and is reaped at its end or at the next press; never released while running (zombies otherwise).
- Owner's decision C: docs say use `foot`; with `footclient` or a terminal outside the table each press opens a new window, no toggle. The Mango floating rule in `docs/compositors.md` is unverified: check it on the owner's Mango before Lot 7's pages.
- `foot` is in the flake's dev shell only. The headless test passed on pc-simu; its final "nothing remains" check has no demonstrated bite (a drop guard kills only the PIDs the test recorded).
- A reflex press within milliseconds of a focus change may close instead of focus (the sway tree is re-read on each event); accepted, no GET_TREE at the press.

## - [x] Lot 3 : `alpheus` lives in the window

### Task 8: `alpheus` without a TTY asks the daemon

**Files:**
- Modify: `crates/alpheus/src/main.rs`, `crates/alpheus/src/mode.rs`, `crates/alpheus/src/mode/tests.rs`
- Modify: `crates/alpheus-center/src/app/run.rs` (`Options` gets `tool: Option<External>` and `managed: Option<String>`; `parse_options` reads `--tool <mixer|network|bluetooth>` (through `External::from_slug`, new beside `label`; Task 10 adds `connections`) and `--managed <token>`, the token checked by `center_control::token_ok`)
- Modify: `docs/cli.md`

**Interfaces:**
- Consumes: `Request::Center` (Task 1), `launcher_ipc::exchange`, `terminals::{launcher_terminals, window_argv}` (Task 2).
- Produces: `pub enum Mode { Terminal, Ask }`; `pub fn ask_of(o: &Options) -> CenterAsk`; `pub fn alone_argv(t: &Terminals, args: &[String]) -> Vec<String>` (the terminal running `alpheus --terminal <args>`, no `--managed`, no colours: the daemon owns the theme).

- [ ] **Step 1: Failing tests** (`mode/tests.rs`): `no_tty_asks_the_daemon` (`choose(false, cli)` == `Mode::Ask`); `terminal_flag_or_tty_runs_here`; `ask_of_maps_tab_preset_and_tool` (`--tab network --tool network` → `CenterAsk{tab:Some("network"), then:Some(Tool("network"))}`); `no_daemon_starts_the_terminal_itself` (`alone_argv(&Terminals::default(), &["--tab","sound"])` == `["foot","--app-id=alpheus","-e","alpheus","--terminal","--tab","sound"]`); `parse_options` tests in `alpheus-center`: `tool_and_managed_parse`, `a_bad_token_is_refused`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus -p alpheus-center` → FAIL.
- [ ] **Step 3:** Implement `main`: `Mode::Ask` → `exchange` with `Request::Center`; `Done` → exit 0; unreachable (no socket, refused) → `exec` of `alone_argv`; a daemon too old (unknown request) → same. `surface_path` and the exec of `alpheus-surface` are deleted (the crate itself goes in Lot 7).
- [ ] **Step 4:** PASS. Mutate `choose` to return `Terminal` without a TTY: `no_tty_asks_the_daemon` fails.
- [ ] **Step 5:** `docs/cli.md` (the TTY rule now: ask the daemon; `--tool`; `--managed` documented as internal). Commit `feat(alpheus): without a terminal, ask the daemon for the managed window`.

### Task 9: the managed `alpheus` serves its control socket and holds the busy lock

**Files:**
- Modify: `crates/alpheus-center/src/app/run.rs` (`run`: bind `center_control::Server` when `options.managed`; `TerminalFront::wait` serves it once per turn after `event::poll`; `TerminalFront::tools` holds `center_control::Busy` for the length of `external_tools::open`/`open_noticed`), `crates/alpheus-center/src/app/mod.rs` (`pub fn show(&mut self, tab: Tab, then: Option<Then>, now: Instant)`)
- Test: `crates/alpheus-center/src/app/tests/…` (existing app test module for tabs) and `run.rs`'s fake-`Front` tests.

**Interfaces:**
- Consumes: Task 4's `Server`, `Busy`, `Show`; Task 8's `Options.tool`/`managed`.
- Produces: `App::show(&mut self, tab: Tab, then: Option<Then>, now: Instant)` where `pub enum Then { Preset(Preset), Tool(External) }`; an unknown tab/preset/tool word is ignored (nothing logged).

- [ ] **Step 1: Failing tests:** `show_switches_tab_and_opens_the_preset`; `show_with_a_tool_queues_it_in_the_external_slot` (`take_external()` == `Some(External::Network)` and `app.tab == Tab::Network`); `an_unknown_word_changes_nothing`; `a_start_tool_runs_before_the_first_draw` (fake `Front` log: `tools` before `draw` on turn one when `Options.tool` is set, and the tab is the tool's tab: Mixer→Sound, Network/Connections→Network, Bluetooth→Bluetooth); `the_busy_lock_is_held_only_while_a_tool_runs` (a fake `Launcher` that checks `center_control::is_busy` from inside `run` → true; after → false).
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-center` → FAIL.
- [ ] **Step 3:** Implement. No new thread or timer: serving rides the existing `TURN` poll.
- [ ] **Step 4:** PASS. Mutate the `Busy` hold to drop before `open`: `the_busy_lock_is_held_only_while_a_tool_runs` fails.
- [ ] **Step 5:** Commit `feat(center-app): the managed control center switches on request and marks a running tool`.

### Task 10: child tools inline — Connections, and output actions wait for a key

**Files:**
- Modify: `crates/alpheus-center/src/app/action.rs` (`External::Connections`, label `Edit connections`), `app/mod.rs` (`external_argv`), `crates/alpheus-common/src/config.rs` (`CommandsConfig.connections`, default `["nmtui-edit"]`), `crates/alpheus-center/src/external_tools.rs` (`open_noticed` always waits for Enter after the tool, success or failure), the Network tab's palette/buttons (the entry beside `Choose a network`), the `alpheus-center` guardrail program list if it lists `nmtui`.
- Modify: `docs/configuration.md` (`[commands] connections`), `docs/features/control-center.md`, `docs/decisions.md` (new entry "Child tools run on the control center's own TTY; `terminal_hold` stays for the Tools menu's diagnostics").

- [ ] **Step 1: Failing tests:** `connections_runs_nmtui_edit_by_default`; `a_unit_action_waits_for_enter_after_success` (fake screen log ends `…, "run systemctl", "say …Press Enter…", "wait enter", "restore screen"`); the existing `open` test for interactive tools still shows no wait.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-center -p alpheus-common` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS. Mutate the wait back to failure-only: `a_unit_action_waits_for_enter_after_success` fails.
- [ ] **Step 5:** Commit `feat(center-app): edit connections inline, and an output action waits for a key`.

**Lot 3 notes (done 2026-12-01, branch `feat/menus-unify-lot3` `1ed32460..ba5669ad`, run in parallel with Lot 2 and merged after it; reviewed once, fixes applied):**
- `ask_of(o, tab_given)`: a tool or preset always carries its tab (a tool its own tab, a preset `diagnostics`); a tab given on the command line is sent even when it is Home (the spec's "a door asking for something else switches"). `every_ask_survives_the_wire` pins `alpheus`'s ask against the daemon's decoder.
- Only an old daemon's refusal (`unknown request "center"`, `not a launcher request`) starts the terminal alone; any other `Reply::Error` opens nothing a second time. Timeout or `Busy` prints a fixed message, exit 1. `alone_argv` strips `--managed`. `--tool` with `--preset` is refused (exit 2).
- Task 9's code lives in `crates/alpheus-center/src/app/run/managed.rs` (`App::show`, `run_loop`, `while_busy`): `app/mod.rs` and `run.rs` sit at their ceilings. The `while_busy` wrapping in `TerminalFront::tools` is not covered by a test (real front), said in a comment.
- Network tab: an `Edit connections` button (glyph 󰒓) under `Choose a network`; a unit action waits for Enter even on success ("Done. Press Enter to go back to alpheus.").
- `alpheus-surface` got a two-line edit to compile (`Options` is no longer `Copy`). The ignored headless tests `crates/alpheus-daemon/tests/center_surface.rs` and `center_memory.rs` still assume `alpheus` execs `alpheus-surface`: they fail (safely, isolated) under `--include-ignored` until Lot 7 removes or rewrites them.

## - [x] Lot 4 : the doors go through the managed window

### Task 11: the quick panel's `More…` and `Mixer…` defaults

**Files:**
- Modify: `crates/alpheus-daemon/src/config/quick.rs` (`resolve_wifi_more`, `resolve_vpn_more`, `resolve_mixer` keep `None` when absent instead of building a terminal argv), `crates/alpheus-daemon/src/quick/mod.rs` (`QuickAction::Center(CenterAsk)`), `quick/wifi.rs`, `quick/vpn.rs`, the mixer row's module, the `QuickAction` handler (route to Task 6's `center_request`).
- Modify: `docs/configuration.md`, `docs/features/quick-settings.md`, `crates/alpheus-daemon/src/config.rs` header comments.

**Interfaces:**
- Produces: `pub enum More<'a> { Hidden, Run(&'a [String]), Center(CenterAsk) }`; `pub fn more(config: &QuickConfig, default: CenterAsk) -> More` (None → `Center(default)`, `Some([])` → `Hidden`, `Some(argv)` → `Run`).
- Defaults: Wi-Fi `More…` → `center network tool=network`; VPN `More…` → `center network tool=connections`; `Mixer…` → `center sound tool=mixer`.

- [ ] **Step 1: Failing tests:** `an_unset_more_opens_the_managed_window` (each of the three), `a_set_more_runs_as_given` (`wifi_more = ["kitty","-e","nmtui"]` → `RunAndClose` with that argv), `an_empty_more_hides_the_row`; the guardrail `every_quick_command_stays_on_the_allowlist` unchanged and green.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon quick` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS. Mutate `more` to treat `Some([])` as `Center`: `an_empty_more_hides_the_row` fails.
- [ ] **Step 5:** Commit `feat(quick): More… and Mixer… open the managed window on their tool`.

### Task 12: the Tools menu, `open_tab` and the bar's clicks

**Files:**
- Modify: `crates/alpheus-daemon/src/launcher/tools/catalog.rs` (drop `tab.sound`, `tab.network`, `tab.bluetooth`; keep `tab.home`, `tab.power`, `tab.displays`, `tab.appearance`, `tab.diagnostics`), `launcher/tools/app.rs` (`BuiltinAction::Tab` and `BuiltinAction::Preset` replay `Request::Center` when `open_tab` is empty; `tab_argv` keeps the set-`open_tab` path only), `crates/alpheus-daemon/src/config.rs` (`open_tab` default `[]`), `crates/alpheus-daemon/src/actions.rs` (`open_tab(bar, m)` → the managed window when empty), the history of removed ids (a pinned or recent `tool:builtin:tab.sound` is dropped silently, as an unknown id already is — check, do not add code if it is).
- Modify: `docs/features/tools-menu.md`, `docs/configuration.md`, `docs/decisions.md` (mark "A tab opens through `[actions] open_tab`, else in the terminal" superseded by the new entry "A tab opens in the managed window unless `[actions] open_tab` is set").

- [ ] **Step 1: Failing tests:** `the_tools_menu_has_one_entry_per_setting` (no `tab.sound|network|bluetooth`; every `quick.*` kept with its letter); `a_tab_entry_asks_the_managed_window` (`BuiltinAction::Tab` on `tab.displays` with empty `open_tab` → `Request::Center(CenterAsk{tab:Some("displays"),then:None})`); `a_preset_asks_the_managed_window` (`center diagnostics preset=<slug>`); `a_set_open_tab_runs_as_given`; `a_bar_click_with_default_open_tab_opens_the_managed_window`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon tools catalog actions` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS. Mutate the catalog to keep `tab.sound`: `the_tools_menu_has_one_entry_per_setting` fails.
- [ ] **Step 5:** Commit `feat(tools): one entry per setting, deep tabs in the managed window`.

### Task 13: the note for the owner

**Files:**
- Create: `docs/superpowers/notes/2026-12-01-menus-owner-note.md` (never the owner's config itself)

- [ ] **Step 1:** Write: the Mango and Sway floating rules for app id `alpheus` (copied from `docs/compositors.md`), Super+A bound to `alpheus-launch --center` (or `alpheus`, both work), `launcher.toml` `terminal` must be `foot` not `footclient`, the bar.toml keys that, if set, keep the old behaviour (`wifi_more`, `vpn_more`, `mixer`, `open_tab`).
- [ ] **Step 2:** Commit `docs(notes): what the owner sets for the managed window`.

**Lot 4 notes (done 2026-12-01, `0d18445b..e939d0af`, reviewed once, fixes applied):**
- Defaults go through `center_verb` (quick `More…`/`Mixer…` via `quick/more.rs`, bar clicks via `actions::Action::Center`, Tools tabs via `Builtin::center_ask`); a set `wifi_more`/`vpn_more`/`mixer`/`open_tab` runs as given, `[]` hides a quick row. Tools catalog 47 → 44 (`tab.sound|network|bluetooth` gone).
- A journal preset always asks the managed window, whatever `open_tab` says (a set `open_tab` cannot carry a preset; the old path spawned a bare `alpheus` that asked the daemon anyway).
- Guardrails: `every_click_on_a_full_bar_stays_on_the_allowlist` now pins a set `open_tab`; the default config is pinned by `guardrails_center.rs::a_default_bar_click_only_asks_the_window_for_a_tab` on the drawn zones (no argv with `alpheus` or `dpms`).
- `App::quick_center` and `App::run_action` (2-3 line matches onto `center_verb`) have no unit test (a full `App`).
- Owner note: `docs/superpowers/notes/2026-12-01-menus-owner-note.md` (Mango rule unverified).

## - [x] Lot 5 : the launcher on the command panel (one drawing type)

### Task 14: `Sheet`, the panel's content as data; the Tools menu drawn from it

**Files:**
- Create: `crates/alpheus-daemon/src/launcher/view/sheet.rs` (types only), `launcher/view/panel/tools.rs` (Tools → `Sheet`)
- Modify: `launcher/view/panel.rs` (draws a `Sheet`; Tools-specific reading moves to `panel/tools.rs`)

**Interfaces:**
- Produces (`view::sheet`):
  - `pub struct Sheet<'a> { pub field: Field<'a>, pub tabs: Vec<Cow<'a, str>>, pub open_tab: Option<usize>, pub rows: Vec<SheetRow<'a>>, pub selected: Option<usize>, pub card: Option<Card<'a>>, pub hints: &'static [Hint] }`
  - `pub struct Field<'a> { pub text: Cow<'a, str>, pub placeholder: &'a str, pub masked: bool }`
  - `pub enum SheetRow<'a> { Label(Cow<'a, str>), Item { tile: Option<(char, Tint)>, name: Cow<'a, str>, marks: Vec<u32>, description: Option<Cow<'a, str>>, trail: Trail<'a> } }`
  - `pub enum Trail<'a> { None, Letter(char), Switch(bool), Chips(&'a [String], Option<usize>), Note(Cow<'a, str>) }`
  - `pub struct Card<'a> { pub tile: Option<(char, Tint)>, pub title: Cow<'a, str>, pub lines: Vec<(Cow<'a, str>, Style)>, pub actions: Vec<Cow<'a, str>>, pub picked_action: Option<usize> }`
  - `panel::render_sheet(s: &Sheet, b: &BoxLayout) -> Boxed`; `panel::hit_sheet(s: &Sheet, b: &BoxLayout, column: u16, row: u16) -> Option<Click>`
  - `panel::tools::sheet(l: &Launcher, t: &ToolsState) -> Sheet`

- [ ] **Step 1:** Run the existing Tools-panel snapshot tests (`view/tests.rs`, `tools/panel/tests.rs`) and record them green: they are this task's failing-test equivalent — a pure refactor must keep every snapshot byte for byte.
- [ ] **Step 2:** Implement the split; `panel.rs` and `panel/tools.rs` each ≤ 800 lines.
- [ ] **Step 3:** `nix develop -c cargo test -q -p alpheus-daemon launcher::view launcher::tools` → PASS with no snapshot changed (`git diff --stat` shows no `*.snap`/expected-text change). Mutation: drop `Trail::Letter` drawing → a Tools snapshot fails.
- [ ] **Step 4:** Commit `refactor(launcher): the command panel draws a Sheet, the Tools menu builds one`.

### Task 15: the launcher's modes as a `Sheet`

**Files:**
- Create: `crates/alpheus-daemon/src/launcher/view/panel/launcher.rs` (modes → `Sheet`), its tests in `view/panel/launcher/tests.rs`
- Modify: `launcher/view.rs` (`render` and `hit` send All, Apps, Windows, Commands, the prefixes' rows to the panel), `launcher/view/preview.rs` (its lines become `Card::lines`; its file stays the source of the card's text)

**Interfaces:**
- Consumes: Task 14's `Sheet`; `view::rows::describe` (name, generic text) and `preview::preview_lines`.
- Produces: `pub fn sheet(l: &Launcher, width: u16) -> Sheet`. Tabs: `All`, `Apps`, `Windows`, `Commands` (the modes row's order, `Mode::CYCLE`), `open_tab` the current mode. Row: tile = the source's icon with a hue per source kind (App: `Tint::Accent`, Window: `Tint::Accent2`, Command/Shell: `Tint::Warn`, Calc/Search/Emoji: `Tint::Ok` — the Tools menu's category hues), name with match marks, description = the app's `GenericName`/`Comment`, a window's `workspace · class`, a command's path; `Trail::Note` for the old right-aligned kind. Card: the selected row's preview lines; `actions` = a desktop entry's Actions names (Enter runs the main one, the card's picked action runs with →/← as the Tools menu's options do). Hints: `⏎ Open`, `Tab Mode`, `Esc Close` (and `→ Actions` when the card has actions).

- [ ] **Step 1: Failing tests** (snapshots on anonymised fixtures: apps `Files`, `Browser`, `Editor`; a window `Notes — editor` on workspace `2`): `all_mode_draws_tabs_two_line_rows_and_card`; `windows_mode_rows_show_workspace`; `a_desktop_action_is_a_card_action`; `the_calculator_row_is_first_in_all`; `a_click_on_a_tab_switches_mode`; `a_click_on_a_row_selects_it`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon panel::launcher` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS. Mutation: description always `None` → `all_mode_draws_tabs_two_line_rows_and_card` fails.
- [ ] **Step 5:** Commit `feat(launcher): the launcher's modes drawn as the command panel`.

### Task 16: the reduced panel for the variants without descriptions or actions

**Files:**
- Modify: `launcher/view/panel/launcher.rs` (+ tests), `launcher/view.rs`

**Interfaces:**
- Produces: the rules of the spec, in `sheet`: one mode → `tabs` empty; no card content → `card: None`; no description → `SheetRow::Item { description: None, .. }` drawn on one line (Task 14's drawer handles a one-line item).
- Variants: dmenu (`Mode::Script`), `--password` (`Field.masked`, no rows), script menus, clipboard history, notes' list if it is a launcher list, the window switcher (`--windows`), the calculator (`--calc`), emoji (`:`), the kill list (`Mode::Processes`: name, then `pid · memory` as description, the signal choices as card actions).

- [ ] **Step 1: Failing tests:** `dmenu_rows_are_one_line_and_have_no_card`; `password_draws_bullets_only` (the field shows `•••`, no row, the text absent from the `Boxed` snapshot); `the_switcher_has_no_tab_strip`; `clipboard_rows_are_one_line`; `the_kill_list_cards_its_signals`; `calc_alone_shows_its_answer`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; mutation: keep tabs with one mode → `the_switcher_has_no_tab_strip` fails.
- [ ] **Step 5:** Commit `feat(launcher): a reduced panel for menus without descriptions or actions`.

**Lot 5 notes (done 2026-12-01, branch `feat/menus-unify-lot5` `e786d07b..4550bb10`, run in parallel with Lots 2-3; reviewed once, fixes applied):**
- `Sheet` is wider than this plan's sketch so the Tools snapshots stay byte for byte: `Tile` struct, `Trail` a struct (letter, switch, chevron together), `CardAction{label, keys}`, `marks: &[u32]`, `hit_sheet -> Click`. `sheet(l, page)` builds only the visible slice.
- Staged behind `BoxLayout::panel` (true only for `tools_box`): no launcher mode reaches the panel in production until Lot 6 sizes the box.
- The card's picked action: →/← step a desktop entry's actions, Enter runs the picked one, a new selection drops it; footer `→ Actions`. The clipboard card wraps the copy (title `Clipboard`).
- Owner (2026-12-01): footer verbs per source kept (`⏎ Focus/Run/Copy/Search/Quit`); a command row says `command`, its path only in the card (no stat per row per frame). `Tint::Hue(Hue::Green)` stands for the plan's `Tint::Ok`.
- Moved to Lot 6 Task 17 (owner): collapse the blank tab row of one-mode panels; match marks for the visible page, computed at rank time and on scroll.

## - [x] Lot 6 : one drawing left, the box sized like the panel

### Task 17: the launcher's box sized at open; `rows` becomes a cap on results

**Files:**
- Modify: `launcher/view.rs` (`layout` retired for the launcher: every mode uses `tools_layout(output_columns, output_rows, panel_room(...))`), `launcher/host.rs` / `launcher/surface.rs` (the size asked at open), `launcher/config.rs` (`rows` doc: caps how many results are listed), `launcher/model.rs` (`fit`/`top` use the panel's rows).
- Modify: `docs/configuration.md`, `docs/decisions.md` (new entry "The launcher's box is the panel's; `rows` caps the results").

- [ ] **Step 1: Failing tests:** `the_launcher_box_is_the_panels_size` (same `BoxLayout` for `Mode::All` and `Mode::Tools` on a 200×60 output); `rows_caps_the_results_listed` (`rows = 3`, 10 matches → 3 rows listed); `a_small_output_still_fits` (80×24).
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; mutation: ignore `rows` → `rows_caps_the_results_listed` fails.
- [ ] **Step 5:** Commit `feat(launcher): one box size for every mode, rows caps the results`.

### Task 18: delete the list view

**Files:**
- Modify: `launcher/view.rs` (remove `layout`, `modes_row`, `input_row`, `help_text`, `clips_help`, `processes_help`, the list path of `render`, the preview pane drawing, `BOX_COLUMNS`/`PREVIEW_COLUMNS` if unused), `launcher/view/rows.rs` (keep only what `panel/launcher.rs` uses), `launcher/view/tests.rs` (list-view snapshots deleted; each deleted test names in the commit body the panel test that now covers its behaviour), `crates/alpheus-daemon/tests/size_ceiling.rs` (entries lowered or removed)
- Modify: `crates/alpheus-daemon/tests/guardrails.rs`: new test `the_launcher_box_has_one_drawing` (no `fn render` path in `launcher/view.rs` but the panel's; e.g. `view.rs` contains no `fn input_row`/`fn modes_row`, and `render` calls `panel::render_sheet` for every mode).

- [ ] **Step 1:** Write `the_launcher_box_has_one_drawing` → FAIL.
- [ ] **Step 2:** Delete; `nix develop -c cargo test -q -p alpheus-daemon` and clippy → PASS.
- [ ] **Step 3:** Commit `refactor(launcher): remove the list view, one drawing for the box`.

### Task 19: measure the launcher, retake its screenshot

**Files:**
- Modify: `docs/measurements.md` (the figures), `docs/features/launcher.md`, `docs/images/launcher.png` (retaken in the headless session on anonymised data, as the existing screenshot test helper does), `README.md` if it shows it.

- [ ] **Step 1:** On pc-simu, base `main` built in its own target dir, back to back: the memory suite's launcher-open test(s) (`--test memory -- --list | grep launcher`), three runs each; report PSS and anonymous deltas.
- [ ] **Step 2:** Any growth stated and justified in the commit body.
- [ ] **Step 3:** Commit `docs(launcher): the panel view measured, its screenshot retaken`.

**Lot 6 notes (done 2026-12-01, branch `feat/menus-unify-lot5` `0791af01..98311ad2`, merged as `1e74a2e2`; reviewed once, fixes applied):**
- Every launcher mode opens in the panel's box; `rows` caps the results; one-mode menus lose the tab row; match marks for the visible page only (`Launcher::row_marks`); the pane keeps at least one line on a tiny output. The box keeps the panel's height when `rows` caps the list (owner, 2026-12-01).
- The list view is deleted; Mod+Space's `/` Tools jump keeps a list (decision "Mod+Space never shows the panel") drawn in the panel's frame, `edge()` is Shapes for every launcher box (owner). Tool rows in All carry their Tools glyph as a tile (owner); a root tool with no category says `tool`.
- `the_launcher_box_has_one_drawing` lives in `tests/launcher_one_drawing.rs` (`guardrails.rs` at its ceiling). `view/tests.rs` 1919 → 1547 (still above the 1500 rule, only goes down); new `view/list_tests.rs`.
- Task 19: open PSS +1.0..1.4 MB against main (the box's shm buffers, about four times the pixels), open latency 1.6-2.2 ms against 1.0-1.1, nothing grows over 50 cycles. Missing runs moved to Task 22's pass. Screenshot `docs/images/launcher.png` retaken on harness fixtures.
- The merge resolution added `pid: None` to two fixtures and joined one comment in `view/tests.rs` to stay at 1547.

## - [x] Lot 7 : `alpheus-surface` goes, the docs follow

### Task 20: remove `alpheus-surface` and the surface-only paths

**Files:**
- Delete: `crates/alpheus-surface/` (and `center_control`'s leftovers kept only for it, if Task 4 left any)
- Modify: root `Cargo.toml` (workspace members), `flake.nix` (package and any `alpheus-surface` install/wrap), `crates/alpheus-center/src/app/mod.rs` and `app/diagnostics.rs` (the hidden-box paths: "The box is hidden behind a tool's terminal (the surface)", the surface's `system_unit_done` variant), `crates/alpheus/tests/memory.rs` (surface cases), guardrails/boundary tests naming the crate (a test whose subject disappears is deleted with the crate, named in the commit body; none is loosened), `AGENTS.md` and `docs/ARCHITECTURE.md` (crate list), `docs/tour.md` if it walks the surface.

- [ ] **Step 1:** `grep -rn 'alpheus-surface\|alpheus_surface' --exclude-dir=target .` lists every reference; each is removed or rewritten.
- [ ] **Step 2:** `nix develop -c cargo test -q --workspace`, clippy, then on pc-simu `nix build .#alpheus-demon .#alpheus .#alpheus-launch && nix flake check` → PASS.
- [ ] **Step 3:** Commit `refactor: remove alpheus-surface, the control center runs in a terminal only`.

### Task 21: decisions, changelog, feature pages, images

**Files:**
- Modify: `docs/decisions.md` — mark superseded (title kept, a first line `Superseded by "…" (2026-12-01).`): "The control center becomes its own layer-shell program", "The control center paints its ratatui buffer on a layer surface through the shared painter", "The control center is two programs: `alpheus` execs `alpheus-surface` when it has no TTY", "On the surface, Esc on Home closes the box; a held Esc never does", "A tool's terminal opened from the surface survives the box; a hidden box waits without a timer", "The surface's focus loss, the "Restarted" toast, a second tool and the frame colour are implementation choices". New entry "Deep tools run in one terminal window the daemon manages" (the spec's decisions and this plan's technical choices).
- Modify: `CHANGELOG.md` (Unreleased: launcher on the panel, managed window, `alpheus-surface` removed, `[commands] connections`, `--center`, default changes of `wifi_more`/`vpn_more`/`mixer`/`open_tab`, Tools menu entries removed), `docs/features/control-center.md`, `docs/features/README.md`, `docs/GLOSSARY.md` (managed window), `docs/images/control-center-surface.png` deleted and every link to it removed.

- [ ] **Step 1:** `grep -rn 'surface' docs/features/control-center.md docs/cli.md README.md docs/GLOSSARY.md` → each control-center-surface mention rewritten.
- [ ] **Step 2:** Commit `docs: the two families of menus, the surface decisions superseded`.

**Lot 7 progress (2026-12-01): Tasks 20 and 21 done and reviewed (`905222c9..c3615a0a`), Task 22 not started.**
- Removed with the crate: the ignored headless `center_surface.rs`/`center_memory.rs`, the surface guardrails and the hidden-box tests (subjects gone, named in `905222c9`'s body); `alpheus-paint::cells` and `config::font::bar_font` (test-only after the surface). New guardrail `the_control_center_starts_the_known_tools_only`. `crates/alpheus/tests/memory.rs` now starts `alpheus --managed 1-1` for Task 22; its base is `center_memory.rs` at `main`.
- Lot 4 had left three ignored headless tests stale; rewritten (`e6bdab1c`, `4c903253`). Headless suite on pc-simu: 349/350, the one red `displays_hooks::hotplug_applies_the_matching_profile_once` (a wake-up under load) passes 3/3 alone with `--exact`.
- `CHANGELOG.md` Unreleased describes Lot 6's end state: merge `feat/menus-unify-lot5` (Lot 6) into this branch before Task 22 and before ticking Lot 7.
- `nix build .#alpheus-demon` SIGABRTs in the sandbox (libdbus, no `/etc/machine-id`), pre-existing on `main` since `216fcc73`: owner's choice, a dedicated `/flow bug` session from `docs/superpowers/bugs/machine-id-abort.md` (in the main checkout, uncommitted), then this branch rebased onto the fix before the final review.

### Task 22: measure the daemon and the window

**Preparation (written 2026-12-01, before Lot 6's merge):**
- **Order:** merge `feat/menus-unify-lot5` (Lot 6, reviewed) into this branch, then `git rebase --rebase-merges main` (main now carries `ec844fa6`, the machine-id fix, so `nix build .#alpheus-demon` passes), update the SHAs the plan's notes cite, full test run, then Task 22.
- **Base:** `main` at `a0655b54` (the rebase base, so the deltas are this branch's only), built in its own remote worktree and target dir; head: this branch after the rebase.
- **One agent for the measurements only,** no code: budget ~1 h 30 and ~120k tokens, stated in its brief; it reports at the budget even if unfinished.
- **Pre-flight, read-only, before any run** (`ssh pc-simu`): `lslocks | grep alpheus` (who holds `/tmp/alpheus-memory.lock`), `pgrep -af 'fake-record|sleep [0-9]+|alpheus'`, `git -C ~/projets/alpheus worktree list`, `uptime`. A holder or a leftover not of this run is reported to the owner, never killed.
- **The lock:** `flock -o /tmp/alpheus-memory.lock nice -n 19 nix develop -c cargo test …`. Without `-o` the test's fakes (an orphan `sleep 600`) inherit the lock and keep it up to 10 min after each run (Lot 6 lost most of its time to it).
- **What to run, three times each, base then head back to back:**
  - the daemon resident: `--test memory -- --list | grep startup_tray` (e.g. `startup_tray::pss_under_budget_and_stable`, `startup_tray::startup_pss_per_source`), with `--release --include-ignored --exact`;
  - the control center: base `crates/alpheus-daemon/tests/center_memory.rs::center_surface_pss_open_walk_close` (the surface box, headless) and base `crates/alpheus/tests/memory.rs::the_control_center_stays_light_through_every_tab`; head `crates/alpheus/tests/memory.rs::the_control_center_stays_light_through_every_tab` (now `alpheus --managed 1-1`).
- **Task 19's leftovers, same pass:** `startup_tray::at_rest_no_wakeups_after_a_launcher_cycle` and the clipboard launcher test (`--list | grep clipboard_launcher`), three runs each base and head; and the third `--exact` rerun of `startup_tray::startup_pss_per_source` on head. Figures added to Lot 6's section of `docs/measurements.md`.
- **Stop rule:** the resident daemon grows → stop and report (spec). A total-PSS failure once → rerun alone three times with `--exact`.
- **After:** remote worktrees and temporary branches removed, `pgrep` shows nothing of the run; figures in `docs/measurements.md`.

- [ ] **Step 1:** On pc-simu, back to back against `main`: the daemon resident (the memory suite's startup tests), three runs each; `alpheus` in `foot` with `--managed` against the old `alpheus-surface` box (base build) — `crates/alpheus/tests/memory.rs` cases, adapted in Task 20 to measure the terminal version.
- [ ] **Step 2:** Expected: the resident daemon does not grow (a growth is a regression: stop and report). Write the figures in `docs/measurements.md`.
- [ ] **Step 3:** Commit `docs(measurements): the managed window against the surface box`. Then the final branch review (dedicated session) and the merge only on the owner's go.

**Lot 7 notes (done 2026-12-01):** Tasks 20-21 `905222c9..c3615a0a` (reviewed, fixes applied); `main` merged in as `da44ff1b` (the machine-id fix, so `nix build .#alpheus-demon` passes; a merge, not a rebase, by the owner's choice, so the SHAs above stay valid); Task 22 measured in `a09099b6` (base `a0655b54`, head `da44ff1b`, `pc-simu-vpn`), its test's token fixed in `f0bd28ec`.
- The resident daemon: +24 KB PSS at start, about +0.1 MB after warm-up (mostly the larger binary's pages), +8 to +12 KB anonymous, zero wake-ups at rest. Accepted by the owner (2026-12-01) as the managed window's price, against the spec's stop rule.
- The launcher open: +1.0 to 1.4 MB, the clipboard view on 50 entries +2.4 MB, all returned on close, nothing grows over 50 cycles. Accepted by the owner as the panel-sized box's transient price.
- The control center: `alpheus --managed` 3.5 MB PSS against 9.8 MB for the old surface box (`foot` not counted).
**Final review (2026-12-01, dedicated session):** one reviewer over `main...d9487e3a`, no critical finding; clippy, fmt and the workspace tests clean. Fixed with the owner's agreement (`c9050d41..1475339d`, reviewed once): a press within `GRACE` (1 s) of a start whose window is not yet listed opens no second window (it waits, or writes the door's tab); a running retired terminal is never released (the cap of four removed, each entry a live window); `alpheus --managed` without a terminal exits 1; the pid-less compositor case noted in `docs/decisions.md`. Accepted as best effort: a door's tab sent in the new window's first ~100 ms, before its socket is bound, is lost (logged). Its docs follow-up: `cfc5e915`.
- Next: the merge, only on the owner's go.
