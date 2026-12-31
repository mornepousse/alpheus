# The lock screen

`alpheus-lock` locks the session and asks for your password. It is a small program of its own,
started when you want the screen locked and gone when you unlock: nothing of it stays in memory
while you work, and it is not part of the bar daemon. This page says what it does, how to use it,
what it reads, how it is built, which rules the tests enforce on it and what it costs. It describes
the code as it is today. The design is in
[the 2026-12-03 spec](../history/superpowers/specs/2026-12-03-lock-screen-design.md); the measured
comparison with hyprlock is in [the audit](../history/superpowers/audits/2026-12-03-lock-screen.md).

## What it does

- It locks through `ext-session-lock-v1`, which the compositor enforces: while the lock is held, no
  other client can show a surface or take a key. Mango and sway both implement it.
- Every output is covered by the theme's `bar_bg` colour. Every output shows the time (`HH:MM`) and
  the date; the output that has the keyboard focus also shows the password field (one `•` per
  typed character, `checking…` while the password is being checked, `Wrong password` for 2 s after a
  failure) and `Caps Lock` while that key is on.
- With more than one keyboard layout, the same output names the active one under the field, muted,
  by its short name (`us`, `fr`, as the bar's keyboard module shortens it): alone, or after
  `Caps Lock`. It follows a layout switch. With one layout nothing is shown. The names are read
  from the keymap the compositor hands over with the keyboard. After a refused account, the
  system's message keeps that line for itself while it shows.
- The password is checked by PAM, service name `alpheus-lock`, for the user who runs it. The right
  password unlocks and the program exits 0. No fingerprint, ever.
- An output plugged in while locked is covered at once; one that is resized stays covered.
- It never unlocks by any other way: a crash, a signal, a dead Wayland connection or the compositor
  ending the lock all leave the session locked.

## Using it

Run `alpheus-lock`, with no argument (any argument is ignored and logged). Type the password and press
Enter. Backspace deletes a character (and repeats while held), Esc or Ctrl+U clears the field (the cards' Esc cancels instead; see [the key grammar](../keys.md)).
The pointer is ignored; a click does not move the focus away from the field.

If another `alpheus-lock` already holds the lock it exits 0 at once. If the compositor refuses the
lock (it does not implement the protocol, or another locker holds it) it exits 2, writes one line
and never draws anything that looks locked. If the PAM service `alpheus-lock` is not
installed it locks nothing, writes one line and exits 1 ([Wiring](#wiring)). If the authentication child dies, a spare takes over;
with none left the screen says `Authentication unavailable` and stays locked, and the way out is
the compositor's fallback (a second TTY, killing and restarting the compositor).

The program logs to its standard error, in fixed words: never the password or a key (a headless test
checks it).

## Configuration

There is none of its own. `alpheus-lock` reads two things once, at start, and never again while
locked:

- the `[font]` table of `bar.toml` (family and size; the clock is six times the size, the date and
  the field one and a half times), the same font as the bar;
- the theme, resolved by the shared resolver (`theme.toml`, its preset, wallpaper colours, and the
  light or dark mode file): `bar_bg` for the background, the other roles for the text.

A font that cannot be loaded leaves the colour alone and says so in the log. A missing, unreadable or invalid `bar.toml` (only its `[font]` is read) or a missing
`theme.toml` gives the defaults.

## How it is built

- **Two processes' worth of care.** At start the program sets itself not dumpable, then forks two
  authentication children (one answers, one is spare) over `socketpair`s, before any thread or
  Wayland connection exists. A child reads a length-prefixed password, runs PAM
  (`pam_authenticate`, `pam_acct_mgmt`), writes one byte back and wipes its buffer. The binding to
  libpam is about 150 lines of hand-written FFI, no crate. A check that takes too long is killed
  and the spare takes over.
- **One instance.** A `flock` on `$XDG_RUNTIME_DIR/alpheus/lock.pid`.
- **The secret.** The password lives in a 1 KiB `mlock`ed buffer, wiped after each attempt and on
  exit, and is never formatted. The key's text is read once, then wiped.
- **One unlock.** `unlock_and_destroy` is called in exactly one place, after a child's OK.
- **The drawing.** The background is one 1x1 shm buffer shared by every lock surface and stretched
  to the output with a `wp_viewport`. The time, date and field are on a small subsurface per output,
  centred, with an empty input region so the keyboard stays on the lock surface. Its buffers are
  the content box's size (438x295 at scale 1, 876x588 at scale 2), never the output's, at most two
  from one pool. Text is drawn by `alpheus-paint` (cosmic-text) through `alpheus-surface`'s grid and painting,
  the same code as the bar's; the lock does not depend on the daemon crate and does not compile
  it (nor libdbus). The integer scale follows the output.
- **The minute.** One `CLOCK_REALTIME` timer armed for the next minute boundary repaints the clock,
  so a resume or a clock jump shows the right time. Key repeat and the 2 s message run only while
  typing or right after an attempt. Idle, the loop does not wake.

Code: `crates/guard/alpheus-lock/src/`, by role: `session/` the Wayland side (`app/` the lock and its
surfaces), `screen/` the drawing (`painter.rs`, `layout.rs`, `keymap.rs` for the layout names), `auth/` the authentication (the
children in `child/`, `pam.rs`, `wire.rs`), `password/` the field and the locked buffer
(`secret.rs`), `process/` the hardening and the one instance (`harden.rs`, `instance.rs`).

## The rules its tests enforce

- `crates/guard/alpheus-lock/tests/guardrails.rs` (text checks on the production code, each with a
  fixture that proves the scanner bites):
  - `no_panicking_path`, `nothing_is_debug_formatted`,
    `no_signal_handler_no_command_no_compositor_word`;
  - `the_secret_types_cannot_be_printed`, `the_key_text_is_read_once_then_wiped`,
    `no_test_calls_pam`;
  - `the_only_unlock_follows_the_ok_verdict`, `a_released_keyboard_is_held_not_dropped`,
    `a_child_speaking_garbage_is_dropped`, `stdio_is_filled_before_the_lock_file`;
  - `the_short_deadline_is_a_test_build_only`, `the_fake_stays_out_of_alpheus_lock`,
    `no_unit_test_touches_wayland`;
  - `the_content_takes_no_pointer`, `no_buffer_is_sized_from_the_output`,
    `the_lock_depends_on_no_daemon`.
- `crates/guard/alpheus-lock/src/auth/pam.rs` tests: the service file is looked for in each directory, a
  directory or a file the user cannot open does not count (`an_unreadable_service_file_is_not_installed`,
  skipped as root), and a missing service refuses before anything is locked. In `guardrails.rs`,
  `the_binary_checks_the_pam_service_before_locking`: in `main.rs`, comments stripped, the
  `preflight` result must decide the exit (`if let Some(code) = …` then `exit(code)`) before `run`.
- `crates/guard/alpheus-lock/tests/headless_lock.rs`: against a disposable sway, a second locker exits 0, a
  refused lock exits 2, killing the locker leaves sway locked, every output (resized, hot-plugged,
  tiny) is covered in the theme colour, the clock shows on every output and the field on one and
  follows when its output goes, the content is centred and whole at scale 2, a click keeps typing in
  the field, the right password unlocks and exits 0, a wrong one says so and stays locked, the
  password never reaches the log, a dead child gives way to the spare, none left means nothing
  unlocks, and a hung check is killed (`the_right_password_unlocks_and_the_locker_exits_0`,
  `a_wrong_password_says_so_and_stays_locked`, `the_password_never_reaches_the_log`,
  `with_no_child_left_nothing_unlocks`, `idle_locked_it_does_not_wake`, among others).
- `crates/guard/alpheus-lock/tests/memory.rs` (release, `--test-threads=1`):
  `pss_locked_3_outputs_within_10_mb`, `an_output_costs_its_content_only` (at most 1 MB per extra
  output), `twenty_wrong_attempts_do_not_grow` (at most 256 KB), `idle_between_minutes_it_never_wakes`
  (0 wake-ups and under 0.5 ms of CPU in 40 s), `wakeups_over_two_minutes` (at most 5).
- `crates/guard/alpheus-lock/tests/acceptance.rs`: `lock_cpu_and_time` prints the CPU and time to lock and
  the PSS, and bounds them at hyprlock's documented figures (2400 ms, 400 ms).
- No test calls the real PAM: they use `alpheus-lock-fake`, a separate binary.

## What it costs

Release build, on the X230t, headless sway, one 1280x720 output, medians of three rounds back to
back with hyprlock ([the audit](../history/superpowers/audits/2026-12-03-lock-screen.md), and
[../measurements.md](../measurements.md)). The harness has no GPU, so hyprlock draws in software
there: read the comparison as same-harness, not as a real session.

| | alpheus-lock | hyprlock |
|---|---|---|
| PSS locked, 1 output | 5 327 KB | 112 631 KB |
| PSS locked, 3 outputs, with the authentication children | 5 843 KB | not measured |
| per extra output | 260 KB | not measured |
| CPU to lock | 13.7 ms | 204.5 ms |
| Time to lock | 808 ms | 2 213 ms |
| CPU locked, per 2 s (after locking) | 2.5 ms | 1 928 ms |
| CPU of the unlock | 33.7 ms | 740 ms |

- Idle and locked: 0 wake-ups and 0 ns of CPU in 40 s between two minute ticks; the only wake-up
  is the minute.
- 20 wrong attempts: +4 KB of anonymous memory (bound 256 KB).
- Unlocked: nothing resident; the program has exited.
- Without the daemon crate (2026-12-21, [../measurements.md](../measurements.md)): PSS locked 5,401 KB on 1
  output and 5,933 KB on 3 (−9 KB), the binary 12 KiB smaller, a cold build 59 % shorter, no libdbus in
  its build.

## Wiring

alpheus-lock is a program like any other: whatever locks the session runs it. This repository
edits no system configuration; what a system needs:

- A PAM service named `alpheus-lock`, the name the program asks PAM for. Without it PAM falls
  back to its `other` service, which denies everything on Fedora and NixOS: the session would lock
  and never unlock. So before it takes the session lock, `alpheus-lock` looks for a file of that
  name in `/etc/pam.d`, `/usr/lib/pam.d` and `/usr/etc/pam.d` (one stat each); if none exists it
  locks nothing, writes `the PAM service alpheus-lock is not installed, so the lock was refused`
  to standard error and exits 1. The check opens the file as PAM does, so one the user cannot
  read counts as missing. The refusal fails open: the session stays unlocked (under `swayidle
  before-sleep alpheus-lock` the machine suspends unlocked) and the line goes to standard error,
  that is the idle daemon's log. A system with only a `pam.conf`, or a custom vendor directory,
  needs the file in `/etc/pam.d`. An empty file, or one that includes a missing stack, still
  denies every password and no file check can catch it. Per distribution:
  - Debian and Ubuntu: the `.deb` ships the file (`crates/guard/alpheus-lock/pam/alpheus-lock.debian`).
  - Fedora and RHEL: the rpm ships it (`alpheus-lock.redhat`).
  - Arch: copy `crates/guard/alpheus-lock/pam/alpheus-lock.redhat` to `/etc/pam.d/alpheus-lock`. Arch's
    `login` stack includes `pam_faillock`, so three wrong passwords lock the account for its
    configured time, as with swaylock.
  - NixOS: `security.pam.services.alpheus-lock = {};` in the system configuration.
- `alpheus-lock` on the `PATH` of whatever starts it (the package `alpheus-lock` of this
  repository's flake, `packages.<system>.alpheus-lock`).
- An idle daemon's lock command (hypridle's `lock_cmd`, swayidle's `-w timeout N 'alpheus-lock'`)
  set to `alpheus-lock`, with the sleep hook calling `loginctl lock-session` as usual so that the
  lock is up before the machine suspends. The lock process staying alive after the session is
  locked is its ready signal; check what the installed idle daemon needs before relying on
  `inhibit_sleep = 3`.
- Every trigger runs the same command: the lock key bind, the Tools menu's lock entry,
  `XF86ScreenSaver`, and a start-up lock after an autologin. The bar's power menu runs its
  `lock` command, `alpheus-lock` by default: it is the default of the Lock button and the ⏻ menu's
  Lock row. (`loginctl lock-session` only emits logind's Lock signal and locks nothing unless an idle
  daemon listens, so it is no longer the default.) Running the locker directly bypasses logind: no
  Lock signal is emitted, so `LockedHint` and the listeners of the signal (idle daemons, the keyring)
  do not react to the button. To keep hypridle's `lock_cmd` path, set
  `[quick] lock = ["loginctl", "lock-session"]`. Under systemd's user manager the bar, the ⏻ menu and
  the control center start the locker in its own `systemd-run --user --scope` (bare without it), so
  the lock survives a restart of the daemon. The program is looked up first, so a missing
  `alpheus-lock` (its own package) or a mistyped `[quick] lock` is reported, not started detached
  and lost. If the systemd socket exists but `systemd-run` then fails (a stale socket, a manager that
  does not answer), the detached start has already returned Ok and nothing locks: accepted, rare
  (the socket check), as for the launcher (docs/decisions.md, "Everything a built-in spawns runs in
  its own scope"). A `[quick] lock` of your own keeps priority. When
  the PAM service is missing, the refusal above fails open: the button then does nothing visible and
  the line goes to standard error, which nothing reads there.

A VM test drives the lock screen in a real host configuration: [tests/vm/README.md](../../tests/vm/README.md).
