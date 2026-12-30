# The polkit agent

`alpheus-polkit`, a polkit authentication agent: a tiny resident that registers with polkitd, and a
prompt that exists only while a card is on screen. This page says what it does, how to use it, how
to configure it, how it is built, which rules the tests enforce on it and what it costs. It describes
the code as it is today.

## What it does

When something asks for authentication (`pkexec`, a settings panel, a mount), polkitd asks the
session's agent to collect the password. This one draws a centred card over a screen dimmed to
black at 40 %, the bar included, in the theme's colours and font, and talks to polkit's own helper
(the program that runs PAM) for the identity you picked.

- **The card** has a title, polkit's message (wrapped in at most three rows, `…` when cut), the
  identities, a notice row, the field and the keys. It is 48 columns wide and never changes height.
- **Identities.** With one, nothing is shown to pick. With several, `[chosen]` is in the accent
  colour and the others are dim; `Tab` cycles; the row scrolls so the chosen one is always whole. At most 64 identities are offered: a request
  that carries more is cut to its first 64 by the resident (a huge admin group is not shown whole).
- **The PAM conversation is shown as PAM sends it**: `Password: ••••••••` for a hidden answer,
  `Verification code: 123456` for a visible one, PAM's info and error lines in the notice row.
- **A wrong password** keeps the card, clears the field and starts a new conversation. A helper that
  fails before it asks anything (a broken, non-setuid helper) shows its error and waits for `Enter`
  instead of looping.
- **No configuration, no icon, no details.** The action's icon and details are not shown.

One agent per session: polkit refuses a second one, so the desktop's own agent must be stopped first.

## Using it

- `⏎` authenticates, `Esc` cancels, `Ctrl+U` clears the field, `Tab` changes identity when there
  are several ([the key grammar](../keys.md)).
- The packages install `alpheus-polkit.service` and never enable it. To switch from another agent:

  ```sh
  systemctl --user disable --now <the old agent's unit>
  systemctl --user enable --now alpheus-polkit.service
  ```

  An old agent that your compositor's autostart launches is removed from that autostart, not with
  `systemctl`.

  The agent is a user unit that needs the compositor's `WAYLAND_DISPLAY` in the user manager and
  `graphical-session.target` reached. Have the compositor's startup run
  `systemctl --user import-environment WAYLAND_DISPLAY` (or
  `dbus-update-activation-environment --systemd WAYLAND_DISPLAY`) before it starts that target.
  Without it the resident never starts, or it exits 3 ("not here") and is not restarted.

- **Exit statuses of the resident.** `0` on SIGTERM or SIGINT; `1` for an ordinary failure (the unit
  restarts it after 2 s); `3` for "not here": polkit refused the registration, there is no `WAYLAND_DISPLAY`,
  or the prompt binary is missing (`RestartPreventExitStatus=3`: no restart loop).
- **If polkitd restarts** (an update, a crash), the resident exits `1` and systemd starts it again
  after `RestartSec=2`, so it registers with the new polkitd instead of sitting registered with
  nobody. The pause matters: until polkitd owns its name again the registration fails and the
  resident exits `1` again, and without it systemd's start limit (5 in 10 s) would be reached in
  about half a second and leave the agent down for the session.
- **If the resident itself dies** (a crash, SIGKILL), the open card gets SIGTERM from the kernel
  (`PR_SET_PDEATHSIG`) and lets the keyboard go, instead of staying up as an orphan until Escape.
- **The prompt's exit status**: `0` authenticated, `1` cancelled (or no usable identity), `2` failed
  (a bad request, no Wayland).

## Configuration

None. The theme is read from `theme.toml` like the launcher's. The prompt is looked up beside the
resident's own binary; `--prompt <path>` names another one (used by the tests).

## How it is built

Two programs, two crates, so that neither links the other's stack.

- **`alpheus-polkit`** (`crates/guard/alpheus-polkit`, the resident): dbus-rs on the system bus, libc,
  `alpheus-common`. No Wayland, no font, no thread, no timer. It sleeps in one `poll(…, -1)` on the
  bus descriptor, a signalfd and the prompt's pidfd. `BeginAuthentication` is answered only after
  the prompt exits; it serves only the unique name that owned `org.freedesktop.PolicyKit1` at
  registration. The session id is `XDG_SESSION_ID`, else logind's `GetSessionByPID`, else the
  user's display session, as polkit's own agents do. Before reading the owner it asks the bus to
  start polkitd (`StartServiceByName`), as polkit-gnome's proxy does: polkitd is bus-activated, and
  at login nothing may have woken it yet.
- **`alpheus-polkit-prompt`** (`crates/guard/alpheus-polkit-prompt`, one per request): layer-shell and
  calloop through `alpheus-paint`, like the launcher. It resolves the identities itself (NSS loads
  modules into the process that calls it; the resident must stay small), speaks polkit's helper
  protocol (the socket `/run/polkit/agent-helper.socket`, else the setuid helper), and exits.
- **The request** (message, cookie, identities, helper paths) travels on the prompt's stdin, in the
  format of `alpheus-polkit-request/src/request.rs`: never on a command line, where `/proc` shows it.
- **The password** lives only in the prompt's `Secret`: a fixed buffer, `mlock`ed, wiped with
  volatile writes after each use and on drop; never a `String` of ours, never `Clone` or `Debug`.
  Each typed character still arrives as the `utf8` `String` of smithay-client-toolkit's key event:
  the card wipes its copy, sctk keeps its own until the next key
  ([decisions.md](../decisions.md#the-typed-text-passes-through-sctk)). A helper
  answer is at most 510 bytes: a key that would pass it is refused whole, never half a character.

## Rules it keeps

The `tests/` files below are in `crates/guard/alpheus-guard-tests/`.

- `the_polkit_agent_logs_fixed_words_only`, `the_polkit_password_stays_in_its_buffer`,
  `the_polkit_request_never_goes_on_a_command_line`, `the_polkit_agent_kills_only_its_prompt` and
  `the_polkit_panic_hook_is_installed_first_and_prints_no_message`,
  `the_polkit_prompt_hardens_itself_before_reading` (`tests/guardrails_polkit.rs`):
  a log line is a fixed word (never the action, message, user, cookie, PAM text or a path), the
  password never leaves its buffer, the request never goes on an argv, only a PID the agent started
  is signalled, a panic prints no payload, and the prompt sets `PR_SET_DUMPABLE` 0 and
  `RLIMIT_CORE` 0 before it reads its request. `boundaries.rs` pins each crate's dependencies.
- `tests/polkit_private_bus.rs` (a private `dbus-daemon`, a fake polkitd, fake prompts): every
  `BeginAuthentication` gets exactly one reply, a cancel always gets an empty return, a foreign
  caller is denied, a refused registration exits `3`, `polkit_owner_change_exits_1`.
- `tests/polkit_prompt_headless.rs` (the isolated sway, a fake helper script): the card is centred
  and every output dimmed, a wrong password retries, `instant_failure_does_not_loop`,
  `non_ascii_password_reaches_the_helper`, and `the_lock_keeps_its_keys_while_a_card_waits` (a
  card asked for under a lock leaves the keys to the lock and takes them after the unlock;
  [decisions](../decisions.md#the-card-asks-for-the-keyboard-only-once-the-compositor-has-presented-it)).
- `tests/polkit_memory.rs`: no thread, no wake-up and no growth, below.
- Never a real polkitd, helper, password or session in a test.

## What it costs

Measured in release, three runs (the method and the full table are in
[measurements](../measurements.md#the-polkit-agent)).

- **The resident at rest:** 228 KB of anonymous memory, 1.07 to 1.13 MB PSS, one thread, no context
  switch and no CPU tick over 10 s (bounds 2 MB, 5 MB). The stripped binary is 816 KB.
- **After 200 requests:** anonymous memory 228 KB before and 232 KB after, +4 KB (bound +64 KB): the prompt is
  another process and takes its memory with it. A request alone is too small to read, so the test
  answers 200 in a row.
- **The prompt, while a card is up:** 4.7 to 5.0 MB PSS, 7.7 to 7.9 MB peak resident size, paid only
  for the seconds the card is on screen.
- **Against polkit-gnome 0.105, side by side on the X230t** (the owner's session, the real polkitd):
  236 KB of anonymous memory against 7,360 KB, 3.5 MB PSS against 17.8 MB, 1 thread against 6,
  5 libraries against 71, and no tick over 10 minutes at rest (polkit-gnome: 1 tick, 11 switches).
- **Time to the card:** 55 to 67 ms from `pkexec true` to the card's first frame over six warm runs on
  the X230t, most of it pkexec and polkitd. The first run with nothing in the page cache took 384 ms.

See: [decisions.md](../decisions.md) ("Every part is measured, resident or not").

A VM test drives the polkit prompt in a real host configuration: [tests/vm/README.md](../../tests/vm/README.md).
