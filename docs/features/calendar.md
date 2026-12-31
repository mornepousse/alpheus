# The calendar

A month grid under the clock, with optional world clocks and a read-only local `.ics` agenda.
This page says what it does, how to use it, how to configure it, how it is built, which rules the
tests enforce on it, and what it costs. It describes the code as it is today.

## What it does

A left click on the clock opens a popup under it with the current month as a grid of cells:

- the title (`October 2026`) centred in bold accent colour, then the weekday initials (`Mo Tu We`)
  dim, then the days;
- today inverted, like the active workspace;
- the first day of the week taken from the locale, Monday when the locale says nothing usable;
- optionally the ISO 8601 week number of each row, dim, on the left;
- only the weeks of the shown month, 4 to 6 rows (the popup's height follows them).

Two optional sections appear below the grid only when configured under `[clock]`:

- **Local agenda (`calendars`).** Local `.ics` files or folders (such as those synced outside
  alpheus by `vdirsyncer` or any CalDAV client) are read when the popup opens, in read-only mode
  with no network. Days with events are tinted in the accent colour, the selected day (today on
  open) is highlighted with the selection band, and its events are listed below a horizontal rule
  (all-day events first, then timed events in local time, up to 6 rows plus `+N more`). Common
  `RRULE` recurrences (`DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`, `INTERVAL`, `COUNT`, `UNTIL`,
  `BYDAY`, `BYMONTHDAY`, `BYMONTH`, `WKST`) and `EXDATE` exclusions are expanded only for the
  shown month.
- **World clocks (`zones`).** Up to 8 IANA time zones (such as `"UTC"`, `"America/New_York"`, or
  `"NYC=America/New_York"` for a short custom label) are read from the system zoneinfo database
  (`TZDIR`, `/etc/zoneinfo`, `/usr/share/zoneinfo`) when the popup opens and shown below a
  horizontal rule with `+1d` / `-1d` when their date differs from local today. While the popup
  stays open, the existing bar clock tick refreshes their minutes without touching disk.

The text is English, like the clock's. There is no network, and nothing is kept while the calendar
is closed: a `Calendar` (its month, loaded zones and parsed events) is built at each open and
dropped at close.

## Using it

- **Left click on the clock** opens the calendar; a second left click on the clock closes it.
- **← and →** show the previous and the next month. The **mouse wheel** over the popup does the
  same.
- **↑ and ↓** (or **Ctrl+P** and **Ctrl+N**) move the selected day when `[clock] calendars` is
  configured, crossing month boundaries automatically. **Left click on a day** selects that day.
- **Home** or **t** jumps back to today.
- **Esc**, or a click outside the popup, closes it.

The popup is opened with a grab (`Input::Grab`). [The bar page](bar.md) notes what that means for the bar's
keyboard on Hyprland.

## Configuration

In `bar.toml`, read at start (a change needs a restart of the bar).

| Key (under `[clock]`) | Default | Meaning |
| --- | --- | --- |
| `calendar` | `true` | a left click on the clock opens the calendar; `false` opens nothing |
| `week_numbers` | `false` | show the ISO week numbers on the left of the days |
| `zones` | `[]` | up to 8 world clocks shown under the grid (`"UTC"`, `"America/New_York"`, or `"NYC=America/New_York"`) |
| `calendars` | `[]` | up to 8 local `.ics` files or directories (`~/` allowed) read on open, read-only, no network |

The first day of the week is not configured: it comes from the locale's `LC_TIME` (`LC_ALL`,
`LC_TIME`, `LANG`, in glibc's order).

```toml
[clock]
week_numbers = true
zones = ["UTC", "NYC=America/New_York", "Asia/Tokyo"]
calendars = ["~/.local/share/calendars"]
```

## How it is built

The pure model lives in `crates/shell/alpheus-popups/src/calendar/` and its daemon glue in
`crates/shell/alpheus-daemon/src/features/calendar/`:

- `popup.rs`, `month.rs`, `dates.rs`, `locale.rs`: `Calendar` (the shown month, today, the first
  day, week numbers, loaded zones and agenda), `Month`, `iso_week`, and `locale_first_day` (the
  one function that reads the locale, with three small `unsafe` blocks that each say why they are
  sound). `Calendar::render` returns the popup's rows as cell grids and `Calendar::render_boxed`
  wraps them with horizontal rules between sections. Dates are worked out in `dates.rs` (days
  counted from 1 January 1970), with no date crate.
- `zones.rs`: pure-Rust RFC 8536 TZif (v1/v2/v3) and POSIX TZ footer parser, reading system
  zoneinfo files through `open_regular` with a 64 KiB cap per file and never mutating `TZ`.
- `ics.rs` and `rrule.rs`: bounded read-only RFC 5545 `.ics` reader (at most 512 files, 1 MiB per
  file, 4 MiB total, depth 4, symlinks inside walked directories skipped, at most 2,048 events) and
  month-window `RRULE` expander.
- `features/calendar/app.rs`: the wiring. `CalendarApp` holds `Option<Calendar>`, answers
  `toggle`, `key`, `pointer` and `tick` with `Out`, and drops everything on `closed`.

The tests live in `crates/shell/alpheus-popups/src/calendar/tests/` (`dates.rs`, `locale.rs`,
`month.rs`, `zones.rs`, `rrule.rs`, `ics.rs`, `popup.rs` and its snapshots in `snapshots/`) and at
the foot of `features/calendar/app.rs`.

**The path of a click.** The bar's click handler (`App::click` in `wayland/app/mod.rs`) finds the
clock's zone and calls `module_toggle` (`shell/popup/kinds.rs`), which calls `CalendarApp::toggle`.
Inside the popup a key reaches `CalendarApp::key`, a pointer event reaches `CalendarApp::pointer`,
and each bar clock tick reaches `CalendarApp::tick` (no-op while closed).

## Rules it keeps

- `the_tray_spawns_no_thread`: `alpheus-popups/calendar/` starts no thread, process or command.
- `render_normalises_out_of_range_fields`: `shown` and `first_day` are public fields, and `render`
  never panics whatever they hold.
- Privacy: no log line ever carries a zone label, a calendar file path or an event title; only
  `calendar shown YYYY-MM` and `calendar shows YYYY-MM` are logged.
- Bounded hostile input: corrupt TZif files (`corrupt_or_truncated_tzif_is_rejected_without_panicking`),
  malformed `RRULE` strings (`malformed_rrule_is_rejected_without_panicking`) and symlinked `.ics`
  files (`directory_loader_expands_tilde_reads_nested_ics_and_skips_symlinks_and_non_ics`) are
  handled without panicking or looping.
- The headless tests `menus::the_calendar_opens_on_the_clock_and_closes_on_escape_or_a_second_click`,
  `calendar_false_opens_nothing`, `an_open_calendar_is_repainted_too`,
  `an_output_going_away_closes_the_calendar`, `opening_the_launcher_closes_the_calendar` and
  `a_tray_menu_replaces_the_calendar` pin how it opens and closes.
- The reasons are in [decisions.md](../decisions.md): "The calendar is written in English, like the
  clock", "The calendar's first day comes from the locale, read at each open", "Calendar week
  numbers are ISO 8601", and "Calendar world clocks and local `.ics` agendas are read on open only".

## What it costs

The calendar has no figure of its own in [measurements](../measurements.md): it was measured with the tray's menus.

- **Closed:** nothing exists of it. Without a click on the clock nothing is built, no locale,
  zoneinfo or `.ics` file is read at start, and no timer or thread is added.
- **Open:** with `zones` and `calendars` left empty (the defaults), the layout and work are
  unchanged. When configured, zoneinfo and `.ics` files are read once at open (bounded to 64 KiB
  per zone file and 4 MiB total across `.ics` files) and freed at close; world clocks refresh on
  the bar's existing clock tick without re-reading disk.
- **Open and closed twenty times:** the tray's memory test cycles a menu and the calendar together
  and reads +32 KB in each of 3 runs (`popups_free_everything_on_close`).
