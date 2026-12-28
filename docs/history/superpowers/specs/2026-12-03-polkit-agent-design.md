# alpheus-polkit, a polkit authentication agent (design)

Date: 2026-12-03. Status: draft, for the owner's review.

## Intent

Replace `polkit-gnome-authentication-agent-1` with an agent of alpheus: a small resident process that
registers with polkit, and a short-lived prompt drawn in the alpheus theme that it starts on demand.
The owner wants to leave the GNOME leftovers of his session (the agent maps a whole GTK 3 and X11
stack for a dialog shown a few times a month; upstream is archived since 2011).

**It is kept only if it measures better than polkit-gnome** (owner, 2026-12-03). If it does not, it is
not merged, and the audit's recommendation (swap to an existing agent in nixos-config) stands.

alpheus will be public: the agent is meant to work on other distributions, not only on the owner's
three machines (scope "B, publishable", owner, 2026-12-03).

## The bar to beat (polkit-gnome 0.105)

From `docs/superpowers/audits/2026-12-01-cpu-spikes.md` § polkit agent (branch `feat/cpu-spikes`),
X230t, about 22 h after login:

| | polkit-gnome |
|---|---|
| Anonymous memory (private) | 7.2 MiB |
| PSS | 17.3 MiB |
| RSS | 28.1 MiB |
| Threads | 6 |
| Shared libraries mapped | 71 |
| CPU at rest | 2 ticks in 10 min (about 16 ms per hour) |

## Acceptance: "better than polkit-gnome"

Measured in release (`docs/measurements.md`), resident process at rest after registration:

1. **Anonymous memory and PSS of the resident process both clearly below** polkit-gnome's (target
   well under 2 MiB anonymous and 5 MiB PSS; the comparison is what decides, the target is a guide).
2. **No wake-up at rest**: no timer, no polling; the resident process sleeps in one blocking read of
   the system bus (CPU at rest 0 ticks over 10 minutes on the X230t).
3. **The prompt costs nothing once closed**: the resident process's memory after a prompt equals its
   memory before (the prompt is another process, which exits).
4. **Time from request to visible prompt** under 150 ms on the X230t (owner's check by hand); the
   prompt's own peak memory is recorded, not budgeted against polkit-gnome (which never pays it at
   start, its dialog is already loaded).

Figures 1 and 2 also measured by the owner on the X230t, in his session, against the running
polkit-gnome, with the same `smaps_rollup` read as the audit.

## Goals

- Register as the session's polkit authentication agent and answer every request polkitd sends.
- A prompt the user trusts: centred card, rest of the screen dimmed, theme colours and font.
- Work with polkit ≥ 127 (socket-activated helper, the owner's machines) and older polkit (setuid
  helper), on any wlroots-like compositor with layer-shell.
- Multi-admin machines: choose the identity.
- Any PAM conversation: password, echo-on prompt (OTP code), info and error lines (fingerprint).

## Non-goals and anti-goals

- **Not inside the bar daemon.** The owner's call (2026-12-03): the password never passes through the
  daemon, a crash of the bar does not take the agent with it, and the daemon does not grow.
- No GTK, Qt, GLib or `libpolkit-agent-1`: the agent speaks D-Bus (dbus-rs, already a dependency) and
  the helper's line protocol itself.
- No new dependency without a written reason and a measurement (`AGENTS.md`).
- No X11, no non-layer-shell fallback window.
- **Anti-goals** (fail even if it works): a resident cost near polkit-gnome's; a password, user name,
  action id, message or prompt text in any log line; a prompt that can be mistaken for an app window;
  a prompt that steals the keyboard without being visible.
- No change to the owner's nixos-config from here (see Wiring).

## Approaches considered

1. **Inside the daemon**: the agent object on the daemon's existing system bus connection, the prompt
   a layer-shell surface of the daemon. Cheapest at rest (no process). Rejected by the owner: the
   password would live in the bar's memory, a bar crash would remove the agent, the daemon grows.
2. **Daemon registers, a short-lived process prompts**: the password leaves the daemon, but a bar crash
   still removes the agent. Rejected for the same coupling.
3. **A separate resident agent plus a short-lived prompt.** Chosen (owner, 2026-12-03). Costs one small
   resident process, isolated from the bar.
4. **cmd-polkit with `alpheus-launch` as its front-end**: no D-Bus code in alpheus, but the resident
   agent is cmd-polkit (GLib, `libpolkit-agent-1`, store references to gtk3, memory never measured);
   not sure to beat polkit-gnome and adds an external dependency. Dropped.

## The design

### Two processes

- **`alpheus-polkit`** (resident, started by a systemd user unit). Holds only the system bus: registers,
  waits for `BeginAuthentication`, starts the prompt, replies. No Wayland connection, no font, no
  configuration beyond what is needed to find the prompt and the theme path.
- **`alpheus-polkit-prompt`** (one per request, exits when done). Connects to Wayland, draws the card,
  reads the keyboard, runs the helper conversation for the chosen identity, exits with a result. All
  drawing memory dies with it (acceptance 3). Separate so that the resident's heap never holds the
  peak of a drawn frame or a loaded font (glibc does not reliably give it back).

The password exists only in the prompt process, in a buffer zeroed after it is written to the helper.

### Resident: polkit side

- Find the session: `XDG_SESSION_ID` if set, otherwise logind's `GetSessionByPID` on its own pid
  (system bus). A user unit has no session of its own on some systems: the builder checks how other
  agents started as user units resolve it (soteria, polkit-gnome on NixOS) and follows them.
- `RegisterAuthenticationAgent(("unix-session", {"session-id"}), locale, object_path)` on
  `org.freedesktop.PolicyKit1.Authority`; `UnregisterAuthenticationAgent` on SIGTERM. If registration
  fails because another agent holds the session, log one fixed line and exit non-zero (no retry loop).
- Export `org.freedesktop.PolicyKit1.AuthenticationAgent` with dbus-rs's object server (the pattern of
  `session_bus/watcher.rs`, here on the system bus):
  - `BeginAuthentication(action_id, message, icon_name, details, cookie, identities)`: the reply is
    **held** until the prompt exits. Reply empty on success; error
    `org.freedesktop.PolicyKit1.Error.Cancelled` on cancel or failure.
  - `CancelAuthentication(cookie)`: kill the matching prompt by its PID (a PID the agent started),
    reply Cancelled to the held call.
- One prompt at a time. A second `BeginAuthentication` while one is open waits in a queue and is shown
  after (polkit-gnome does the same); a cancel of a queued cookie removes it.
- The resident loop must wait on both the bus and the prompt's exit without a timer: e.g. the bus fd
  and a `pidfd` of the child in one `poll`. The builder chooses the mechanism; no polling interval.

### Resident to prompt

- The resident starts the prompt with the request on a pipe (stdin): message, the identities, the
  cookie, and the helper path to use. Nothing of it on the command line (visible in `/proc`).
- The prompt's exit status carries the result (success, cancelled, failed); nothing else comes back.

### Prompt: helper conversation

- For the chosen identity, open the helper:
  - **socket form** (polkit ≥ 127): connect to `/run/polkit/agent-helper.socket`;
  - **setuid form** (older polkit, or no socket): spawn `polkit-agent-helper-1` (path found at build
    time or by probing the usual locations: `/run/wrappers/bin`, `/usr/lib/polkit-1`,
    `/usr/libexec`, `/usr/lib/policykit-1`).
- Then the line protocol of `libpolkit-agent-1` (`polkitagentsession.c`): send user name and cookie
  in the form each variant expects, then answer `PAM_PROMPT_ECHO_OFF` / `PAM_PROMPT_ECHO_ON` lines
  with the typed text, show `PAM_ERROR_MSG` / `PAM_TEXT_INFO` lines, end on `SUCCESS` or `FAILURE`.
  The exact handshake is read in polkit's source at plan time; soteria (Rust) is the closest code.
- On `FAILURE` the card shows the error line, clears the field and starts a new helper session for
  the same identity (the dialog stays open, like polkit-gnome). Esc cancels.
- Changing identity cancels the current helper session and starts one for the new identity.

### Prompt: what it shows (approved mockups, 2026-12-03)

```
 ░░░░░░░░░░░░░░ whole screen dimmed ░░░░░░░░░░░░░░
 ░░   ┌──────────────────────────────────────┐   ░░
 ░░   │ 🔒 Authentication required           │   ░░
 ░░   │ <message from polkit>                │   ░░
 ░░   │ alice         (or: [alice] admin root)│   ░░
 ░░   │ <PAM info / error line, if any>      │   ░░
 ░░   │ ••••••••▏                            │   ░░
 ░░   │ ⏎ Authenticate  Esc Cancel  (Tab User)│  ░░
 ░░   └──────────────────────────────────────┘   ░░
```

- **Placement B** (owner, 2026-12-03): card centred, the rest of every output dimmed, the bar
  included. The dim is a 1×1 buffer scaled by the compositor (`alpheus-paint`'s `Scrim`,
  `crates/alpheus-paint/src/overlay.rs`), not a full-screen buffer. No configuration key to turn the
  dim off (agent's call: simpler; can be added later).
- Layer `overlay`, keyboard interactivity exclusive. Card on the focused output; dim on all.
- Theme colours and font from the theme file, like the launcher and quick settings.
- **States** (owner approved the mockups):
  1. usual: the current user is among the identities, chosen, no picker;
  2. several identities: shown as chips, the current user first if listed, otherwise the first; Tab
     cycles;
  3. wrong password: red error line, field cleared, dialog stays open;
  4. PAM info lines shown as given; an echo-on prompt shows the typed text instead of dots.
- UI strings in English (repository rule); the message comes from polkit in the system's language.
- `icon_name` and `details` are not shown (scope B, not C).

### Lock and fullscreen

- A request arriving while the session is locked: the prompt opens as usual; the compositor keeps it
  under the lock surface, and it is there after unlocking. Nothing is cancelled (owner, 2026-12-03).
- Above a fullscreen game: the overlay layer shows above it and takes the keyboard, like the launcher.

### Logs and guardrails

- Fixed words only: never the action id, message, user name, identities, cookie, prompt text, PAM
  lines or the helper's path. A new guardrail entry in `crates/alpheus-daemon/tests/guardrails.rs`
  (or the new crate's equivalent) pins the agent's files, like every other feature.
- The password buffer is zeroed after use and never copied into a `String` that outlives the write.

### Delivery

- Binaries in the workspace's packages (flake, `.deb`, `.rpm`), with a systemd user unit
  `alpheus-polkit.service` (`PartOf=graphical-session.target`, restart on failure).
- **Not enabled by the packages** (owner, 2026-12-03): the unit is installed, never enabled by a
  `.deb` or `.rpm` post-install, because most machines already run their desktop's agent and polkit
  accepts one per session. The README says how to stop the old agent and enable this one.
- **Wiring is the owner's, in nixos-config, never edited from here**: disable polkit-gnome's service
  and enable `alpheus-polkit.service`. Polkit refuses two agents for one session, so the old one must
  stop first. A note for the owner, with the exact lines, ships with the branch.

## Tests (follow `CONTRIBUTING.md`: tests first, mutated to prove they bite)

- Unit: the helper line protocol against a fake helper (a socketpair or a fake process), every line
  kind, success, failure and retry, cancel mid-conversation.
- Unit: identity choice (current user listed, not listed, groups).
- Resident: `BeginAuthentication` / `CancelAuthentication` against a **private `dbus-daemon`** in an
  `#[ignore]`d isolated test, with a fake prompt program (never the real system bus, never polkitd).
- Prompt drawing: on the isolated headless sway of `crates/alpheus-daemon/tests/common`, the four
  states and the dim; Esc and Enter.
- Memory: a `tests/memory` case for the resident process at rest, and before/after one fake request
  (acceptances 1 and 3). (Note 2026-12-03: shipped as `crates/alpheus-daemon/tests/polkit_memory.rs`,
  plan T15.)
- Guardrails: the log-line test above.
- Never: a real polkitd, a real helper, a real password, the user's session.

## Settled after the builder check (agent's calls, for the owner to check)

- **Group identities** (`unix-group:wheel`, the NixOS default): expanded into their member users,
  like polkit-gnome; the picker only ever shows user names (the helper takes a user name). Members
  that do not resolve to a user are dropped; if nothing is left, the prompt replies Cancelled.
- **Registration refused** (another agent holds the session): exit with a dedicated status listed in
  the unit's `RestartPreventExitStatus=`, so systemd does not loop on it. Other start failures
  (polkitd or logind not ready yet) exit with an ordinary failure and are restarted.
- **No prompt possible** (no `WAYLAND_DISPLAY` at start): do not register, exit with the same
  dedicated status, so another agent can take the session. Prompt missing or crashed during a
  request: reply Cancelled to that request, one fixed log line, the agent stays registered.
- **The only benchmark is polkit-gnome** (owner, 2026-12-03: each redo is judged against the piece it
  replaces); the audit's alternatives were never measured and are not a second bar.

## Left to the builder

- Which crate holds the two binaries (new crate depending on `alpheus-common` and `alpheus-paint`
  is the expectation; the prompt must not pull in the daemon crate if `alpheus-paint` is enough).
- The exact helper handshake of each form, read from polkit's source.
- How the session id is found when started as a user unit.
- The wait mechanism of the resident (pidfd or SIGCHLD self-pipe), as long as it has no timer.
- Card dimensions and spacing, following `docs/STYLE.md` and the equal margins rule (pixel frames).

## Out of scope

- Showing `icon_name` and `details` (scope C).
- A configuration key for the dim.
- Any other system piece (the lock screen and the wallpaper have their own designs).
