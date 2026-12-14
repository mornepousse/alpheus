# Automatic behaviours

Opt-in behaviours of the desktop, each switched on by its own key of the `[auto]` table of
`bar.toml`. This page says what each one does, how to configure it, the rules it keeps and what it
costs. It describes the code as it is today; power saving is the first behaviour written.

## What it does

A key that is left out costs nothing: no source, no watch, no timer, no wake-up, no D-Bus read. Each
behaviour is a small state machine that is fed by messages the daemon already receives and answers
with orders; the daemon carries the orders out through the executor and the notification server.

What alpheus did is kept in memory only: a restart forgets it. What you did by hand is never undone,
and what you undid is never redone.

### Power saving

With `power_saver = 20`, once the battery is discharging and at or under 20 %, alpheus:

- sets the `power-saver` profile (`powerprofilesctl set power-saver`), and
- lowers the backlight by one step of the quick panel's brightness row (`[quick] step`), never below
  the row's minimum (`brightnessctl`, on the device `[osd] backlight` names, else the first one),
- tells you in a bubble ("Power saving", "Battery at 20 %: power saver on, screen dimmed"), only
  while alpheus's own notification server already serves (the `notifications` module): the key
  does not start it, and without it the bubble is dropped and never retried.

It acts once, on the edge: a level that wavers around the threshold never fires twice in one
discharge. It arms again only after the battery was charging, full or pending charge.

When the charger comes, the profile and the brightness alpheus changed go back, unless you changed
them in between:

- The profile goes back only if the active one is still `power-saver` and no other profile was seen
  since alpheus's own change was echoed by the daemon. A `power-saver` that was already on at the edge
  is yours: it is neither saved nor restored.
- The brightness goes back only if the level read now is the one alpheus set, give or take one step
  of the device's own scale (a screen with a maximum of 10 reads back in tens).
- Each is judged on its own: moving the screen by hand does not stop the profile coming back.

Without power-profiles-daemon only the brightness part runs; without a backlight only the profile
part; without a battery the key does nothing. A charge that cannot be read (`Unknown`) neither fires
nor re-arms, except when a line power device is online: then it counts as mains, so the battery
re-arms and the restore runs. With the mains absent or offline it does nothing.

## Configuration

See [`[auto]`](../configuration.md#auto). `power_saver` is an integer from 5 to 50.

## How it is built

`crates/alpheus-daemon/src/features/auto/`: `config.rs` (the table), `power.rs` (the pure machine),
`app.rs` (the glue: `AutoApp`, and `App::auto_feed` and `App::auto_run`). The machine never reads a
clock or a file: the glue judges a battery reading together with the profile of the same publish (the battery message is
kept until the profile message that follows it), and reads the backlight only when that can matter:
at the edge, or while a dimmed screen waits for the mains.

## Rules it keeps

- A log line is a fixed word (`auto: profile`, `auto: brightness`, with `could not start (<word>)`
  when the command did not start): never a percentage, a device or a command line
  (`auto_logs_carry_no_private_value`).
- The executor is the only way a command runs.
- Never fight the user (above); `power::tests` pin each case.

## What it costs

Without `power_saver`: nothing. With it: the battery and power-profile reads the quick panel and the
bar already use, a read of the backlight's two files only at the edge and at the restore, and no timer. It does not start the notification server.
