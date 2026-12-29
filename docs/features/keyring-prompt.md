# The keyring prompt and the pinentry

`alpheus-keyring-prompt` and `alpheus-pinentry`: two small programs that draw the password and PIN
cards of the session, the ones gcr's `gcr-prompter` and `pinentry-gnome3` draw elsewhere. Neither
is resident. This page says what they do, how to use them, how they are built, which rules the
tests enforce on them and what they cost. It describes the code as it is today.

## What they do

- **`alpheus-keyring-prompt`** owns the session bus names `org.gnome.keyring.SystemPrompter` and
  `org.gnome.keyring.PrivatePrompter` and serves gcr's prompter interface, so gnome-keyring,
  oo7-daemon and any gcr client ask for a password through alpheus. The bus starts it when the
  first prompt arrives; it exits 5 seconds after the last one.
- **`alpheus-pinentry`** is a pinentry for gpg-agent: Assuan on stdin and stdout, started by the
  agent for each request. It serves the smartcard PIN, a passphrase, and SSH through gpg-agent.

Both draw the same card as the polkit prompt (`alpheus-card`): centred over a screen dimmed to
black at 40 %, in the theme's colours and font, the field masked.

- **Kinds of card.** A password; a new password (two fields and a line when they differ); a
  confirmation (yes and no, no field), which the pinentry also uses for `MESSAGE` as a one-button
  card. Button labels are the caller's when it sends them.
- **Texts are the caller's, as given.** The title, the message, the description, the warning
  (gcr's `warning`, the pinentry's `SETERROR`) and the labels come from the program that asks.
  When it sends none, the words are gcr's: `Continue` and `Cancel` and `Password:` /
  `Confirm:` on the keyring prompt, `PIN:` and `Repeat:` on the pinentry.
- **No application name.** gnome-keyring is the caller, not the application, and gcr sends nothing
  reliable about it; no name is better than an invented one.
- **No "unlock automatically" checkbox.** gcr's `choice-label` is never shown and `choice-chosen`
  is answered false.
- **A wrong password keeps the card.** gnome-keyring asks again with a warning and gpg-agent runs
  `GETPIN` again after `SETERROR`; the same card shows the warning and an empty field. An answered
  card stays mapped for at most 3 seconds for such a retry and `Esc` hides it at once.
- **The caller leaves, the card closes.** The keyring prompt watches the caller's bus name; the
  pinentry ends with its stdin.
- **One card at a time.** Other prompts queue behind it, across the polkit prompt too.
- **A time limit of 5 minutes** from the request's arrival: a card nobody answers is cancelled
  (gcr: the reply is "no"; pinentry: `ERR 83886142`, timeout). A shorter `SETTIMEOUT` of gpg-agent
  is honoured.
- **Cancel** answers `ERR 83886179 Operation cancelled` on the pinentry and "no" on the keyring
  prompt. **No Wayland display** (a stale `WAYLAND_DISPLAY` in the agent's environment) is an
  immediate cancel, never a hang; there is no curses fallback.

## Using them

- `⏎` answers, `Esc` cancels, `Ctrl+U` clears the field. On a one-button card both answer OK.
- The keyring prompt needs the session bus to find it and the compositor's `WAYLAND_DISPLAY` and
  `XDG_RUNTIME_DIR` in the bus's activation environment: have the compositor's startup run
  `dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_RUNTIME_DIR` before the first
  prompt. Without them it finds no compositor and every prompt is answered "no".
- To switch, [install.md](../install.md#the-keyring-prompt-and-the-pinentry) lists the three steps:
  install the two D-Bus service files where the session bus looks, make sure gcr's two prompter
  files lose (the bus takes the first service directory that has the name), and set `pinentry-program`
  in `gpg-agent.conf`.
- The pinentry reads no setting of its own. It never reads or writes a passphrase cache:
  `allow-external-password-cache` is accepted and ignored, so `S PASSWORD_FROM_CACHE` is never
  sent.
- Not handled: `SETQUALITYBAR` and `SETGENPIN` (accepted, nothing shown), a third button
  (`SETNOTOK` is stored and has no key: cancel is the refusal, which gpg-agent treats as one), a
  curses or tty mode.

## Configuration

None. The theme is read from `theme.toml` like the polkit prompt's.

## How it is built

Three crates over a fourth; no program links another.

- **`alpheus-card`** (`crates/guard/alpheus-card`): what the polkit prompt had and is not polkit's: the
  card, the field, the `Secret`, the drawing, the style, the layer-shell loop (`screen::shell`), the lock
  that keeps one card on screen (`screen::turn`) and `harden`. It was moved out of
  `alpheus-polkit-prompt` as its own commit, without a change of behaviour. It carries no crypto
  and no D-Bus.
- **`alpheus-keyring-prompt`** (`crates/guard/alpheus-keyring-prompt`): `bus` (the session bus through
  dbus-rs, as the polkit resident: no async runtime), `prompter` (the pure state: a FIFO of
  callers, one card at a time, the answers), `props` (`PerformPrompt`'s properties),
  `exchange` (the `sx-aes-1` secret transport) and `app` (the card, the deadline, the idle exit).
  Before the first card there is no Wayland connection: one `poll` on the bus, whose only timeout
  is the idle exit.
- **`alpheus-pinentry`** (`crates/guard/alpheus-pinentry`): `assuan` (parsing and escaping by hand, no
  libassuan), `session` (the commands and their answers) and `app`. Before the first card it reads
  stdin blocking; with a card, stdin is a calloop source.
- **The secret transport** is gcr's `sx-aes-1`: Diffie-Hellman over the 1536-bit IKE MODP group,
  HKDF-SHA256 to 16 bytes, AES-128-CBC with PKCS#7, base64 fields in a key file. Three crates do
  what must not be written by hand (`crypto-bigint`, `sha2`, `aes`); the rest is written in
  `exchange/mod.rs` and checked against vectors. The crates are in the keyring prompt only
  ([decisions.md](../decisions.md#the-keyring-prompts-crypto-crypto-bigint-sha2-and-aes-the-rest-by-hand)).
- **One card across alpheus.** Each program takes an exclusive `flock` on
  `$XDG_RUNTIME_DIR/alpheus-card.lock` while its card is mapped and a second one waits unmapped
  (the wait counts inside its 5 minutes). No process, socket or timer for it
  ([decisions.md](../decisions.md#one-card-on-screen-a-shared-lock-under-the-runtime-directory)).
- **No lock detection.** A card asked for while the screen is locked maps with no keyboard
  interactivity and takes the keyboard only after the compositor has drawn its first frame; under
  `ext-session-lock-v1` that comes after the unlock
  ([decisions.md](../decisions.md#the-card-asks-for-the-keyboard-only-once-the-compositor-has-presented-it)).
  The limit: a card fully covered by another opaque overlay never gets a frame, so it stays
  without keys until its deadline (the polkit prompt, until the caller cancels).
- **The password** lives in the card's `Secret` (fixed buffer, `mlock`ed, wiped with volatile
  writes) and goes out through one write: the pinentry escapes it into a locked buffer for the
  `D` line, the keyring prompt encrypts it into the exchange's reply. Never a `String` of ours, a
  log line or a cache. One exception we do not own: each typed character arrives as the `utf8`
  `String` of smithay-client-toolkit's key event; the card wipes its copy after reading it, sctk
  keeps its own until the next key
  ([decisions.md](../decisions.md#the-typed-text-passes-through-sctk)). The DH private key, the shared secret and the AES key are in `mlock`ed buffers of
  their own, wiped on drop. Both programs set `PR_SET_DUMPABLE` 0 and `RLIMIT_CORE` 0 first and
  install a panic hook that prints nothing.

## Rules they keep

The `tests/` files below are in `crates/guard/alpheus-guard-tests/`, unless a crate is named.

- `tests/guardrails_keyring.rs`: `logs_are_fixed_words` (a log line is a fixed word, never a
  description, title, keyring name, bus name or caller path), `pin_never_in_a_string`,
  `no_secret_in_a_string`, `no_cache_status`, `the_pinentry_hardens_itself_before_reading`,
  `the_keyring_prompt_hardens_itself_before_serving`, `crypto_stays_in_the_keyring_prompt` (the
  crypto crates are in no other program's dependencies).
- `crates/guard/alpheus-keyring-prompt/tests/private_bus.rs` (a private `dbus-daemon`, a fake gcr
  client): the unlock flow with the password opened from the exchange, a wrong password then the
  right one on one card, cancel, `StopPrompting`, a second client waiting, a caller that vanishes,
  the errors gcr sends (`org.freedesktop.DBus.Error.Failed` and `.InvalidArgs`).
- `tests/keyring_prompt_headless.rs` and `tests/pinentry_headless.rs` (the isolated sway):
  `retry_keeps_one_card`, a new password asked twice, `confirm_card`, an answered card hiding after
  its grace and on `Esc`, `five_minute_limit`, `idle_exit`, `card_hidden_while_locked` and
  `no_key_reaches_the_card_under_a_lock` (a test locker records what its keyboard receives),
  `polkit_and_keyring_never_together`, and a pinentry whose stdin closes.
- `crates/guard/alpheus-pinentry/tests/no_display.rs`: the real binary, environment cleared, answers a
  `GETPIN` with a cancel within a second.
- `tests/keyring_memory.rs` and `tests/pinentry_memory.rs` (release): memory with a card up, and
  nothing left after the card closes (below).
- The 5-minute limit cannot be shortened in a shipped build: the test override of the keyring
  prompt exists only under `debug_assertions`.
- Never a real gpg-agent, card, keyring, session bus or password in a test.

## What it costs

Nothing between prompts: neither program is resident, no timer or thread is left. P16, release,
method of [measurements](../measurements.md#the-keyring-prompt-and-the-pinentry).

- **`alpheus-pinentry`, with a card up:** 5.4 MB PSS, 7.7 MB peak resident size (three runs, the
  same). The stripped binary is 3.48 MB.
- **`alpheus-keyring-prompt`, with a card up:** 5.8 to 6.1 MB PSS, 8.6 to 8.8 MB peak resident size
  (the polkit prompt: 4.7 to 5.0 MB and 7.7 to 7.9 MB). The stripped binary is 3.93 MB.
- **The crypto** costs +89 KiB of stripped binary over a program holding only a `Secret`
  ([decisions.md](../decisions.md#the-keyring-prompts-crypto-crypto-bigint-sha2-and-aes-the-rest-by-hand)).
- **After a prompt:** the keyring prompt idles out 5 seconds after the queue empties and its
  process is gone; between the last answer and the exit it does not tick or switch context
  (`keyring_memory.rs`).

### Against gcr, on the X230t

The design's acceptance, measured in a disposable session on the X230t (headless sway, private bus,
throwaway gnome-keyring and `GNUPGHOME`; `scripts/measure/keyring-x230t.sh`), with a prompt up,
six warm runs ([measurements](../measurements.md#the-keyring-prompt-and-the-pinentry)):

- **Keyring:** `alpheus-keyring-prompt` 6.0 MB PSS and 8.6 to 8.7 MB peak, one thread, 7 shared
  libraries, first frame 50 to 61 ms after the request; `gcr-prompter` 25.3 to 25.8 MB PSS and
  36.3 to 36.7 MB peak, 8 threads, 74 libraries, 155 to 162 ms.
- **gpg:** `alpheus-pinentry` 5.5 MB PSS and 7.6 to 7.7 MB peak, one thread, 5 libraries, 21 to
  23 ms; `pinentry-gnome3` draws through `gcr-prompter`, so the pair costs 3.4 to 3.6 plus 25.1 to
  25.6 MB of PSS, 5 plus 8 threads, 21 plus 74 libraries, 172 to 188 ms.
- **After the prompt:** the keyring prompt is gone 4.5 s after the answer, the pinentry at once;
  `gcr-prompter` leaves about 10 s after its last dialog.
- **Interoperability:** the password typed into the card unlocked the real gnome-keyring's
  collection (`sx-aes-1`) and the passphrase gave a signature gpg verifies, in every run.
- **The polkit prompt** first measured 6,144 KB PSS against 5,672 KB at the merge base (+472 KB,
  pc-simu, `polkit_memory`): the card drew a second buffer on the configure that follows taking the
  keyboard. Fixed (a configure at the drawn size only commits): 5,646 KB PSS, 7,788 KB peak, back to
  the base's figures.

See: [decisions.md](../decisions.md) ("Every part is measured, resident or not"), the owner's
wiring note `docs/superpowers/notes/2026-12-05-keyring-prompt-wiring.md`, and the polkit agent's
page, [polkit.md](polkit.md), for the card.
