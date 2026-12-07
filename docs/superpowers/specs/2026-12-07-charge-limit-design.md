# Charge limit: keep a laptop that lives on mains below a full battery — design

Date: 2026-12-07. Status: validated by the owner on 2026-12-07. Source: the "Optimised charging" lead of
`docs/superpowers/notes/2026-12-06-feature-leads.md` (branch `docs/feature-leads`), ticked **wanted**.
Choices the owner did not state are marked **(my call)**.

## Intent

The owner's laptops are plugged in nearly all the time, at work and at home. A lithium battery held
at 100 % all day wears faster than one held around 80 %. alpheus should keep the charge under a cap
while on mains, show how worn the battery is, and give a one-gesture way out for the day the
laptop leaves with a full battery.

alpheus is public: on a machine whose firmware or UPower cannot limit the charge, nothing of this
shows and nothing of it runs.

## Goals

- Turn UPower's charge limit on (or off) from `bar.toml`, and keep it that way across restarts.
- A **Battery** row in the quick settings: the limit's state, the battery's health and cycle
  count, and a **Charge to 100 % until unplugged** button.
- The full charge is one-shot: the limit comes back by itself when the laptop is unplugged.

## Non-goals

- Learning the owner's habits (macOS's optimised charging that tops up before the usual unplug
  time): the laptops are on mains all day, a fixed cap answers the need.
- Choosing the thresholds. They are UPower's (from the system's udev hwdb, `CHARGE_LIMIT`, or the
  firmware's own); alpheus shows them, never writes them.
- "Smarter alerts": the owner reported nothing wrong with today's low-battery bubbles. Left in the
  leads note.
- A control center tab, a bar badge, a new hook. The bar's battery module is unchanged.

## Anti-goals (failure even if it "works")

- A root helper, a udev rule, or any write under `/sys`: alpheus acts only through UPower.
- Fighting another tool: with the key unset, alpheus never calls UPower to change the limit, so a
  user of GNOME, TLP or their own script keeps theirs.
- A limit left off forever: a "charge to 100 %" pressed and then a power-off without unplugging
  must not leave the battery at 100 % for good.
- A resident cost for a user without the key: no new connection, thread, timer or polling.

## Approaches

1. **UPower over D-Bus (picked by the owner).** `EnableChargeThreshold(b)` on the laptop's battery
   device; `ChargeThresholdSupported`, `ChargeThresholdEnabled`, `ChargeStartThreshold`,
   `ChargeEndThreshold`, `Capacity` and `ChargeCycles` read with the battery's other properties.
   UPower ≥ 1.90 (the owner's machines have 1.91.5). Its polkit action
   `org.freedesktop.UPower.enable-charging-limit` is `allow_active: yes` on NixOS: no password. It is
   what GNOME 48 does.
2. A configured command, as for the power profile (`tlp setcharge …`): open to any tool, but the
   state and the health would have to be read elsewhere, and the user writes the commands.
   Fragile for a public product.
3. Writing `charge_control_*_threshold` under `/sys`: needs a udev rule on each machine and fights
   UPower, which drives the same files. Ruled out.

## How it behaves

### Configuration

`[battery] charge_limit`, a boolean, **unset by default** (my call):

- unset: alpheus never changes the limit. The row still shows the state and the health when the
  battery supports a limit, without the button (nothing to undo).
- `true`: at start, and on every reconnection to UPower, alpheus turns the limit on if it is off.
- `false`: the same, turning it off.

Read at start, like the other `[battery]` keys. Needs the `battery` module (the source of the
readings): a config with the key but without `battery` is a config error, as `osd.kinds` `"dnd"`
is without `notifications`. It does **not** need `quick` (my call): the start rule and the unplug
rule are the daemon's, and only the row and its button need the panel.

### The quick settings row

Shown when UPower reports a present laptop battery with `ChargeThresholdSupported = true`. Hidden
otherwise (a desktop, an old UPower, a battery the kernel cannot limit). Placed right under the
power profile row (`Profile`, in `quick/rows.rs`), the other power row (my call).

Row text (English, my call):

| State | Row reads |
| --- | --- |
| limit on | `Limited to 80 %` (the end threshold; `Limited` when UPower gives none) |
| one-shot full charge in progress | `Charging to 100 %` |
| limit off | `No limit` |

`›` (Enter, →, a click) opens the detail:

```
 Battery            Limited to 80 %   ›
 ┌──────────────────────────────────────────┐
 │ Health          87 %  (277 cycles)       │
 │ Limit           75 – 80 %                │
 │ [ Charge to 100 % until unplugged ]      │
 └──────────────────────────────────────────┘
```

- **Health**: `Capacity`, rounded, a percentage of the design capacity. `(N cycles)` only when
  `ChargeCycles` ≥ 0. The whole line is hidden when `Capacity` is 0 or absent.
- **Limit**: `start – end %` when both are known; only `end %` when the start is unknown; the line
  is hidden when neither is.
- **The button** is there only with `charge_limit = true`, the limit on, and the laptop **on mains**
  (my call: on battery a full charge means nothing, and a press there would be undone at the next
  reading). While the one-shot is in progress it reads `Keep the limit` and puts the limit back at
  once (my call: a mistaken press is undone without unplugging).

### The one-shot full charge

- Pressing the button calls `EnableChargeThreshold(false)` and sets a flag held **in the daemon's
  memory only**.
- "Off mains" is the line power device's `Online = false` (type 1, `line_power_*`), **not** the
  display device's `State`: with the limit on, a full-at-the-cap battery can read pending-charge or
  pending-discharge while still plugged in, and must not count as unplugged. `upower::read` already
  fetches every enumerated device, the line power included, on each re-read; it only has to keep
  `Online` instead of skipping it.
- While the flag is set, the first reading with `Online = false` makes alpheus call
  `EnableChargeThreshold(true)` and clear the flag. An unplug always changes the display device's
  `State` (charging or full → discharging), which is a followed signal, so the re-read that sees
  `Online = false` comes without following the line power's own signals.
- Suspend: the flag survives a sleep. Unplugged while asleep, the first reading after resume (the
  display device's `State` has changed) sees `Online = false` and puts the limit back.
- A daemon restart (reboot, crash, session end) loses the flag; the start rule (`charge_limit =
  true` turns the limit on) puts it back. That is the guard against "a limit left off forever".
- No timer: an off-mains reading and the start are the only two moments the limit comes back.

### Errors

- A refused or failed call (polkit says no on a stricter distribution, UPower errors) leaves the
  state as UPower reports it; the row shows the real state, never the hoped-for one. The log is a
  fixed word: `battery: charge limit refused`.
- On a distribution whose policy asks for authentication, alpheus's own polkit agent shows its card;
  nothing special to do.

## How it is built (the parts decided)

- **Reads** on the existing read-only system-bus connection (`sources/dbus/upower.rs`). The
  threshold properties live on the laptop's **real** battery device
  (`/org/freedesktop/UPower/devices/battery_*`), not on the display device the bar reads today.
  `upower::read` already `GetAll`s every enumerated device, the real battery and the line power
  included, and skips them: it keeps their few properties instead. No new call. The battery model
  (`system.rs`, `Battery`) gains the limit state, thresholds, capacity, cycles and `on_mains`; the
  quick panel's `Live` (`quick/mod.rs`) gains the battery, from what the bar already holds.
- **Signals stay as they are** (my call). `upower_device_ignored` (`sources/dbus/signal.rs`) keeps
  dropping every `battery_*` and `line_power_*` signal, and its test
  (`upower_raw_battery_and_line_power_signals_are_dropped_display_device_carries_them`) is not
  touched: it guards against a signal storm. The real battery's properties are therefore as fresh
  as the last re-read, which comes with every percentage or state change of the display device
  (about once per percent), and alpheus re-reads once after each of its own calls is answered. The
  one case left stale: another tool flipping the limit while nothing else changes; the row catches
  up at the next percent. Accepted.
- **Writes** on a short-lived **acting connection**, on the pattern of Bluetooth's
  (`sources/dbus/bt_act.rs`): one pinned method, `EnableChargeThreshold`, built in one place,
  auto-start off, sent to UPower's unique name, opened for a call and closed after the answer. Unlike
  Bluetooth's, it is **owned by the daemon's D-Bus source, not by the panel**: the start rule and the
  unplug rule run with the panel closed. The read connection stays read-only
  (`sources/dbus/mod.rs`'s rule).
- **Several batteries** (a ThinkPad with BAT0 and BAT1): every present battery with
  `ChargeThresholdSupported` gets the same call; the row shows the state of the first in path order,
  and `Limited` holds only when all are limited (my call: a half-limited pair would silently miss
  the goal).
- **The start rule** opens that connection once when the read connection first sees the battery
  (and after a reconnection to UPower) and the state differs from the key; nothing is opened when
  they agree or the key is unset.
- Docs: `docs/features/quick-settings.md` (the row), `docs/configuration.md` (the key),
  `docs/decisions.md` (an entry: "The charge limit goes through UPower, and alpheus reasserts it at
  start"), `CHANGELOG.md`.

## Rules the tests enforce

- With `charge_limit` unset, no `EnableChargeThreshold` is ever sent (fake bus, every path through
  the row included).
- `true` at start with the limit off sends exactly one `EnableChargeThreshold(true)`; with the limit
  already on, none.
- The button sends `false`, then an unplug sends `true` once; a second unplug sends nothing.
- A reading with the display device at pending-charge or pending-discharge and the line power
  `Online = true` does not count as unplugged.
- The button is absent on battery; with two limitable batteries, both get each call.
- The existing BAT0 / line-power signal-drop test stays green and unchanged.
- A restart with the flag lost and the limit off sends `true` (the "left off forever" guard).
- The row is absent when `ChargeThresholdSupported` is false or absent.
- Guardrails in `tests/guardrails.rs`: the acting connection sends only the pinned method (counted
  as for Bluetooth); the new log lines are fixed words; no panicking path in the new D-Bus file.

## Cost

- Without the key: a few more properties kept from `GetAll` answers the daemon already receives on
  each re-read; no new signal, call, thread, timer or connection.
- With the key: one acting connection for the duration of a call, at start and on the rare press or
  unplug.
- Measured against `main` per `docs/measurements.md` (daemon PSS at start with and without the key).

## Decisions (my calls; each can be vetoed in one line)

1. `charge_limit` unset by default, and unset means "never touch".
2. The row shows the state and the health even with the key unset; only the button needs `true`.
3. The one-shot is undone at once by a second press (`Keep the limit`).
4. English row texts as in the table above.
5. The start rule also applies after a reconnection to UPower, not only at the daemon's start.
6. The key needs `battery`, not `quick`.
7. The row sits right under the power profile row.
8. The button is shown only on mains.
9. With several limitable batteries, all get the call.
10. No live signal from the real battery: its state refreshes with the display device's re-reads
    and after alpheus's own calls.

## Left to the builder

- The exact wording of the log lines and the config error, following the existing ones.
- How the acting connection hangs off the D-Bus source's loop (its fd, the answer, the re-read).
