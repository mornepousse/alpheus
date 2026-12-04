# alpheus-polkit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository, batches: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy").

**Goal:** a polkit authentication agent of alpheus that measures better than polkit-gnome: a tiny resident
`alpheus-polkit` (system bus only) and a short-lived `alpheus-polkit-prompt` (layer-shell card, PAM helper
conversation) started per request.

**Architecture:** the resident registers with polkitd over dbus-rs, holds each `BeginAuthentication`
reply, and starts the prompt with the request on its stdin; it sleeps in one `poll` on the bus fd, a
signalfd and the prompt's pidfd, with no timeout. The prompt resolves the identities, talks to polkit's
helper (socket or setuid), draws a centred card over a dimmed screen with `alpheus-paint`, and exits
0 / 1 / 2. A request format shared by both lives in `alpheus-common`.

**Tech Stack:** Rust 2024, dbus-rs 0.9 (resident only), smithay-client-toolkit 0.21 + calloop +
cosmic-text through `alpheus-paint` (prompt only), libc (pidfd, signalfd, mlock, getpw*/getgr*).

**Spec:** `docs/superpowers/specs/2026-12-03-polkit-agent-design.md` (read it first; this plan argues from it).

**Branch:** work in this worktree (`.worktrees/polkit-agent`). Lot 1 starts with
`git switch -c feat/polkit-agent` (it carries the spec and plan commits). Never `main`.

## Decisions taken while planning

Owner (2026-12-03, at plan time):
- The PAM prompt text is shown **dim, before the field**: `Password: ••••••••▏`, `Verification code: 123456▏`.
- The dim is **black at 40 %** (premultiplied `[0, 0, 0, 102]`), the bar included.
- The users row **scrolls** so `[chosen]` is always whole, with `…` on each cut side; a single name wider than the row is cut with `…`.
- A long PAM prompt is **cut with `…`** so at least 8 columns stay for the field (dots or text, and the cursor).

Agent's calls (technical, or left to the builder by the spec):
1. **Two crates**, so neither binary links the other's stack: `crates/alpheus-polkit` (resident:
   dbus, libc, alpheus-common) and `crates/alpheus-polkit-prompt` (prompt: alpheus-paint, sctk,
   alpheus-common, libc, unicode-width, toml, serde). The request format sits in
   `alpheus-common/src/polkit_request.rs`, like `launcher_ipc`. `boundaries.rs` pins both closures.
2. **Identities are resolved in the prompt**, not the resident: NSS (`getpwuid`, `getgrgid`) loads
   its modules into the process that calls it, and the resident must stay small for ever.
3. **Helper handshake** (read in polkit 127's `src/polkitagent/polkitagentsession.c` and
   `polkitagenthelper-pam.c`):
   - socket form: connect `/run/polkit/agent-helper.socket`, write `"<user>\n<cookie>\n"`;
   - setuid form: spawn `<helper> <user>` (argv[1], polkit's own protocol), write `"<cookie>\n"` on stdin;
   - socket present but connect fails: fall back to setuid, as libpolkit-agent does;
   - helper lines are `g_strescape`d; unescape like `g_strcompress` (`\n \t \r \b \f \v \\ \"`, `\ooo` octal);
   - kinds: `PAM_PROMPT_ECHO_OFF <text>`, `PAM_PROMPT_ECHO_ON <text>`, `PAM_ERROR_MSG <text>`,
     `PAM_TEXT_INFO <text>`, `SUCCESS`, `FAILURE`; an unknown line, EOF or HUP is a failure;
   - a response is the bytes then `\n`; the helper reads it with `fgets(buf, 512)`, so at most
     **510 bytes** and no `\n` inside;
   - the helper itself tells polkitd on success: the agent only replies to `BeginAuthentication`.
   - A setuid helper runs as root: the prompt cannot kill it; closing its pipes ends it (EOF in `fgets`).
4. **Session id** (as polkit's `polkitunixsession-systemd.c` does): `XDG_SESSION_ID`, else logind
   `GetSessionByPID(own pid)` → session's `Id`, else logind `GetUser(uid)` → user's `Display` (`(so)`) id.
5. **Sender check**: `BeginAuthentication` / `CancelAuthentication` are served only to the unique name
   that owned `org.freedesktop.PolicyKit1` at registration; others get `org.freedesktop.DBus.Error.AccessDenied`.
   A `NameOwnerChanged` for that name ends the resident with an ordinary failure, so systemd restarts
   it and it registers again with the new polkitd (one match rule, no timer).
6. **Exit statuses.** Prompt: `0` authenticated, `1` cancelled (Esc, no usable identity), `2` failed
   (bad request, no Wayland). Resident: `0` on SIGTERM/SIGINT, `1` ordinary failure (restarted),
   `3` "not here" (registration refused by polkit, no `WAYLAND_DISPLAY`, prompt binary missing),
   listed in `RestartPreventExitStatus=3`.
7. **Refusal vs not ready**: a registration error whose name starts with
   `org.freedesktop.PolicyKit1.Error.` is a refusal (exit 3); any other (ServiceUnknown, NoReply…) is
   not ready (exit 1).
8. **Prompt location**: `--prompt <path>` (tests), else `alpheus-polkit-prompt` beside
   `std::env::current_exe()`. The flake builds both binaries in one package; `.deb`/`.rpm` put both in `/usr/bin`.
9. **No hot loop on a broken helper**: after `FAILURE`, a new helper session starts at once only if the
   finished one asked at least one question; otherwise the card shows the error and waits for Enter.
10. **Strings** (English, UI): title `"\u{f023} Authentication required"` (Nerd Font lock), keys
    `"⏎ Authenticate  Esc Cancel"` plus `"  Tab User"` with several identities, failure
    `"Authentication failed"` (unless PAM sent its own error line in that attempt, which is shown
    instead), helper unreachable `"Authentication unavailable"`.
11. **Card**: 48 columns; rows: title, message (wrapped by display width, at most 3 rows, `…` when cut),
    users, notice (always reserved, blank when none: the card never changes height), field, keys.
    Several users: `[chosen]` in accent, the others dim, one space apart. Object path
    `/org/alpheus/PolkitAgent`, layer namespace `alpheus-polkit`.

## Global Constraints

- No GTK, Qt, GLib, `libpolkit-agent-1`, zbus or new crate beyond the workspace's existing dependencies.
- Resident: no Wayland, no font, no thread, no timer, no polling interval: one `poll(…, -1)`.
- Never a real polkitd, a real helper, a real password, the real system or session bus, the user's
  session in a test (private `dbus-daemon`, headless sway, fake helper scripts).
- Logs: fixed words only. Never the action id, message, user name, identities, cookie, prompt text,
  PAM lines, helper path, or a Debug of any of them.
- The password lives only in the prompt's `Secret` (fixed buffer, `mlock`ed, volatile wipe after each
  write and on drop); never a `String`, never `Clone`/`Debug`.
- Nothing of the request on a command line: the resident passes it on the prompt's stdin.
- Kill only a PID the process started, by that PID.
- Packages install the unit, never enable it. Never edit nixos-config: a note for the owner.
- Commits: `type(scope): …`, one change each, staged by name, `git diff --cached` read, trailers
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Every test mutated once to prove it bites (`CONTRIBUTING.md`); say which mutation in the commit body.

## Review Focus

1. **polkitd restarts** (update, crash): the old registration is gone; the agent must exit 1 and be
   restarted, not sit registered with nobody (T12 `polkit_owner_change_exits_1`).
2. **A broken helper** (not setuid: it sends `PAM_ERROR_MSG Incorrect permissions…` then `FAILURE`
   at once): the card shows the line and waits; no restart loop burning CPU
   (T13 `instant_failure_does_not_loop`).
3. **A long or wide message** (300 chars without spaces, CJK): wrapped by display width, 3 rows,
   ellipsis, never past the card (T6 `long_wide_message_wraps_in_three_rows`).
4. **A password at the limit or non-ASCII** (é, ß, emoji): a key that would pass 510 bytes is refused
   whole, never half a character; the helper receives exact UTF-8 (T4 `full_secret_refuses_whole_char`,
   T13 `non_ascii_password_reaches_the_helper`).
5. **A cancel while the prompt is gone or a cookie is unknown**: `CancelAuthentication` always gets
   an empty return, the held `BeginAuthentication` exactly one reply (T10 `every_begin_gets_one_reply`).

---

## Lots

- [x] Lot 1 : pure foundations (T1–T4)
- [x] Lot 2 : the prompt (T5–T8)
- [x] Lot 3 : the resident (T9–T11)
- [x] Lot 4 : integration, headless, guardrails (T12–T14)
- [x] Lot 5 : memory and delivery (T15–T16)
- [ ] Acceptance (owner): X230t figures against polkit-gnome, time to prompt < 150 ms

---

## Lot 1: pure foundations

### Task 1: the request format

**Files:**
- Create: `crates/alpheus-common/src/polkit_request.rs` (tests in `crates/alpheus-common/src/polkit_request/tests.rs`, the crate's habit)
- Modify: `crates/alpheus-common/src/lib.rs` (`pub mod polkit_request;`)

**Interfaces:**
- Produces:
  ```rust
  pub const MAX_COOKIE: usize = 256;
  pub const MAX_MESSAGE: usize = 4096;   // bytes
  pub const MAX_IDENTITIES: usize = 64;
  pub const MAX_PATH: usize = 4096;
  pub const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";
  pub const SETUID_CANDIDATES: [&str; 4] = [
      "/run/wrappers/bin/polkit-agent-helper-1", "/usr/lib/polkit-1/polkit-agent-helper-1",
      "/usr/libexec/polkit-agent-helper-1", "/usr/lib/policykit-1/polkit-agent-helper-1"];
  #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Identity { User(u32), Group(u32) }
  #[derive(Debug, Clone, PartialEq, Eq, Default)] pub struct HelperPaths { pub socket: Option<PathBuf>, pub setuid: Option<PathBuf> }
  #[derive(Clone, PartialEq, Eq)] pub struct Request { pub cookie: String, pub message: String, pub identities: Vec<Identity>, pub helper: HelperPaths }
  #[derive(Debug, PartialEq, Eq)] pub enum DecodeError { Truncated, TooLong, BadUtf8, BadTag, Trailing, BadMagic }
  pub fn encode(r: &Request) -> Vec<u8>;
  pub fn decode(bytes: &[u8]) -> Result<Request, DecodeError>;
  pub fn probe_helper(exists: impl Fn(&Path) -> bool) -> HelperPaths;
  ```
  `Request` has no `Debug` (it carries the cookie and message).
- Format: `b"AP1"`; strings and paths as u32 LE length + bytes; path as tag `0` (absent) / `1` + string;
  identities as u32 LE count, then tag `1` user / `2` group + u32 LE id. `encode` cuts the message at
  `MAX_MESSAGE` on a char boundary and keeps the first `MAX_IDENTITIES`; `decode` refuses anything over a cap.

- [x] **Step 1: failing tests** in `polkit_request/tests.rs`:
  `round_trip_keeps_every_field` (two users, a group, both paths, a message with `é` and `\n`);
  `encode_cuts_a_long_message_on_a_char_boundary` (`"é".repeat(3000)` → decoded len ≤ 4096, valid UTF-8);
  `every_truncated_prefix_is_an_error` (for every `n < full.len()`, `decode(&full[..n])` is `Err`, no panic);
  `trailing_bytes_are_refused` (`Err(Trailing)`); `oversized_cookie_is_refused` (hand-built bytes, length 257 → `Err(TooLong)`);
  `unknown_identity_tag_is_refused` (`Err(BadTag)`);
  `probe_prefers_the_socket_and_the_first_setuid_candidate` (`exists` true for the socket and candidates 2 and 3 → socket `Some`, setuid = candidate 2);
  `probe_with_nothing_is_empty`.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-common polkit_request` → FAIL (module missing).
- [x] **Step 3:** implement `polkit_request.rs` with a module doc (`//!` what, Never:, See: the spec).
- [x] **Step 4:** tests PASS; mutate (drop the `Trailing` check) → `trailing_bytes_are_refused` fails; restore.
- [x] **Step 5:** commit `feat(polkit): the request the agent hands its prompt`.

### Task 2: the helper's line protocol (prompt crate created here)

**Files:**
- Create: `crates/alpheus-polkit-prompt/Cargo.toml` (deps listed in Decision 1; `[lints] workspace = true`; `[[bin]] name = "alpheus-polkit-prompt"`), `src/lib.rs`, `src/main.rs` (stub `fn main() { std::process::exit(2) }` until T8), `src/helper_protocol.rs` (+ `helper_protocol/tests.rs`)
- Modify: root `Cargo.toml` (`members` += `"crates/alpheus-polkit-prompt"`)

**Interfaces:**
- Produces:
  ```rust
  pub const MAX_RESPONSE: usize = 510;
  pub const MAX_LINE: usize = 8192;
  #[derive(PartialEq, Eq)] pub enum HelperLine { EchoOff(String), EchoOn(String), Error(String), Info(String), Success, Failure }
  pub fn unescape(s: &[u8]) -> Vec<u8>;            // g_strcompress
  pub fn parse_line(line: &[u8]) -> HelperLine;    // unknown → Failure; text lossily UTF-8
  pub struct LineBuffer { /* private */ }
  impl LineBuffer { pub fn new() -> Self; pub fn push(&mut self, bytes: &[u8]) -> Vec<HelperLine>; } // over MAX_LINE without '\n' → [Failure], then poisoned (yields nothing)
  pub fn write_response(w: &mut impl Write, secret: &[u8]) -> io::Result<()>; // InvalidInput if > MAX_RESPONSE or contains b'\n'
  ```
  `HelperLine` has no `Debug` (it may carry PAM text); tests compare with `matches!`/`==`.

- [x] **Step 1: failing tests**: `each_kind_is_parsed` (the six kinds, text after the first space);
  `the_text_is_unescaped` (`b"PAM_TEXT_INFO a\\nb \\\"q\\\" \\303\\251"` → `Info("a\nb \"q\" é")`);
  `an_unknown_line_is_a_failure`; `lines_split_across_reads_are_joined` (push `b"PAM_PROMPT_ECHO_"`, then `b"OFF Password: \nSUCC"`, then `b"ESS\n"`);
  `an_endless_line_poisons_the_buffer`; `a_response_ends_with_one_newline` (`b"pw"` → `b"pw\n"`);
  `a_response_over_510_bytes_is_refused`; `a_response_with_a_newline_is_refused`.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-polkit-prompt helper_protocol` → FAIL.
- [x] **Step 3:** implement; module doc cites the polkit source files and Decision 3.
- [x] **Step 4:** PASS; mutate (`\ooo` octal ignored) → `the_text_is_unescaped` fails; restore.
- [x] **Step 5:** commit `feat(polkit): the helper's line protocol, as libpolkit-agent speaks it`.

### Task 3: identities to user names

**Files:** Create `crates/alpheus-polkit-prompt/src/identities.rs` (+ `identities/tests.rs`)

**Interfaces:**
- Consumes: `alpheus_common::polkit_request::Identity`.
- Produces:
  ```rust
  pub trait Accounts {
      fn user_name(&self, uid: u32) -> Option<String>;
      fn group_members(&self, gid: u32) -> Option<Vec<String>>; // gr_mem, in order
      fn user_exists(&self, name: &str) -> bool;
  }
  pub struct System; // impl Accounts with getpwuid_r / getgrgid_r / getpwnam_r (libc), growing the buffer on ERANGE up to 1 MiB
  pub fn users(ids: &[Identity], accounts: &impl Accounts, me: u32) -> Option<Vec<String>>;
  ```
  Rules (spec "Settled after the builder check"): polkit's order; a group expands to its members in
  `gr_mem` order; a member that is not a user is dropped; a name appears once; the current user moved
  first when listed; `None` when nothing is left. The chosen user is always index 0.

- [x] **Step 1: failing tests** with a `FakeAccounts` (maps): `current_user_listed_comes_first`;
  `without_the_current_user_the_first_listed_leads`; `a_group_expands_in_member_order`;
  `a_member_that_is_no_user_is_dropped`; `a_name_appears_once` (user 1000 and a group containing it);
  `an_unknown_uid_is_dropped`; `nothing_left_is_none`; `system_resolves_root` (`System.user_name(0) == Some("root")`).
- [x] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** PASS; mutate (skip the dedup) → `a_name_appears_once` fails.
- [x] **Step 5:** commit `feat(polkit): the users a request may authenticate as`.

### Task 4: the secret and the field

**Files:** Create `crates/alpheus-polkit-prompt/src/secret.rs`, `src/field.rs` (+ `field/tests.rs`)

**Interfaces:**
- Produces:
  ```rust
  // secret.rs — no Debug, no Clone
  pub const CAPACITY: usize = helper_protocol::MAX_RESPONSE; // 510
  pub struct Secret { /* [u8; CAPACITY], len */ }
  impl Secret { pub fn new() -> Box<Secret>; /* mlock best effort */ pub fn push(&mut self, c: char) -> bool; pub fn pop(&mut self) -> bool; pub fn bytes(&self) -> &[u8]; pub fn chars(&self) -> usize; pub fn is_empty(&self) -> bool; pub fn wipe(&mut self); }
  impl Drop for Secret // wipe, munlock
  pub fn wipe_bytes(b: &mut [u8]); // ptr::write_volatile per byte + compiler_fence

  // field.rs
  pub enum Key { Enter, Escape, Tab, Backspace, Text(char) }
  #[derive(Clone, Copy, PartialEq, Eq)] pub enum Echo { Hidden, Visible }
  pub enum Notice { Info(String), Error(String) }
  #[derive(Debug, PartialEq, Eq)] pub enum Action { None, Redraw, Submit, Cancel, NextUser }
  pub enum Shown<'a> { Dots(usize), Text(&'a str) }
  pub struct FieldView<'a> { pub prompt: &'a str, pub shown: Shown<'a> }
  pub struct Field { /* Box<Secret>, echo, prompt: String, notice: Option<Notice>, asked: bool */ }
  impl Field {
      pub fn new() -> Field;
      pub fn ask(&mut self, prompt: String, echo: Echo); // asked = true
      pub fn key(&mut self, key: Key, users: usize) -> Action; // Enter: Submit only if asked; Tab: NextUser only if users > 1; Text: control chars ignored, push refused past CAPACITY (Redraw only when it changed)
      pub fn secret(&self) -> &[u8];
      pub fn submitted(&mut self);           // wipe, asked = false
      pub fn notice(&mut self, n: Notice);
      pub fn clear_notice(&mut self);
      pub fn reset(&mut self);               // wipe, asked = false, prompt cleared (new helper session, Tab)
      pub fn view(&self) -> FieldView<'_>;   // Visible: Text(from_utf8(secret) borrowed), Hidden: Dots(chars)
      pub fn notice_ref(&self) -> Option<&Notice>;
  }
  ```

- [x] **Step 1: failing tests**: `typing_fills_and_backspace_removes`; `enter_submits_only_once_asked`;
  `escape_cancels`; `tab_moves_only_with_several_users`; `control_chars_are_ignored`;
  `full_secret_refuses_whole_char` (fill to 509 bytes, push `é` → refused, len 509; push `a` → 510);
  `hidden_shows_dots_visible_shows_text`; `submitted_wipes`; `wipe_bytes_zeroes`.
- [x] **Step 2:** run → FAIL. **Step 3:** implement (the only `unsafe` in `secret.rs`: the volatile write and `mlock`/`munlock`, each with a `// SAFETY:`). **Step 4:** PASS; mutate (`push` without the capacity check) → `full_secret_refuses_whole_char` fails.
- [x] **Step 5:** commit `feat(polkit): the password field and its wiped buffer`.

---

## Lot 2: the prompt

**Carried from the Lot 1 review:**
- The prompt reads its stdin with a bound (`take(...)` over the largest encodable request), never a bare `read_to_end`: `decode` caps fields, not the read.
- sctk hands each typed character as `KeyEvent.utf8: Option<String>`, an unwiped `String` for a moment; unavoidable with sctk. The feature page (T16) says so instead of claiming the password never sits in a `String`.
- `write_response` wipes its copy only if the writer is unbuffered (`UnixStream`, `ChildStdin`): never wrap the helper's stdin in a `BufWriter`.
- Lot 3: the resident refuses a `BeginAuthentication` whose cookie exceeds `MAX_COOKIE` (see `polkit_request.rs` module doc).

### Task 5: the helper session

**Files:** Create `crates/alpheus-polkit-prompt/src/helper.rs` (+ `helper/tests.rs`)

**Interfaces:**
- Consumes: `HelperPaths` (T1), `LineBuffer`, `HelperLine`, `write_response` (T2).
- Produces:
  ```rust
  pub struct HelperSession { /* Stream::Socket(UnixStream) | Stream::Pipes{stdin, stdout, child}, LineBuffer, asked: bool */ }
  impl HelperSession {
      pub fn open(paths: &HelperPaths, user: &str, cookie: &str) -> io::Result<HelperSession>; // socket, else setuid, else NotFound
      pub fn over_socket(stream: UnixStream, user: &str, cookie: &str) -> io::Result<HelperSession>; // tests and open
      pub fn spawn_setuid(path: &Path, user: &str, cookie: &str) -> io::Result<HelperSession>;      // stdin/stdout piped, stderr null
      pub fn read_fd(&self) -> BorrowedFd<'_>;   // O_NONBLOCK set
      pub fn read_available(&mut self) -> Vec<HelperLine>; // drains; EOF → [.., Failure]; marks asked on EchoOff/EchoOn
      pub fn asked(&self) -> bool;
      pub fn respond(&mut self, secret: &[u8]) -> io::Result<()>;
  }
  impl Drop for HelperSession // closes both directions; a setuid child is reaped with try_wait only (it runs as root: never kill)
  ```

- [x] **Step 1: failing tests** (`UnixStream::pair` for the socket form; a `#!/bin/sh` fake helper in a `mktemp -d`-style dir under `std::env::temp_dir()` for the setuid form):
  `socket_handshake_is_user_then_cookie` (peer reads `"alice\nc00kie\n"`);
  `setuid_handshake_passes_the_user_as_argument_and_the_cookie_on_stdin` (script writes `$1` and its first stdin line to files);
  `a_conversation_reaches_success` (peer: EchoOff → reads `"pw\n"` → `SUCCESS`);
  `a_wrong_answer_ends_in_failure`; `info_and_error_lines_come_through`;
  `eof_mid_conversation_is_a_failure`; `a_missing_socket_falls_back_to_setuid`;
  `neither_form_is_not_found`; `asked_is_false_until_a_prompt_line`.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-polkit-prompt helper::` → FAIL.
- [x] **Step 3:** implement. **Step 4:** PASS; mutate (cookie before user on the socket) → first test fails.
- [x] **Step 5:** commit `feat(polkit): a helper session over the socket or the setuid helper`.

### Task 6: the card's rows

**Files:** Create `crates/alpheus-polkit-prompt/src/card.rs` (+ `card/tests.rs`)

**Interfaces:**
- Consumes: `FieldView`, `Notice` (T4).
- Produces:
  ```rust
  pub const COLUMNS: u16 = 48;
  pub const MESSAGE_ROWS: usize = 3;
  pub const TITLE: &str = "\u{f023} Authentication required";
  pub const KEYS: &str = "⏎ Authenticate  Esc Cancel";
  pub const KEYS_TAB: &str = "  Tab User";
  pub const FAILED: &str = "Authentication failed";
  pub const UNAVAILABLE: &str = "Authentication unavailable";
  pub const CURSOR: char = '▏';
  #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Tone { Title, Text, Dim, Error, Selected }
  #[derive(Debug, PartialEq, Eq)] pub struct Span { pub text: String, pub tone: Tone }
  pub struct View<'a> { pub message: &'a str, pub users: &'a [String], pub chosen: usize, pub notice: Option<&'a Notice>, pub field: FieldView<'a> }
  pub fn wrap(text: &str, width: usize, rows: usize) -> Vec<String>;     // display width (unicode-width); breaks at spaces, else mid-word; last row ends in '…' when cut; ≥ 1 row
  pub fn rows(view: &View, columns: u16) -> Vec<Vec<Span>>;             // title, message rows, users, notice (blank row if none), field, keys
  ```
  Field row: prompt (Dim) + dots `•` or text (Text) + `CURSOR`; when longer than the row, the tail is kept.
  Notice: Info → Dim, Error → Error. One user → its name in Text.

- [x] **Step 1: failing tests**: `rows_in_order_with_one_user`; `several_users_bracket_the_chosen`;
  `the_notice_row_is_kept_when_empty` (row count equal with and without a notice);
  `the_pam_prompt_is_dim_before_the_field` (`Password: ` Dim then `••••` then `▏`);
  `visible_echo_shows_the_text`; `a_long_field_keeps_its_tail`;
  `long_wide_message_wraps_in_three_rows` (300 × `漢` → 3 rows, each ≤ inner width by display width, last ends with `…`);
  `keys_offer_tab_only_with_several_users`; `no_row_is_wider_than_the_card`.
  The inner width is `COLUMNS - 2` (the pad cell each side, `Frame`'s rule).
- [x] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** PASS; mutate (`chars().count()` instead of display width) → the wide-message test fails.
- [x] **Step 5:** commit `feat(polkit): what the prompt's card says, row by row`.

### Task 7: a dimming scrim in alpheus-paint

**Files:**
- Modify: `crates/alpheus-paint/src/overlay.rs` (`Scrim`), `crates/alpheus-paint/src/overlay/tests.rs`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ScrimFill { Clear, Dim }
  pub const DIM_PIXEL: [u8; 4] = [0, 0, 0, 102];         // black at 40 %, premultiplied BGRA (owner, 2026-12-03)
  pub fn scrim_pixel(fill: ScrimFill) -> [u8; 4];        // Clear → [0; 4]
  pub fn scrim_exclusive_zone(fill: ScrimFill) -> i32;   // Clear → 0 (beside the bar), Dim → -1 (over the bar)
  impl Scrim { pub fn with<D>(…same as new…, fill: ScrimFill) -> Option<Scrim>; } // `new` = `with(…, ScrimFill::Clear)`; `show` fills with `scrim_pixel(self.fill)`
  ```
  `Scrim` gains `pub fill: ScrimFill`. The daemon's callers are unchanged (they call `new`).

- [x] **Step 1: failing tests**: `dim_is_black_at_forty_percent`; `clear_stays_transparent`;
  `dim_covers_the_bar_clear_does_not`.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-paint overlay` → FAIL.
- [x] **Step 3:** implement; update the module doc (the scrim now also dims). **Step 4:** PASS, plus `cargo test -q -p alpheus-daemon --lib` still green; mutate (`Dim` zone 0) → test fails.
- [x] **Step 5:** commit `feat(paint): a scrim that dims its output, the bar included`.

### Task 8: the prompt program

**Files:**
- Create: `crates/alpheus-polkit-prompt/src/app.rs` (Wayland state, calloop, handlers), `src/draw.rs` (card pixels), `src/style.rs` (font and roles), `src/log.rs`
- Modify: `src/main.rs`, `src/lib.rs`

**Interfaces:**
- Consumes: everything of T1–T7; `alpheus_paint::{fonts::Fonts, frame::{Frame, draw_frame}, overlay::{Scrim, ScrimFill, box_size, keyboard_with_repeat, pool_size}, pixels}`;
  `alpheus_common::theme::settings::resolve_dir`, `theme::mode_file::{read_mode, runtime_from}`, `paths::config_dir`, `config::font::FontConfig`.
- Produces:
  ```rust
  pub const EXIT_AUTHENTICATED: i32 = 0;
  pub const EXIT_CANCELLED: i32 = 1;
  pub const EXIT_FAILED: i32 = 2;
  pub const MAX_STDIN: usize = 64 * 1024;
  pub fn read_request(r: &mut impl Read) -> Option<Request>;     // ≤ MAX_STDIN, then decode
  pub fn font_config(config_dir: &Path) -> FontConfig;           // `[font]` of bar.toml, default on any error (serde struct with only `font`, unknown keys ignored)
  pub fn key_of(sym: Keysym, utf8: Option<&str>) -> Option<Key>; // Return/KP_Enter, Escape, Tab/ISO_Left_Tab, BackSpace, else the first char of utf8
  pub fn run(request: Request) -> i32;
  pub fn log(word: &'static str);                                // "alpheus-polkit-prompt: <word>" on stderr
  ```
- Behaviour of `run` (spec § Prompt): users via `identities::users(&ids, &System, getuid())`, none → 1.
  Connect Wayland (failure → log, 2). One `Scrim::with(…, ScrimFill::Dim)` per output, then the card:
  layer `Overlay`, output `None` (the compositor's focused output), no anchor (centred),
  `KeyboardInteractivity::Exclusive`, namespace `alpheus-polkit`, size from `box_size(COLUMNS, rows, …)`.
  Card background `roles.popup_bg`, frame as the launcher's, tones: Title `fg` bold, Text `fg`,
  Dim `fg_dim`, Error `error`, Selected `accent`. Helper fd as a calloop `Generic` source, replaced on each new session.
  Lines: EchoOff/EchoOn → `field.ask`; Info/Error → notice; Success → exit 0;
  Failure → notice (PAM's error of this attempt, else `FAILED`), `field.reset()`, new session at once
  if `asked()`, else wait for Enter (Decision 9). Open error → notice `UNAVAILABLE`, Enter retries.
  Submit → `respond(secret)` then `field.submitted()`. Tab → drop session, rotate users, new session.
  Esc → 1. Theme read once at start; scale from the card surface's preferred scale.

- [x] **Step 1: failing tests** (unit, no Wayland): `read_request_refuses_oversized_input`;
  `read_request_decodes_what_encode_wrote`; `font_config_reads_only_the_font_table` (a bar.toml with
  unknown tables and `[font] size = 18`); `font_config_defaults_on_garbage`;
  `key_of_maps_enter_escape_tab_backspace_and_text`.
- [x] **Step 2:** run → FAIL. **Step 3:** implement `app.rs`, `draw.rs` (text spans with `Fonts::glyph` and `Fonts::edge`, `pixels::rect` for the background, `draw_frame`), `main.rs` (`read_request(stdin)` → `run`, exit code).
- [x] **Step 4:** PASS; `nix develop -c cargo clippy -p alpheus-polkit-prompt --all-targets -- -D warnings` clean. The drawing is checked in T13.
- [x] **Step 5:** commit `feat(polkit): the prompt, a card over a dimmed screen`.

---

## Lot 3: the resident

### Task 9: the resident crate, its session and its registration

**Files:**
- Create: `crates/alpheus-polkit/Cargo.toml` (deps: `alpheus-common`, `dbus`, `libc`; `[[bin]] name = "alpheus-polkit"`), `src/lib.rs`, `src/main.rs` (stub), `src/register.rs` (+ `register/tests.rs`), `src/log.rs`
- Modify: root `Cargo.toml` (`members`; the `dbus` comment becomes "Daemon and alpheus-polkit only")

**Interfaces:**
- Produces:
  ```rust
  pub const AGENT_PATH: &str = "/org/alpheus/PolkitAgent";
  pub const POLKIT_NAME: &str = "org.freedesktop.PolicyKit1";
  pub const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
  pub const AUTHORITY_IFACE: &str = "org.freedesktop.PolicyKit1.Authority";
  pub fn session_id(env: Option<String>, by_pid: impl FnOnce() -> Option<String>, display: impl FnOnce() -> Option<String>) -> Option<String>; // first non-empty, lazily
  pub fn locale(var: impl Fn(&str) -> Option<String>) -> String;  // LC_ALL, LC_MESSAGES, LANG, first non-empty, else "C"
  pub fn register_call(session: &str, locale: &str) -> Message;   // subject ("unix-session", {"session-id": <s>}), locale, AGENT_PATH
  pub fn unregister_call(session: &str) -> Message;
  #[derive(Debug, PartialEq, Eq)] pub enum StartFailure { Refused, NotReady }
  pub fn classify(error_name: Option<&str>) -> StartFailure;      // Decision 7
  pub fn log(word: &'static str);                                 // "alpheus-polkit: <word>" on stderr
  ```
  logind lookups (blocking calls at start only, 5 s reply timeout each) live in `register.rs` as
  `pub fn logind_by_pid(c: &Channel) -> Option<String>` and `pub fn logind_display(c: &Channel) -> Option<String>`.

- [x] **Step 1: failing tests**: `the_environment_wins_and_logind_is_not_asked` (closures panic if called);
  `an_empty_env_falls_to_the_pid_then_the_display`; `none_when_all_fail`;
  `locale_order_and_default`; `register_call_carries_the_subject_and_path` (read back with `msg.read3::<(&str, PropMap), &str, Path>()`, `session-id` variant equals the input);
  `unregister_call_names_the_same_path`; `policykit_errors_are_refusals_others_not_ready`.
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-polkit register` → FAIL.
- [x] **Step 3:** implement. **Step 4:** PASS; mutate (`classify` always `NotReady`) → test fails.
- [x] **Step 5:** commit `feat(polkit): the resident agent's session and registration`.

### Task 10: the agent's dispatch

**Files:** Create `crates/alpheus-polkit/src/agent.rs` (+ `agent/tests.rs`)

**Interfaces:**
- Consumes: `Request`, `Identity`, `probe_helper` (T1); `AGENT_PATH` (T9).
- Produces:
  ```rust
  pub const AGENT_IFACE: &str = "org.freedesktop.PolicyKit1.AuthenticationAgent";
  pub const CANCELLED: &str = "org.freedesktop.PolicyKit1.Error.Cancelled";
  pub enum Effect { Send(Message), Start(Request), Stop }  // Stop: SIGTERM the running prompt
  #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PromptOutcome { Authenticated, Cancelled, Failed }
  impl PromptOutcome { pub fn of(status: std::process::ExitStatus) -> PromptOutcome; } // 0 → Authenticated, 1 → Cancelled, else Failed
  pub struct Agent { /* polkit owner, running: Option<Held{call, cookie, stopping}>, queue: VecDeque<Held> */ }
  impl Agent {
      pub fn new(polkit_owner: String, helper: Box<dyn Fn() -> HelperPaths>) -> Agent;
      pub fn on_call(&mut self, call: Message) -> Vec<Effect>;
      pub fn on_prompt_exit(&mut self, outcome: PromptOutcome) -> Vec<Effect>; // replies to the running Begin (empty if Authenticated and not stopping, else Cancelled), starts the next queued
      pub fn on_shutdown(&mut self) -> Vec<Effect>;  // Cancelled to every held call, Stop if running
      pub fn is_running(&self) -> bool;
  }
  ```
  `on_call`: sender ≠ owner → AccessDenied; `BeginAuthentication(s s s a{ss} s a(sa{sv}))` → held, `Start`
  if idle (else queued); identities `unix-user`/`uid` and `unix-group`/`gid` (`u32` in the variant), others
  skipped; bad arguments → `org.freedesktop.DBus.Error.InvalidArgs`; `CancelAuthentication(s)` → empty
  return always, plus: running cookie → `Stop` (reply at exit), queued cookie → removed, Cancelled sent;
  `org.freedesktop.DBus.Introspectable.Introspect` → a fixed XML of the two methods; anything else → UnknownMethod.
  `Failed` outcomes and a spawn error (the loop calls `on_prompt_exit(Failed)`) log `"prompt failed"` in T11, not here.

- [x] **Step 1: failing tests** (messages built with `Message::new_method_call` + `set_sender`):
  `begin_starts_a_prompt_with_the_request` (cookie, message, identities decoded);
  `an_authenticated_prompt_replies_empty`; `a_cancelled_or_failed_prompt_replies_cancelled`;
  `a_second_begin_waits_then_starts` ; `cancel_of_the_running_cookie_stops_and_replies_at_exit`;
  `cancel_of_a_queued_cookie_replies_cancelled_at_once`; `cancel_of_an_unknown_cookie_is_just_returned`;
  `a_foreign_sender_is_denied`; `bad_arguments_are_invalid_args`; `shutdown_cancels_every_held_call`;
  `every_begin_gets_one_reply` (a sequence of begin/cancel/exit/shutdown, count method returns + errors per Begin serial == 1);
  `outcome_of_exit_statuses` (via `ExitStatus::from_raw`).
- [x] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** PASS; mutate (forget to pop the queue on exit) → `a_second_begin_waits_then_starts` fails.
- [x] **Step 5:** commit `feat(polkit): the agent answers polkitd, one prompt at a time`.

### Task 11: the resident's loop

**Files:** Create `crates/alpheus-polkit/src/run.rs` (+ `run/tests.rs`), `src/prompt.rs`; modify `src/main.rs`

**Interfaces:**
- Consumes: T9, T10; `polkit_request::encode`.
- Produces:
  ```rust
  pub const EXIT_OK: i32 = 0;
  pub const EXIT_FAILURE: i32 = 1;
  pub const EXIT_NOT_HERE: i32 = 3;
  pub fn prompt_path(arg: Option<PathBuf>, exe: io::Result<PathBuf>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf>;
  pub struct Prompt { pid: i32, pidfd: OwnedFd }   // prompt.rs
  impl Prompt {
      pub fn start(path: &Path, request: &Request) -> io::Result<Prompt>; // stdin piped (request written, closed), stdout null, stderr inherited, no args
      pub fn pidfd(&self) -> BorrowedFd<'_>;                              // pidfd_open(2) via libc::syscall
      pub fn stop(&self);                                                 // kill(self.pid, SIGTERM): only this child
      pub fn reap(self) -> PromptOutcome;                                 // waitpid(self.pid)
  }
  pub fn run(args: impl Iterator<Item = String>) -> i32;
  ```
  Start order: `--prompt` / sibling found and `WAYLAND_DISPLAY` set, else log `"no prompt possible"`, 3;
  block SIGTERM+SIGINT, `signalfd`; system bus (`Channel::get_private(BusType::System)`, so
  `DBUS_SYSTEM_BUS_ADDRESS` is honoured); session id (none → `"no session"`, 1); `GetNameOwner(POLKIT_NAME)`;
  `AddMatch` `type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.PolicyKit1'`;
  register (refused → `"registration refused"`, 3; not ready → `"polkit not ready"`, 1); log `"registered"`.
  Loop: `poll([bus, signalfd, pidfd?], -1)`; bus → `read_write(Some(0))`, pop, `Agent::on_call`, apply effects,
  `flush`; NameOwnerChanged for the name → `"polkit restarted"`, 1; connection lost → 1; pidfd →
  `reap` → `on_prompt_exit` (Failed → `"prompt failed"`); signal → `on_shutdown`, apply, unregister (5 s
  reply timeout), 0. A spawn error → `on_prompt_exit(Failed)`.

- [x] **Step 1: failing tests**: `the_prompt_argument_wins`; `the_sibling_is_found_beside_the_executable`;
  `no_prompt_anywhere_is_none`; `a_prompt_gets_the_request_on_stdin_and_no_argument` (start a `#!/bin/sh`
  script that writes `$#` and its stdin to files; decode equals; `$#` is `0`); `stop_ends_the_prompt_and_reap_says_failed`
  (script `exec sleep 30`); `an_exit_status_comes_back` (script `exit 1` → `Cancelled`).
- [x] **Step 2:** run → FAIL. **Step 3:** implement (one `unsafe` per libc call, `// SAFETY:` each).
- [x] **Step 4:** PASS; mutate (`stop` sends to pid 0) → the stop test hangs/fails (bound it with a 5 s guard in the test); restore. `pgrep -f alpheus-polkit` shows nothing of yours afterwards.
- [x] **Step 5:** commit `feat(polkit): the resident sleeps on the bus, its signals and its prompt`.

---

## Lot 4: integration, headless, guardrails

### Task 12: the resident against a private dbus-daemon

**Carried from the Lot 3 review** (two more private-bus cases for this task):
- A second `BeginAuthentication` sent right as the first prompt exits (the prompt script exits at once) must start the second prompt: no request is left unread in libdbus's queue.
- Shutdown (SIGTERM) with a prompt that ignores SIGTERM (`trap '' TERM; exec sleep 30`) exits within a bound: the resident drops the prompt (SIGKILL), it does not wait for it.

**Files:**
- Create: `crates/alpheus-daemon/tests/polkit_private_bus.rs`, `crates/alpheus-daemon/tests/support/polkit.rs`

**Interfaces:**
- Consumes: `common::{PrivateBus, GroupChild, TempDir}`; the `alpheus-polkit` binary built by the test
  (`cargo build -q -p alpheus-polkit`, same profile as the test, as `launch_memory.rs` builds `alpheus-launch`;
  `ALPHEUS_POLKIT_UNDER_TEST` overrides).
- Produces (support/polkit.rs, reused by T15):
  ```rust
  pub struct FakeAuthority { /* thread on its own dbus-rs connection, owns org.freedesktop.PolicyKit1 */ }
  impl FakeAuthority {
      pub fn start(bus: &PrivateBus, refuse: bool) -> FakeAuthority;
      pub fn registered(&self, within: Duration) -> Option<String>;  // the agent's unique name
      pub fn unregistered(&self, within: Duration) -> bool;
      pub fn begin(&self, agent: &str, cookie: &str, identities: &[(&str, &str, u32)]) -> Receiver<Result<(), String>>; // error name on Err
      pub fn cancel(&self, agent: &str, cookie: &str);
      pub fn release_name(&self);
  }
  pub fn polkit_binary() -> PathBuf;
  pub fn fake_prompt(dir: &Path, body: &str) -> PathBuf;              // #!/bin/sh script, chmod 755
  pub fn start_agent(bus: &PrivateBus, prompt: &Path, wayland: bool) -> GroupChild; // cleared env: DBUS_SYSTEM_BUS_ADDRESS, XDG_SESSION_ID=c1, WAYLAND_DISPLAY if wayland, PATH=/usr/bin:/bin
  ```
- All tests `#[ignore = "private dbus-daemon (nix develop)"]`; the agent is killed by its PID, the bus stopped.

- [x] **Step 1: tests**: `registers_on_the_session_with_its_path`; `an_authenticated_prompt_answers_polkit`;
  `a_cancelled_prompt_answers_cancelled`; `a_crashed_prompt_answers_cancelled_and_the_agent_stays`
  (script `kill -9 $$`, then a second begin succeeds); `cancel_authentication_stops_the_prompt`
  (script `exec sleep 30`: reply Cancelled within 2 s, the sleep's PID gone); `a_second_request_waits_for_the_first`;
  `the_request_reaches_the_prompt_on_stdin`; `a_refused_registration_exits_3`; `a_foreign_caller_is_denied`;
  `sigterm_unregisters_and_exits_0`; `polkit_owner_change_exits_1`; `no_wayland_exits_3_without_registering`.
- [x] **Step 2:** `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test polkit_private_bus -- --ignored` → PASS (the code exists since Lot 3; a failure is a bug to fix in T9–T11 first).
- [x] **Step 3:** mutate (agent ignores `NameOwnerChanged`) → `polkit_owner_change_exits_1` fails; restore. `pgrep -f 'alpheus-polkit|dbus-daemon'` shows nothing of yours.
- [x] **Step 4:** commit `test(polkit): the resident agent against a private bus and a fake polkitd`.

### Task 13: the prompt on the headless sway

**Carried from the Lot 2 review** (the `App` calloop wiring has no unit test; only these cover it):
- a wrong password, then the right one, authenticates **without an extra Enter** (the restart keeps its new session);
- a pixel outside the card reads as the dim `[0,0,0,102]` over the bar (nothing pure checks that `Scrim::show` uses the dim fill);
- optional cleanup: a `spawn_setuid` failure after the child started (and a `try_clone_to_owned` failure in `app.rs`) should hand the child to `Conversation`'s reap list instead of a bare `try_wait`.

**Files:** Create `crates/alpheus-daemon/tests/polkit_prompt_headless.rs`

**Interfaces:**
- Consumes: `common::{Sway, VirtualKeyboard, TempDir, GroupChild}`, `Sway::screenshot`; the prompt binary
  built by the test (`cargo build -q -p alpheus-polkit-prompt`, `ALPHEUS_POLKIT_PROMPT_UNDER_TEST`
  overrides); `polkit_request::encode`; `alpheus_common::theme::settings::resolve_dir` (the test's own
  `XDG_CONFIG_HOME` with a known preset, for the expected `popup_bg`).
- Fake helper: a `#!/bin/sh` script given as `HelperPaths { socket: None, setuid: Some(script) }`; it
  appends `$1` to `users.log`, reads the cookie, sends `PAM_PROMPT_ECHO_OFF Password: ` (or `ECHO_ON`
  / an immediate `FAILURE`, by test), reads one line into `answers.log`, prints `SUCCESS` if it is
  `right`, else `FAILURE`.
- Every test `#[ignore = "headless sway (nix develop)"]`, two outputs.

- [x] **Step 1: tests**: `the_card_is_centred_and_every_output_dimmed` (pixel at the focused output's
  centre = `popup_bg`; a corner of each output darker than the same corner before the prompt, the bar's
  row included); `the_right_password_exits_0`; `a_wrong_password_keeps_the_card_and_retries`
  (`users.log` has two lines, then `right` → exit 0); `escape_exits_1`; `tab_switches_the_user`
  (identities = current uid and uid 0; Tab, type, Enter → last line of `users.log` is `root`);
  `non_ascii_password_reaches_the_helper` (type `é`, `answers.log` holds `c3 a9`);
  `an_echo_on_answer_reaches_the_helper`; `instant_failure_does_not_loop` (helper prints `FAILURE` at once:
  after 1 s `users.log` has one line; Enter → two); `no_usable_identity_exits_1`; `garbage_on_stdin_exits_2`.
- [x] **Step 2:** `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test polkit_prompt_headless -- --ignored` → PASS (fix T8 where not).
- [x] **Step 3:** mutate (Dim scrim with zone 0) → the bar-row corner check fails; restore. `pgrep` clean.
- [x] **Step 4:** commit `test(polkit): the prompt's states on the headless sway`.

### Task 14: guardrails and boundaries

**Files:**
- Modify: `crates/alpheus-daemon/tests/guardrails.rs` (a `polkit_files()` reading both new crates' `src/` from `CARGO_MANIFEST_DIR/..`, through the existing `production_code_without_comments`)
- Modify: `crates/alpheus-common/tests/boundaries.rs`

- [x] **Step 1: tests**, guardrails.rs:
  `the_polkit_agent_logs_fixed_words_only` (every `log(` call in both crates takes a string literal with no `{`; at least 6 found);
  `the_polkit_password_stays_in_its_buffer` (`struct Secret` derives neither `Debug` nor `Clone`;
  `secret.rs`'s `unsafe` blocks are only `write_volatile`, `mlock`, `munlock`; `Secret`/`.secret()` never appears in a `format!`, `String::from`, `to_string`, `to_owned` or `from_utf8(` line outside `field.rs`'s `view`);
  `the_polkit_request_never_goes_on_a_command_line` (`prompt.rs` has one `Command::new` and no `.arg(`/`.args(`; the prompt crate's only `.arg(` is in `spawn_setuid`);
  `the_polkit_agent_kills_only_its_prompt` (one `libc::kill(` in the resident, in `Prompt::stop`, on `self.pid`; none in the prompt crate).
  boundaries.rs: `the_polkit_agent_carries_no_wayland_nor_fonts` (closure of `alpheus-polkit` lacks
  `alpheus-paint`, `smithay-client-toolkit`, `cosmic-text`, `wayland-client`, `ratatui`);
  `the_polkit_prompt_carries_no_dbus` (closure of `alpheus-polkit-prompt` lacks `dbus`, `alpheus-daemon`,
  `ratatui`, `zbus`); add `alpheus-polkit-prompt` to `dbus_stays_in_the_daemon`'s list (it is not loosened: a crate is added).
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon --test guardrails polkit` and `-p alpheus-common --test boundaries` → PASS.
- [x] **Step 3:** mutate each once (a `log(&format!(…{cookie}…))` line; `#[derive(Debug)]` on `Secret`; `.arg(` in `prompt.rs`; `dbus` in the prompt's Cargo.toml) → each fails; restore.
- [x] **Step 4:** commit `test(polkit): the agent's guardrails and crate boundaries`.

---

## Lot 5: memory and delivery

### Task 15: memory and wake-ups

**Files:**
- Create: `crates/alpheus-daemon/tests/polkit_memory.rs`
- Modify: `docs/measurements.md` (a "polkit agent" section: method, the three runs, the bounds)

**Interfaces:** Consumes `support/polkit.rs` (T12), `common::Sway` for the prompt's figures. Release only (`require_release`, as `launch_memory.rs`).

- [x] **Step 1: tests** (`#[ignore]`):
  `resident_at_rest_is_small_and_asleep`: agent registered, 1 s settle, then `Anonymous:` of
  `/proc/<pid>/smaps_rollup` ≤ **2048 KB**, `Pss:` ≤ **5120 KB**, `Threads:` = 1, and over 10 s
  `voluntary_ctxt_switches` + `nonvoluntary_ctxt_switches` and `utime+stime` (stat fields 14–15) unchanged;
  `resident_memory_after_a_prompt_equals_before`: anonymous before, one request answered by a fake prompt (`exit 0`), anonymous after − before ≤ **64 KB**;
  `prompt_peak_is_recorded`: the real prompt on the headless sway, `Pss:` and `VmHWM:` sampled every 10 ms
  until Esc; bound = about twice the highest of three runs, rounded up to the MB (the `launch_memory.rs` rule), figures in `docs/measurements.md`.
- [x] **Step 2:** `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test polkit_memory -- --ignored --test-threads=1` → PASS; a PSS failure is rerun alone three times with `--exact` before it counts.
- [x] **Step 3:** mutate (a `std::thread::spawn` idle thread in the resident) → the at-rest test fails; restore.
- [x] **Step 4:** commit `test(polkit): the resident's memory at rest and after a prompt`, then `docs(measurements): the polkit agent's figures`.

### Task 16: delivery and documentation

**Carried from the Lot 4 review:** the optional cleanup of a `spawn_setuid` / `try_clone_to_owned` failure (hand the already-started child to `Conversation`'s reap list instead of a bare `try_wait`) is still open, as a follow-up.

**Files:**
- Create: `crates/alpheus-polkit/alpheus-polkit.service`, `docs/features/polkit.md`,
  `docs/superpowers/notes/2026-12-03-polkit-wiring.md` (the owner's note)
- Modify: `flake.nix`, `.github/release/package.sh`, `.github/release/linux-packages.sh`,
  `.github/workflows/release.yml` (the `ldd` loop), `README.md`, `docs/features/README.md`, `CHANGELOG.md` (unreleased)

- Unit (`@bindir@` substituted at install):
  ```ini
  [Unit]
  Description=alpheus polkit authentication agent
  PartOf=graphical-session.target
  After=graphical-session.target

  [Service]
  ExecStart=@bindir@/alpheus-polkit
  Restart=on-failure
  RestartSec=2
  RestartPreventExitStatus=3

  [Install]
  WantedBy=graphical-session.target
  ```
- flake: `paquet` gains `crates ? [ crate ]` (`cargoBuildFlags = concatMap (c: [ "-p" c ]) crates`);
  package `alpheus-polkit` with `crates = [ "alpheus-polkit" "alpheus-polkit-prompt" ]`,
  `tests = [ "alpheus-polkit" "alpheus-polkit-prompt" "alpheus-paint" ]`, `env.ALPHEUS_POLICES = fontDir pkgs`,
  `buildInputs = [ pkgs.dbus pkgs.libxkbcommon ]`, `postInstall` installing the unit to
  `$out/lib/systemd/user/` with `@bindir@` → `$out/bin`; listed in `checks`.
- `.deb`/`.rpm`/tarball: both binaries in `/usr/bin`, the unit in `/usr/lib/systemd/user/` (`@bindir@` → `/usr/bin`),
  **no** post-install enabling. CI `Run` step: both binaries in the `ldd` loop.
- README: a short "polkit agent" section: what it is, `systemctl --user disable --now <old agent>`
  then `systemctl --user enable --now alpheus-polkit.service`, "one agent per session".
- Owner's note: the exact nixos-config lines (disable polkit-gnome's user service, add the package,
  enable `alpheus-polkit.service` under `graphical-session.target`); never applied from here.
- Feature page per `docs/STYLE.md`: what, use, construction (two processes), the rules its tests enforce, cost (T15's figures).

- [x] **Step 1:** `nix build .#alpheus-polkit` → `result/bin/alpheus-polkit`, `result/bin/alpheus-polkit-prompt`,
  `result/lib/systemd/user/alpheus-polkit.service` with the store path in `ExecStart`.
- [x] **Step 2:** `bash .github/release/linux-packages.sh 0.0.0 target/release "$(mktemp -d)"` after
  `cargo build --release --workspace` (on pc-simu if heavy) → `dpkg-deb --contents` lists both binaries and the unit; no `postinst`.
  *Done by the orchestrator with `nix shell nixpkgs#dpkg nixpkgs#rpm nixpkgs#binutils` (release binaries, `alpheus` standing in for `alpheus-launch`): the .deb and the .rpm list the five binaries in `/usr/bin` and the unit in `/usr/lib/systemd/user/` with `ExecStart=/usr/bin/alpheus-polkit`; no maintainer script in either.*
- [x] **Step 3:** `nix flake check` green; `nix develop -c cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --all --check` on touched files.
- [x] **Step 4:** commits, one each: `build(polkit): the agent's package and user unit`,
  `ci(release): the polkit agent in the tarball, the .deb and the .rpm`,
  `docs(polkit): the feature page, the README section and the owner's wiring note`.

---

## Acceptance (owner)

- [ ] On the X230t, in his session, polkit-gnome stopped and `alpheus-polkit.service` enabled through
  nixos-config (binaries built on pc-simu): `smaps_rollup` anonymous and PSS of the resident, read as the
  audit did, clearly below 7.2 MiB / 17.3 MiB; 0 ticks over 10 minutes at rest; a `pkexec true`
  shows the card in under 150 ms. If it is not better, the branch is not merged (spec § Intent).

**Measured by the orchestrator on the X230t, 2026-12-03 evening** (owner's go to run anything there; the
full table is in `docs/measurements.md` § The polkit agent). The transient-unit swap was undone afterwards:
polkit-gnome runs again, nixos-config untouched.
- Resident against the running polkit-gnome: 236 KB anonymous against 7,360 KB, 3.5 MB PSS against
  17.8 MB, 1 thread against 6, 0 ticks and 0 switches over 10 min (polkit-gnome: 1 tick, 11 switches).
  Anonymous after 5 prompts: 244 KB.
- `pkexec true` to the card's first frame: 55 to 67 ms warm (six runs). **Open for the owner:** the very
  first run, cold page cache, took 384 ms. A first prompt after boot may be that slow; polkit-gnome never
  pays it, its dialog being already loaded.
- Found and fixed on the way: the registration's object path was sent as `o` instead of `s`, and the real
  polkitd refused it (`435195fc`).
- Left to the owner: the switch through nixos-config (the wiring note) and the check by hand, then this box.

**Final review (2026-12-03).** Fixed: the echo mode leaked across answers (A, `field.rs`: `submitted()`
and `reset()` now hide), and the resident never started a bus-activated polkitd (B: `StartServiceByName`
before `GetNameOwner`, a name appearing from nobody is not a restart). Left open as minor: logind lookups
never run against a fake login1 (`register.rs:92-106`); helper zombies until the next event
(`helper.rs:95-98`, `conversation.rs:93`); the helper inherits the prompt's environment (`helper.rs:90`;
the helper and glibc clean it); outputs added while the card is up are not dimmed (`app.rs:314`).
