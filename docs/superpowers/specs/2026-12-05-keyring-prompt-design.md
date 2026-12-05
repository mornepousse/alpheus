# alpheus keyring prompt and pinentry (design)

Date: 2026-12-05. Status: draft, for the owner's review.

## Intent

The owner wants no GNOME left in his session ("je veux plus de gnome", 2026-12-05). After the polkit
agent, the next GNOME pieces on screen are gcr's: `gcr-prompter`, the GTK dialog that gnome-keyring
opens to unlock a collection, and `pinentry-gnome3`, the PIN dialog of gpg-agent (the owner's
smartcard, and SSH through gpg-agent's `enableSSHSupport`), which links libgcr and talks to the same
prompter.

Leaving gnome-keyring is done in two steps (owner, 2026-12-05):

1. **This design**: replace gcr's two dialogs with two alpheus programs drawn with the polkit card.
   gnome-keyring stays for now; gcr leaves the session.
2. **Later, its own design**: replace gnome-keyring itself, after measuring oo7-daemon on the X230t
   against gnome-keyring (3.1 MB PSS today), then adopting it or writing an alpheus provider.
   oo7-daemon asks the same prompter outside GNOME and KDE, so this step's prompt serves it too.

alpheus will be public: both programs must work for any user of gnome-keyring, oo7-daemon or gpg-agent
on a wlroots-like compositor, not only on the owner's machines.

Prior art (gitignored notes): `.superpowers/sdd/2026-12-05-keyring/prior-art-prompts.md` (protocols,
desktops, pitfalls) and `prior-art-providers.md` (providers, step 2). The closest project is psst
(Rust: keyring prompter, pinentry and polkit agent on layer-shell, heavy UI toolkit): we take its
protocol knowledge and hardening, not its dependencies.

## Goals

- `alpheus-keyring-prompt`: owns the session bus name `org.gnome.keyring.SystemPrompter` and serves
  gcr's prompter interface, so gnome-keyring, oo7-daemon and any gcr client prompt through alpheus.
- `alpheus-pinentry`: a pinentry for gpg-agent (Assuan on stdin/stdout).
- Both draw the polkit card: same theme, dimmed screen, masked field, same `Secret` handling.
- Nothing resident between prompts.
- **Kept only if better** than what it replaces ([`decisions.md`](../../decisions.md), "refaire si
  mieux", owner 2026-12-03): measured against `gcr-prompter` and `pinentry-gnome3` showing a prompt.

## Non-goals

- Replacing gnome-keyring or the Secret Service provider (step 2).
- The external passphrase cache of pinentry (`allow-external-password-cache`, storing PINs in the
  keyring): never used; the pinentry never reads or writes a cache.
- A password-strength gauge, a quality bar (`SETQUALITYBAR`), PIN generation (`SETGENPIN`).
- Naming the application that asks (see Behaviour).
- PKCS#11 or ssh-agent jobs of gnome-keyring.

## Anti-goals

- A resident process, a timer at rest or a thread kept between prompts.
- The crypto crates of the keyring prompt landing in the polkit prompt or the pinentry.
- A prompt that blocks gpg or ssh indefinitely.
- A secret (typed password, DH private key, AES key, Assuan `D` line) in a `String`, a log line or an
  unwiped buffer.

## Behaviour (settled with the owner, 2026-12-05)

- **The card**: the polkit card. Title and description are the ones the caller sends (gcr's
  `message` and `description`; pinentry's `SETTITLE`/`SETDESC`/`SETPROMPT`), shown as given. A
  `warning` (gcr) or `SETERROR` (pinentry) shows under the field.

  ```
  ┌──────────────────────────────────────────┐
  │  Unlock keyring                          │
  │  An application wants access to the      │
  │  keyring "Default".                      │
  │                                          │
  │  [ ••••••••                          ]   │
  │  The password was incorrect              │  ← warning, when sent
  │                                          │
  │                    Cancel   Unlock       │
  └──────────────────────────────────────────┘
  ```

- **Kinds of card**: password; new password (two fields, password and confirmation, with a line when
  they differ; gcr `password-new`, pinentry `SETREPEAT`); confirmation yes/no (gcr type `confirm`,
  pinentry `CONFIRM`, `CONFIRM --one-button` and `MESSAGE` as a one-button card). Button labels come
  from the caller when sent (`continue-label`/`cancel-label`, `SETOK`/`SETCANCEL`/`SETNOTOK`).
- **No application name.** gnome-keyring is the caller, not the application, and gcr passes nothing
  reliable about it; an invented name would be worse than none. gpg's own description of the key or
  card is shown as gpg sends it.
- **No "unlock automatically" checkbox.** gcr's `choice-label` is ignored (never shown, `choice-chosen`
  returned false): with autologin it cannot work, and the cache it stands for is a non-goal.
- **Wrong password: the same card stays** and shows the warning (gcr re-`PerformPrompt`s with
  `warning`; gpg-agent re-runs `GETPIN` after `SETERROR`), instead of closing and reopening.
- **The caller leaves, the card closes**: gcr watches the caller's bus name (`on_caller_vanished`);
  the pinentry dies with its stdin.
- **One card at a time**: other prompts queue, as gcr's single mode does.
- **Screen locked: the request waits, at most 5 minutes** (owner, 2026-12-05). A card requested while
  the screen is locked shows once the screen is unlocked; a request not answered within 5 minutes of
  its arrival is cancelled (gcr: reply `no`; pinentry: `ERR` timeout). *Builder's call, flagged for
  the owner*: the 5 minutes run from the request's arrival whether or not the screen is locked, one
  rule instead of two, so an unattended unlocked card is cancelled too.
  *Builder's call, how the wait happens*: nothing detects the lock. The card maps at once; under
  `ext-session-lock-v1` the compositor must show and give input only to lock surfaces, so the card is
  hidden and keyless until the unlock, then shows. No lock-detection module, no poll, no IPC with
  alpheus-lock (logind's `LockedHint` is unreliable, `docs/decisions.md`). The headless suite checks
  it on the disposable sway with a test locker: the card is not focused while locked and gets the
  keyboard after the unlock.
- **One card on screen across alpheus** (*builder's call*): the polkit prompt, the keyring prompt and
  the pinentry are separate processes, and two exclusive-keyboard cards at once would fight for the
  keys. Each takes an exclusive `flock` on one file under `$XDG_RUNTIME_DIR` before mapping its card
  and releases it on close; a second program waits for it (the wait counts inside its 5 minutes).
  The blocking wait happens before the program's event loop starts (or on a short-lived thread that
  ends with the wait), never as a poll.

## Approaches (picked: A, owner 2026-12-05)

- **A. A shared card library and two small binaries.** The card, field, `Secret`, drawing and style
  move out of `alpheus-polkit-prompt` into a library crate (the move is its own commit);
  `alpheus-polkit-prompt`, `alpheus-keyring-prompt` and `alpheus-pinentry` each depend on it. Each
  binary pays only for what it uses; crypto stays in the keyring prompt.
- B. One `alpheus-polkit-prompt` binary with three modes (flag or argv0). Fewer crates, but the polkit
  prompt would carry D-Bus and crypto it never uses, and the security separation blurs. Rejected.
- C. Inside the `alpheus-polkit` resident. It lives on the system bus, the prompter belongs on the
  session bus, and it would turn a few-times-a-day service into a permanent cost. Rejected.

## Construction

### The card library

A new crate (name is the builder's call, e.g. `alpheus-card`) takes from `alpheus-polkit-prompt` what
is not polkit: `card`, `draw`, `field`, `secret`, `style`, the layer-shell `app` loop as far as it is
generic. Polkit-only parts (`conversation`, `helper`, `helper_protocol`, `identities`) stay. The
library gains: a confirmation card (no field), a two-field new-password card, caller-supplied button
labels, a warning line, and a way to update a shown card (retry with a warning) without remapping it.
The polkit prompt's behaviour, tests, memory and time-to-card are unchanged by the move (its suites
pass untouched, its measurement repeats within noise).

### alpheus-keyring-prompt

- **Started by D-Bus**: a session `.service` file (`Name=org.gnome.keyring.SystemPrompter`,
  `Exec=` the binary) in the package's `share/dbus-1/services`. It exits after a short idle time once
  no prompt is open or queued (gcr-prompter does the same); the delay is the builder's call, a few
  seconds, and is not a polling timer (one deadline armed only when the queue empties).
- **Serves gcr's prompter** at `/org/gnome/keyring/Prompter`, interface
  `org.gnome.keyring.internal.Prompter`: `BeginPrompting(o)`, `PerformPrompt(o, s, a{sv}, s)`,
  `StopPrompting(o)`; calls the client's `org.gnome.keyring.internal.Prompter.Callback`
  `PromptReady(s, a{sv}, s)` and `PromptDone()` with `NO_AUTO_START`; errors as gcr's prompter
  sends them, `org.freedesktop.DBus.Error.Failed` / `.InvalidArgs` (gcr's
  `org.gnome.keyring.Prompter.InProgress` is raised by its client, never sent). Properties handled: `title`, `message`,
  `description`, `warning`, `password-new`, `password-strength` (returned: 0 empty, 1 otherwise),
  `choice-label`/`choice-chosen` (ignored, false), `caller-window` (ignored: a layer-shell card has no
  parent), `continue-label`, `cancel-label`. The flow is in the prior-art note § 1.1; the interface
  is officially internal, so its behaviour is pinned by tests on a private bus.
- **Secret transport `sx-aes-1`**: DH over the 1536-bit IKE MODP group, HKDF-SHA256 to 16 bytes,
  AES-128-CBC with PKCS#7 and a 16-byte IV, key-file encoded exchange strings with base64 fields.
  New dependencies are needed (psst uses `crypto-bigint`, `sha2`, `hkdf`, `aes`, `cbc`, `zeroize`
  plus a random source; `sha2` and `getrandom` are already in `Cargo.lock`). Each new crate gets its
  written reason in `Cargo.toml` and `decisions.md`, and the binary's size and memory are measured;
  a smaller set (e.g. a hand-written modexp on an existing bignum) is the builder's call if it
  measures lighter. Tested against gcr's own test vectors or a reference exchange recorded from gcr.
- **D-Bus through the workspace's `dbus` crate** (libdbus, blocking), as the polkit resident does:
  no new bus library, no async runtime.
- **One prompt at a time**, a FIFO of waiting callers; a caller that vanishes while queued is dropped.
- **Also `org.gnome.keyring.PrivatePrompter`** (*builder's call*): gcr 3 ships an activation file for
  it too, and removing gcr removes both. A second `.service` file points at the same binary, which
  serves both names through the same object and the same queue (gcr runs the private one in its
  multiple mode; serialising it is a choice, consistent with "one card on screen").

### alpheus-pinentry

- Spawned by gpg-agent per request (`pinentry-program`), Assuan line protocol on stdin/stdout, written
  by hand (no libassuan): `OK`/`ERR`, percent-escaped `D` lines, `S` status lines.
- Commands: `SETDESC`, `SETPROMPT`, `SETTITLE`, `SETOK`, `SETNOTOK`, `SETCANCEL`, `SETERROR`,
  `SETREPEAT` (+ `SETREPEATERROR`, `SETREPEATOK`, `S PIN_REPEATED`), `SETKEYINFO` (accepted,
  unused), `SETTIMEOUT`, `GETPIN`, `CONFIRM [--one-button]`, `MESSAGE`, `GETINFO`
  (`flavor`, `version`, `pid`), `OPTION` (all accepted; `allow-external-password-cache` ignored, so no
  `S PASSWORD_FROM_CACHE` is ever sent), `BYE`, `RESET`. Unknown commands answer the standard
  "unknown command" error. `SETQUALITYBAR` and `SETGENPIN` are accepted and do nothing.
- Cancel answers `ERR 83886179 Operation cancelled`; the 5-minute limit (or a shorter `SETTIMEOUT`)
  answers the timeout error. The PIN is percent-encoded into a locked buffer, never a `String`.
- One card for the whole pinentry run: a retry (`SETERROR` then `GETPIN`) updates the shown card.
- **Fails fast**: no Wayland display reachable (stale `WAYLAND_DISPLAY` in the agent) means an
  immediate cancel, never a hang. No curses fallback.

### Common to both

- Keyboard: exclusive keyboard interactivity on the overlay layer, as the polkit card; no text-input
  or IME on the field.
- Hardening: `PR_SET_DUMPABLE` 0 and `RLIMIT_CORE` 0 at start; the `Secret` (fixed buffer, `mlock`,
  volatile wipe) for typed text; DH private key, shared key and AES key wiped after use.
- Panic hook that prints no message, as the polkit binaries.
- Logs follow the guardrail rule: fixed words only, never a description, title, keyring name, key
  info, bus name or caller path. A guardrail test pins the new files
  (`crates/alpheus-daemon/tests/guardrails.rs`).
- Theme and fonts read the same way as the polkit prompt.

### Packaging and the owner's wiring

- Flake packages for both binaries (or one package with both), carrying the D-Bus service file.
- alpheus never edits the owner's NixOS configuration. A wiring note
  (`docs/superpowers/notes/2026-12-05-keyring-prompt-wiring.md`) tells the owner how to: drop gcr from
  `services.dbus.packages` (gnome-keyring's module and the gnupg module with the gnome3 flavour both
  add it; two activation files for one name make dbus-daemon pick either), put alpheus's package
  there instead, and set `programs.gnupg.agent.pinentryPackage` to alpheus's pinentry. The note says
  how to check the result (`busctl --user status org.gnome.keyring.SystemPrompter` after a prompt,
  `gpg-connect-agent` with a test card) without touching the session from a test.
- `docs/install.md` gets the same in distribution-neutral words.

## Tests (the rules they enforce)

- Unit: Assuan parsing and escaping (round trips, a `%0A` in a description, an over-long line); the
  `sx-aes-1` exchange (against reference vectors, both directions, a wrong key fails); property
  decoding of `PerformPrompt`; the queue (order, a vanished caller dropped, a second `BeginPrompting` refused).
- On a private `dbus-daemon` (`#[ignore]`d, isolated as the polkit tests): a fake gcr client runs
  unlock, wrong password then right, new password, confirm, cancel, `StopPrompting`, caller vanishing,
  idle exit. The card side is replaced by a scripted answerer: never a real compositor or keyring.
- Pinentry: a fake gpg-agent on pipes runs `GETPIN`, retry with `SETERROR`, `SETREPEAT` mismatch then
  match, `CONFIRM`, cancel, timeout, no display → immediate cancel.
- Headless session test: the card maps on the disposable sway with exclusive keyboard and closes;
  the time limit cancels an unanswered card.
- Guardrails: no secret or caller text in logs; the polkit prompt does not link the crypto crates
  (checked on its dependency tree).
- Never the user's session bus, keyring, gpg-agent or card.

## Cost and acceptance

- **Where it is measured** (owner, 2026-12-05): on the X230t, in a disposable session the agent sets
  up there (its own headless sway, a private session bus, a throwaway keyring and `GNUPGHOME`), never
  the owner's session, keyring or keys. Both the baseline and the comparison run there.
- **The bar to beat**, measured on the X230t before the comparison, with a prompt on screen:
  `gcr-prompter` (PSS, peak RSS, threads, libraries, time to card) and `pinentry-gnome3` (same).
  Between prompts both alpheus programs cost nothing; gcr-prompter also idles out, so the comparison
  is per prompt.
- **Accepted** if, with a card on screen, each alpheus program's PSS and peak RSS are clearly below
  its gcr counterpart, time to card warm is not worse, nothing remains after the card closes (the
  keyring prompt exits after its idle delay), and the polkit prompt's own figures do not move.
- Measured in release, method of `docs/measurements.md`, figures in the feature page.

## Left to the builder

- Crate names and the exact split between library and binaries.
- The crypto crate set, under the measurement rule above.
- The idle delay of the keyring prompt.
- How the 5-minute limit is armed (one deadline per request, no periodic timer).
- The feature page (`docs/features/keyring-prompt.md` or two pages), README section, CHANGELOG entry,
  `decisions.md` entry.

## Open questions for the owner

- None left after the builder check (2026-12-05). The calls marked *builder's call* above are for
  the owner to check while reading.
