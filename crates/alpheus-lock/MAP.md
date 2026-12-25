# alpheus-lock: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                  alpheus-lock — the lock screen (docs/features/lock.md)
  main.rs                 The production locker: always fully hardened, always the system PAM
  fake.rs                 The test authenticator: accepts `FAKE_PASSWORD` only, and pauses on a wrong one like PAM's own failure delay
  log.rs                  The locker's log: a single function, used everywhere instead of `eprintln!`
  auth/                   The password's check, away from the screen: the authentication children, PAM, the wire between them
    authenticator.rs      `Authenticator`, what an authentication child runs
    expiry.rs             `Expiry`, what a check past its deadline came to
    pam.rs                The system libpam, by hand: the PAM calls and a conversation that answers with the password
    reap.rs               `Reap`, the seam that reaps a killed child without waiting
    verdict.rs            `Verdict`, the child's answer to one attempt
    wire.rs               The parent–child wire
    child/                `Link`, the parent's end of one authentication child; the fork that makes one, the child's loop
      children.rs         The authentication children (docs/features/lock.md, "How it is built")
  bin/
    alpheus-lock-fake.rs  The headless tests' locker: alpheus-lock with the fake authenticator (`fake::FAKE_PASSWORD`)
  password/               The password as it is typed: the field and the locked buffer it never leaves
    action.rs             `Action`, what a key asks of the session
    field.rs              The password field, with no Wayland: what a key does, what the field shows, when its message goes
    secret.rs             The lock's password buffer: the common one at the wire's capacity
    show.rs               `Show`, what the field shows
    tone.rs               `Tone`, the colour a message of the field is drawn in
  process/                The locker's own process: its hardening and the one instance a session may run
    harden.rs             The lock's hardening: the common `apply`, with one line per protection that failed
    instance.rs           One locker at a time, by an exclusive `flock` on a pid file under `$XDG_RUNTIME_DIR`
  screen/                 What the lock draws: the painter, the layout of its column, the date line's names
    date.rs               The date line under the clock: "{weekday} {day} {month}", in the locale's words
    layout.rs             Where things go on a lock surface, in physical px, and which output is active
    painter.rs            What the lock shows, painted into an ARGB8888 buffer: the clock, the date and the field
    stack.rs              `Stack`, the rows of the lock's column, and the layout that places them
    view.rs               `View`, what one surface shows
  session/                The session lock on Wayland: the lock and its surfaces, the background, the buffers, the minute timer
    background.rs         `Background`, how the background is made, decided once from the compositor's globals
    buffer_plan.rs        `BufferPlan`, which buffer a paint takes, and the choice of it
    minute_timer.rs       The minute timer: a `CLOCK_REALTIME` timerfd armed at the next wall-clock minute boundary
    tick.rs               `Tick`, what reading the minute timer said
    app/                  The Wayland side of the lock: the session lock, a surface per output and the content on them
      child_link.rs       How the lock talks to its authentication child: decoding a reply, sending an attempt, losing it
      handlers.rs         The protocol handlers of `App`: session lock, compositor, output, seat, keyboard, shm and registry
      paint.rs            The painting of `App`: the stretched pixel, the content box and the buffer retries
      startup.rs          `App::new`: binds the globals the lock needs and asks the compositor for the lock
      surfaces.rs         Which lock surface is which, which one has the field, and repainting them
      timers.rs           The lock's two timers: the minute boundary of the clock and the deadline of a message or a check
```
