# alpheus keyring prompt and pinentry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository, execution goes by batches (AGENTS.md "Token economy"): one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot, one final review of the branch.

**Goal:** Replace gcr's two dialogs (`gcr-prompter`, `pinentry-gnome3`) with `alpheus-keyring-prompt` and `alpheus-pinentry`, drawn with the polkit card moved into a shared library.

**Architecture:** A new library crate `alpheus-card` takes the polkit prompt's card, field, `Secret`, drawing, style and a generic layer-shell runtime (`Shell<D: Driver>`). `alpheus-polkit-prompt` becomes one driver of it; `alpheus-pinentry` (Assuan on stdin/stdout) and `alpheus-keyring-prompt` (gcr's prompter on the session bus through the `dbus` crate, plus the `sx-aes-1` secret exchange) are two more. Nothing is resident between prompts; one card is on screen across the three programs through a shared `flock`.

**Tech Stack:** Rust workspace, smithay-client-toolkit 0.21 + calloop, `alpheus-paint`, `dbus` 0.9 (libdbus, blocking, already in the workspace), new crypto crates under the measurement rule (Task 8).

**Spec:** `docs/superpowers/specs/2026-12-05-keyring-prompt-design.md` (read it first; this plan argues from it). Prior art (gitignored): `.superpowers/sdd/2026-12-05-keyring/prior-art-prompts.md` § 1.1 (gcr protocol), § 1.4 (Assuan), § 3 (pitfalls).

## Global Constraints

- Nothing resident between prompts; no periodic timer, no poll; a thread only while waiting for the card turn (Task 4), ending with the wait.
- Crypto crates only in `alpheus-keyring-prompt`; `alpheus-card`, `alpheus-polkit-prompt` and `alpheus-pinentry` never depend on them (guardrail, Task 12).
- Every new dependency: a written reason in the workspace `Cargo.toml` comment and in `docs/decisions.md`, and a measurement (binary size, PSS with a card up).
- A secret (typed text, DH private key, shared key, AES key, Assuan `D` payload) lives only in a `Secret` or a wiped fixed buffer; never a `String`, `Vec` that may grow, `Debug` or log.
- Log lines are fixed words (`log(&'static str)`), prefixed with the program's name; never a title, description, keyring name, key info, bus name, object path or caller.
- Time limit: a request not answered within **5 minutes** of its arrival is cancelled (gcr: `PromptReady("no", …)`; pinentry: the timeout `ERR`). `SETTIMEOUT` may shorten it, never lengthen it.
- gcr's `choice-label` is never shown; `choice-chosen` is returned `false`. `caller-window` is ignored. `password-strength` is returned `0` for an empty password, `1` otherwise.
- No application name on any card. No curses fallback. No passphrase cache: `allow-external-password-cache` accepted and ignored, `S PASSWORD_FROM_CACHE` never sent.
- Bus names `org.gnome.keyring.SystemPrompter` and `org.gnome.keyring.PrivatePrompter`, object `/org/gnome/keyring/Prompter`, interface `org.gnome.keyring.internal.Prompter`, callback interface `org.gnome.keyring.internal.Prompter.Callback`, errors `org.gnome.keyring.Prompter.InProgress` / `org.gnome.keyring.Prompter.Failed`.
- Pinentry cancel: `ERR 83886179 Operation cancelled`; timeout: `ERR 83886142 Timeout`.
- Never the user's session bus, keyring, gpg-agent, card or session in a test: private `dbus-daemon`, the disposable sway of `crates/alpheus-daemon/tests/common`, fake agents on pipes. All repository text in English.
- One logical change per commit; a move is its own commit; trailers as the session gives them.

## Review Focus

1. **A long or multi-line description** (gpg sends `%0A` line breaks and long key descriptions; gnome-keyring's descriptions name the keyring): it must wrap within the card's message rows and end with `…`, never overflow or push the field off the card. Test in Task 2 and Task 5.
2. **gpg-agent kills the pinentry or closes its stdin while a card is up** (its own `pinentry-timeout`, or a cancelled `ssh`): the card closes and the process exits at once, leaving nothing. Test in Task 6.
3. **The caller vanishes while its card is on screen, with another caller queued**: the card closes, the queued prompt shows next, no `PromptReady` is sent to the vanished name. Test in Task 10.
4. **A password with non-ASCII characters** (`é`, `ß`, a dead-key composition): it must reach gnome-keyring byte-exact through `sx-aes-1`. Tests in Task 8 (round trip) and Task 11 (typed through `wtype`).
5. **A second `BeginPrompting` from the same caller, or `PerformPrompt` from a caller that is not the active one**: answered with `InProgress`/queued per gcr, never two cards. Test in Task 9.

---

## Lot 1: the card library (Tasks 1–4)

### Task 1: Move the generic card modules into `alpheus-card`

A pure move: no behaviour, no rename beyond paths.

**Files:**
- Create: `crates/alpheus-card/Cargo.toml`, `crates/alpheus-card/src/lib.rs`
- Move (git mv, with their `tests.rs`): `crates/alpheus-polkit-prompt/src/{card,draw,field,secret,style}.rs` and `src/{card,draw,field,secret,style}/` → `crates/alpheus-card/src/`
- Modify: `Cargo.toml` (members, `alpheus-card = { path = "crates/alpheus-card" }`), `crates/alpheus-polkit-prompt/Cargo.toml`, `crates/alpheus-polkit-prompt/src/lib.rs`, every `use crate::{card,draw,field,secret,style}` in the polkit prompt, `flake.nix` (`tests` of `alpheus-polkit` gains `"alpheus-card"`), `crates/alpheus-daemon/tests/guardrails_polkit.rs` (`polkit_files()` also scans `alpheus-card`; the `>= 8` file floor per crate is adjusted to each crate's real count, never loosened as a rule).

**Interfaces:**
- Produces: `alpheus_card::{card, draw, field, secret, style}` with today's public items unchanged. `secret::CAPACITY` becomes the literal `510` with a comment naming polkit's helper `fgets` as its origin (the polkit prompt keeps `helper_protocol::MAX_RESPONSE` and a test asserts `MAX_RESPONSE == alpheus_card::secret::CAPACITY`).

- [ ] **Step 1:** Add the test `capacity_matches_the_helper` in `crates/alpheus-polkit-prompt/src/helper_protocol/tests.rs`: `assert_eq!(MAX_RESPONSE, alpheus_card::secret::CAPACITY);`
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-polkit-prompt capacity_matches` → FAIL (no crate `alpheus_card`).
- [ ] **Step 3:** Create the crate, `git mv` the modules, fix the paths. `alpheus-card` depends on `alpheus-common`, `alpheus-paint`, `libc`, `unicode-width`, and what the moved modules use (no more).
- [ ] **Step 4:** Run `nix develop -c cargo test -q -p alpheus-card -p alpheus-polkit-prompt` and `nix develop -c cargo test -q -p alpheus-daemon --test guardrails_polkit` → PASS; `cargo clippy --workspace --all-targets -- -D warnings` clean.
- [ ] **Step 5:** Commit `refactor(card): move the polkit card's generic modules into alpheus-card` (stage by name, read `git diff --cached --stat`: renames only plus the manifests).

### Task 2: Card kinds, caller labels and the new-password field

**Files:**
- Modify: `crates/alpheus-card/src/card.rs`, `crates/alpheus-card/src/field.rs`, their `tests.rs`; `crates/alpheus-polkit-prompt/src/app.rs` (builds the new `View`).

**Interfaces:**
- Produces in `card`:
  ```rust
  pub enum Body<'a> { Field(FieldView<'a>), Confirm }
  pub struct View<'a> {
      pub title: &'a str, pub message: &'a str,
      pub users: &'a [String], pub chosen: usize,   // empty slice: no users row
      pub notice: Option<&'a Notice>, pub body: Body<'a>, pub keys: &'a str,
  }
  pub fn rows(view: &View, columns: u16) -> Vec<Vec<Span>>;   // same name, new View
  ```
  The polkit constants `TITLE` and `KEYS`/`KEYS_TAB` move to `alpheus-polkit-prompt` (`src/labels.rs`); the polkit card's rows stay byte-identical.
- Produces in `field`:
  ```rust
  pub enum Stage { Single, NewFirst, NewRepeat }
  impl Field {
      pub fn ask_new(&mut self, prompt: String, repeat_prompt: String);   // two entries
      pub fn stage(&self) -> Stage;
  }
  pub enum Action { None, Redraw, Submit, Cancel, NextUser, Mismatch }
  ```
  In `NewFirst`, Enter keeps the first entry in a second `Secret` and moves to `NewRepeat`; in `NewRepeat`, Enter returns `Submit` when both match, otherwise wipes both, returns `Mismatch` and goes back to `NewFirst`. `secret()` returns the confirmed entry. Esc is `Cancel` in every stage. In `Confirm` cards the shell maps Enter to `Submit` and Esc to `Cancel` without a field.

- [ ] **Step 1: Write the failing tests** in `card/tests.rs` and `field/tests.rs`:
  - `polkit_rows_are_unchanged`: today's polkit view built through the new `View` with the polkit title/keys gives exactly the rows the current snapshot tests expect (reuse their expected rows).
  - `no_users_row_when_empty`: `users: &[]` → rows are title, message rows, notice, field, keys (one fewer row than with one user).
  - `confirm_has_no_field_row`: `Body::Confirm` → no row contains `CURSOR`.
  - `long_description_wraps_and_ends_with_ellipsis`: a 400-char message with two `\n` gives exactly `MESSAGE_ROWS` message rows, the last ending in `…`, every row ≤ `COLUMNS - 2` columns.
  - `new_password_mismatch_resets`: `ask_new`, type `ab`, Enter → `Redraw` and `stage() == NewRepeat`; type `ac`, Enter → `Mismatch`, `stage() == NewFirst`, `secret()` empty.
  - `new_password_match_submits`: `ab`, Enter, `ab`, Enter → `Submit`, `secret() == b"ab"`.
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-card` → the new tests FAIL to compile.
- [ ] **Step 3:** Implement. The second `Secret` is a `Box<Secret>` like the first; both wiped on `reset` and `Drop`.
- [ ] **Step 4:** Run `nix develop -c cargo test -q -p alpheus-card -p alpheus-polkit-prompt` → PASS; `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test polkit_prompt_headless -- --include-ignored` → PASS unchanged.
- [ ] **Step 5:** Commit `feat(card): confirmation cards, caller labels and a new-password field`.

### Task 3: The generic layer-shell runtime `Shell<D: Driver>`

The Wayland half of `alpheus-polkit-prompt/src/app.rs` (registry, outputs, seats, shm, layers, scrims, card surface, keyboard, scale, draw) moves into `alpheus-card/src/shell.rs`; the polkit half (request, users, conversation, helper) stays and implements `Driver`.

**Files:**
- Create: `crates/alpheus-card/src/shell.rs`, `crates/alpheus-card/src/shell/tests.rs`, `crates/alpheus-card/src/log.rs`
- Modify: `crates/alpheus-polkit-prompt/src/app.rs` (shrinks to the driver), `crates/alpheus-polkit-prompt/src/log.rs` (calls `alpheus_card::log::set_program("alpheus-polkit-prompt")`).

**Interfaces:**
- Produces:
  ```rust
  pub trait Driver: 'static {
      /// What the card shows now; called on every redraw.
      fn view(&self, field: &Field) -> OwnedView;          // OwnedView: title, message, users, chosen, body kind, keys as owned Strings
      /// A key's meaning, already decoded by the field; returns what the shell does next.
      fn action(&mut self, action: Action, field: &mut Field) -> Next;
  }
  pub enum Next { Stay, Redraw, Hide, Exit(i32) }
  pub struct Shell<D: Driver> { pub driver: D, pub field: Field, /* private Wayland state */ }
  impl<D: Driver> Shell<D> {
      pub fn show(&mut self);      // maps scrims on every output + the card, exclusive keyboard
      pub fn hide(&mut self);      // unmaps them, keeps the Wayland connection
      pub fn redraw(&mut self);
      pub fn exit(&mut self, code: i32);
      pub fn shown(&self) -> bool;
  }
  pub enum Unavailable { NoDisplay, MissingGlobal }
  pub fn connect<D: Driver>(driver: D, namespace: &'static str) -> Result<(EventLoop<'static, Shell<D>>, Shell<D>), Unavailable>;
  pub fn run<D: Driver>(event_loop: EventLoop<'static, Shell<D>>, shell: Shell<D>) -> i32;  // dispatches until exit
  ```
  Drivers register their own calloop sources on `event_loop.handle()`; callbacks get `&mut Shell<D>` and reach `shell.driver` and `shell.field`. Whether `Shell` is generic through sctk's `delegate_*!(@<D: Driver> Shell<D>)` or holds `Box<dyn Driver>` is the implementer's call; the signatures above are what the three programs use.
- `alpheus_card::log::{set_program(&'static str), log(&'static str), install_panic_hook()}`: same output format as today's polkit `log`, program name from `set_program`.

- [ ] **Step 1: Write the failing tests** in `shell/tests.rs` (pure parts only): `key_of` moves here and keeps its tests; `next_of_action` maps `Action::Cancel` on a `Confirm` card and `Enter` on a `Confirm` card per Task 2. A test in `crates/alpheus-card/src/log.rs`'s tests: `log_uses_the_program_name` (captured through a writer parameter on an inner `log_to(w, word)`).
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-card` → FAIL to compile.
- [ ] **Step 3:** Move and adapt. The polkit driver maps the card at start (`show()` before `run`), as today. The calloop loop keeps "nothing else wakes it".
- [ ] **Step 4:** Run `nix develop -c cargo test -q -p alpheus-card -p alpheus-polkit-prompt`, then `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test polkit_prompt_headless -- --include-ignored` and `--test polkit_private_bus -- --include-ignored` → PASS unchanged. `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test polkit_memory -- --include-ignored --test-threads=1` → PASS (bounds untouched).
- [ ] **Step 5:** Commit `refactor(card): a generic layer-shell runtime the polkit prompt drives`.

### Task 4: One card on screen across alpheus

**Files:**
- Create: `crates/alpheus-card/src/turn.rs`, `crates/alpheus-card/src/turn/tests.rs`
- Modify: `crates/alpheus-polkit-prompt/src/app.rs` (takes its turn before `show()`), `docs/decisions.md` (the shared lock and why).

**Interfaces:**
- Produces:
  ```rust
  pub const LOCK_FILE: &str = "alpheus-card.lock";            // under $XDG_RUNTIME_DIR
  pub struct Turn { /* OwnedFd holding LOCK_EX; drop releases */ }
  pub enum Ask { Now(Turn), Later(calloop::channel::Channel<Turn>) }
  pub fn ask_turn(runtime_dir: &Path) -> std::io::Result<Ask>;
  ```
  `ask_turn` opens (creating, mode 0600) the lock file and tries `flock(LOCK_EX | LOCK_NB)`. Free → `Now`. Busy → one thread that blocks in `flock(LOCK_EX)`, sends the `Turn` and ends; if the receiver is gone, the `Turn` is dropped and released at once. No thread when the lock is free.

- [ ] **Step 1: Write the failing tests** in `turn/tests.rs` (temp dir as runtime dir):
  - `free_lock_is_now`: first `ask_turn` → `Ask::Now`.
  - `busy_lock_is_later_then_arrives`: hold a `Turn`; second `ask_turn` → `Ask::Later(ch)`; drop the first; `ch` delivers within 1 s.
  - `abandoned_wait_releases`: hold a `Turn`; `Later(ch)`; drop `ch`; drop the first; a third `ask_turn` within 1 s → `Now`.
  - `lock_file_is_private`: mode of the file `& 0o077 == 0`.
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-card turn` → FAIL.
- [ ] **Step 3:** Implement; the polkit prompt inserts `Later`'s channel into its loop and calls `show()` when the turn arrives.
- [ ] **Step 4:** Run the crate tests and `polkit_prompt_headless` → PASS. Add `two_prompts_never_show_together` to `crates/alpheus-daemon/tests/polkit_prompt_headless.rs`: start two polkit prompts on the disposable sway; the screenshot (`Ppm`) shows one card; answer it (wtype Esc); the second card then shows. Run → PASS. `polkit_memory` → PASS (no thread at rest).
- [ ] **Step 5:** Commit `feat(card): one card on screen at a time across alpheus's prompts`.

## Lot 2: alpheus-pinentry (Tasks 5–7)

### Task 5: The Assuan session, pure

**Files:**
- Create: `crates/alpheus-pinentry/Cargo.toml`, `src/lib.rs`, `src/assuan.rs`, `src/assuan/tests.rs`, `src/session.rs`, `src/session/tests.rs`
- Modify: `Cargo.toml` (member), `flake.nix` (package `alpheus-pinentry`, `tests = [ "alpheus-pinentry" "alpheus-card" ]`, buildInputs `libxkbcommon`).

**Interfaces:**
- Produces in `assuan`:
  ```rust
  pub const MAX_LINE: usize = 1000;                       // Assuan's line limit
  pub fn unescape(arg: &str) -> String;                   // %XX → byte, for SETDESC & co (not secrets)
  pub fn escape_into(secret: &[u8], out: &mut Secret) -> bool;   // percent-encodes %, CR, LF; false if it does not fit
  pub enum Line<'a> { Command { name: &'a str, arg: &'a str }, TooLong }
  pub fn parse(line: &str) -> Line<'_>;
  ```
- Produces in `session`:
  ```rust
  pub struct Texts { pub title: String, pub desc: String, pub prompt: String, pub error: Option<String>,
                     pub ok: Option<String>, pub cancel: Option<String>, pub notok: Option<String>,
                     pub repeat: Option<String>, pub repeat_error: Option<String> }
  pub enum CardAsk { Pin, Confirm { one_button: bool } }
  pub enum Step { Reply(&'static str), Info(String), Card(CardAsk), Bye }  // Reply: "OK" or a fixed ERR line
  pub struct Session { pub texts: Texts, pub timeout: Option<Duration> }
  impl Session {
      pub fn greeting() -> &'static str;                  // "OK Pleased to meet you"
      pub fn line(&mut self, line: &str) -> Step;
  }
  ```
  `GETINFO flavor|version|pid` → `Info` (`D alpheus`, `D <crate version>`, `D <pid>`) followed by `OK`. `SETTIMEOUT n` with `n > 0` sets `timeout = min(n s, 5 min)`. `SETERROR` stays until the next `GETPIN` answer. `MESSAGE` → `Card(CardAsk::Confirm { one_button: true })`. Unknown command → the Assuan unknown-command error exactly as pinentry 1.3 prints it (check its source; `ERR 536871187 Unknown IPC command` expected). `OPTION`, `SETKEYINFO`, `SETQUALITYBAR`, `SETGENPIN`, `RESET`, `NOP` → `OK`.

- [ ] **Step 1: Write the failing tests:**
  - `assuan/tests.rs`: `unescape("a%0Ab%25") == "a\nb%"`; `escape_round_trip` (bytes `é%\n\r` escaped then unescaped equal); `escape_refuses_overflow`; `parse("SETDESC Hello%20you")` gives name `SETDESC`, arg `Hello%20you`; a 1001-byte line → `TooLong`.
  - `session/tests.rs`: `setdesc_then_getpin_asks_a_pin`; `confirm_one_button`; `message_is_one_button`; `settimeout_is_capped_at_five_minutes` (`SETTIMEOUT 900` → `timeout == Some(300 s)`); `unknown_command_errs`; `allow_external_password_cache_is_ignored` (`OPTION allow-external-password-cache` → `OK`, and no later step ever produces `S PASSWORD_FROM_CACHE`); `getinfo_flavor`; `multiline_desc_keeps_newlines` (`SETDESC a%0Ab` → `texts.desc == "a\nb"`).
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-pinentry` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS.
- [ ] **Step 5:** Commit `feat(pinentry): the Assuan session of alpheus-pinentry`.

### Task 6: The pinentry program

**Files:**
- Create: `crates/alpheus-pinentry/src/main.rs`, `src/app.rs`, `src/app/tests.rs`, `src/log.rs`
- Create: `crates/alpheus-card/src/harden.rs` (+ tests)
- Test: `crates/alpheus-daemon/tests/pinentry_headless.rs`, `crates/alpheus-daemon/tests/common/pinentry.rs` (a fake gpg-agent on pipes)

**Interfaces:**
- Consumes: `Session`, `Step`, `CardAsk` (Task 5); `Shell`, `Driver`, `Next`, `connect`, `run` (Task 3); `ask_turn` (Task 4); `Field::ask`, `Field::ask_new`, `Body::Confirm` (Task 2).
- Produces: `alpheus_card::harden::harden()` (sets `PR_SET_DUMPABLE` 0 and `RLIMIT_CORE` 0; best effort, logs one fixed word on refusal). Program behaviour: stdin is a calloop source; the Wayland connection is made at the first `Card` step (no display → the step answers `ERR 83886179 Operation cancelled` at once and the program keeps serving lines); one card per run, updated on retries (`SETERROR` + `GETPIN` while shown → notice, field reset, no remap); a deadline (calloop `Timer` armed when a card is requested, removed when answered) answers `ERR 83886142 Timeout`; stdin EOF or `BYE` → exit 0 at once, card or not. `GETPIN` answers `D <escaped pin>` then `OK`, the escaped bytes built in a `Secret`; `SETREPEAT` uses `ask_new` and adds `S PIN_REPEATED` before `D`.

- [ ] **Step 1: Write the failing tests:**
  - `harden` unit test: after `harden()`, `prctl(PR_GET_DUMPABLE) == 0` and `getrlimit(RLIMIT_CORE)` is `(0, 0)` (run in a forked child so the test process stays dumpable).
  - `app/tests.rs`: `no_display_cancels_at_once` (driver with `WAYLAND_DISPLAY` pointing nowhere: `GETPIN` → `ERR 83886179 Operation cancelled` within 1 s).
  - `pinentry_headless.rs` (`#[ignore]`, disposable sway, fake agent writes lines and reads replies):
    - `getpin_answers_what_was_typed`: `SETDESC Card%0Aserial`, `GETPIN`, wtype `12é4` + Return → `D 12é4` (escaped form) then `OK`.
    - `retry_keeps_one_card`: `GETPIN`, type a PIN, Return; `SETERROR Bad PIN`, `GETPIN` → the same layer surface (sway's `get_tree` shows one `alpheus-pinentry` layer, never two); screenshot shows the error tone.
    - `repeat_mismatch_then_match`: `SETREPEAT`, `GETPIN`, `ab`⏎`ac`⏎ (mismatch notice), `ab`⏎`ab`⏎ → `S PIN_REPEATED`, `D ab`, `OK`.
    - `confirm_and_cancel`: `CONFIRM` + Return → `OK`; `CONFIRM` + Escape → `ERR 83886179 Operation cancelled`.
    - `stdin_closed_exits_with_the_card_up`: `GETPIN`, then the fake agent closes the pipe → the process exits within 1 s; `pgrep` of its PID finds nothing.
    - `timeout_cancels`: `SETTIMEOUT 2`, `GETPIN`, no key → `ERR 83886142 Timeout` within 4 s.
    - `long_description_stays_on_the_card`: a 600-char `SETDESC` with `%0A`s → the card's height equals a short-description card's height.
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-card harden -p alpheus-pinentry` and `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test pinentry_headless -- --include-ignored` → FAIL.
- [ ] **Step 3:** Implement. `harden()` is the first call of `main`, before reading stdin.
- [ ] **Step 4:** Run the same commands → PASS. Check with `pgrep -u $USER alpheus-pinentry` that nothing of the tests remains.
- [ ] **Step 5:** Commit `feat(pinentry): alpheus-pinentry draws gpg-agent's PIN card` (harden may be its own commit `feat(card): harden the card programs against dumps`).

### Task 7: Pinentry memory and guardrails

**Files:**
- Create: `crates/alpheus-daemon/tests/guardrails_keyring.rs` (pinentry part now; Task 12 adds the keyring prompt), `crates/alpheus-daemon/tests/pinentry_memory.rs`

- [ ] **Step 1: Write the failing tests:**
  - `guardrails_keyring.rs`, scanning `alpheus-pinentry/src` and `alpheus-card/src` with `support/code.rs`: `logs_are_fixed_words` (every `log(` call takes a string literal); `pin_never_in_a_string` (no `String` or `format!` in the functions that build the `D` line: the escape writes into a `Secret`); `no_cache_status` (the text `PASSWORD_FROM_CACHE` appears nowhere in production code).
  - `pinentry_memory.rs` (`#[ignore]`, release, disposable sway): with a card up, PSS and peak RSS recorded (bounds: PSS < 6 MB, peak RSS < 10 MB, refined after the first measurement to the polkit card's figures + 1 MB); after `BYE`, the process is gone.
- [ ] **Step 2:** Run them → FAIL (files missing) then make the scanners point at the right files.
- [ ] **Step 3:** Fix any finding in the code, never the test.
- [ ] **Step 4:** Run `nix develop -c cargo test -q -p alpheus-daemon --test guardrails_keyring` and `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test pinentry_memory -- --include-ignored --test-threads=1` → PASS.
- [ ] **Step 5:** Commit `test(pinentry): guardrails and memory of alpheus-pinentry`.

## Lot 3: alpheus-keyring-prompt (Tasks 8–11)

### Task 8: The `sx-aes-1` secret exchange

**Files:**
- Create: `crates/alpheus-keyring-prompt/Cargo.toml`, `src/lib.rs`, `src/exchange.rs`, `src/exchange/tests.rs`
- Modify: `Cargo.toml` (member, the crypto crates with their reason comments), `docs/decisions.md` (the crates, why, their measured cost).

**Interfaces:**
- Produces:
  ```rust
  pub struct Exchange { /* DH private key in a wiped buffer, peer key, derived AES key */ }
  impl Exchange {
      pub fn new() -> Exchange;                              // fresh DH key pair
      pub fn begin(&self) -> String;                         // "[sx-aes-1]\npublic=<base64>\n"
      pub fn receive(&mut self, peer: &str) -> bool;         // reads the peer's public key, derives the key; false on a bad string
      pub fn send(&self, secret: &[u8]) -> Option<String>;   // "[sx-aes-1]\npublic=..\nsecret=<b64>\niv=<b64>\n"
      pub fn open(&self, exchange: &str, out: &mut Secret) -> bool;  // the client side, for tests and fakes
  }
  ```
  Byte compatibility with gcr is the requirement: match oo7's `server/src/gnome/secret_exchange.rs` (0.7.3) and gcr's `gcr-secret-exchange.c` exactly: the RFC 2409 1536-bit MODP prime, generator 2, public key as big-endian bytes, the shared secret's byte length and leading-zero handling, HKDF-SHA256 with no salt and no info to 16 bytes, AES-128-CBC, PKCS#7, 16-byte random IV, key-file layout and base64 alphabet. Crate set (e.g. `crypto-bigint`, `sha2`, `hkdf`, `aes`, `cbc`, `getrandom`, or a hand-written base64/HKDF over `sha2`) is the implementer's call under the measurement rule: record the stripped binary size with and without each crate in the commit body.

- [ ] **Step 1: Write the failing tests** in `exchange/tests.rs`:
  - `round_trip`: prompter `Exchange` and a client `Exchange` swap `begin()`/`receive`; `send(b"p\xc3\xa9ss")` then client `open` → `b"p\xc3\xa9ss"`.
  - `wrong_key_fails`: a third party's `open` returns false.
  - `bad_strings_refused`: missing `[sx-aes-1]`, bad base64, a public key of the wrong length → `receive` false.
  - `reference_vector`: fixed private keys and IV (through a `#[cfg(test)]` constructor) produce the exact `secret=` string recorded from an independent implementation; the commands that produced it (Python `cryptography` or `openssl`) are in a comment.
  - `keys_are_wiped_on_drop`: the private key buffer type is the wiped one (a test on the buffer type's `Drop`, as `secret.rs` tests do).
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-keyring-prompt exchange` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS; `cargo tree -p alpheus-polkit-prompt -p alpheus-pinentry` lists none of the new crates.
- [ ] **Step 5:** Commit `feat(keyring): the sx-aes-1 secret exchange of gcr's prompter`.

### Task 9: The prompter's state, pure

**Files:**
- Create: `crates/alpheus-keyring-prompt/src/prompter.rs`, `src/prompter/tests.rs`, `src/props.rs`, `src/props/tests.rs`

**Interfaces:**
- Produces in `props`:
  ```rust
  pub struct Props { pub title: Option<String>, pub message: Option<String>, pub description: Option<String>,
                     pub warning: Option<String>, pub password_new: bool,
                     pub continue_label: Option<String>, pub cancel_label: Option<String> }
  impl Props { pub fn merge(&mut self, changed: &[(String, Variant)]); }   // unknown keys and choice-*/caller-window ignored
  pub fn reply_props(password_strength: Option<i32>) -> Vec<(String, Variant)>;  // always choice-chosen=false; strength when a password was asked
  ```
  (`Variant` is the `dbus` crate's `arg::Variant<Box<dyn RefArg>>` or a small local enum the bus layer converts; implementer's call.)
- Produces in `prompter`:
  ```rust
  pub struct Caller { pub name: String, pub path: String }     // bus unique name + callback object path
  pub enum Kind { Password, Confirm }
  pub enum In { Begin(Caller), Perform { caller: Caller, kind: Kind, changed: Vec<(String, Variant)>, exchange: String },
                Stop(Caller), Vanished(String), Answered(Answer), TimedOut }
  pub enum Answer { Password, Confirmed, Cancelled }   // the typed bytes stay in the shell's Field
  pub enum Out { Ready { to: Caller, reply: &'static str /* "", "yes", "no" */, props: Vec<(String, Variant)>, exchange: String },
                 Done(Caller), Error { to: Caller, name: &'static str }, ShowCard, UpdateCard, HideCard, ArmDeadline, DisarmDeadline, Idle }
  pub struct Prompter { /* active caller, FIFO of waiting callers, Props, Exchange */ }
  impl Prompter { pub fn new() -> Prompter; pub fn step(&mut self, input: In, secret: Option<&[u8]>) -> Vec<Out>; }
  ```
  Flow per prior-art § 1.1: `Begin` of the idle prompter → `Ready("", props, exchange.begin())`; `Begin` while another caller is active → queued; same caller twice → `Error InProgress`; `Perform` from the active caller → `ShowCard` (first) or `UpdateCard` (retry, warning set) + `ArmDeadline`; `Answered(Password)` → `Ready("yes", reply_props(Some(1 or 0)), exchange.send(secret))` + `DisarmDeadline`; `Answered(Cancelled)` or `TimedOut` → `Ready("no", …)`; `Stop` → `HideCard`, `Done`, then the next queued caller's `Ready("")`; `Vanished` of the active caller → `HideCard`, no message to it, next caller; of a queued caller → dropped; nothing active and queue empty → `Idle`. `Perform` from a non-active caller → `Error InProgress`.

- [ ] **Step 1: Write the failing tests** (`prompter/tests.rs`, `props/tests.rs`):
  - `unlock_flow`: Begin → Ready(""); Perform(Password) → ShowCard, ArmDeadline; Answered(Password, "pw") → Ready("yes") whose exchange opens to "pw" on a client `Exchange`; Stop → HideCard, Done, Idle.
  - `wrong_then_right_keeps_one_card`: second Perform with `warning` → UpdateCard (never a second ShowCard).
  - `cancel_replies_no`; `timeout_replies_no`.
  - `second_caller_waits`: A Begin, B Begin (no output to B), A Stop → Done(A) then Ready("", to B).
  - `same_caller_begin_twice_is_in_progress`; `perform_from_non_active_is_in_progress`.
  - `active_vanishes_next_shows`: A active with a card, B queued; Vanished(A) → HideCard, Ready("", to B), no Out addressed to A.
  - `queued_vanishes_is_dropped`.
  - `choice_never_shown_and_false`: props with `choice-label` → `Props` has no field for it; reply props contain `choice-chosen=false`.
  - `strength_zero_for_empty`.
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-keyring-prompt prompter props` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS.
- [ ] **Step 5:** Commit `feat(keyring): the state of gcr's prompter, without bus or card`.

### Task 10: The prompter on the session bus

**Files:**
- Create: `crates/alpheus-keyring-prompt/src/bus.rs`, `src/bus/tests.rs`
- Test: `crates/alpheus-keyring-prompt/tests/private_bus.rs` (`#[ignore]`, a private `dbus-daemon --session --nofork --print-address`, killed by PID)

**Interfaces:**
- Consumes: `Prompter`, `In`, `Out` (Task 9).
- Produces:
  ```rust
  pub struct Bus { /* dbus::channel::Channel, owned names, match on NameOwnerChanged */ }
  impl Bus {
      pub fn connect(address: Option<&str>) -> Result<Bus, ()>;  // None: the session bus; requests both names, DO_NOT_QUEUE | REPLACE_EXISTING
      pub fn fd(&self) -> RawFd;                                  // for a calloop Generic source
      pub fn read(&mut self) -> Vec<In>;                          // non-blocking: drains and decodes; replies to Introspect/Peer itself
      pub fn write(&mut self, out: &[Out]);                       // method returns, PromptReady/PromptDone calls with NO_AUTO_START, errors
  }
  ```
  A name already owned that refuses replacement → `connect` fails and the program exits with a fixed log word. Calls to a caller's callback are sent without waiting for their reply (the reply is read and discarded).

- [ ] **Step 1: Write the failing tests** in `tests/private_bus.rs`, a fake gcr client written with the `dbus` crate exporting `org.gnome.keyring.internal.Prompter.Callback` and the card replaced by feeding `In::Answered` from the test (the test drives `Bus` + `Prompter` in-process in a thread):
  - `owns_both_names`; `begin_gets_prompt_ready_with_a_public_key`;
  - `unlock_with_password_reaches_the_client` (client opens the exchange to the scripted password `pässwd`);
  - `wrong_then_right`; `cancel_gives_no`; `stop_gives_prompt_done`;
  - `caller_vanishing_drops_its_prompt`: client A with a card disconnects, client B queued → B gets `PromptReady("")`, and the bus layer sent nothing to A after its disconnect;
  - `second_client_waits`.
- [ ] **Step 2:** Run `nice -n 19 nix develop -c cargo test -q -p alpheus-keyring-prompt --test private_bus -- --include-ignored` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS; `pgrep -u $USER dbus-daemon` shows only the processes that were there before.
- [ ] **Step 5:** Commit `feat(keyring): gcr's prompter interface on the session bus`.

### Task 11: The keyring prompt program

**Files:**
- Create: `crates/alpheus-keyring-prompt/src/main.rs`, `src/app.rs`, `src/app/tests.rs`, `src/log.rs`, `crates/alpheus-keyring-prompt/org.gnome.keyring.SystemPrompter.service.in`, `org.gnome.keyring.PrivatePrompter.service.in`
- Modify: `flake.nix` (package `alpheus-keyring-prompt`: buildInputs `dbus libxkbcommon`, postInstall installs both service files into `$out/share/dbus-1/services` with `Exec=$out/bin/alpheus-keyring-prompt`)
- Test: `crates/alpheus-daemon/tests/keyring_prompt_headless.rs`

**Interfaces:**
- Consumes: `Bus` (Task 10), `Prompter` (Task 9), `Shell`/`Driver` (Task 3), `ask_turn` (Task 4), `harden` (Task 6), `Field::ask_new`, `Body::Confirm` (Task 2).
- Produces: the program. `harden()` first; `Bus::connect(None)`; the bus fd is a calloop source; the Wayland connection is made at the first `ShowCard` (no display → `Answered(Cancelled)`); `ShowCard` asks the turn then `show()`; `HideCard` → `hide()` and drops the `Turn`; `ArmDeadline` → a calloop `Timer` 5 minutes from the `Perform`'s arrival → `In::TimedOut`; `Idle` → a one-shot calloop `Timer` of the idle delay (implementer's value, a few seconds; cancelled by the next `Begin`) → exit 0. Card texts: `message` as title (fallback "Unlock"), `description` as message, `warning` as the notice, `continue-label`/`cancel-label` in the keys row.

- [ ] **Step 1: Write the failing tests** in `keyring_prompt_headless.rs` (`#[ignore]`, disposable sway + private bus; the fake gcr client from Task 10 moved to `crates/alpheus-daemon/tests/common/gcr_client.rs`; the prompt binary started by the test with `DBUS_SESSION_BUS_ADDRESS` of the private bus):
  - `unlock_card_answers_the_typed_password`: Perform(Password, message "Unlock", description "Keyring Default") → screenshot shows a card; wtype `pässwd` + Return → the client opens `pässwd`.
  - `new_password_card_asks_twice`: `password-new` true → two entries, mismatch notice, then match.
  - `confirm_card`: type `confirm`, Return → `yes`; Escape → `no`.
  - `idle_exit`: after `StopPrompting` and the idle delay + 1 s, the process is gone.
  - `card_hidden_while_locked`: a test locker (a minimal `ext-session-lock` client in `tests/common`, or `swaylock` if in the dev shell) locks sway; Perform → the card gets no keyboard focus (wtype text does not reach it; the client gets nothing); unlock → the card shows and takes the password.
  - `five_minute_limit` with the limit overridable only in test builds (`#[cfg(test)]`-free: an env var read only when `ALPHEUS_TEST_KEYRING_LIMIT_MS` is set and the binary is a debug build) → `no` after the limit.
  - `polkit_and_keyring_never_together`: a polkit prompt up, a keyring Perform → one card on screen; Esc on the first, the keyring card shows.
- [ ] **Step 2:** Run `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test keyring_prompt_headless -- --include-ignored` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS; `nix build .#alpheus-keyring-prompt .#alpheus-pinentry .#alpheus-polkit` → both service files present with store paths; `pgrep` check.
- [ ] **Step 5:** Commit `feat(keyring): alpheus-keyring-prompt, gcr's prompter drawn with the alpheus card`.

## Lot 4: guardrails, measurement and documents (Tasks 12–15)

### Task 12: Keyring guardrails and memory

**Files:**
- Modify: `crates/alpheus-daemon/tests/guardrails_keyring.rs`
- Create: `crates/alpheus-daemon/tests/keyring_memory.rs`

- [ ] **Step 1: Write the failing tests:**
  - guardrails: `keyring_logs_are_fixed_words`; `no_secret_in_a_string` (exchange and app code: the typed bytes and keys never pass through `String`, `format!`, `to_string`); `crypto_stays_in_the_keyring_prompt`: the `[dependencies]` of `alpheus-card`, `alpheus-polkit-prompt` and `alpheus-pinentry` manifests name none of the crypto crates listed in `alpheus-keyring-prompt`'s manifest.
  - `keyring_memory.rs` (`#[ignore]`, release, private bus + disposable sway): with a card up, PSS and peak RSS recorded (bounds as Task 7, refined after measurement); after Stop and the idle delay, the process is gone; at idle before exit, 0 CPU ticks over the delay.
- [ ] **Step 2–4:** Run, fix the code if a scanner finds something, run → PASS (commands as in Task 7 with the new test names).
- [ ] **Step 5:** Commit `test(keyring): guardrails and memory of alpheus-keyring-prompt`.

### Task 13: Measurement on the X230t, against gcr

Owner's authorisation (2026-12-05): a disposable session on the X230t (`mae@192.168.1.20`, binaries built on pc-simu, `[[x230t-machine-patate]]`), never the owner's session, keyring or keys.

**Files:**
- Create: `scripts/measure/keyring-x230t.sh` (or under `tests/`, as the polkit comparison did; reuse its layout)
- Modify: `docs/measurements.md` (section "The keyring prompt and pinentry")

- [ ] **Step 1:** Before running anything, check on the X230t that no earlier run of ours remains (`pgrep -u mae -f` on the script's own markers only; never a pattern kill) and that the build lock on pc-simu is free (`flock -o`, as `[[anticiper-mesures-pc-simu]]`).
- [ ] **Step 2:** In a disposable session (headless sway, `XDG_RUNTIME_DIR` in `mktemp -d`, private `dbus-daemon`, `HOME` in a temp dir with a throwaway gnome-keyring collection and a throwaway `GNUPGHOME` with a test key): trigger a gnome-keyring unlock with `gcr-prompter` and a gpg passphrase with `pinentry-gnome3`; record PSS, peak RSS, threads, libraries, time from request to first frame, six warm runs and one cold.
- [ ] **Step 3:** Same with `alpheus-keyring-prompt` (owning the name on that private bus) and `alpheus-pinentry` (`pinentry-program` in the test `gpg-agent.conf`). The unlock must succeed against the real gnome-keyring (this is the interoperability check of `sx-aes-1`), and the gpg signature must succeed.
- [ ] **Step 4:** Write the table and the verdict against the spec's acceptance: PSS and peak RSS clearly below, time to card warm not worse, nothing left after close, polkit figures unmoved (rerun `polkit_memory`). If a part is not better, stop and report to the owner (it is not merged).
- [ ] **Step 5:** Commit `docs(keyring): the X230t comparison against gcr-prompter and pinentry-gnome3`. Kill only the PIDs the script started; final `pgrep` check.
- [ ] **Step 6 (merge gate, by the owner):** A hand check on the owner's Mango session, with the branch's binaries wired in: the polkit, keyring and pinentry cards each take the keys (typing reaches the card, `Esc` cancels); a card asked for while the screen is locked leaves the keys with the lock (the unlock password goes to the lock screen, not the card) and takes them once the screen is unlocked. The headless tests run sway only; Mango's layer-shell focus is checked here. Not merged until this passes.

### Task 14: Feature page, README, changelog, decisions

**Files:**
- Create: `docs/features/keyring-prompt.md` (both programs: what, use, configuration, construction, test rules, cost from Task 13)
- Modify: `docs/features/README.md`, `README.md` (a short section next to the polkit one), `CHANGELOG.md` (Unreleased), `docs/decisions.md` (approach A, no app name, no checkbox, 5-minute limit, one card across alpheus, no lock detection), `docs/install.md` (distribution-neutral: install the service files where the session bus finds them, remove gcr's two prompter service files, set `pinentry-program`), `docs/ARCHITECTURE.md` (the three card programs over `alpheus-card`).

- [ ] **Step 1:** Write the pages from the spec and Task 13's figures; every number cites `measurements.md`.
- [ ] **Step 2:** `nix develop -c typos` (as CI) and the doc link checks of the repository pass.
- [ ] **Step 3:** Commit `docs(keyring): the feature page, the README section and the decisions`.

### Task 15: The owner's wiring note

**Files:**
- Create: `docs/superpowers/notes/2026-12-05-keyring-prompt-wiring.md`

- [ ] **Step 1:** Write, for the owner's nixos-config (never edited by us): add `alpheus-keyring-prompt` to `services.dbus.packages`; remove gcr from it (the gnome-keyring module and the gnupg module with the gnome3 flavour both add it — say which options do, and that two activation files for one name make dbus-daemon pick either); set `programs.gnupg.agent.pinentryPackage` to `alpheus-pinentry`; remove the duplicate `gcr-ssh-agent` (gpg-agent's `enableSSHSupport` already serves SSH); how to check after a switch (`busctl --user status org.gnome.keyring.SystemPrompter` during a prompt shows `alpheus-keyring-prompt`; `echo GETPIN | pinentry` path check; `gpg --clearsign` on a test file with the card).
- [ ] **Step 2:** Commit `docs(keyring): the owner's wiring note for nixos-config`.

---

## Final

- [ ] Full checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, the headless, private-bus and memory suites of Tasks 3–12 at `nice -n 19`, `nix build .#alpheus-polkit .#alpheus-keyring-prompt .#alpheus-pinentry`, `nix flake check`.
- [ ] One final review of the whole branch (`alpheus-reviewer`).
- [ ] Merge and push only on the owner's go.
