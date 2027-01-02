# Decisions

This file lists decisions that are settled: things alpheus does a certain way on purpose, and
the reason. It is not a history of how alpheus was built. Code comments point here when a rule
would otherwise look arbitrary to someone reading the code.

Entries are in the order they were written, the newest last. The wording is neutral: "decision",
not a person's name.

Only current decisions are here. An entry that a later one replaced moves whole to
[history/decisions-superseded.md](history/decisions-superseded.md), under a "Replaced by" line that
names the entry that took its place.

To add one, append an entry with this shape and point to it from the code that depends on it:

```
### <the decision, as a short sentence>

One or two sentences: what is decided, and why.

Date: <YYYY-MM-DD> · Source: <the tests or code that pin it>
```

An entry may carry one more line, `Status: awaiting confirmation at the trial`. It means the
decision was taken while the feature was built, it is to be confirmed once the feature has been
tried, and that has not been done yet; the line is removed when it has. An entry
with no `Status` line is settled.

Each feature's decisions are added when its code is brought to the house standard
(`docs/STYLE.md`); the features it covers have a page in `docs/features/` (listed in
[features/README.md](features/README.md)).

---

### The timer is drawn at rest

The `timer` module is in the default modules, and when nothing runs it still shows one dim
glyph. Without it the mouse would have nowhere to click to open the popup. `[timer] idle =
"hidden"` draws nothing at rest instead (the `alpheus-launch --timer popup` verb still opens the
popup).

Date: 2026-11-15 · Source: tests `the_chip_reads_minutes` and `timer_defaults_and_bounds`; headless `timer_a_click_opens_the_popup_and_enter_starts_a_countdown`

Status: awaiting confirmation at the trial

### The timer counts wall-clock time

A timer keeps its end (or its start) as a Unix time in milliseconds, not as a count of ticks. So
time that passes while the laptop sleeps counts: a countdown rings when the laptop wakes, and a
stopwatch has counted the sleep. A clock set backwards can make a countdown's time left look
longer than the countdown itself, so the time left is cut to the total.

Date: 2026-11-15 · Source: tests `the_time_left_is_clamped_and_each_kind_has_its_word` and `the_stopwatch_counts_and_caps`; headless `timer_survives_a_daemon_restart`

Status: awaiting confirmation at the trial

### One deadline, armed only while a timer runs

The timer uses one `DeadlineTimer` (a one-shot timer on the event loop), set to the next moment
anything about the timer changes: the end, or the next minute of the chip's text. An idle or
paused timer arms nothing, so the daemon sleeps. A one-second tick would wake the daemon 60 times
a minute for a chip that changes once.

Date: 2026-11-15 · Source: tests `next_change_follows_the_chip_or_the_seconds`, `the_wait_for_a_target_is_zero_when_past_and_never_overflows` and `a_deadline_already_armed_for_that_instant_stays`; guardrail `the_timer_is_wired_through_one_path`

Status: awaiting confirmation at the trial

### The clock's minute tick re-checks the timer

The deadline is a monotonic timer on the event loop, and monotonic timers do not run while the
laptop sleeps, so after a suspend it fires late. The clock module's tick is also
a timer on the loop; it is re-aimed at each wall-clock minute (at each second when the clock's
format shows seconds), so it is at most a minute away. It calls `timer_check_clock` as well, so an
end that passed during sleep is seen within a minute of waking.
A deadline that fires early only arms the next one.

Date: 2026-11-15 · Source: test `the_clock_check_applies_one_end_and_says_to_save`; guardrail `the_timer_is_wired_through_one_path`

Status: awaiting confirmation at the trial

### A late end is applied once

If the end of a Pomodoro phase passed long ago (a sleep, a stalled loop), it is applied once, and
the next phase starts at the moment the end is noticed, not at the old end. Otherwise one long
sleep would make several phases end one after another with a notification each.

Date: 2026-11-15 · Source: test `a_late_end_is_applied_once_and_the_next_phase_starts_now`

Status: awaiting confirmation at the trial

### A change applies a due end first

Before any change (a click, a key, a verb) the timer first applies an end that is already due. A
Pause or an Add after a resume therefore finds nothing to pause or extend, instead of pausing a
timer that has in fact already ended. `change_step` does this in one place, and `timer_do` must go
through it.

Date: 2026-11-15 · Source: test `a_due_end_is_applied_before_the_change`; guardrail `the_timer_is_wired_through_one_path`

Status: awaiting confirmation at the trial

### Under do-not-disturb the end goes to the history only

When do-not-disturb is on, a timer's end sends its notification to the server, which keeps it in
the history and counts it on the bell, but shows no bubble. The optional sound does not play. The
chip's `done` shows either way. The notification is sent only while alpheus's own server owns its
name, and is never kept for later: a late timer notice is noise.

Date: 2026-11-15 · Source: test `effects_follow_dnd_serving_and_the_sound`; headless `timer_under_dnd_ends_without_bubble_or_sound`

Status: awaiting confirmation at the trial

### The 24-hour stopwatch stop is silent

A stopwatch stops itself, paused, after a day. That writes one log line and notifies nothing.

Date: 2026-11-15 · Source: tests `the_stopwatch_counts_and_caps` and `each_end_has_its_fixed_log_line`

Status: awaiting confirmation at the trial

### `done` is cleared by looking, and is never saved

After a countdown or a Pomodoro set ends, the chip reads `done` until someone looks at it:
opening the popup, a middle click, any `--timer` verb or starting a new timer clears it. An end
that the popup showed counts as seen when the popup closes. `done` is not written to the state
file, so it does not come back after a restart.

Date: 2026-11-15 · Source: tests `a_new_start_replaces_whatever_runs_and_seen_clears_done`, `closing_the_popup_dismisses_a_done_chip_only` and `the_saved_line_round_trips`; headless `timer_an_end_seen_in_the_open_popup_is_seen`

Status: awaiting confirmation at the trial

### The state file is hostile input

The timer's state file is read back at start as if someone else had written it: exact fields,
digits only, every length within its bounds, a running end at most 25 hours ahead, a round from 1
to 12. Anything else is dropped with one log line, and the timer starts idle. The code that reads
it never panics (clippy denies it, see the crate's `lib.rs`).

Date: 2026-11-15 · Source: tests `parse_saved_refuses_what_is_out_of_bounds` and `loading_reads_a_good_file_drops_a_bad_one_and_ends_silently`; clippy's `unwrap_used`, `expect_used` and `panic` lints

Status: awaiting confirmation at the trial

### The popup lists what the state allows

The popup offers only the actions that make sense now: an idle timer offers to start one of the
three kinds, a countdown offers Pause or Resume, Add 1 min and Stop, a Pomodoro offers Skip
instead of Add, a stopwatch only Pause or Resume and Stop. The first action is selected when the
popup opens, and again whenever the list changes. It stays open after an action. Stop asks no
question and a new start replaces whatever runs.

Date: 2026-11-15 · Source: tests `the_items_follow_the_state` and `follow_resets_the_selection_when_the_items_change` (`crates/shell/alpheus-timer/src/popup/tests/`)

Status: awaiting confirmation at the trial

### The popup's one-second tick exists only while it is open

While the popup is open and a timer runs, the time in it counts each second, through the same one
deadline. When the popup closes, by any way, the tick goes with it (the popup's `closed` hook
re-sets the deadline). With the popup closed the chip changes at most once a minute.

Date: 2026-11-15 · Source: guardrail `the_timer_popup_closing_drops_its_tick_and_sees_the_end`; headless `timer_the_popups_second_tick_stops_at_close`

Status: awaiting confirmation at the trial

### The verb opens the popup under the chip

`alpheus-launch --timer popup` opens the popup under the chip on the focused output's bar, or
under the bar's right end when the chip is hidden, taking the keyboard without a grab. A second
verb within 250 ms of the one that opened it is ignored, because some compositors fire a key bind
twice (Hyprland re-fires a press bind).

Date: 2026-11-15 · Source: headless `timer_popup_verb_opens_and_closes_it`; `TOGGLE_DEBOUNCE` in `shell/debounce.rs`

Status: awaiting confirmation at the trial

### Logs carry fixed words and numbers only

The timer's log lines are fixed words (`timer: paused`, `timer: countdown ended`) and numbers. They
never hold the sound's command, a path, or an error's own text, since any of these can name the
user. A failed start of the sound logs a kind word only (`not found`, `timeout`, `io`). The rule is
the daemon's, not the timer's: the power menu (`power: power off could not start (not found)`), the
resources popup's `Monitor…` row, the quick panel (`quick: <what> could not start (<kind word>)`,
the `what` word of the action, never the program) and the right click on a module (`action: could
not start (<kind word>)`) all log the entry's word and the executor error's kind word, never the
command, the program, the arguments or the error's own text. Every other line that used to print a
system error (`{e}`, `{e:?}`) logs `log::error_word` or `log::kind_word` instead: an OS message can
quote a path, and so can a library's. A source thread that panics logs `source down: panic` and
nothing the panic carried; the daemon-wide hook already logged its thread and place. The guardrail
`no_log_line_names_a_program_an_error_text_or_a_panic_payload` reads every production line and keeps
a short list of lines that format an error for a reader that is not the log (the launcher's box, a
client's reply, the errors that cross a thread and become a word before a `log(` sees them, and the
panic messages the hook never prints). The media lines follow it: `media popup shown` and the
"players already followed" line name neither the track, the artist nor the player; the headless
tests read the popup from the grid.

Four exceptions are kept, approved by the maintainer on 2026-11-24, because each is the user's own
or is not private: the output's connector name in `bar placed on` and `bar removed from` (a
connector such as `DP-1`, never a monitor's make or model); the config parser's message for
`bar.toml` and `launcher.toml` (the user's own file, which can quote a value of it); the user's own
labels for launcher sources and sensor patterns; and UPower's validated D-Bus error name.

Date: 2026-11-15 (extended 2026-11-24: the whole daemon) · Source: guardrail `no_log_line_names_a_program_an_error_text_or_a_panic_payload`; tests `each_end_has_its_fixed_log_line`, `change_lines_are_fixed_words`, `the_sound_spawns_its_argv_and_logs_no_command`, `an_entry_spawns_its_command_and_logs_its_word_only` and `spawn_monitor_logs_without_the_command`

Status: awaiting confirmation at the trial (the timer part)

### A source that is down is not a state

A value that becomes unknown because its source went away is not taken for a state, and each
consumer answers in its own way:

- **Hooks:** a source going down (the system bus closing, NetworkManager or BlueZ leaving the bus,
  a missing reading) fires nothing and keeps the seed; the next real value is compared with it. Of
  the battery events, only `battery_charge` ignores `unknown`: `battery_level` still fires, and its
  `ALPHEUS_CHARGE` may read `unknown`.
- **The `failed` count:** the last known value is kept and the notice is not re-armed. Only a count
  that was never known is absent, and the `failed` module draws nothing then rather than a
  placeholder.

The bar's other modules do not keep their value: the network, Bluetooth and battery modules show
`–` while their bus is out.

Date: 2026-11-15 · Source: tests `a_source_down_is_not_a_state`, `the_sound_source_going_down_fires_nothing`, `the_compositor_going_down_keeps_only_the_screen` (`features/hooks/tests/hooks.rs`) and `an_unknown_total_changes_nothing` (`crates/shell/alpheus-notify/src/failed/tests/notice.rs`)

### The failed-units count is pushed by a subscription, and read on triggers when it is off

systemd sends the Manager's `PropertiesChanged` only while some client has called `Subscribe()`, so
without it no signal about the count arrives. `[failed] subscribe` is `true` by default: the icon is
instant, and the cost lands on systemd and dbus-daemon (a signal per unit change to every
subscriber), not on alpheus. While subscribed, the read added to another domain's wake-up is
skipped, since systemd pushes the change. With `subscribe = false` the count is read on triggers:
session start, resume, `alpheus-launch --failed-refresh`, and a read added to another domain's
wake-up at most once a minute. No timer is added for it, either way.

Date: 2026-11-24 · Source: the maintainer's choice at the trial of the diagnostics work: an instant icon is worth a signal per unit change on systemd and dbus-daemon. It replaces the 2026-11-22 entry that read the count on triggers and made `Subscribe` off by default; tests `the_client_subscribes_once_unless_subscribe_is_off`, `an_already_subscribed_manager_counts_as_subscribed` and `the_managers_signal_reads_the_count_again`; headless `failed_refresh_rereads_the_user_count_unsubscribed`

### The failed-units count is asked for one property, never the whole interface

The count is a `Get` of `NFailedUnits` on the Manager object, on the owner's unique name. A
`GetAll` of the Manager would also carry its environment, which may hold secrets, so the call
builder refuses any other interface and property pair, and the daemon never reads a unit name: it
counts, it does not list.

Date: 2026-11-21 · Source: guardrails `the_user_manager_is_asked_for_one_property_and_subscribed_to` and `no_acting_systemd1_method_in_the_daemon`; test `the_client_asks_for_the_owner_then_reads_the_count`

### The failed-units notice waits for both managers

`[failed] notify` sends one notice when the total rises above the last total notified, and a total
of 0 re-arms it. The notice waits until the system manager and the user manager have each answered
once (a manager nobody will ask, with `user_units = false` or no session bus, is not waited for),
so the first notice carries the whole total and not half of it. Like the battery alerts, it counts
as given only while alpheus's own notification server is serving, and the latest total is offered
again when the server starts.

Date: 2026-11-21 · Source: tests `a_notice_waits_until_both_managers_answered_once`, `a_notice_goes_on_a_rise_and_is_rearmed_at_zero`, `a_notice_waits_for_the_server` and `a_notice_offered_again_after_settling_carries_the_total`

### The bar has no ignore list for failed units

A unit that fails at every boot keeps `󰀦 1` on the bar until it is fixed or reset (the Diagnostics tab's
`c`). An ignore list would need the daemon to list units and read their names, which it never
does (see "The failed-units count is asked for one property, never the whole interface").

Date: 2026-11-22 · Source: the count is a number and never a list: test `the_total_adds_the_known_counts`; guardrails `the_user_manager_is_asked_for_one_property_and_subscribed_to` and `no_acting_systemd1_method_in_the_daemon`

### A hook fires on a change, never for the state at start

Each event's first observed value is a seed and never fires, and for the first 3 seconds after the
daemon starts (`QUIET`) any change only moves the seed, so that the state at start never fires a
hook. The window covers the portal's first answer, the first PipeWire graph, a camera held across a
restart and a profile applied at start. `started` is the one event that ignores the window. The
window is a timestamp compared when an edge arrives, never a timer.

Date: 2026-11-15 · Source: tests `the_first_value_of_each_event_is_a_seed_and_never_fires`, `edges_inside_the_quiet_window_only_move_the_seed`, `started_ignores_the_quiet_window` and `the_quiet_window_is_marked_once_when_it_ends`

### A hook's data reaches it through the environment, never the arguments

The event's data is given as `ALPHEUS_*` environment variables. No placeholder is expanded in the
command, and `~` and `$VAR` are not expanded either (a hook that wants a shell is `["sh", "-c",
"…"]`). Placeholders such as `{device}` were rejected as an injection surface: a device or profile
name comes from outside and must never become an argument or a shell word. The names handed over
are cleaned and cut to 255 bytes, and no hook log line ever holds a command, a variable or a name.

Date: 2026-11-15 · Source: tests `the_environment_of_each_event`, `the_argv_never_holds_event_data`, `a_hostile_device_name_is_cleaned_and_cut` and `a_hook_never_inherits_a_variable_its_event_does_not_set`; guardrail `hook_logs_carry_fixed_words_only`

### Each hook has a token bucket

Per event, 5 runs may happen at once, then one more every 3 seconds. A run without a token is
dropped, not queued, and the first drop of an episode logs one `throttled` line. A source that
flaps (a dock plugging in a loop, a radio bouncing) therefore costs at most that. The bucket is a
timestamp compared when the event arrives, not a timer.

Date: 2026-11-15 · Source: tests `the_bucket_gives_five_then_one_every_three_seconds` and `a_throttled_event_is_said_once_per_episode`; headless `hooks_a_flapping_event_is_throttled`

### A hook never adds a source

Events come from what the configured modules already read, an OSD kind's source included (the
`bluetooth` kind starts BlueZ, so a `bluetooth` hook fires with it). An event nothing reads never
fires, and the daemon says so once at start (`hooks: <event> never fires (needs <modules>)`). A hook
on `bluetooth` with no Bluetooth module would otherwise make the daemon read BlueZ: a cost hidden
behind a hook.

Date: 2026-11-15 · Source: tests `an_event_is_read_only_when_its_modules_are_in_modules`, `the_start_lines_name_each_hook_that_never_fires` and `the_start_lines_count_the_source_an_osd_kind_starts`; headless `hooks_say_what_never_fires`

### A hook runs in its own systemd scope

A hook is started like the launcher starts an app: in `systemd-run --user --scope --quiet
--collect --` when a user manager runs, and detached on its own otherwise, or when `systemd-run`
is missing. The hook therefore never dies with the bar, and a restart of the bar never kills it.
The choice is made once at start. alpheus never waits for a hook, reads its output or kills it.

Date: 2026-11-15 · Source: tests `a_hook_runs_in_a_systemd_scope`, `a_hook_runs_detached_when_asked_to` and `a_hook_runs_detached_when_systemd_run_is_missing`

### The calendar is written in English, like the clock

The month title (`October 2026`) and the weekday initials (`Mo Tu We`) are in English, as the
clock's text is.

Date: 2026-10-05 · Source: test `the_day_and_month_names_are_english` (`alpheus-common/src/local_time/tests/clock.rs`)

### The calendar's first day comes from the locale, read at each open

The first day of the week is the locale's `LC_TIME` setting. The `C` and `POSIX` locales, or a
locale that cannot be read, give Monday (ISO 8601). The locale is read each time the calendar
opens, through `newlocale`, `nl_langinfo_l` and `freelocale`: this is thread-safe, changes no
global locale, and nothing is kept while the calendar is closed.

Date: 2026-10-05 · Source: tests `the_first_day_comes_from_the_locale_fields_and_unreadable_ones_give_monday` and `locale_first_day_reads_lc_time` (`tests/calendar_locale.rs`)

### Calendar week numbers are ISO 8601

When `[clock] week_numbers` is on, the numbers are ISO 8601 weeks. In a calendar whose week starts
on Sunday, a row shows the ISO week of its Monday.

Date: 2026-10-05 · Source: tests `week_numbers_show_the_iso_week_of_each_rows_monday` and `iso_week_numbers_are_right_at_the_edges_of_a_year`

### The power menu runs the `[quick]` commands, and `[power]` adds rows

The ⏻ menu runs `[quick]`'s `lock`, `logout`, `reboot` and `poweroff`, the commands the quick
panel's session buttons run, so one setting serves both. An entry whose command is empty is not
shown. alpheus never handles sleep, so there is no suspend or hibernate entry.

Reversed in part on 2026-11-27: this entry was "The power menu runs the `[quick]` commands and has
no setting of its own", saying a `[power]` table would only repeat them. The menu still runs them,
and `[power]` now adds up to eight rows of the user's own after them (`[[power.entry]]`: a name,
an icon, an argv, whether it asks first) and can hide the four (`builtins = false`), because the
owner's custom logout and lock need rows beside or instead of the fixed ones, and a `[quick]`
command could not hold two lock rows or a differently named one. `[quick]` is not repeated: the
fixed rows keep reading it. The menu and its button exist when any row does, fixed or user.

Date: 2026-10-13, amended 2026-11-27 · Source: tests `the_rows_follow_the_commands_in_order_and_none_means_no_menu`, `power_defaults_change_nothing`, `user_rows_follow_the_fixed_ones_in_file_order`, `builtins_false_hides_the_four_rows`, `the_button_shows_with_user_rows_only`, `an_entry_spawns_its_command_and_logs_its_word_only` and `the_verb_is_refused_only_without_any_session_command`

### A user row of the power menu never sleeps

A `[[power.entry]]` whose `run` holds `suspend`, `hibernate`, `hybrid-sleep`, `dpms`, niri's
`power-off-monitors` or `wlopm` anywhere in any argument, in any case, makes `bar.toml` invalid,
with the reason, as every refused key does. A user row would otherwise be a way round "alpheus never
handles sleep or the screens' power": the menu is alpheus's, so what it runs is too. The match is on
words inside arguments, so `["sh", "-c", "… hibernate"]` is caught; a script that sleeps without
naming it is the user's own and cannot be seen. The source matches the stem `dpm`, because the
guardrail `output_power_management_never_appears` keeps the word itself out of every source file; a
guardrail test outside the sources checks the word. Niri's `power-off-monitors` and the `wlopm` tool
are refused the same way (the owner's decision 12, 2026-11-27); Sway's `output … power off` stays
allowed, its words being too common to spot without refusing harmless rows. A row that asks first
(`confirm = true`) follows the same rule as Reboot: a second activation 0.4 s to 3 s later.

Date: 2026-11-27 · Source: tests `a_power_entry_naming_sleep_makes_bar_toml_invalid` (`crates/shell/alpheus-config/src/bar/tests/power_config.rs`) and guardrails `a_power_entry_naming_sleep_or_dpms_makes_bar_toml_invalid` and `every_power_menu_activation_is_a_configured_session`; `check_power`

### The power menu's countdown lives and dies with the menu

`[power] countdown` (and a row's own `countdown`) turns the run of a row into a countdown: the row
reads `⏻ Power off in 5 s · Esc` in the warning colour and runs at 0. It is a field of the menu's
model (`Power::counting`), so closing the menu by any route drops it, and its one-second ticks use
the menu's own `DeadlineTimer`, armed only while a question or a countdown is pending: no new
timer, no wake-up at rest. Esc cancels it and leaves the menu open, so a hand that reached for
Esc too late does not also lose the menu; a second Esc closes. Any other key or a hover or
press on another row cancels it and does nothing else (a press never runs a second row). Enter
and Space do nothing, because the key that confirmed may still be down or pressed twice. The
global countdown applies to the rows that ask; a row's own applies whether it asks or not, and
counts from its activation when it does not ask. Decision Q2 (a) of the session menu design: no
countdown on the quick panel's buttons.

Date: 2026-11-27 · Source: tests `the_confirming_activation_starts_the_countdown`, `the_countdown_steps_each_second_then_runs`, `esc_cancels_the_countdown_and_runs_nothing`, `enter_and_space_during_the_countdown_do_nothing`, `any_other_key_or_a_hover_elsewhere_cancels_it`, `a_rows_own_countdown_overrides_the_global_one`, `countdown_zero_runs_at_once`, `the_countdown_logs_its_start_and_its_cancel_in_fixed_words`; guardrails `power_countdown_closed_popup_disarms_the_timer` and `every_power_menu_activation_is_a_configured_session`; headless `power_countdown_escape_runs_nothing`, `power_countdown_runs_at_its_end`; memory `at_rest_no_wakeups_after_the_power_menu`, `power_countdown_wakes_once_a_second`

### Reboot and power off ask first, and a second activation confirms from 0.4 s to 3 s

Lock and Log out run at once. Reboot and Power off turn their row into `Reboot? ⏎` or
`Power off? ⏎` in the warning colour; a second activation runs the command only from 0.4 s after the
question appeared and until 3 s after it, so a double click or a double Enter never confirms. Moving
the selection, hovering or pressing another entry, any other key, or 3 s passing cancels the
question. The rule is two functions, `confirm::activate` and `confirm::expire`, shared with the
quick panel, so the panel and the menu cannot drift apart.

Date: 2026-10-13 · Source: tests `power_off_asks_and_a_second_activation_confirms_it`, `moving_another_entry_a_key_or_3_s_cancel_the_question` and `reboot_and_power_off_ask_then_confirm_from_0_4_s_until_3_s` (`launch/tests/confirm.rs`); headless `power_two_enters_a_tenth_of_a_second_apart_run_nothing`

Status: awaiting confirmation at the trial for one part, any other key cancelling the question; the 0.4 s to 3 s rule is settled

### The first row is selected when a popup opens

Every bar popup with a list selects its first row at open (the notifications panel: the newest
entry; the power menu: Lock; the resources popup: `Monitor…`), and hovering a row selects it; a
selection is clamped and never wraps, as in every alpheus list. This replaces the 2026-10-13 rule
that the power menu opened with nothing selected (as in a tray menu), which made ↓ the first key of
every menu and left the popups answering differently: the owner chose one rule for all of them
(consistency plan, 2026-12-17). Enter at once therefore acts on the first row; Reboot and Power off
are never first, and ask anyway.

Date: 2026-12-17 · Source: tests `power_menu_opens_on_its_first_row`, `resources_popup_opens_on_its_first_row`, `media_hover_selects_the_button`, `quick_hover_selects_the_row`; headless `power_a_click_opens_the_menu_and_enter_locks`

Status: awaiting confirmation at the trial

### A held key repeats only to move, in the power menu

The keyboard's auto-repeat moves the selection but never activates: a held Enter acts once. Without
this the repeat would arrive inside the 0.4 s to 3 s window and confirm the question that the
first Enter had just asked. The wheel and the right and middle buttons do nothing in the menu.

Date: 2026-10-13 · Source: tests `a_held_enter_acts_once` and `the_pointer_selects_and_presses_entries_only`

Status: awaiting confirmation at the trial

### A digit picks a power row, and the same digit confirms

The keys 1 to 9 select their row and activate it, under the same rule as Enter: a row that does
not ask runs at once; a row that asks (Reboot, Power off, a `confirm` row) asks, and the same
digit 0.4 s to 3 s later confirms. So `4` `4` powers off, never a lone `4`, and a quick double
press never confirms. Another digit moves to its row and asks that row's own question, and a held
digit never acts (the repeat rule above). A digit past the rows is any other key. Each of rows 1
to 9 shows its digit in a capsule at its right, outside the selection band, and the menu's width
follows its longest text (label, question or countdown line) instead of a fixed 16 cells, so a
24-character name shows whole and the popup keeps one size. Decision Q5 (a) of the session menu
design.

The top row's keys are read by position (evdev `KEY_1` to `KEY_9`) while the menu is open, so on
AZERTY the `&` key is 1 without Shift; the typed character still counts too, so the keypad with
NumLock and QWERTY's digits work as before. Only the power menu reads a key by position: every other
box follows the layout (`keys.rs`), because a letter or a word must mean what the user chose, while
a row number is a place on the keyboard. Only a top-row key that types no character, or one that
is not an ASCII letter or digit, is read by position: a typed ASCII letter or digit is that
character and a named key (an arrow, Enter, Esc) keeps its meaning, whatever code it came on,
because a virtual keyboard (wtype, squeekboard) numbers its keys as it likes, and a letter it sent
on code 3 read as row 2 could run Log out (which does not ask) at once. The layouts whose top row
needs this type punctuation or accented letters there (AZERTY, Bépo, Czech, programmer Dvorak),
never an ASCII letter, so the rule keeps them. The risk left: a virtual keyboard that sends ASCII
punctuation on the top row's codes is still read as a row digit while the menu is open, so a row
that does not ask may run at once; rows that ask still need a second press. The owner's decision 11
(2026-11-27), after the first version needed Shift on AZERTY.

Date: 2026-11-27 · Source: tests `a_digit_runs_a_row_that_does_not_ask`, `a_digit_on_a_row_that_asks_needs_the_same_digit_again`, `a_held_digit_never_acts`, `rows_past_nine_have_no_capsule`, `the_width_fits_the_longest_row`, `the_top_rows_keys_are_digits_by_position`, `the_power_menu_reads_the_top_rows_digits_by_position`; guardrail `every_power_menu_activation_is_a_configured_session` (digits among its keys); headless `power_a_digit_runs_a_user_row`

### The power menu has its own timer

The question's 3 s expiry uses a `DeadlineTimer` of the menu's own, armed only while a question is
pending and released whatever closes the menu. The quick panel's timer is not reused, because that
one may still serve a followed Wi-Fi attempt after its panel has closed.

Date: 2026-10-13 · Source: guardrail `the_power_menu_lets_go_of_its_timer_and_runs_only_its_entry`; headless `power_escape_closes_it_with_its_question_and_nothing_stays_awake`

### `alpheus-launch --power` opens the menu without a grab

The verb opens the menu under the bar's right end on the focused output and takes the keyboard
without a grab: a verb has no pointer press to grab with, exactly as `--quick` does. It works
whether or not the `power` module is in `modules`, and is refused (exit 2) only when no `[quick]`
session command is set or no bar can anchor the menu; both are decided before an open launcher is
closed. A second verb closes the menu, except within 250 ms of its own open (some compositors fire a key bind twice:
Hyprland re-fires a press bind).

Date: 2026-11-21 · Source: tests `the_verb_is_refused_only_without_any_session_command` and `the_verb_is_refused_without_a_bar_to_open_under`; headless `power_verb_opens_and_closes_the_menu`; `TOGGLE_DEBOUNCE` in `shell/debounce.rs`

### The resources history is kept always, as whole samples

While the `resources` module is on, the bar keeps a ring of the last 60 samples (about 3.3 KB, written
in place on the existing tick, with no allocation after start), whether or not the popup is open.
The popup therefore opens on a graph that is already full. A ring filled only while the popup is
open would save those 3.3 KB but open on an empty graph that takes a minute or two to say anything.
Every pass is stored, including one with no reading, so a missing reading is a gap in the graph and
the time axis never shifts.

The bound pinned by `the_history_stays_small` was 3 KiB; the owner approved 4 KiB on 2026-11-27 so the
sample can carry the GPU, its video memory and four disks (+8 bytes per sample, 48 to 56: a 56-byte
sample makes the ring 3,376 bytes, above 3,072). The anonymous-memory bound of the memory test is
unchanged.

Date: 2026-11-15 · Source: tests `the_ring_keeps_the_last_sixty_and_push_reports_last_only` and `the_history_stays_small` (`system.rs`); memory `resources_popup_pss_idle_open_and_closed`

Status: awaiting confirmation at the trial

### The resources popup spans 60 times the interval

The popup's samples come at the same cadence, `[resources] interval`, whether it is open or closed,
so its 60 samples span `60 × interval` seconds and the header reads `last {interval} min` (two
minutes at the default of 2 s, one at `interval = 1`). A faster tick while the popup is open would
mix two spacings in one ring and need the timer re-armed on every open and close.

Date: 2026-11-15 · Source: test `the_header_span_follows_the_interval`

Status: awaiting confirmation at the trial

### Every resources item keeps its block in the popup

Each item of `[resources] show` has its block in the popup, in the order written, whether or not it
has a figure at that moment (a dash and an empty graph stand in), so the popup keeps its size while
it is open and a reading that appears or goes never resizes it.

Date: 2026-11-15 · Source: tests `an_item_with_no_figure_keeps_its_block_so_the_size_never_changes` and `the_default_items_give_a_header_three_blocks_and_the_monitor_row`

Status: awaiting confirmation at the trial

### Each resources graph has a set scale; the network's follows its peak, with a floor

CPU and disk graphs run from 0 to 100 %, memory from 0 to the machine's total, temperature and GPU
from 0 to 100 °C (clamped). The network graph shares one scale between download and upload, the
highest rate of either in the ring, never below 128 KiB/s, so that an idle link does not fill the
graph with noise. A point is in permille of the scale, rounded down, at most 1000.

Date: 2026-11-15 · Source: tests `each_item_scales_to_permille_and_the_edges_never_overflow_or_divide_by_zero` and `the_network_top_skips_a_sample_with_no_reading_and_goes_on`

Status: awaiting confirmation at the trial

### The resources popup has no timer of its own

The popup repaints on each tick of the bar's resources timer, and only while it is the open popup;
a tick with the popup closed paints nothing. It owns no timer, so opening it adds no wake-up, and
the reading is applied to the bar before the popup is repainted.

Date: 2026-11-15 · Source: guardrail `a_resources_tick_repaints_only_an_open_popup_after_applying_the_reading`; memory `at_rest_no_wakeups_after_the_resources_popup`

Status: awaiting confirmation at the trial

### The left click opens the resources popup and the right click runs `[actions] resources`

A left click on the resources module opens the popup, which has a `Monitor…` row that runs
`[actions] resources`; the right click runs the same command directly. It was the left click's job
before the popup existed. The command is required: an empty `[actions] resources` refuses the file
(2026-12-29, a command from a file is an Argv), so the row is always there.

Date: 2026-11-15 · Source: tests `resources_left_opens_the_popup_right_runs_the_monitor` and `actions_and_resources_defaults_and_settings`; headless `resources_escape_closes_and_right_click_runs_the_monitor`

Status: awaiting confirmation at the trial

### The active media player is the pinned one, else the best status

A player chosen in the media popup stays the active one while it exists and is not stopped.
Otherwise the active player is the one with the best status (playing over paused; a stopped player
is never shown), and a tie goes to the player whose status changed last. Players the `ignore` list
names are never queried, so they never count. (The reason for the order is not recorded.)

Date: 2026-10-08 · Source: tests `a_pinned_player_stays_active_until_it_stops_or_leaves`, `playing_beats_paused_and_a_tie_goes_to_the_latest_change` and `playerctld_is_always_ignored_then_the_substrings`; `ignored_names_and_playerctld_are_never_queried` (`tests/media_private_bus.rs`)

### One connection owning two MPRIS names keeps the first

Players are matched to signals by the unique name of their connection, because a signal carries
only that. So when one connection owns two MPRIS names, only the first is followed, and the second
is refused like a name already known. A 17th player is refused too.

Date: 2026-10-08 · Source: test `the_17th_player_is_refused_and_a_name_counts_once`; `Players::add`

### The media popup computes the position, and reads it only while open

MPRIS does not signal the playback position. The popup works it out as the last position read, plus
the time since, times the rate, while the player plays, and cuts it to the track's length. The
position is read with one call when the popup or the notification panel opens, on `Seeked`, and
when the status, the track or the rate changes while one is open; closed, it stays unknown. The
`Seeked` rule is on the bus only while one is open, and the 1 s redraw timer exists only while one
is shown and the active player plays: no polling, no wake-up at rest.

Date: 2026-10-08 · Source: tests `the_position_runs_at_the_rate_while_playing_and_is_clamped`, `a_status_track_or_rate_change_forgets_the_position`, `the_tick_runs_only_while_open_playing_and_before_the_end` and `an_unknown_position_never_ticks`

### A player is labelled by its identity, else by its name

The popup's list, and the bar's last fallback for a title, name a player by its `Identity` when it
has one, and otherwise by the first label after `org.mpris.MediaPlayer2.` (`vlc` for
`org.mpris.MediaPlayer2.vlc.instance42`). (The reason is not recorded.)

Date: 2026-10-08 · Source: tests `identity_is_cleaned_and_a_blank_one_is_none` and `the_title_falls_back_to_the_url_then_the_name`

### A paused player's module is fully dim

On the bar, `▶ Title` takes the module's purple (as `module_colors` says) while the player plays;
`⏸ Title` is dim as a whole, whatever `module_colors` says. A state wins over the hue, as it does
for the other modules.

Date: 2026-10-08 · Source: test `media_takes_the_purple_by_module_colours_and_paused_stays_dim` (`layout/tests/segments.rs`)

### Media titles are cut by display width, never inside a cluster

The title is cut to `title_max` cells and ends with `…`. Width is counted per character as the grid
counts it, after putting the text in NFC form, and a cut never falls inside a cluster (a combining
mark, a variation selector or a skin tone after its base, a ZWJ sequence, a flag's two regional
indicators). It is written by hand on the `unicode-width` crate the daemon already uses, so that no
dependency is added.

Date: 2026-10-08 · Source: tests `truncation_counts_cells_like_the_grid` and `truncation_never_splits_a_cluster`; `truncate_title`

### The microphone pill shows only when its mute flips

The OSD shows the default source only when its mute state flips, with the level the source has
then. A change of its level never shows: WebRTC apps move the capture gain during calls, and the
pill would pop all through one. The sound source publishes no microphone level change alone, so a
call wakes nothing. A message that changes both the sink and the microphone shows the sink.

Date: 2026-10-09 · Source: tests `the_microphone_shows_only_when_its_mute_flips` and `the_microphone_and_the_brightness_pills`; headless `osd_the_microphone_and_a_default_sink_switch_show_their_pills`

### A sound change within a second of a start or a new default device shows nothing

The first state after `pw-dump` (re)starts is a baseline and never shows. Each stream (sink,
source) has its own 1 s grace, started by that baseline and by its default appearing, going or being
switched: a change inside it shows nothing, since the levels of a new default settle in silence
(WirePlumber restores them). The end of the second counts as outside it. While the sink's name card
is on screen, a change inside it updates the card. The switch itself shows the card, unless an
earlier grace is running; a card waiting for a volume that arrives inside the second shows then.

Date: 2026-10-09 · Source: tests `nothing_shows_within_the_grace_and_a_change_at_its_end_does`, `the_first_state_is_the_baseline_and_a_restart_takes_a_new_one`, `a_shown_card_follows_a_switch_and_a_level_inside_the_grace` and `a_switch_before_its_volume_shows_the_card_once_the_volume_is_known`; `side` in `features/osd/mod.rs`

### The OSD counts a volume change in whole percent

A change is worth a sink pill when the mute flipped or the integer percent differs. The sound model
publishes whole percents (as wpctl and the bar show them), so a level that moved by less than half
a point never reaches the OSD. Carrying tenths would publish, and wake the loop, for changes nobody
can see.

Date: 2026-10-09 · Source: test `only_a_moved_level_or_a_flipped_mute_shows`

### Brightness is shown on request, read once

The brightness pill comes only from `alpheus-launch --osd brightness`, which reads the backlight's
`brightness` and `max_brightness` once, then shows the pill. Nothing watches the backlight and
the OSD never writes it (the quick panel's slider changes it, through `brightnessctl`): the user's
brightness key keeps changing it the same way and then calls the verb. A watcher would pop the pill each time hypridle dims and restores the
screen.

Date: 2026-10-09 · Source: test `the_backlight_level_is_a_small_integer_or_nothing`; headless `osd_the_brightness_verb_reads_the_fake_backlight_and_shows_the_pill` and `osd_without_a_backlight_or_the_module_the_verb_exits_0_and_shows_nothing`; guardrail `the_osd_only_reads`

### The OSD pill is an Overlay surface with an empty input region, made on show

The pill is one layer surface on the Overlay layer (Hyprland draws the Top layer under a fullscreen
window), anchored at the bottom with an exclusive zone of 0, taking no keyboard. Its input region is
empty, so it never takes a click; if the empty region cannot be made, nothing is shown, since a
surface without one would take every click. It is created when a pill is shown and dropped when it
goes, with its own pool, so that nothing of it stays at rest.

Date: 2026-10-09 · Source: guardrail `the_osd_and_the_bubbles_are_created_on_the_overlay_layer`; headless `osd_the_pill_never_takes_a_click` and `osd_pss_idle_shown_and_gone` (`tests/memory.rs`)

### The pill follows the focused output only when its content changes

A pill is created on the focused output. While it is shown it moves to a newly focused output only
when its content changes, as the notification bubbles do (`bubbles::moves`); a change of focus alone
leaves it where it is.

Date: 2026-10-09 · Source: headless `osd_the_pill_stays_put_when_the_focus_moves_until_its_content_changes`

### The OSD logs once when its surface appears and once when it goes

One log line when the surface appears (with what it shows) and one when it goes (with how many
changes it showed), never one per change: a held key would write 25 lines a second to the journal.
No line names a device (a card's label stays out of the journal).

Date: 2026-10-09 · Source: test `each_pill_is_described_for_the_log`; `describe` in `features/osd/mod.rs`

### A tray menu is shown only once its layout has arrived

Pressing an icon asks for its menu, but nothing is drawn until the menu's first layout is back, and
if it takes more than 2 s nothing is drawn at all. A half-built menu is never shown.

Date: 2026-10-05 · Source: test `no_answer_within_2_s_closes` (`crates/shell/alpheus-session-bus/src/tray/tests/menu_session.rs`); headless `a_menu_answering_after_2_s_is_not_shown` and `a_silent_menu_never_opens_and_leaves_nothing_pending`

### A tray menu opens with its first entry selected

The first selectable entry is selected before the popup is first drawn, so Enter or a key press has
something to act on at once.

Date: 2026-10-05 · Source: tests `arrows_skip_separators_and_disabled` and `relayout_keeps_selection_by_id` (`crates/shell/alpheus-daemon/src/features/tray/tests/menu.rs`); headless `a_fake_apps_menu_opens_runs_an_item_and_closes`

### A submenu opens in the same popup

A submenu replaces the menu's current level inside the same popup (→ or Enter enters it, ← goes back
one level), with the first row showing `◂ <parent label>`. No cascading popups are opened.

Date: 2026-10-05 · Source: tests `submenu_level_with_its_header`, `enter_or_right_on_a_submenu_asks_for_it` and `left_goes_back_one_level_escape_closes` (`crates/shell/alpheus-daemon/src/features/tray/tests/menu.rs`); headless `a_submenu_opens_with_right_and_back_with_left`

### A failed Activate opens the menu of the icon that was pressed

A left click sends `Activate`; when the item answers with a D-Bus error (Steam's libappindicator has
no such method) the bar opens its menu instead, if the item has a `Menu`, else nothing. That answer comes later, so the bar remembers the icon,
the cells it occupies and the button that pressed it, and the menu belongs to that press, not to
whatever is under the pointer when the answer arrives. A press that lands on no icon forgets the
remembered one, so a late answer never opens a menu for an icon the user has left. A timeout is not a
failure, because a slow application may have acted.

Date: 2026-10-05 · Source: tests `a_failed_activate_opens_the_menu`, `a_failed_activate_without_menu_does_nothing`, `a_timed_out_activate_does_not_open_the_menu` and `the_remembered_press_is_consumed_by_the_menu_it_opens`; headless `a_late_failed_activate_after_clicking_elsewhere_opens_nothing`

### A tray menu is closed by the button that opened it, or by any right click

A press on the icon whose menu is open only closes that menu, and does nothing else, when it is made
with the button that opened it, or with the right button whatever opened it. So Steam's menu, opened
by a left click, closes with the same left click, with no new Activate and no flicker.

Date: 2026-10-06 · Source: headless `a_second_left_click_on_steams_icon_only_closes_its_menu` and `a_second_right_click_closes_the_menu`

### A press right after the compositor closed a menu only closes it

A compositor may deliver `xdg_popup.done` before the press that follows it reaches the bar. For 300 ms
after such a close, a press on the same icon that would have closed the menu (its opening button, or a
right click) still only closes: it does not reopen what was just closed.

Date: 2026-10-06 · Source: `RECENT_CLOSE_WINDOW` and `recently_closed` (`features/tray/menu_app.rs`); headless `a_quick_right_click_after_closing_reopens_the_menu` (the case where the press itself closed the menu)

### A late submenu graft is refused once the selection has moved

A submenu's children are fetched when it is opened, and entered when they arrive. If by then the
user has moved the selection, gone back, asked for another submenu or run an entry, the fetch is
dropped. Steam and Electron send `LayoutUpdated` often enough that a late graft could otherwise jump
into "More" long after the user looked elsewhere.

Date: 2026-10-06 · Source: tests `a_submenu_fetch_grafts_only_while_still_selected` and `a_menu_already_asked_for_an_icon_is_not_asked_again` (`features/tray/tests/menu_app.rs`); `submenu_still_selected`

### A burst of tray changes is redrawn once per frame callback

A signal such as `NewIcon` only marks a property dirty. The bar asks for one frame callback on the
first bar that can take one, and re-reads every dirty property once when it comes. The request is
committed with one pixel of buffer damage on every compositor, because an undamaged commit may get no
frame callback at all (Hyprland) or one throttled to about a second (niri).

Date: 2026-10-05 · Source: tests `a_burst_marks_dirty_and_rereads_once_per_frame` and `a_storm_of_layout_updates_is_one_read_per_frame`; `a_burst_of_signals_gives_one_reread_and_one_redraw` (`tests/tray_private_bus.rs`)

### A closed session bus is never reconnected

When the session bus closes, the tray is dropped and left empty, one line is logged, and no
reconnection is tried: a retry loop would wake the bar at rest. The media and notification
clients that live on the one session connection (the tray, media, notifications, the portal, the failed-units count) go with it.

Date: 2026-10-05 · Source: tests `a_call_after_the_bus_closed_is_disconnected_with_no_timer` and `the_bus_going_away_is_closed_once` (`tests/tray_private_bus.rs`); headless `a_closed_session_bus_empties_the_tray_once`; `bus_output`

### A muted app stream still lights the microphone

The model has no per-stream mute: a stream that is linked and running holds the device, so the
indicator stays lit even when the app muted its own stream, since the app still holds the
microphone. Only the default source's mute changes how it is drawn: the glyph is dim, and so is the
popup's heading.

Date: 2026-10-16 · Source: tests `an_app_muted_stream_still_lights_the_microphone`, `the_microphone_dims_with_the_default_source_mute` and `the_popups_width_counts_the_glyph_of_a_heading` (`crates/shell/alpheus-status/src/privacy/tests/capture.rs`, `crates/shell/alpheus-status/src/privacy/tests/indicators.rs` and `crates/shell/alpheus-status/src/privacy/tests/render_popup.rs`; the note "The model has no per-stream mute" is in the first)

Status: awaiting confirmation at the trial

### A running camera with no link lights it unnamed

When a device video source (a v4l2 or libcamera device, or a source with the Camera role) is running
and no link from it is seen, the camera indicator is lit with no app name. The same holds for a
running screen producer, as long as no link has named a screen holder.

Date: 2026-10-16 · Source: tests `a_running_camera_with_no_link_lights_it_unnamed` and `a_camera_is_a_device_video_source_linked_to_a_video_stream`; the screen case is `capture` in `features/privacy/mod.rs`

### An indicator going off stays shown for half a second

An indicator that is no longer live stays shown for 0.5 s, and one that comes back within that time
never blinked: a stream that renegotiates (a call changing codec, a share switching window) drops
for a few batches. Lighting up is immediate. One deadline timer, armed only while an indicator is
pending off, serves every indicator.

Date: 2026-10-16 · Source: tests `lighting_up_is_immediate_and_going_off_waits_the_delay`, `coming_back_within_the_delay_never_blinks` and `a_later_setter_never_pushes_the_deadline_back`; guardrail `the_privacy_timer_is_bar_level_and_fired_before_due` (the figure is GNOME's)

### A compositor's screencast release counts after a one-second hold

Hyprland sends a release about 500 ms after the last frame of a cast, and a screenshot gives a short
blip, so its release counts only after a hold of 1 s, after which the 0.5 s off-delay applies (1.5 s
in all). niri's hold is zero. A cast that comes back during the hold never blinks the screen.

Date: 2026-10-16 · Source: tests `hyprland_releases_count_after_the_hold`, `a_zero_hold_goes_off_at_release_plus_the_delay` and `a_cast_coming_back_during_the_hold_never_blinks`; headless `privacy_hyprland_screencast_lights_the_screen`

Status: awaiting confirmation at the trial

### A screen lit by the compositor alone reads `(unnamed)`

The compositor's cast events say that a screen is captured and what is captured, never who captures
it. The screen indicator is lit when PipeWire or the compositor says so, and the popup's names come
from PipeWire; a screen lit by the compositor alone shows `(unnamed)`.

Date: 2026-10-16 · Source: tests `the_screen_merges_pipewire_and_the_compositor`, `a_portal_or_niri_producer_is_the_screen` and `a_release_adds_no_deadline_while_pipewire_holds_the_screen`

### The privacy popup lists apps and selects nothing

The popup has one heading per lit indicator and one row per app, and no row can be selected: Esc
closes it and every other key, the wheel and a click inside do nothing. While open it follows what is
shown, and it closes (`nothing captured`) once nothing is shown, after the off-delay. It is at most 32
cells wide; a longer name is cut.

Date: 2026-10-16 · Source: tests `the_popup_lists_each_indicator_and_its_apps` and `the_popup_closes_when_nothing_is_captured_after_the_delay`; headless `privacy_the_popup_closes_when_the_capture_ends` and `privacy_left_click_lists_the_app_and_middle_click_mutes`

Status: awaiting confirmation at the trial

### The camera is read from `/proc` after a trigger, never counted

An open or a close of a `/dev/video*` node, a node appearing or going, or a lost event queue only
means "look again". What is shown comes from one scan of `/proc`, because a counter of opens drifts
(descriptors inherited by `fork` or `dup`, opens made before the daemon started, an overflowing event
queue). The scan reads the links of `<pid>/fd` of the daemon's own user, never opens anything under
`/dev`, and names a holder by its `comm`.

Date: 2026-10-20 · Source: tests `a_holder_is_named_by_its_comm`, `a_process_of_another_user_is_skipped`, `an_open_and_a_close_of_a_node_are_triggers` and `a_node_touched_again_is_not_counted_twice` (`crates/shell/alpheus-status/src/privacy/tests/camera.rs`, `crates/shell/alpheus-status/src/privacy/tests/camera_watch.rs`); guardrail `the_camera_watch_opens_nothing_under_dev`

### A burst of camera triggers is scanned at most one second after its first

A trigger moves the scan 300 ms ahead, so that an open and its close (a browser listing the cameras)
scan once and find nothing. The scan still runs at the latest 1 s after the first trigger of the
burst, so that a process that opens and closes a node non-stop cannot postpone it for ever.

Date: 2026-10-20 · Source: test `a_steady_stream_of_triggers_is_scanned_within_the_max_wait` (`SCAN_MAX_WAIT`); headless `privacy_a_camera_blip_lights_nothing`

Status: awaiting confirmation at the trial

### PipeWire's own hold on a camera adds no name

A holder whose `comm` is `pipewire` or `wireplumber`, and the daemon itself, are left out of the
scan. PipeWire's hold on the device is already named by the client that reads the camera through it,
which the PipeWire graph names.

Date: 2026-10-20 · Source: test `pipewire_wireplumber_and_the_daemon_itself_are_not_holders`

### A video node udev has not opened to the user yet is watched again when its attributes change

A node udev has just created may belong to root alone, so watching it is refused. The refusal is
kept, and the watch is tried again when the name's attributes change (the group and ACL arriving), or
when it is created again, and forgotten when the name goes. A refusal because of a permission is not
logged.

Date: 2026-10-20 · Source: tests `a_refused_node_is_retried_on_its_attrib` and `a_watched_node_at_the_limit_keeps_its_watch_on_attrib`; `CameraWatch::watch_node` (the permission refusals not logged)

Status: awaiting confirmation at the trial

### The camera scan runs on the event loop

The scan is synchronous on the bar's event loop and not on a thread of its own. The rule is that a scan of 10 ms or less stays on the loop; it is judged on a harness of 120 processes of 30 descriptors (the shape of the workstation's own
user: 93 processes, 2,726 descriptors), where the median is 4.0 to 4.1 ms; beyond 10 ms the scan
would have moved to a short-lived thread. A 500 by 20 tree, printed only, reads a median of
14 to 15 ms and a maximum near 20 ms (`camera_scan_duration`).

The scan also has a total budget of 32,768 descriptors over all processes (`MAX_TOTAL_FDS`; the
workstation's own user holds about 4,500), beside the 4,096 processes and 4,096 descriptors per process:
a same-user process can no longer make it read millions of links. Measured on 1,024 processes of 4,096
descriptors each: 5.7 s before, 45 ms after. When the budget runs out the scan stops and is marked
bounded (one log line, as for the other bounds); the holders already found stay lit, and only processes
not yet read (higher pids) are missed.

Date: 2026-10-20 · Source: guardrail `the_camera_tick_fires_before_scanning`; test `the_total_bound_cuts_many_processes_each_within_the_per_process_bound`; the measurement `camera_scan_duration` (`tests/memory.rs`)

### The camera watch is a second inotify instance

The watch on the video devices has its own inotify instance, apart from the theme watch's. This keeps
the theme watch untouched and the two lifetimes apart, at the cost of one file descriptor. An earlier
design had planned to use the existing instance.

Date: 2026-10-20 · Source: guardrails `the_theme_and_camera_watches_only_read` and `the_camera_watch_opens_nothing_under_dev`; headless `privacy_camera_pss_and_rest` (`tests/memory.rs`)

### An unknown Shield state is never read as off

The mode is on while the flag file exists, off when it does not, and unknown when its existence cannot
be told (any error but "not found"). Unknown is not off: the switch reads `·`, the bar draws nothing,
Space does nothing and `toggle` answers an error (exit 2), and the detail says `Shield state unknown` instead of `Shield is off`.
The rule is "never "off" on a guess", the one `[quick]`'s `file:` states already follow.

Date: 2026-11-21 · Source: tests `read_flag_tells_missing_from_unreadable`, `an_unknown_state_is_an_error_but_for_status` and `unknown_state_starts_nothing`; `a_click_on_the_row_switches_to_the_other_state_and_does_nothing_when_unknown` (`features/shield/app/tests.rs`)

Status: awaiting confirmation at the trial

### A Shield switch succeeds when the flag reaches its target

A switch to on or off is judged by the flag file, not by the command's exit code: it succeeds when the
flag reaches its target, before or after the command exits. A non-zero exit fails at once, after one
look at the flag; an exit 0 gives the flag 5 s; a command still running after 60 s fails the switch
(without being killed). The flag is the truth: a change that arrives late clears `failed` and is
announced like any change.

Date: 2026-11-21 · Source: tests `the_attempt_ends_on_the_flag_the_exit_or_the_deadline`, `the_deadline_follows_the_grace` and `a_late_change_clears_failed`

Status: awaiting confirmation at the trial

### A running Shield command is never killed at its deadline

The 60 s deadline judges a switch and kills nothing. A command's output goes to `/dev/null` and it is
waited for with no bound of its own: a pipe that alpheus closed at a deadline or at shutdown would
kill a privileged helper on its next write, half way through its work (a setuid `pkexec` cannot be
signalled, but SIGPIPE reaches it). At shutdown the daemon stops only the commands it can still
reach; one already running as root finishes.

Date: 2026-11-21 · Source: guardrail `a_shield_action_is_never_a_capture_and_shutdown_stops_the_commands`; test `a_late_done_frees_the_slot_only`

Status: awaiting confirmation at the trial

### Shield commands and reads run on a short-lived thread

`on`, `off` and `allow` (through `run_silent`) and the listing of blocked devices (through `capture`)
each run on a thread that lives only while the job runs, and mail the outcome back. For the three
commands: a `failed` on a non-zero exit is wanted, and only a command that is waited for gives an exit
code; a detached spawn never sees one. For the listing: `capture` blocks up to its deadline, so it runs
off the event loop (the comment on `only_the_runners_capture_and_never_through_a_shell`).

Date: 2026-11-21 · Source: tests `the_worker_delivers_once_and_ends`, `a_panicking_worker_still_reports` and `a_worker_starts_only_when_the_loops_mail_channel_exists` (`crates/shell/alpheus-shield/src/shield/tests/run.rs`, `startup/route/shield.rs`); guardrail `only_the_runners_capture_and_never_through_a_shell`

Status: awaiting confirmation at the trial

### A Shield verb for the state already held runs nothing

`alpheus-launch --shield on` while the mode is on (and `off` while off) answers `Done` and runs no
command. Running the configured `on` again could repeat a real effect (for example,
regenerating the USB policy), which a stray key should not cause.

Date: 2026-11-21 · Source: test `on_and_off_in_the_asked_state_run_nothing`

Status: awaiting confirmation at the trial

### The picker line starts with the checked vendor and product ids

A blocked device is shown as `<vid:pid>  ·  <name>`, with no USBGuard id. The ids are checked text and
come first, so a hostile name ending in `(1234:5678)` cannot pose as them; the device id means nothing
to the user and stays inside the daemon. `status` prints the same line.

Date: 2026-11-21 · Source: tests `the_picker_line_has_the_name_and_ids_but_not_the_device_id`, `a_serial_cannot_pose_as_the_name` and `the_picker_lines_ids_and_names_go_together`

Status: awaiting confirmation at the trial

### The blocked USB devices are read when asked, never watched

The list is read once each time the detail opens, once after an allow, for `status` and for the
picker; never when a device is plugged, and nothing is read while the mode is off. Reopening the
detail is the refresh. The design rejects a notice on every plug: that is background watching, and
allowing stays a deliberate gesture.

Date: 2026-11-21 · Source: tests `status_reads_the_list_only_while_on_and_listable`, `a_read_does_not_hold_the_action_slot` and `one_read_at_a_time`; headless `shield_the_detail_lists_and_allows` and `shield_at_rest_no_wakeups`

Status: awaiting confirmation at the trial

### The Shield flag may not share a directory with alpheus's configuration

The flag's directory and its parent may equal neither the configuration directory nor its parent;
otherwise Shield mode is turned off with one warning at start. The theme target and the flag target
would then share inotify watch descriptors (one inode, one descriptor), and re-arming one would drop
the other. An alias the paths do not show (a symlink, a bind mount) is caught when the watch arms: the
flag is then not watched and the unwatched mode applies.

Date: 2026-11-21 · Source: tests `a_flag_sharing_the_config_directory_is_refused` and `the_flag_location_is_compared_after_lexical_normalisation` (`startup/run/tests.rs`); `resolve_shield`

Status: awaiting confirmation at the trial

### The Shield flag is watched in the theme watch's inotify instance

The flag's directory is a second target of the theme watch's one inotify instance, so Shield adds no
descriptor, thread or timer (no new descriptor, thread or timer). The instance is
created when either target needs it, and one target failing to arm leaves the other working. This is
the opposite of the camera watch, which has an instance of its own.

Date: 2026-11-21 · Source: guardrail `the_shield_watch_is_the_theme_watchs_instance`; tests `the_flag_counts_as_watched_only_when_the_theme_watch_armed_its_target` and `an_unconfigured_shield_adds_no_watch`

Status: awaiting confirmation at the trial

### The displays are changed by the daemon, and its trial lives there

The resident daemon, not the control center, speaks the compositor's output protocol and holds the
15 s "keep these settings?" trial. The hotplug behaviour needs the daemon resident anyway, the control
center must stay free of Wayland (a boundaries test), and a control center that dies mid-trial can no
longer leave a broken layout, because the daemon reverts at the deadline.

Date: 2026-10-30 · Source: test `the_trial_reverts_at_the_deadline_without_the_tui` (`crates/shell/alpheus-displays/src/control/controller/tests.rs`); guardrail `the_displays_are_restored_before_the_app_is_dropped`; the boundaries tests of alpheus-common and the control center (`the_tui_does_not_carry_wayland`, retargeted to `alpheus-center` when the surface arrived)

### displays.toml is read at each evaluation of the profiles, never watched

The daemon reads `displays.toml` each time the controller evaluates the profiles (`displays_tick`): when
the debounce that follows a change of screens ends (the first one follows the first `done` at start), and
when the re-check of a profile skipped by the 3-a-minute limit comes due. It does not watch the file and
does not keep it between evaluations (reason not recorded).

Date: 2026-10-30 · Source: tests `a_burst_of_dones_evaluates_once_after_the_debounce`, `a_skipped_profile_is_retried_when_the_window_ends` and `displays_toml_is_read_whole_to_the_config_cap_from_a_regular_file_only`; `displays_tick`

### A DisplayLink screen is told from the DRM directory, once per screen name

A screen is DisplayLink when its connector's DRM card is driven by `evdi`: the `card*-<name>` entry of
`[displays] drm_dir` (default `/sys/class/drm`) whose driver link ends in `evdi`. The answer is read once
for each new screen name and never watched, and nothing under `/dev` is opened (`is_displaylink` reads
only `drm_dir`). The directory is configurable so that tests can point elsewhere (reason for reading once:
not recorded).

Date: 2026-10-30 · Source: tests `displaylink_detection_reads_the_driver_link`, `displaylink_is_read_once_per_new_head_name` and `a_driver_name_must_end_in_evdi_and_an_unreadable_name_is_not_displaylink`; `is_displaylink`

### A screen's identity and a profile file's errors are never logged

A profile's name is the user's own word and may be logged (`displays: profile "<name>" does not resolve`);
a screen's identity is device data and never is, and an invalid `displays.toml` is logged as one fixed line
with no error text, because the error may quote a screen's identity.

Date: 2026-10-30 · Source: tests `an_invalid_displays_toml_is_logged_once_per_change` and `a_profile_that_does_not_resolve_names_itself`; the comment on `LOG_INVALID_FILE` in `features/displays/app.rs`

### The Tools menu reaches the clipboard, the shield and the diagnostics tab through one file

The three features were built in parallel with the menu. `features/tools/join.rs` is the only file of the
menu that calls their own functions and types, with one function each for "does its row show" and "open
it" (the diagnostics tab is a constant). `app.rs` has a `Join` struct carrying the three answers and
reads that constant. The guardrail `the_parallel_branches_are_named_only_in_tools_join` looks in the
folder's other files for `clipboard_availability`, `launcher_open_clipboard`, `shield_open_detail`,
`ShieldConfig` and the `"diagnostics"` slug. All three are real since the merges.

Date: 2026-11-21 · Source: guardrails `the_parallel_branches_are_named_only_in_tools_join` and `the_join_hooks_are_filled_in`

Status: awaiting confirmation at the trial

### A built-in replays the daemon's own verb after the box has closed

A built-in that opens a feature (the quick panel, Notes, Timer, the power menu) calls the daemon's own
verb internally, with no process and no socket round trip, and does so after the launcher's box has
closed, in the same pass (the reason for replaying after the close is not recorded). The verbs open
their popups with the keyboard taken as a socket verb would, which is why a held Enter does nothing in
the Tools mode: the repeat of the key that ran a built-in must not act in the popup it opened.

Date: 2026-11-21 · Source: headless `tools_opens_and_a_builtin_runs_after_the_box_closed`, `tools_wifi_builtin_opens_the_quick_detail_and_the_repeat_stays_out` and `tools_a_held_enter_drills_once_and_runs_nothing`; test `a_held_enter_does_nothing_in_tools`

Status: awaiting confirmation at the trial

### Every action of the Tools menu closes the box, toggles included

Running an entry, opening a built-in's feature and flipping a toggle all close the box; the switch is not
redrawn in place. Only opening a level, going up, a confirmation question and a missing program (said in
the box) keep it open. The reason is not recorded.

Date: 2026-11-21 · Source: tests `enter_on_a_plain_tool_runs_it_and_a_builtin_is_handed_out` and `confirm_asks_waits_runs_and_expires`; headless `tools_choices_cmd_filters_and_runs`

Status: awaiting confirmation at the trial

### A tab opens in the managed window unless `[actions] open_tab` is set

A built-in for a control center tab, and a bar click on a module's tab, ask the daemon's
managed window (`center`, on that tab) when `[actions] open_tab` is empty, which is the default; a journal
preset always asks it, on the Diagnostics tab and that preset (`open_tab` takes a tab and nothing else).
A set `open_tab` is run as given, with `{tab}` replaced; when its program is not on the `$PATH` the box says
`program not found` and stays open, and no terminal is tried in its place. The Tools menu keeps one entry per
setting: Sound, Network and Bluetooth are the quick settings' entries (their detail has `More…` and `Mixer…`
for the deep tools), the tabs with no quick setting (Home, Power, Displays, Theme, Diagnostics) keep theirs.
`bar.toml` accepts an empty `open_tab`; a set one still needs a program.

Date: 2026-12-01 · Source: tests `a_tab_entry_asks_the_managed_window`, `a_preset_asks_the_managed_window`, `a_set_open_tab_runs_as_given`, `the_tools_menu_has_one_entry_per_setting`, `a_bar_click_with_default_open_tab_opens_the_managed_window`, `a_default_bar_click_only_asks_the_window_for_a_tab`

Status: awaiting confirmation at the trial

### Everything a built-in spawns runs in its own scope

A command spawned for a built-in (a tab, a toggle, Lock, Reload the bar) runs in its own
`systemd-run --user --scope`, bare when there is no systemd, and its program is looked up first. The reason
is that `[tools] reload` (for example `shell-ctl reload-bar`) must survive the daemon's own control
group being killed.

The session commands follow the same rule: the quick panel's session rows, the ⏻ menu's rows and the
control center's Power tab start in their own scope (a locker lives as long as the lock and must
outlive a restart of the daemon), through one spawner shared by the daemon and the control center
(`alpheus_common::exec::scope::spawn_scoped`: program look-up first, bare when `systemd-run` is missing).
A scope that systemd's manager then refuses (the socket exists but is stale, or the manager does not
answer) is not seen: `systemd-run` starts detached, the spawn returned Ok and nothing locks. This is
accepted, as for the launcher: the socket check makes it rare, and a synchronous wait would cost
every start.

Date: 2026-11-21 · Source: tests `a_built_in_that_spawns_runs_in_its_own_scope`, `the_glues_spawn_follows_the_runtime_dirs_systemd` and `builtin_argv_is_only_the_configured_command`; guardrail `the_tools_glue_spawns_only_through_launch`. Session commands: tests `a_missing_program_is_not_found_even_in_a_scope`, `a_program_starts_in_its_scope_or_bare_when_systemd_run_is_missing` (`alpheus-common/src/exec/tests/scope.rs`), `a_session_command_runs_in_its_own_scope_under_systemd` and `a_program_that_is_not_installed_is_reported_and_nothing_is_started` (`backends/power/tests.rs`); guardrails `the_quick_panels_run_and_close_spawns_in_its_own_scope` and `the_session_commands_in_a_scope_are_still_on_the_allowlist`

Status: awaiting confirmation at the trial

### The Tools menu reads states and choices one job at a time on a short-lived thread

The state of each entry and the lines of a `choices_cmd` are read on a thread of their own that lives only
during a read, one job at a time, shaped like the launcher's scan thread. The `--tools` open runs no apps
scan, so the reader is its own thread. States are delivered one entry at a time; a choices read that
a drill-in asks for goes first, the states read stops after its current entry and its unread entries wait
behind it; a delivery for a closed open still frees the slot.

Date: 2026-11-21 · Source: tests `one_job_at_a_time`, `states_arrive_one_by_one` and `preempt_stops_after_the_current_entry_and_returns_the_rest` (`crates/shell/alpheus-launcher/src/tools/read/tests.rs`); guardrail `the_tools_reads_belong_to_the_tools_mode_and_stop_with_the_box`

Status: awaiting confirmation at the trial

### The Tools menu reads every state again at each open

The Tools menu's `state` commands run at every open, never answered from the last read: a toggle changed from a key binding or another program is shown as it is. A freshness window would have saved about 2.4 ms of the reopen (16 probes) and shown a stale state for as long as the window. The owner chose exact states over that gain on 2026-12-21.

Date: 2026-12-21 · Source: cpu `tools::super_x_panel_reopen_cpu` (asserts the states are read again on the second open)

### The notification server queues behind another server and never replaces it

alpheus asks for the name `org.freedesktop.Notifications` with flags 0: it waits in the queue while
another server (mako, for example) owns the name, and it is neither allowed to replace that server nor
replaceable by one. While the name is not held, alpheus answers no call and shows no bubble; the bell
shows only the history it already has. If alpheus exits, mako's D-Bus activation
brings mako back on the next `Notify`; this fallback is intended.

Date: 2026-10-09 · Source: tests `queued_behind_mako_nothing_is_served_until_it_releases_the_name`, `a_mako_started_late_is_refused_and_alpheus_keeps_the_name` and `mako_disconnecting_hands_the_name_over_too` (`tests/notifications_private_bus.rs`); headless `mako_holding_the_name_dims_the_bell_until_it_stops`

### A bubble's timeout follows its urgency

A critical notification has no timeout (its bubble stays until clicked). For any other, an `expire_ms`
of -1 (or any negative number) means `[notifications] timeout` (5 s), 0 means `timeout_max` (20 s), and
any other value is clamped to `timeout_min..=timeout_max` (2 to 20 s). The reason for these numbers is
not recorded.

Date: 2026-10-09 · Source: test `a_bubbles_timeout_follows_its_urgency_and_the_apps_own_choice`

### A bubble is given by guards in a fixed order, and a critical one always shows

A notification that no mute rule matches gets a bubble when (a) it replaces a live bubble (also under
do-not-disturb), or (b) it is critical, or (c) do-not-disturb is off, fewer than 32 notifications are
live and its app's token bucket gives a token (10 tokens, one more per second). Under (c) the checks run
in that order, so that do-not-disturb and a full screen spend no token. A critical one always gets a
bubble: at the live cap of 32 the oldest bubble that is not critical goes to the history, closed as
expired, and at most `max_visible` × 2 critical bubbles stay live, the oldest going to the history past
that, so that a flood never hides a real one. A notification with no bubble is history only: it is not
live, has no timer, sends no signal, and is still answered with its id. A mute that replaces a live
bubble ends it, sending `NotificationClosed` with reason 1.

Date: 2026-10-09 · Source: tests `ten_bubbles_then_one_per_second_and_critical_bypasses_the_bucket`, `a_critical_one_gets_a_bubble_at_the_live_cap`, `a_flood_of_criticals_never_blocks_a_real_one`, `replacing_a_live_bubble_under_do_not_disturb_keeps_it_live_with_a_new_expiry`, `a_mute_replacing_a_live_bubble_closes_it` and `do_not_disturb_filters_before_it_takes_the_visible_ones`

### A bubble's timeout starts when it first shows

A bubble beyond `max_visible` waits with no timer and gets its whole timeout when it first shows. One
that the host has drawn keeps its expiry when newer bubbles push it back: a steady flow of notifications
used to push every shown bubble back before it expired, so nothing expired. Under
do-not-disturb a live bubble that is hidden still has its timer and closes on time. Waiting bubbles
used to count down too; they no longer do.

Date: 2026-10-09 · Source: tests `a_waiting_bubble_gets_its_full_timeout_once_shown`, `a_bubble_pushed_back_after_it_showed_still_expires_on_time` and `a_steady_flow_keeps_expiring_and_a_critical_still_shows`; headless `under_dnd_a_hidden_replaced_bubble_still_expires_on_time`

### An identical notification within one second is merged, unless it would add a bubble

With no `replaces_id` and no tag match, a notification with the same identity, summary, body and
urgency as an entry that arrived less than 1 s before is the same notification: its id is returned and
nothing else changes, and each merge slides the window (so an app looping on one text stays one entry).
A merge spends no token. It does not swallow a bubble the first one never got (do-not-disturb, an empty
bucket) when this one would get one.

Date: 2026-10-09 · Source: tests `an_identical_notification_within_one_second_merges`, `a_merge_never_swallows_a_higher_urgency_nor_a_bubble_owed` and `a_muted_duplicate_still_merges`

### A notification's text is cleaned in one linear pass

Every raw field is first cut to 16 KiB, so the rest of a hostile body is never looked at, and markup is
stripped in one pass: a tag left unclosed is text and so is every `<` after it, so no second scan is
ever made. A `<br>`, with spaces or attributes too, is a line break (test
`a_br_with_spaces_or_attributes_is_a_line_break`). Only the summary and the body are stripped;
`<br>` is a line break in the body only (in the summary, a space).

Date: 2026-10-09 · Source: tests `hostile_markup_never_hides_text_nor_panics`, `a_100_kb_field_keeps_its_cap_cut_on_a_character`, `markup_is_stripped_and_the_five_entities_decoded` and `a_br_with_spaces_or_attributes_is_a_line_break`

### An unknown `replaces_id` is accepted as that id

A non-zero `replaces_id` that matches no entry is taken as the new notification's id, because Electron's
tag ids rely on it.

Date: 2026-10-09 · Source: test `ids_count_from_1_and_an_unknown_replaces_id_makes_the_counter_jump`

### A rule is matched on the whole app name, any case

A `[[notifications.rules]]` entry matches when its `app` equals, in full and ignoring case, the sender's
app name or its desktop entry. `drop` answers the sender (with its `replaces_id` when non-zero, else a
fresh id) and stores nothing; `mute` with any urgency still means no bubble. Battery alerts go through
the same path, so a rule on `alpheus` applies to them.

Date: 2026-11-15 · Source: tests `rules_match_the_whole_name_in_any_case`, `rules_match_the_desktop_entry` and `a_dropped_app_is_answered_but_never_stored`

Status: awaiting confirmation at the trial

### The do-not-disturb file holds one of three forms

`$XDG_STATE_HOME/alpheus/dnd` is empty (on, untimed), `until <unix seconds>` or `sharing`. Any file still
means "on" to the shell scripts that read only whether it exists. At start, an end already passed reads
as off, `sharing` reads as off (a capture still running turns it back on when evaluated again), and
contents that cannot be read read as on, because an existing file was always "on". When what was read
differs from what is saved, the file is rewritten or removed at once.

Date: 2026-11-15 · Source: tests `loaded_drops_a_past_end_and_a_sharing_state`, `saved_forms_round_trip` and `an_end_with_a_sign_or_no_space_after_until_is_unreadable` (`crates/shell/alpheus-ipc/src/dnd/tests/file.rs`); headless `a_past_or_sharing_dnd_file_is_cleaned_at_start`

Status: awaiting confirmation at the trial

### The user's choice wins over a capture

Every user path clears "by sharing". The bell's middle click, the panel's row and the quick row's Space
set an untimed state; `--dnd on` on a timed state makes it untimed; `--dnd on --for`, `--dnd on --until`
and the quick panel's duration detail make it timed; `toggle` on a timed one turns it off.
`dnd_while_sharing` reacts to edges only (a capture starts, a capture ends) and only with the `privacy`
module. A timed end reached while a capture is shown and the option is on hands over to "by sharing", so
the capture's end turns it off as usual; this was settled at the final review of that delivery (it used
to turn off).

Date: 2026-11-15 · Source: tests `the_user_clears_the_end_and_sharing`, `sharing_turns_on_only_from_off_and_turns_off_only_its_own`, `an_end_during_a_share_hands_over_to_sharing` and `sharing_reacts_to_edges_only`; headless `a_timed_dnd_ending_during_a_share_hands_over_to_sharing` and `sharing_without_the_notifications_module_leaves_dnd_alone`

Status: awaiting confirmation at the trial

### A timed do-not-disturb ends on the wall clock

The end's timer is monotonic and does not count the time a machine is suspended, so the clock's minute
tick also checks the wall-clock end: after a resume, do-not-disturb ends at most one clock tick late. When
the timer fires and the wall clock says the end is not reached yet, the timer is armed again for the rest.

Date: 2026-11-15 · Source: tests `a_timed_state_goes_off_once_its_end_is_reached` and `the_wait_for_an_end_is_clamped_so_it_never_overflows_an_instant`; headless `a_timed_dnd_is_saved_restored_and_ends`

Status: awaiting confirmation at the trial

### A battery alert is given only while the server serves

An alert is sent only while alpheus's own server holds the name; before that nothing is logged and the
threshold stays armed, so the alert is offered again, with the last reading, when the server starts.

Date: 2026-11-15 · Source: test `an_alert_while_not_serving_waits_for_the_server`; `BatteryAlerts::feed`

Status: awaiting confirmation at the trial

### The bubbles are an Overlay surface, opened again once per stack

The bubbles are one `Overlay` layer surface, not `Top`, because Hyprland draws `Top` under a fullscreen
window. When the compositor closes the surface it is opened again once for that stack of
bubbles (their ids and revisions); closed again for the same stack, it stays closed until the stack
changes, so there is never a create-and-close loop. A close followed in the same dispatch batch by an
output going is that output's loss (an unplug) and does not spend the one reopen.

Date: 2026-10-09 · Source: guardrail `the_osd_and_the_bubbles_are_created_on_the_overlay_layer`; tests `a_compositor_close_reopens_once_per_stack` and `a_close_from_an_unplug_is_not_the_stacks_one_reopen` (`features/notify/closes.rs`)

### The bubbles move to the focused output only when the stack changes

When the focus moves to another output, the bubbles stay where they are until the stack itself changes
(a bubble arrives, expires or is replaced); only then are they placed on the focused output, and only if
that output is known by name and is not the one they are on. The code gives the reason: a bubble must
never jump under the pointer because the focus followed the mouse.

Date: 2026-10-09 · Source: test `the_stack_moves_to_the_focused_output_only_when_it_changes`; headless `the_bubbles_stay_put_when_the_focus_moves_until_the_stack_changes`; `bubbles::moves`

### A slider sends one level per 150 ms window and keeps showing it

The volume and the brightness send absolute levels, at most one command per 150 ms window: a key, a
wheel notch or a click inside a window only moves the level shown, and the latest level goes when the
window ends. After a quiet window the level sent stays shown, and is stepped from, until pw-dump
reports it or 1 s has passed, because a slow `wpctl` or `brightnessctl` would otherwise make the next
press step from a stale level. A default sink switch drops a held or waiting volume
level: it is never sent to the new sink. The pacing is for a held key; why 150 ms is not
recorded.

Date: 2026-10-11 · Source: tests `a_held_slider_key_sends_the_latest_level_once_per_window`, `a_default_sink_switch_drops_the_held_volume` and `brightness_shows_the_expected_level_until_its_re_read`; `Pace`, `COALESCE`, `SETTLE`

### The quick panel never sets the backlight below 1 %

A slider move on the brightness row stops at 1 %, so the panel can never black the screen. The
guardrail on the commands the panel may run pins the same floor.

Date: 2026-10-11 · Source: test `brightness_never_goes_below_one_percent`; `BRIGHTNESS_MIN`

### A click on a slider's bar sets the level of the cell

The bar is 22 cells. A press on a cell sets `(column − bar start + 1) × 100 / 22` percent: the first
cell is 4 % and the last 100 %. Why the first cell is not 0 % is not recorded.

Date: 2026-10-11 · Source: tests `volume_steps_mutes_and_takes_a_click_on_its_bar`, `a_click_beside_the_volume_bar_sets_no_level` and `the_drawn_bar_spans_bar_start_and_its_bar_cells`; `bar_value`

Status: awaiting confirmation at the trial

### The selected slider row is banded across the whole row

The selection band covers a slider's whole row, the bar included; the bar's cells keep their own
foreground colours on it (accent, dim, warning), so the level stays readable. A band that skipped the
bar looked broken.

Date: 2026-10-11 · Source: test `the_rows_style_their_switches_and_tracks_in_warn_accent_and_dim`; `slider` in `draw.rs`

Status: awaiting confirmation at the trial

### Only the arrow keys repeat in the quick panel

Held down, only ↑ ↓ ← → (and Ctrl+P, Ctrl+N) repeat, and Backspace in the Wi-Fi password field. A held
Space or Enter acts once, so a held key never flaps a mute or confirms a reboot. Two later cases
follow from it: a held ← or → on the headset row sends nothing more, because it would send
`wpctl set-profile` again before pw-dump reports the switch, and a held key never answers a
Bluetooth code question, which a key pressed before the question arrived would otherwise reject.

Date: 2026-10-11 · Source: tests `a_held_space_or_enter_acts_once`, `backspace_repeats_in_the_password_field_only` and `a_held_key_never_answers_a_code_question`; `Quick::key`

Status: the base rule awaits confirmation at the trial; the three exceptions came later

### The quick panel's outputs detail stays open after a choice

The outputs detail opens on the default sink and stays open after Enter: the `●` moves when pw-dump
reports the switch. Why it does not close is not recorded.

Date: 2026-10-11 · Source: tests `the_outputs_detail_lists_every_sink_and_sets_the_default` and `the_detail_keeps_its_sink_by_id`; `Quick::choose_sink`

Status: awaiting confirmation at the trial

### A session button closes the quick panel

A session button (lock, log out, and reboot or power off after the second activation) closes the panel
once its command is spawned. Why is not recorded.

Date: 2026-10-11 · Source: test `reboot_and_power_off_ask_first_and_the_question_expires` (`crates/shell/alpheus-quick/src/panel/tests/quick.rs`); `Quick::activate`

Status: awaiting confirmation at the trial

### Do not disturb shows in the quick panel only with the notifications module

The do-not-disturb row exists only when the `notifications` module runs: without it there is no bell,
no server and nothing to mute.

Date: 2026-10-11 · Source: test `a_row_whose_tool_hardware_or_command_is_missing_is_not_shown`; `quick::live`

Status: awaiting confirmation at the trial

### A verb-opened quick panel takes the keyboard without a grab

`alpheus-launch --quick` opens the panel as a popup without a grab, and the bar's layer surface goes
`Exclusive` while the panel is open, on every compositor. A popup grab needs the serial of a press,
and a key bound in the compositor gives the bar none. Esc, the verb again, and a click on the bar or
on a module close the panel; a click on a window does not, because nothing tells the bar about it. On
Hyprland older than 0.56.2 a click inside a verb-opened panel may reach the bar and close it
(hyprwm/Hyprland#15729). A panel opened by a click keeps its grab, like every other popup. A verb
that arrives within 250 ms of the verb's own open is ignored (`quick: toggle debounced`), because
some compositors fire a key bind twice (Hyprland re-fires a press bind; the launcher's
`TOGGLE_DEBOUNCE`).

Date: 2026-10-11 · Source: headless `quick_the_verb_toggles_the_panel_and_its_keys_work_without_a_grab` and `quick_a_verb_right_after_the_verb_opened_it_is_debounced`; `quick_toggle`, `verb_debounced`, `TOGGLE_DEBOUNCE`

### The wheel moves the quick panel's window only when the lines do not fit

Over a slider, `n` wheel notches (at most 10 counted per event) send one command of `n × step` percent
(at most 100). Anywhere else
the wheel moves the panel's window over its lines only when they do not all fit under the bar;
otherwise it does nothing.

Date: 2026-10-11 · Source: tests `the_wheel_takes_ten_notches_at_most` and `the_wheel_elsewhere_moves_the_window_only_when_the_lines_do_not_fit`; `Quick::scroll`

Status: awaiting confirmation at the trial

### The quick panel reads the sink list through a shared tap

The sink list travels in a `SoundTap`, a `Mutex` around the pw-dump model shared by the sound thread
and the event loop. pw-dump is silent at rest, so a panel that is opening could not wait for the next
publication. The mutex is taken once per pw-dump batch and once per open. A sink list that a message
carries is moved into the open panel, and the bar never keeps one.

Date: 2026-10-11 · Source: guardrail `the_quick_panel_lets_go_of_the_sound_and_its_timer_whatever_closes_it`; headless `quick_closed_the_sound_thread_wakes_nothing_for_the_sink_list`; `SoundTap`, `taken_sinks`

Status: awaiting confirmation at the trial

### A Wi-Fi attempt on a new network outlives the quick panel

When the panel closes during an attempt on a network with no saved profile, the attempt is handed to
a follower (`WifiFollow`) that keeps the Wi-Fi read, and the panel's timer stays armed for it alone,
up to 20 s (60 s while the device is still activating). What a failed attempt then deletes is the
rule of "A failed Wi-Fi attempt deletes its new profile only when sure". A panel opened meanwhile
takes the attempt back. An attempt used to be abandoned when the panel closed.

Date: 2026-10-11 · Source: tests `closing_the_panel_keeps_the_detail_read_while_an_attempt_is_followed`, `a_panel_reopened_on_the_wifi_takes_the_attempt_back_and_opens_the_detail` and `a_follower_ends_with_its_attempt_and_deletes_only_a_failed_new_profile`; headless `quick_wifi_closed_during_a_failing_new_network_attempt_still_deletes_its_profile`; `WifiFollow`, `quick_flush`

### The Wi-Fi password lives in one boxed buffer that is wiped

The password is typed into a fixed buffer of 256 bytes on the heap, so moving the panel never copies
it. The buffer is wiped with volatile writes when the field closes, after the password is handed to
`nmcli`, and on drop; it was not locked in memory then (the launcher's `--password` is not; the panel's buffer is, since "One password buffer"). The
password is written to `nmcli`'s standard input straight from the buffer, in parts, never joined into a
copy and never an argument. A character that would not fit is refused whole, and the field then refuses
to connect rather than send a password cut short. What is not wiped: the per-key heap string that SCTK
(the Wayland toolkit) creates for each typed key, and the `Key::Char` on the stack that carries
each character to the panel.

Date: 2026-10-11 · Source: tests `characters_are_counted_not_bytes`, `wipe_zeroes_every_byte` and `the_buffer_never_grows_past_its_capacity` (`alpheus-common/src/secret/buffer/tests.rs`); `the_password_is_handed_on_stdin_and_the_field_closes`; `Secret`

Status: awaiting confirmation at the trial: that `nmcli --ask` reads the password from a pipe is unverified until then

### An SSID that nmcli would misread is never passed to it

`nmcli device wifi connect <ssid>` takes the SSID as an argument, so the panel refuses one it cannot
pass as it is: empty, holding a NUL, starting with `-` (read as an option), not UTF-8 (an argument is
a string), `h`, `he`, `hel` or `help`, or six groups of hexadecimal digits (`refused`: nmcli reads
those as the word help and as a BSSID). Enter on such a network moves the selection to
`More…`, as it does on any network the panel does not handle (it handles only open and WPA-personal
networks). A saved or connected network is reached by its uuid, whatever its SSID.

Date: 2026-10-11 · Source: tests `an_ssid_nmcli_cannot_take_goes_to_more_unless_saved` and `bssid_and_help_lookalikes_are_refused`; `refused`, `Wifi::kind`

Status: awaiting confirmation at the trial

### A failed Wi-Fi attempt deletes its new profile only when sure

When an attempt that can create a profile (`nmcli device wifi connect`, never a `connection up`)
fails, the profile that appeared for its SSID during the attempt is deleted, but only if the saved
list was read whole when the attempt began (so an older profile is never taken for the new one) and
the profile is still saved at the failure. Nothing is deleted when the attempt is still activating
at the 60 s bound (a slow network keeps its profile), when the device was last seen
activated on what may be the new profile, or when the state the failure rests on was kept through
another domain's outage (NetworkManager may have connected since). The cleanup
also deletes nothing after a NetworkManager restart, for a profile reserved to another user, or
after an outage of the network domain during a followed attempt.

Date: 2026-10-13 · Source: tests `a_failed_new_network_shows_failed_and_its_new_profile_is_deleted`, `a_slow_activation_keeps_its_profile`, `an_attempt_begun_without_the_whole_saved_list_deletes_nothing`, `an_attempt_expiring_on_a_state_from_before_an_outage_keeps_its_profile` and `a_connection_up_attempt_never_deletes`; `Attempt::failure`, `Attempt::expired`

Status: awaiting confirmation at the trial

### A row under connection reads `…`

A Wi-Fi network being connected, and a VPN profile being brought up, show `…` after their name, not
`connecting…`. It is short, so the tag column can be `failed`'s six cells wide and an SSID keeps 16
cells.

Date: 2026-10-12 · Source: tests `a_connecting_network_is_tagged_until_it_is_connected` and `the_value_is_the_active_name_then_an_ellipsis_while_under_way_else_off`; `RUNNING_TAG`, `Wifi::tag`, `Vpn::tag`

### alpheus never handles a VPN secret

The VPN detail brings a profile up with `nmcli connection up uuid <uuid>`, never `nmcli --ask`, and
has no password field. `--ask` reads its secrets from standard input, which alpheus never feeds, so
the stored secrets in NetworkManager and any secret agent already registered (a desktop's) answer as
they usually do. A profile whose settings mark a secret as agent-owned or not saved (and not "not
required") does not fail because of it; when its attempt fails, the reason is the hedged
`the connection may need a secret` instead of `the activation failed`, and `More…` is the way.
`GetSecrets` is never called.

Date: 2026-11-15 · Source: test `the_attempt_connects_or_fails` (the hedged reason `NEEDS_SECRET`, `crates/shell/alpheus-quick/src/details/vpn/mod.rs`); headless `quick_vpn_the_verb_opens_the_detail_and_enter_brings_a_profile_up_then_down`

Status: awaiting confirmation at the trial: does `nmcli connection up` find the VPNs' stored secrets without `--ask`?

### Space on the VPN row takes the active profile down, else brings the last used one up

Space takes the first activating or activated profile (in the detail's order) down. With none, it
brings up the last used one: the highest `last_used` (NetworkManager's `connection.timestamp`) over
every profile read, even one past the 16 the detail lists; a tie or no timestamp: the first in the
detail's order. Nothing happens while an attempt runs.

Date: 2026-11-15 · Source: tests `space_takes_the_active_profile_down_else_brings_the_last_used_one_up`, `space_ups_the_last_used_even_past_the_listed_16` and `space_on_the_vpn_row_toggles`; `Vpn::toggle`

Status: awaiting confirmation at the trial

### A VPN attempt lives in the panel only, and taking a profile down is no attempt

`nmcli connection up` creates no profile, so a VPN attempt needs no cleanup after the panel closes:
closing drops it and `nmcli` carries on (the Wi-Fi attempt on a new network, which may leave a
profile behind, is followed after the close instead; see "A Wi-Fi attempt on a new network outlives
the quick panel"). A `connection down` is not followed: an active connection that NetworkManager
reports as activating or deactivating reads `…` from the state itself.

Date: 2026-11-15 · Source: tests `a_new_panel_starts_with_no_vpn_attempt` and `the_value_is_the_active_name_then_an_ellipsis_while_under_way_else_off`; `Vpn::act`, `Vpn::value`

Status: awaiting confirmation at the trial

### Several active connections for one VPN profile count by the most advanced state

After a down then an up, NetworkManager may still list the old active connection, deactivated, beside
the new one. A profile's state is the most advanced of its entries (activated, then activating, then
deactivating, then deactivated), so a stale deactivated entry no longer fails a fresh attempt once the
new entry is listed. A known limit: a snapshot holding only the stale
deactivated entry still fails the attempt at once; the parked fix is to treat that state as waiting
until `activating` was seen.

Date: 2026-11-16 · Source: tests `a_stale_deactivated_entry_never_fails_a_fresh_attempt` and `an_unknown_connection_state_ranks_behind_every_known_one`; `active_state`

### A toggle's state that cannot be read shows `·`, never off

A configured toggle's state is read when the panel opens and 300 ms after its toggle ran, never
watched. A state that is empty, of a form `bar.toml` refuses, a path that cannot be expanded, or a
file whose existence cannot be told (any error but "not found") is unknown, and its row shows `·`:
the panel does not say "off" on a guess. The same rule holds for Shield: see "An unknown Shield
state is never read as off".

Date: 2026-10-11 · Source: tests `an_unreadable_file_state_is_unknown_never_off` and `a_file_state_is_on_while_it_exists_and_expands_the_runtime_dir_and_home` (`crates/core/alpheus-common/src/config/tests/toggle_state.rs`); `state::read`

Status: awaiting confirmation at the trial

### The do-not-disturb detail marks and opens by the current state

The ● sits on `Off` when do-not-disturb is off, on `Until I turn it off` when it is on and untimed
(sharing included), and on `Until HH:MM` when a timed end's local time equals `[quick] dnd_until`;
otherwise on nothing. The detail opens on the ● entry, else on `30 minutes`, also when the ● entry is
`Off` (nothing to turn off). Why `30 minutes` is the fallback is not recorded.

Date: 2026-11-15 · Source: tests `the_mark_sits_on_the_entry_the_state_matches` and `the_six_choices_and_their_labels` (`crates/shell/alpheus-ipc/src/dnd/tests/choices.rs`); `marked`, `DndDetail::open`

Status: awaiting confirmation at the trial

### Space on a blocked Bluetooth radio unblocks it, then powers it on

When rfkill holds the adapter off (`blocked` on the row), Space first runs `rfkill unblock bluetooth`
through the executor, and the adapter is powered on once BlueZ reports it unblocked, as soon as no
other action runs. The reason is that GNOME does the same.

Date: 2026-10-22 · Source: test `space_powers_the_adapter_or_unblocks_a_blocked_radio_first`; `Bt::toggle` and `Bt::set_view`, and the flag that powers the radio once it is unblocked

Date: 2026-12-21 · The control center follows the panel: with `bluetoothctl show` saying `PowerState: off-blocked`, the Bluetooth switch runs `rfkill unblock bluetooth` through its executor, then `bluetoothctl power on`; the decision is `backends::bluetooth::power_plan`, shared with the panel. Tests `unblocked_at_the_first_reread_powers_on_at_once`, `a_failed_unblock_powers_nothing_on` (`crates/shell/alpheus-ipc/src/backends/bluetooth/power_tests.rs`).

### Nearby Bluetooth devices are inserted once, by signal strength

A device found while the detail is open is inserted by its signal strength at that moment and never
moves; later changes of signal are not followed. A device with no signal reading during this open, or
with no name of its own, is not listed. The reason is that a scan then does not wake the loop
several times a second, and nothing moves under the selection. The cost is that a device
advertising without a signal reading is never listed.

Date: 2026-10-20 · Source: test `the_detail_lists_the_paired_devices_then_the_nearby_ones`; `BtReader`, `Bt::devices`

### A paired Bluetooth device is trusted, and a connect that is already done counts as done

After a pairing succeeds, the device's `Trusted` property is set, then a connect follows unless the
device is already connected. The reason for trusting is that the device can then reconnect by
itself next time (the usual behaviour of GNOME and blueman). A Bluetooth LE device is often connected
by the pairing itself, so BlueZ's `AlreadyConnected` answer to a connect counts as a success. A failed
`Trusted` step shows `failed` and stops, with no connect; the device stays paired but untrusted, and
the next Enter connects it.

Date: 2026-10-20 · Source: tests `a_pairing_is_a_pair_then_a_trust_then_a_connect` and `a_pairing_that_already_connected_the_device_skips_the_connect`; `Bt::answered`, `ALREADY_CONNECTED`

Date: 2026-12-21 · The control center follows the panel for the connect: a `bluetoothctl connect` that fails with `org.bluez.Error.AlreadyConnected` is a success (`connect_already_done`, shared); a disconnect gets no such pass. Test `a_connect_that_was_already_done_counts_as_done`. The center pairs nothing itself (`bluetui` does, in its window), so the trust half of this rule is left to `bluetui`, and not verified: bluetui 0.8.3 has a manual Un/Trust key; whether it trusts automatically after a pairing is unknown.

### Forgetting a Bluetooth device asks first, as the power menu does

Delete, or a right click, on a paired device turns its tag into `Forget? ⏎`; Enter then removes the
device. The timing and the cancel rules are those of "Reboot and power off ask first, and a second
activation confirms from 0.4 s to 3 s" (`confirm::CONFIRM_AFTER`, `confirm::CONFIRM`), through the
panel's one confirmation state, which holds either a session question or a forget question. A nearby
device cannot be forgotten. The asked form was chosen from mockups when the feature was designed; why it was
preferred to other forms is not recorded.

Date: 2026-10-20 · Source: tests `the_forget_question_waits_expires_and_is_cancelled_by_other_input`, `a_forget_question_about_another_device_is_not_confirmed_by_enter` and `a_press_on_the_asking_device_confirms_forget`; `Bt::ask_forget`, `Bt::activate`, `session::ask`

### Bluetooth deadlines live in the panel, and a late answer is forgotten

Each call of an action has a 30 s deadline (`CALL_DEADLINE`) kept in the panel's `Action`, not on the
acting connection. The reason is the panel's single timer, and the suspension of the
deadline while a pairing code shows. The cost is that an answer arriving after the deadline has to be
dropped explicitly, which the panel does by sending the connection a `BtOrder::Forget` for that call.

Date: 2026-10-22 · Source: tests `each_call_has_a_30_second_deadline_suspended_while_a_code_shows`, `the_next_deadline_is_the_earliest_of_the_action_and_the_failed_tag` and `an_answer_to_another_call_leaves_the_running_action_alone`; `Action::deadline`, `Bt::due`

### A pairing is answered by alpheus's own agent, for that device only

alpheus registers its own `org.bluez.Agent1` with the `KeyboardDisplay` capability (`RegisterAgent`,
never `RequestDefaultAgent`). The reason is that BlueZ routes a pairing to the agent of the
client that asked for it, so alpheus answers only the pairings it starts and never takes over another
tool's. The agent answers BlueZ's unique name only, and for the device being paired only. Incoming
pairings and codes to type into alpheus (very old devices) are out of scope, and alpheus
authorizes no incoming service. Every agent call goes to the panel for its reply, and only the
acting connection refuses strangers and unknown members, so each reply is a pure decision that a unit
test checks; the cost is that a `Display*` reply waits one loop turn.

Date: 2026-10-20 · Source: tests `each_agent_request_gets_its_state_and_its_reply`, `an_agent_request_for_another_device_is_rejected` and `an_agent_call_with_no_panel_is_rejected`; `Bt::agent`, `CAPABILITY`

Status: awaiting confirmation at the trial: BlueZ's D-Bus policy on NixOS and a real pairing are unverified

### A pairing code has no timeout, and leaving the detail cancels the pairing

A code to compare (`Code 482 913? ⏎`) is not a forget-style question: it has no 0.4 s wait and no 3 s
expiry, since comparing a code takes longer, and it stays until it is answered, BlueZ cancels, or the
panel closes. It is the answer to the running pairing, not a new action. Closing the panel or leaving
the detail during a pairing cancels it (`Device1.CancelPairing`), because the code could no longer be
shown; unlike a Wi-Fi attempt, a pairing does not outlive the panel.

Date: 2026-10-20 · Source: tests `arming_leaves_the_deadline_off_while_a_pairing_code_shows` and `leaving_rejects_then_cancels_pairing_then_stops_discovery`; `Bt::key`, `Bt::leaving`

### The Bluetooth acting connection opens with one blocking connect and asks for BlueZ's owner itself

The acting connection's connect and `Hello` block the event loop once each time the connection is
opened (when the detail opens or a call goes out). Reads never block; writes flush libdbus's queue,
blocking as the tray's session connection does (`BtAct::flush`, called from `bt_run`, and
`BtAct::close`). This is not non-blocking on the event loop, a cost accepted here as it is for the tray. The connection also sends its own `GetNameOwner` for
`org.bluez` at each open, and holds the calls made meanwhile until the answer; the reason is
that the read thread's idea of the owner is not shared with the loop, and the cost is one extra round
trip per open. It asks again after a `NoReply` (`BtAct::recheck`): the same owner
keeps the failure; no owner or a new one answers `Gone` and forgets the owner, so nothing later goes
to an old unique name. When BlueZ goes or its owner changes, the connection is let go without a word.

Date: 2026-10-22 · Source: tests `a_sync_drops_closes_opens_or_keeps_the_connection`, `a_refused_connection_is_not_reopened_by_the_syncs` and `bluez_restarting_closes_the_detail_and_lets_the_connection_go`; `BtAct::system`, `BtAct::flush`, `BtAct::recheck`, `App::bt_open`, `App::bt_let_go`

### UPower is the one service the daemon may start

The D-Bus source reads the system services through their unique names so that no read ever starts
one. The exception is UPower: on some systems (NixOS) it is activated by D-Bus only when a client
asks, so nothing has started it when the daemon comes up and the battery would stay missing. When
the battery is wanted and UPower has no owner at a session's start, the session sends one
`StartServiceByName("org.freedesktop.UPower", 0)` to the bus driver after its first publish, never
retried (a reconnection asks once more); the name appearing brings the battery in through
`NameOwnerChanged`. `dbusrs_bus::message` refuses any other name, and a guardrail lists the method.

Date: 2026-11-21 · Source: tests `start_service_by_name_names_upower_alone`, `upower_absent_and_the_battery_wanted_is_asked_for_once_and_its_appearance_is_followed` and `upower_already_running_is_not_activated`; `upower::activate_if_absent` (`crates/shell/alpheus-sources-dbus/src/battery/upower.rs`)

### Dvorak navigation keys are off by default

The control center moves with the arrow keys alone until a user sets `[keys] dvorak_nav = true` in
config.toml: a shareable product does not assume one keyboard layout.

Date: 2026-11-23 · Source: test `dvorak_is_off_by_default_and_can_be_enabled` (`input/tests/keymap.rs`); `KeysConfig::default`, `Keymap::default`

### alpheus never handles sleep or the screens' power

alpheus has no code for sleep, suspend, `dpms` or turning a screen off. On a DisplayLink output
(evdi) a `dpms off` can freeze the machine, and the shells that arm it by default do exactly that;
idle handling stays with the idle daemon (hypridle, swayidle) that the user already runs. The one
write to the compositor is the screens' layout through the output protocol, which carries no power
state.

Date: 2026-10-02 · Source: docs/SCOPE.md, "Non-negotiable guardrails" (amended 2026-10-30 when the displays were added); `features/displays/wlr.rs`

### The control center's session actions use bar.toml's [quick] commands

The Power tab's Lock, Log out, Reboot and Power off run `[quick]`'s `lock`, `logout`, `reboot` and
`poweroff`, the commands of the bar's ⏻ menu, and an empty command hides its button. They used to
be `hyprlock` and `wm-set exit`, the author's own session, which broke every other setup. The
control center must not depend on the daemon crate, so the four commands, their neutral defaults
and a lenient reader of `bar.toml`'s `[quick]` keys live in alpheus-common (`SessionCommands`);
the daemon takes its defaults from there and keeps the validation of the whole file: the control
center reads only the four keys, so the two can differ when `bar.toml` has an error elsewhere. The
commands start detached, as the bar starts them, so the TUI's 2 s tool limit never kills a user's
command. Suspend stays
`systemctl suspend`: the bar has no such entry and nothing in the project handles sleep policy.

Date: 2026-11-24 · Source: maintainer's approval before the public release; `SessionCommands`, `App::session`

### The theme has 16 colour roles and 7 hues, and the frame colour is derived

Every surface paints with 16 named roles (backgrounds, text, accents, states) and 7 named hues
(`red`, `orange`, `yellow`, `green`, `cyan`, `blue`, `purple`) that give each module its icon colour.
The frame and border colour is not a 17th role: it is `fg_dim` at about 40 % alpha over the surface it
sits on. A colour file with only the old seven keys stayed valid until 0.4.6 (each missing role derived from them; now refused as a file with roles missing),
and a missing hue is a fixed reference hue mixed 30 % toward the accent, so the theme stays in tune.

Date: 2026-10-07 · Source: tests `role_names_cover_every_field_once_in_order`, `hue_names_cover_every_field_once_in_order`, `the_seven_key_file_is_refused_with_a_missing_role` and `missing_hues_are_the_catppuccin_reference_mixed_30_percent_toward_the_accent` (`alpheus-common/src/theme/tests/color_file.rs`); `hues_come_from_the_official_palettes` (`theme/tests/presets.rs`)

### A bad theme input falls back one line at a time, and a reload keeps the colours

Every theme failure is one log line and a fallback, never a stop: an unknown theme name gives the default
theme, an invalid `[colors]` value is ignored for that role, an unknown `style` gives `flat`, an
`opacity` out of range is clamped, and each warning is logged once per change. A hot reload that meets an
unreadable or invalid colour file (matugen caught mid-write) or an empty `theme.toml` (an editor
truncating it mid-save) keeps what is in effect instead of falling back: the colours stay, and the
settings stay while the colour files and the portal's light or dark switch are still read. At start an
empty file means the defaults.

Date: 2026-10-07 · Source: tests `an_unknown_theme_warns_and_keeps_the_default`, `an_unknown_style_warns_once_and_falls_back_to_calm` and `an_opacity_out_of_range_is_clamped_with_one_warning` (`theme/settings/tests.rs`); `an_empty_theme_toml_during_a_reload_keeps_the_settings`, `an_empty_theme_toml_still_reads_the_colour_files` and `a_reload_logs_only_new_warnings` (`watch/tests/reload.rs`); headless `a_truncated_theme_toml_keeps_the_style_and_still_reads_a_new_wallpaper`

### The bar has six styles, and `flat` is the bar as it always was

*Since 2026-12-03 the bar has 23 styles; see "The bar's 23 named styles are fixed combinations of internal parts" below. Since 2027-01-02 the default is `calm`, not `flat` (see "The default bar is calm: three zones, and a fixed block that never moves"), so a user who sets nothing does see a change. The rest of this entry stands.*

`style` in `theme.toml` began as one of `flat` (the default), `islands`, `powerline`, `floating`, `underline`
and a sixth, now named `ghost` (it was `translucent`; the old name was refused from 0.4.6); `opacity` (0.3 to 1.0)
applies to `ghost` only. `flat` writes the same bytes the
bar wrote before styles existed, so a user who sets nothing sees no change, and an unused style costs
only a branch. The layout makes one block per group of modules (workspaces, title, status, resources,
tray, clock, launcher); `flat` keeps its separators and the block styles drop them (`underline` has since moved to the block layout, with no dots). Under `module_colors = "pills"`, `flat` and `underline` behave like `full`.

Date: 2026-10-08 · Source: tests `paint_bar_under_flat_is_paint_to_the_byte` (`paint/tests/painter.rs`), `every_style_is_read_and_calm_is_the_default` (`theme/settings/tests.rs`), `block_styles_drop_the_separators_and_pad_each_block`, `flat_records_no_group` and `flat_separates_with_a_dim_dot` and `underline_lays_out_like_the_block_styles_without_dots` (`layout/tests/bar.rs`) and `pills_paint_nothing_extra_under_flat_and_underline` (`paint/tests/bar_shapes.rs`)

### A restyle that moves the bar waits for the compositor's configure

Switching to or from `floating` changes each bar's margin, size and exclusive zone, so the bar is not
painted until the compositor's configure for the new placement arrives (its old buffer would show under
the new placement). A bar never freezes waiting for an exact echo: only the first configure after a
placement, and only one that answers the previous placement, keeps the hold; the second ends it
whatever its height, so a compositor that refuses the resize cannot hold the bar.

Date: 2026-10-08 · Source: tests `a_bar_waiting_for_its_new_placement_is_not_drawn`, `only_the_answer_to_the_previous_placement_keeps_holding` and `the_second_configure_after_a_placement_always_ends_the_hold` (`wayland/tests.rs`); `only_a_switch_to_or_from_a_floating_placement_reconfigures_the_surfaces` (`watch/tests/reload.rs`); headless `floating_moves_the_bar_down_by_its_margin_and_back`

### The Mango and Sway backends read bounded data

A Mango snapshot is read for at most 16 outputs, 32 tags per output and 512 clients, a Sway tree for at
most 64 workspaces, 512 windows and 64 levels, and labels are cleaned and cut like every backend's.
A Mango line over 1 MiB or a Sway reply over 4 MiB ends the session, which is the usual outage (the bar
shows `–`, then the backoff). No new thread, no wake-up at rest, no child process: Mango is read on two
sockets in one blocking `poll`, and `mmsg` is never spawned.

Date: 2026-10-13 · Source: tests `bounds_and_labels` (`crates/shell/alpheus-compositor/src/models/mango/tests.rs`, `crates/shell/alpheus-compositor/src/models/sway/tests.rs`), `the_walk_stops_at_max_depth` and `a_deep_reply_is_bounded_on_the_compositor_stack`; guardrail `the_mango_and_sway_backends_have_no_panicking_path`; memory `at_rest_no_wakeups_under_sway_and_mango` (`tests/memory.rs`)

### Mango's socket path is read again at each session

The socket a Mango session opens is `$MANGO_INSTANCE_SIGNATURE`, an absolute path that embeds the
compositor's pid, so it is read again each time a session starts, after the first detection and after
every outage and backoff; the detected path is used only when the variable is gone or unusable.

Date: 2026-10-13 · Source: tests `the_mango_path_is_read_again_at_each_session` and `mango_socket_is_the_variable_itself_absolute_only` (`sources/tests/compositor.rs`)

### Nothing of the launcher stays resident while it is closed

The launcher is a layer-shell surface of the daemon, made when it opens and dropped when it closes, with
its click-outside scrims and its catalog; only the history file stays, and the apps are scanned on a
short-lived thread started at open. A launcher error closes the launcher and never the bar. The one
exception is the keyboard, kept after a close (the next entry).

Date: 2026-10-05 · Source: guardrail `nothing_resident_while_the_launcher_is_closed`; memory `at_rest_no_wakeups_after_a_launcher_cycle` (`tests/memory.rs`); headless `thirty_launcher_closes_by_key_then_an_outside_click_keep_the_bar_alive`

### The launcher keeps its keyboard after a close

The launcher's close leaves the seat's keyboard bound, so SCTK parses the locale's Compose table once
and not at every open: about 116 KB resident once a launcher has opened, no wake-up at rest, and
3 ms less CPU per open after the first on pc-simu (the Super+X burst 7.9 -> 5.0 ms, at the 5 ms
line, 7.4 ms on the X230t, under a frame). A popup's close, a capture, a notes pad, a launcher panic
and a keymap change while closed still release it; a daemon whose launcher never opens binds nothing.
A dead key left half typed is the one exception at the next open: SCTK never resets its compose state, so the open drops the kept keyboard (`Composing`), and only that open parses the table again.
The owner chose the CPU over the 116 KB on 2026-12-03.

Date: 2026-12-03 · Source: memory `at_rest_no_wakeups_with_the_launcher_keyboard_kept` (`tests/memory/small_features.rs`); cpu Super+X reopen (`tests/cpu/tools.rs`); commits `a42b66b9`, `a66d350a`; headless `a_dead_key_left_pending_does_not_reach_the_next_open`

### A launched program is never a child of the bar

An app starts in its own `systemd-run --user --scope` when a user manager runs, and fully detached
otherwise or when `systemd-run` is missing (decided once per open), so it never dies with the bar. The
arguments are an argv, never through a shell: the `Exec` field codes are expanded, and a program missing
from `$PATH` is reported in the box before anything is spawned. The command mode (`>`) is the only place
a shell is used, and only for the text the user typed. A window is focused through the configured
template, never in a scope.

Date: 2026-10-05 · Source: tests `an_app_starts_in_its_scope_or_detached`, `without_systemd_run_the_app_is_retried_detached`, `a_missing_program_is_reported_before_systemd_run` and `windows_are_focused_through_the_template_never_in_a_scope` (`crates/shell/alpheus-launcher/src/run/tests/perform.rs`); guardrail `every_launcher_activation_stays_on_the_allowlist`

### The launcher reads its command sources after the apps, on the same thread

The `list` commands of `[[sources]]` run at each open, one after another, on the scan thread that read the
apps and the commands, after the apps were delivered: the box has its apps first and the source entries
join the results as a second delivery. Nothing runs between opens or per keystroke, an unconfigured
source costs nothing, and a source that panics loses its own entries, never the apps. Source entries
show in the All mode on a typed query only; at equal score they come after windows, apps and tools and
before commands, and their frecency is kept per source and line.

Date: 2026-10-10 · Source: tests `a_panicking_source_run_loses_its_entries_never_the_apps` (`crates/shell/alpheus-launcher-kit/src/scan/tests/spawn.rs`), `entries_follow_the_catalog_rule_on_an_app_launcher_only` (`features/launcher/host/tests.rs`), `entries_arriving_after_typing_join_the_results` (`crates/shell/alpheus-launcher/src/state/launcher/tests/launcher.rs`), `the_kind_order_puts_tools_between_apps_and_source_entries` and `entry_frecency_is_kept_per_source_and_line` (`crates/shell/alpheus-launcher/src/matching/tests/ranker.rs`); headless `the_empty_query_shows_no_source_entry`

### A command source is bounded and cannot stall the launcher

A source's `list` command runs with its standard input and error on `/dev/null`, gets 1 s in all (then
it is killed and reaped, and the lines read so far are kept) and is read up to 2,000 lines and 256 KiB
(past either it is killed). Each line is cleaned (invalid UTF-8, control characters and bidi overrides
dropped, lines over 512 bytes and empty lines skipped, duplicates kept once) and a failing source is
logged once per open with its name and never its lines. There are at most 8 sources, and a `run`
command holds `{line}` as exactly one whole argument, so a line can never be split or reinterpreted.

Date: 2026-10-10 · Source: tests `a_hang_is_killed_at_one_second_and_its_lines_so_far_are_kept`, `a_flood_stops_at_the_line_cap`, `a_flood_of_long_lines_stops_at_the_byte_cap`, `a_source_s_lines_are_cleaned_and_deduplicated_in_order` and `run_argv_puts_the_whole_line_in_one_argument` (`crates/shell/alpheus-launcher-kit/src/sources/tests/`); `each_source_rule_refuses_with_its_reason` and `the_source_limits_themselves_are_accepted` (`crates/shell/alpheus-config/src/launcher/tests/launcher_config.rs`); headless `a_hung_source_is_killed_and_nothing_stays_awake`

### The tray owns the watcher when it can, and is a host of another's otherwise

The daemon asks for `org.kde.StatusNotifierWatcher` without replacing an existing owner. When it owns the
name it serves the watcher and is its own host. When another bar owns it, the daemon serves nothing and
follows that watcher's list and signals as a host only; if that watcher leaves, it takes the name, and
applications register again on their own. The watcher and host are written in-house, because the
protocol is small and the crates evaluated block on every call, always fetch icon pixmaps and have no
host-only fallback.

Date: 2026-10-05 · Source: tests `request_name_only_ever_asks_the_watcher_name_without_replacing` (`crates/shell/alpheus-session-bus/src/wire/tests/session_bus.rs`), `nothing_is_served_while_another_watcher_owns_the_name` and `the_watcher_answers_what_clients_check` (`crates/shell/alpheus-session-bus/src/tray/tests/watcher.rs`)

### The tray asks one property at a time, never icon pixmaps, with a 2 s timeout

Every tray call is asynchronous, matched by serial when the answer arrives, and times out after 2 s
(`session_bus::bus::TIMEOUT`), so a silent application never blocks the loop. Each property is one `Get`,
never `GetAll` (which would carry the icon pixmaps, hundreds of KB for Steam or Discord), every property
is optional and allowed to fail, and a failed one is not asked again until a signal names it. The icons
are glyphs, so the pixmaps are never requested.

Date: 2026-10-05 · Source: tests `each_property_is_one_get_never_getall` and `failed_properties_are_not_asked_again_until_a_signal_names_them` (`crates/shell/alpheus-session-bus/src/tray/items/tests/host.rs`), `tooltip_title_without_decoding_pixmaps` (`crates/shell/alpheus-session-bus/src/codec/tests/decoding.rs`)

### The clipboard history is off by default, kept in memory, and wiped when removed

`[clipboard] enabled = true` in `bar.toml` turns it on, read at start: a resident reader of everything
the user copies is a privacy choice, so it is asked for and never inherited. Off, nothing of it is
bound, allocated or armed. On, the last 50 plain-text copies of at most 4 KiB are kept in memory only,
never on disk, and text removed (Delete, Clear, eviction, a dropped read, a cancelled source) is
overwritten before it is freed; the history is wiped at shutdown, pins included. A copy that carries a
password-manager hint is never read, and neither is one made while a launcher password prompt is open
or in the 5 s after it closes.

Date: 2026-11-16 · Source: tests `clipboard_is_off_by_default` (`crates/shell/alpheus-config/src/bar/tests/clipboard_config.rs`), `a_row_wipes_its_first_line_too` and `debug_never_prints_text` (`crates/shell/alpheus-launcher-kit/src/clipboard/history/tests.rs`), `sensitive_hint_wins_over_text` and `quiet_window_rules` (`crates/shell/alpheus-launcher-kit/src/clipboard/offer/tests.rs`); guardrails `the_clipboard_shutdown_wipes_pins_too` and `the_clipboard_sensitive_hint_type_is_never_received`; headless `clipboard_verbs_when_off_exit_2` and `clipboard_skips_copies_around_a_password_prompt`

### One file names the clipboard protocol, and only it sets the selection

`features/clipboard/control.rs` is the only file that names a data-control protocol (`ext-data-control-v1`, else the
wlr one at version 1) and the only one where `set_selection` appears: the history puts an entry back
by owning the selection from the daemon, with a source of its own that carries a marker type, so that
its own copy is not read back. The primary selection is never set, never read, never kept as text and never in the
history. Nothing ever clears the
user's clipboard. This is not a write to the compositor's configuration, which `docs/SCOPE.md` forbids;
it is what every application's copy does.

Date: 2026-11-16 · Source: guardrails `the_clipboard_selection_is_set_only_by_the_own_source` and `the_clipboard_offer_is_wrapped_in_destroy_on_drop`; tests `own_marker_is_skipped` (`crates/shell/alpheus-launcher-kit/src/clipboard/offer/tests.rs`) and `own_offer_is_never_read` (`features/clipboard/tests/app.rs`)

### Night light writes gamma, from one file

`[auto] night_light` colours the screen natively, through `wlr-gamma-control-unstable-v1`, and
`features/auto/gamma/mod.rs` is the only file that names it. It is the owner's choice of 2026-12-14: gamma
is the one colour path that needs no external tool (no wlsunset, no hyprsunset left running), and the
compositors alpheus runs on (Mango, Sway) offer it. It is confined like the output configuration and
the clipboard's selection. At day (6500 K) no control is held, so the compositor's own ramp is back and
a closed feature costs nothing; the manager is bound only with the key. A second gamma client is
refused by the compositor: the control fails and is left alone until the day. An output that refuses
its control (DisplayLink, a virtual output) is skipped: the others keep following the light and the
toggle works. Only when every control alpheus asked for has failed does the row read `in use` (drawn
dim) and alpheus does nothing more until the day. This is a write to the screen's colour, not to the compositor's configuration.

Date: 2026-12-14 · Source: guardrail `gamma_only_in_gamma_rs`; tests `a_new_output_gets_the_ramp_in_force`, `a_control_is_created_once_and_destroyed_with_the_day` and `one_failed_output_among_live_ones_is_skipped_not_in_use` (`features/auto/gamma/tests.rs`)

### The notepad saves on every close and 2 s after the first unsaved edit, and never writes a file it could not read

The pad is written on every close when it was edited, and while it is open 2 s after the first unsaved
edit (one deadline armed only while the pad is open and edited; later keys do not push it back, so at
most 2 s of typing is ever unsaved). A failed save is one log line and `not saved` on the title row, and
the next edit or the close tries again; a close whose save fails keeps the text in memory for the next
open. A file that cannot be read safely (too large, not UTF-8, not a regular file of the user's, in a
directory that is not theirs) opens the pad read only and is never written, so a hand-edited file is
never truncated. The write is private and atomic, and an empty pad removes the file.

Date: 2026-11-15 · Source: tests `the_save_deadline_exists_only_while_open_and_dirty` and `save_is_private_and_atomic` (`crates/shell/alpheus-notes/src/disk/tests/store.rs`), `a_refused_file_is_never_written` and `load_refuses_too_large_and_not_utf8_showing_their_start`, `a_failed_save_stays_edited_so_the_close_saves_again` (`features/notes/app.rs`); headless `notes_a_failed_close_save_is_kept_for_the_next_open` and `notes_autosaves_while_open`

### The control center reads only the visible tab, and a failed domain waits

Only the tab on screen is refreshed, each domain at its own period (Home: the volume every second,
brightness and do not disturb 2 s, keep awake, network and Bluetooth 5 s, profiles, keyboard backlight
and night light 10 s; Sound and Displays 2 s, Bluetooth 3 s, Network 5 s; Power never: the tools that
cost a process or never change on their own are the slow ones, and an action or entering the tab reads
at once, so nothing is shown stale after a gesture; out of focus every period is five times longer, never stopped: a tiled window may stay in view), a domain that failed is retried at most every 15 s (`FAILED_RETRY`), nothing runs in the
background and nothing when the window is closed.

Date: 2026-10-03 · Source: tests `tick_refreshes_home_by_domain`, `home_reads_each_domain_at_its_own_period`, `tick_refreshes_each_tab_at_its_own_period`, `an_action_and_entering_a_tab_read_at_once`, `an_open_home_tab_spawns_few_processes_a_minute` (`run/tests/worker.rs`), `an_unfocused_terminal_reads_at_five_times_the_period`, `a_key_or_a_mouse_event_proves_the_focus`, `tick_reads_nothing_on_power`, `tick_does_not_reread_a_failed_domain` and `a_failed_domain_never_read_is_read_at_the_next_tick` (`app/center/tests/app.rs`)

### The control center reads Shield on entry, after an action and on refresh, never on the period

The Network tab's Shield read makes the daemon run the configured `blocked` command (`usbguard`), so
it is left out of the tab's 2 s tick (and of the failed-domain retry): it is read on entering the tab,
after a Shield request and on the refresh key. A change made elsewhere shows at the next of those.

Date: 2026-12-16 · Source: test `a_tick_never_reads_shield_but_entry_and_f5_do` (`app/center/tabs/network/tests/shield.rs`)

### The control center draws its first frame before any read returns

The first render never waits for a system tool: it is drawn at once and filled as the worker thread
answers, so the window opens in under 100 ms even when every tool takes 500 ms to answer.

Date: 2026-10-04 · Source: tests `first_render_under_100_ms_even_with_slow_tools`, `first_render_of_the_dashboard_under_100_ms_even_with_slow_tools` and `first_render_of_diagnostics_under_100_ms_even_with_slow_tools` (`crates/control/alpheus-center/tests/first_render.rs`)

### The control center runs a fixed list of commands, and systemctl only to read, or to restart or clear a user unit

Every command the control center launches is on an allowlist that a guardrail test checks against a fake
executor. `systemctl` is limited to `suspend`, `reboot` and `poweroff`, reading the failed units and the
services, `show-environment` and `--version`, and, for the user manager only, restarting a unit without
blocking or resetting its failed state: it never starts or stops a unit or changes the environment.
Actions on a system unit never reach the executor: they run in the control center's own window.

Date: 2026-10-04 · Source: tests `every_launched_command_is_on_the_allowlist`, `systemctl_never_starts_stops_or_changes_the_environment` and `the_systemctl_line_rule_itself_bites` (`crates/control/alpheus-center/tests/guardrails.rs`)

### The control center draws its rail from 84 by 26 cells, and its dashboard from 64 by 20

At 84 columns by 26 rows or more the control center draws the left rail with one hue per tab, and the
Home tab as a dashboard when its body is at least 64 by 20; below those sizes it draws the classic tab
bar and rows. The sizes were set after measuring a real 87 by 26 window, and the existing 80 by 24 tests
cover the classic layout.

Date: 2026-11-15 · Source: tests `the_rail_needs_84_columns_and_26_rows`, `an_87_by_26_window_shows_the_rail` and `resizing_across_the_threshold_keeps_hits_honest` (`ui/tests/rail.rs`), `the_dashboard_needs_a_64x20_body` and `a_90_by_26_window_shows_the_whole_dashboard` (`views/tests/home.rs`)

### Screenshots are encoded by the `png` crate, on a short-lived thread, and nothing of a capture is kept

The only new dependency of the captures is `png` with its default features off (its backend is
`flate2` over `miniz_oxide`; no image-format zoo, no `image` crate): about 78 KB in the stripped
daemon, measured back to back against the commit before it. A capture lives in its own shm pool,
dropped the moment the compositor answers, so the bar's pool never grows by a screenshot and a cycle
leaves the anonymous memory where it was. One folder, `features/captures/screencopy/` (one file until 2026-12-24),
speaks the screencopy protocol.

Date: 2026-11-24 · Source: tests `encode_png_round_trips_a_small_image`, `a_wrong_size_is_refused` (`crates/shell/alpheus-captures/src/pixels/tests/encode.rs`), `a_capture_cycle_gives_its_memory_back` and `capture_output_returns_a_frame_of_the_output_size` (`tests/screencopy_headless.rs`), `screencopy_only_in_screencopy_rs` (`tests/guardrails.rs`)

### A capture never touches the clipboard unless it succeeded

A cancelled selection is silent and leaves the clipboard as it was; a capture that failed gives one
critical notice and leaves it too; the success notice follows a capture that happened. The clipboard is
only reached by the worker with PNG bytes in hand, and a copy command that cannot start is a failure,
not a success. A custom `copy` command must accept a PNG on its standard input: the default `wl-copy`
alone is told `--type image/png`. The external tools keep the rule: alpheus copies what an
annotation tool wrote back or the text a recognizer printed, only after the tool exited 0 with a
result; the default satty flags turn its own copy into a save (`--copy-command "cat >/dev/null"
--save-after-copy --early-exit`, checked against satty 0.20.1), so it never reaches the clipboard by
itself. The copy command reads the whole image and throws it away: satty saves only once its write
to the command succeeded, and a command that does not read (`true`) breaks that write for any image
past the pipe's 64 KiB, which would lose the annotation as a silent cancel.

Date: 2026-11-24, tools 2026-11-25 · Source: tests `the_default_annotate_copy_command_reads_a_whole_large_image` (`crates/shell/alpheus-config/src/bar/tests/captures_config.rs`), `a_cancel_is_silent_and_never_copies`, `the_notices_say_what_happened_and_only_a_success_is_a_calm_one`, `a_tool_closed_without_output_is_silent_and_a_failed_one_is_critical` (`crates/shell/alpheus-captures/src/steps/flow/tests.rs`, `crates/shell/alpheus-captures/src/steps/tests/notice.rs`), `a_tool_failure_is_critical_and_never_copies`, `ocr_copies_stdout_text_and_an_empty_output_is_a_cancel` (`crates/shell/alpheus-captures/src/output/tests/tools.rs`), `captures_default_to_the_external_tools_and_no_folder` (`crates/shell/alpheus-config/src/bar/tests/captures_config.rs`), `an_area_outside_the_frame_is_a_capture_failure_and_nothing_is_copied`, `a_copy_that_cannot_start_is_a_copy_failure_and_no_file_stays`, `a_custom_copy_command_is_run_as_written` (`crates/shell/alpheus-captures/src/output/tests/deliver.rs`), `a_cancelled_capture_is_silent_and_copies_nothing` (`tests/headless_session.rs`)

### A capture waits for the selector's removal

The selector's surface is destroyed before its answer is used, but the compositor must deal with the
removal before a frame is asked, or the dim is in the capture. The flow therefore waits for a
`wl_display.sync` sent after the destruction (`Step::Settle`, then `Flow::settled`); the selector's
answer never asks for the frame itself. On the harness's sway the dim stays out even without the wait
(requests are handled in order), so the rule is pinned on the flow and by a guardrail, and the headless
test checks the pixels.

Date: 2026-11-24 · Source: tests `a_selection_waits_for_the_compositor_before_the_frame_is_asked`, `every_scope_waits_for_the_compositor_before_its_frame` (`crates/shell/alpheus-captures/src/steps/flow/tests.rs`), `a_frame_is_asked_only_after_the_selectors_removal_is_settled` (`tests/guardrails.rs`), `an_area_capture_has_no_dim_tint` (`tests/headless_session.rs`)

### A screenshot reaches the copy command as a file on its standard input

`Executor::spawn_with_input` carries at most one page, which a PNG far exceeds. The worker writes the
PNG to a private file (`$XDG_RUNTIME_DIR/alpheus/capture.png`, owner only, atomic), starts the copy
command with that file as its standard input (`Executor::run_with_stdin_file`: no pipe to fill) and waits at most 5 s for the command's own exit,
the foreground of `wl-copy` ending once it has read the file; "copied" means that exit was 0, as
`screenshot.sh` checks `wl-copy`'s. A non-zero exit, a signal or the timeout (the command is killed,
never what it left behind) is a copy failure. The file is removed afterwards, also when the worker
panics (a panic ends the capture as a failure), and a start clears one a killed daemon left. The cut,
the encoding and this run on a short-lived `alpheus-capture` thread, one at a time.

Date: 2026-11-24 · Source: tests `run_with_stdin_file_feeds_a_big_file_and_reports_the_exit`, `run_with_stdin_file_returns_at_the_foreground_exit_and_kills_at_the_limit` (`alpheus-common/src/exec/tests/system.rs`), `the_png_reaches_the_default_copy_command_as_a_file_on_its_stdin`, `a_copy_command_that_exits_badly_or_hangs_is_a_copy_failure`, `a_panicking_executor_ends_the_capture_as_a_failure_and_leaves_no_file`, `stale_private_files_are_removed_at_start_and_nothing_else` (`crates/shell/alpheus-captures/src/output/tests/deliver.rs`), `the_png_is_encoded_on_the_capture_thread_and_copied_through_a_file`, `the_capture_worker_always_mails_its_ending` (`tests/guardrails.rs`), `a_start_clears_the_capture_files_a_killed_daemon_left` (`tests/headless_session.rs`), `at_rest_no_wakeups_after_a_screen_capture` (`tests/memory.rs`)

### A frame that never comes fails the capture, and a late frame is never the next one's

One capture runs at a time, so a compositor that never answered a frame request would hold the slot
until the daemon restarted. A one-shot timer, armed only while a frame is awaited (5 s), fails the
capture, destroys the frame object and frees the slot. Every answer (the round trip, the frame, the
deadline) carries the number of the capture it is for, so the late answer of a capture that has ended
is dropped unread and never taken for the next one's.

Date: 2026-11-24 · Source: tests `a_frame_that_never_comes_fails_the_capture`, `a_late_frame_from_an_old_generation_is_ignored` (`crates/shell/alpheus-captures/src/steps/flow/tests.rs`), `a_capture_that_ends_gives_up_its_frame_and_its_deadline`, `the_frame_deadline_is_armed_only_while_a_frame_is_awaited` and the `Timer::` entry of `nothing_resident_while_the_launcher_is_closed` (`tests/guardrails.rs`)

### The colour picker picks from a frozen frame and copies text through `copy`, as written

The picker captures the focused output once, through the same flow as a whole screen (the settle
round trip first, so a closing menu is not in it), and shows that frame on its own Overlay surface:
moving content stands still, and the lens reads the very pixels the click picks. The frame belongs
to the open picker and goes with it at close; nothing of it stays. The value is text: `{hex}` is
`#RRGGBB` in upper case, `[captures] pick_format` may fill `{r}`, `{g}`, `{b}` and `{hex}` instead.
It reaches `launcher.toml`'s `copy` the way a screenshot does (a private file, `pick.txt`, on its
standard input, from the `alpheus-capture` thread), so "copied" is the command's exit 0; the command
is run as written, with no image type, and a custom one must accept text on its standard input. Esc,
a right click, focus taken or another surface opened is a silent cancel; the compositor taking the
surface away, or no buffer to open it, is a critical failure; the clipboard is touched only by a pick.

Date: 2026-11-24 · Source: tests `a_pick_settles_grabs_the_screen_then_opens_the_picker`, `a_picker_that_fails_ends_the_pick_as_a_critical_failure` (`crates/shell/alpheus-captures/src/steps/flow/tests.rs`), `esc_picks_nothing_and_copies_nothing`, `the_value_is_uppercase_hex_by_default`, `pick_format_fills_r_g_b_hex` (`crates/shell/alpheus-captures/src/pick/tests/picker.rs`, `crates/shell/alpheus-captures/src/pick/tests/value.rs`), `a_picked_value_reaches_the_copy_command_as_text`, `a_picked_value_the_copy_command_refuses_is_a_copy_failure` (`crates/shell/alpheus-captures/src/output/tests/deliver.rs`), `the_picker_frame_is_kept_only_while_the_picker_is_open`, `a_picker_that_cannot_open_fails_its_capture` (`tests/guardrails_captures.rs`), `colour_picker_copies_the_pixel_under_the_pointer` (`tests/headless_session.rs`), `at_rest_no_wakeups_after_a_colour_pick` (`tests/memory.rs`)

### Only screencopy.rs names the capture protocol

`zwlr_screencopy_manager_v1` is named in one place, `features/captures/screencopy/` (one file until 2026-12-24,
since then a folder with one public type a file), which captures one
output into its own short-lived shm pool and answers ready or failed; everything else of the
captures sees a `Frame`. The external recorder speaks the protocol itself, in its own process: alpheus
never records through it. A later move to `ext-image-copy-capture` then touches one folder.

Date: 2026-11-25 · Source: test `screencopy_only_in_screencopy_rs` (`tests/guardrails.rs`)

### An external capture tool runs as a watched child of the daemon

An annotation editor stays open as long as the user works in it, so it cannot run on the
`alpheus-capture` worker, whose waits are bounded in seconds. The daemon starts the tool as its own
child (`Executor::spawn_watched`: its own process group, standard input `/dev/null`, SIGINT if the
daemon dies) and puts the child's pidfd on the event loop: the descriptor turns readable only when the
process ends, so nothing polls, no thread waits and no timer is armed while it runs, and the watch is
removed with the end. The image is a private `capture-<n>.png` in `$XDG_RUNTIME_DIR/alpheus` (owner
only); the tool's output is a private file made by alpheus before the tool starts (`capture-<n>-out.png`
for the editor to write into, `capture-<n>.txt` as the recognizer's standard output), so it stays
owner-only whatever the tool's umask; `{file}` and `{out}` are whole arguments, never inside a longer
one (`[captures]` is refused otherwise). Exit 0 with an image or a text is the result, exit 0 with
nothing is a silent cancel, anything else (another code, a signal, a tool that cannot start, more
than 256 KiB of text) is a critical failure. Every file goes on every path, and a start clears what a
killed daemon left. One capture at a time includes the tool's run: a screenshot asked while the
editor is open is ignored, as during any capture. A kernel without pidfds (before Linux 5.3) cannot
run the tools: the child is killed at once and the capture fails.

Date: 2026-11-25 · Source: tests `a_watched_program_signals_its_end_on_its_descriptor_and_gives_its_code`, `a_watched_program_writes_its_output_to_the_file_given`, `a_watched_program_is_interrupted_when_its_thread_ends` (`alpheus-common/src/exec/tests/system.rs`), `annotate_passes_whole_file_and_out_and_copies_the_result`, `ocr_copies_stdout_text_and_an_empty_output_is_a_cancel`, `a_tool_failure_is_critical_and_never_copies`, `temp_files_are_0600_and_removed` (`crates/shell/alpheus-captures/src/output/tests/tools.rs`), `an_annotation_runs_the_tool_then_copies_what_it_wrote` (`crates/shell/alpheus-captures/src/steps/flow/tests.rs`), `the_tool_placeholders_are_whole_arguments_where_each_tool_needs_them` (`crates/shell/alpheus-config/src/bar/tests/captures_config.rs`), the `Generic::new` entry of `nothing_resident_while_the_launcher_is_closed` and `a_recording_lights_the_privacy_glyph_while_it_runs_and_its_watch_goes_with_it` (`tests/guardrails.rs`), `annotate_copies_what_the_tool_wrote`, `ocr_copies_the_text_the_tool_printed` (`tests/headless_session.rs`)

### Recording is the external tool's, driven and stopped by alpheus

alpheus encodes no video: `[captures] record` (wf-recorder by default) records, as a watched child
of the daemon. alpheus chooses what and where: the whole focused output or a selected area, given as
`{geometry}` (`x,y wxh` in the compositor's logical pixels, as slurp prints it; the whole output is
its own geometry, since wf-recorder asks on its standard input which output to record when there are
several and it has neither `-g` nor `-o`), and a free `screenrecord-%Y%m%d-%H%M%S.mp4` in
`$XDG_VIDEOS_DIR` (else the videos entry of `user-dirs.dirs`, else `~/Videos`), never over a file.
`--capture stop` or the Stop row sends SIGINT to the recorder's own process group, and to nothing
else: no pattern, no other group, only the child alpheus is still the parent of. A recorder that left
its group (the group signal finds nobody) gets the signal by its pid, still only while it is our
unreaped child; what it started is then out of reach, so the recorder must stay in its group.
The recording ends when the recorder does: exit 0 with a non-empty file is "Recording saved" (the file's name in the
notice, never in a log), anything else is critical. One recording at a time; captures may run while it
records. The privacy module's screen glyph shows `alpheus` while it runs (a recorder that bypasses
PipeWire is seen by no other source on Sway or Mango). At the daemon's shutdown the recorder gets
SIGINT and at most 2 s to finish its file, and the signal guard leaves that time; a recorder still
running then is let go, never killed (a kill would leave its file unplayable), and its ending is
logged as not confirmed. An ending at shutdown is a log word only, never a notice: the notification
server is alpheus's own and stops with the daemon, so nobody would see it. Nothing is persisted: a recording is never adopted after a restart.

Date: 2026-11-25 · Source: tests `record_spawns_with_the_geometry_and_stop_sends_sigint_to_it_only`, `the_daemon_stop_ends_the_recording_with_sigint`, `a_recording_never_writes_over_a_file`, `a_recording_that_fails_or_leaves_nothing_is_a_failure` (`crates/shell/alpheus-captures/src/output/tests/record.rs`), `a_released_watched_program_is_not_killed` (`alpheus-common/src/exec/tests/system.rs`), `recording_lights_the_privacy_screen_glyph` (`crates/shell/alpheus-status/src/privacy/tests/indicators.rs`), `the_shutdown_grace_covers_the_recorders_stop_while_recording` (`startup/run/tests.rs`), `the_capture_rows_follow_their_tool_and_stop_shows_only_while_recording` (`crates/shell/alpheus-launcher/src/tools/catalog/tests/catalog.rs`), `interrupt_reaches_the_watched_program_only`, `an_interrupt_is_never_sent_to_a_reaped_pid`, `a_program_outside_its_group_is_signalled_by_its_pid`, `a_watched_program_s_signals_fall_back_to_its_pid` (`alpheus-common/src/exec/tests/system.rs`), `the_recording_signal_reaches_only_the_recorder_alpheus_started`, `the_shutdown_ends_the_recording_before_anything_goes` (`tests/guardrails.rs`), `record_then_stop_notifies_saved`, `recording_lights_the_privacy_screen_glyph_on_the_bar`, `a_recording_running_at_the_daemon_stop_is_finished` (`tests/headless_session.rs`), `at_rest_no_wakeups_after_a_recording` (`tests/memory.rs`)

### Large blocks are always mapped on their own

glibc raises its mmap threshold to the size of the first large block a program frees, and from then
on serves blocks of that size from an arena's heap. In the daemon the first such block is a
capture's frame (3.6 MB at 1280 × 720): after it, the worker's image and PNG came from the second
arena (`M_ARENA_MAX` is 2), where a freed block at the heap's top is never returned by
`malloc_trim`, and one frame's worth of anonymous memory stayed resident from the third capture on
(1,080 → 4,740 KB over ten captures, three runs out of three). The daemon now sets
`M_MMAP_THRESHOLD` to glibc's own default, 128 KiB, at start, next to `M_ARENA_MAX`: setting it
turns the dynamic adjustment off, so every block of 128 KiB or more has its own mapping and is
unmapped when freed. The cost is one `mmap` and one `munmap` per such block: a few per capture,
and elsewhere only where a block that large is allocated. The memory suite is the check that no
other figure rose with it: `startup_pss_per_source` reads the same on both sides, 3 runs each. A
user's `GLIBC_TUNABLES=glibc.malloc.mmap_threshold=…` is overridden by this call.

Date: 2026-11-24 · Source: `limit_malloc_arenas` (`startup/run/mod.rs`), test `at_rest_no_wakeups_after_a_screen_capture` (`tests/memory.rs`)

### Only the user's own processes are offered, and a reused pid is never signalled

The kill list (`alpheus-launch --kill`) lists the processes of the user alpheus runs as, and never
PID 1, alpheus, the session leader, the compositor (found by the kernel's peer credentials of its
socket, since a wrapped compositor runs under another name, and by its name), any ancestor of
alpheus or of the compositor (the script that started the session, the shell that started the bar),
or the user manager (`systemd`): ending one of those ends the session. The exclusions are worked
out once per open and checked again when a signal is sent. A pid alone can name another program
by the time Enter is pressed, so the list keys every row on its pid and its start time (field 22 of
`/proc/<pid>/stat`); before a signal, a pidfd is opened on the pid, the start time is read again,
and the signal goes through that pidfd, which names the process it was opened on for ever. A start
time that differs sends nothing; `kill(2)` by pid is the fallback only for a kernel without
`pidfd_open`. Enter sends SIGTERM; SIGKILL takes Ctrl+Enter and a second Enter 0.4 s to 3 s later,
as the power menu asks. The outcome is said in the box only: no log line or notification carries a
name, a pid or a command line.

Date: 2026-11-24 · Source: tests `only_the_users_processes_are_listed`, `pid_1_alpheus_and_the_session_leader_are_never_offered`, `the_compositor_and_the_user_manager_are_never_offered_by_name`, `a_reused_pid_is_never_signalled`, `a_pid_that_could_reach_a_group_or_init_is_refused`, `an_excluded_pid_is_refused_even_when_asked_for` (`crates/shell/alpheus-launcher-kit/src/processes/tests/`), `ctrl_enter_asks_then_a_second_enter_kills`, `a_reused_pid_says_so_and_sends_nothing`, `every_ancestor_of_the_compositor_and_of_alpheus_is_excluded` (`features/processes/app/tests.rs`), `only_a_kernel_without_pidfd_falls_back_to_kill`, `a_signal_without_a_pinned_process_sends_nothing` (`features/processes/app/signaller/tests.rs`), `the_pid_is_the_peer_of_the_socket`, `a_wedged_compositor_never_blocks_the_caller` (`crates/shell/alpheus-compositor/src/sessions/tests/peer.rs`), `the_kill_list_logs_fixed_words` (`tests/guardrails.rs`), `kill_list_opens_and_signals_by_enter` (`tests/headless_session.rs`)

### A scheduled shutdown always warns a minute before, even when its time has passed

A power off the user did not see coming is the one outcome the shutdown must never have. So the
step after "scheduled" is always the warning (a critical notice with no timeout, `Click to cancel`,
set apart from the notification rules), and the power off comes only after it, at the later of the
end and the warning + 60 s: a laptop that wakes up past the end, or a bar restarted after it, warns
first. A warning the machine slept through (more wall time than monotonic time since it, by over a
second) or one the clock went back before no longer counts and is given again. At start a due
warning waits for alpheus's notification server to own its name, at most 10 s; with no server the
chip still shows the last minute and one log line says the warning was not shown. A shutdown saved
by an earlier boot is dropped at load (the state directory outlives a reboot), as is one with no
`[quick] poweroff` to run. Dismissing the notice does not cancel; its click does. The shutdown is a
slot of the timer, not a timer: a Pomodoro never cancels it and it never ends one.

A warning under a lock screen is not a warning: a notice sits on an overlay layer, below the
locker, so a user who takes over a minute to unlock would be powered off unwarned (the laptop that
slept past the end and woke under hyprlock). So a step due while the session is locked is held, the
warning given before the lock stops counting, and the first check that finds the session unlocked
gives the warning fresh, with its whole minute. The lock is told by a screen locker's process
(`hyprlock`, `swaylock`, `gtklock`, `waylock`, `i3lock`, `xsecurelock`, the user's own), looked up
when a step is due and, during the warning's minute only, every 5 s (a lock that starts and ends
inside the minute would otherwise be missed, and the user powered off with a few seconds of
warning left), once a minute while held, on the shutdown's existing deadline. Logind's `LockedHint`
was set aside because the hyprlock and hypridle 0.1.7 binaries, the only ones read, never mention
it, and its `Lock`/`Unlock` signals because hyprlock, left by its password, sends no `Unlock` (it
does not call `loginctl unlock-session`): a state kept from them would hold the shutdown for ever.
An unknown locker, a zombie or an unreadable `/proc` reads as unlocked, which is how the shutdown
behaved before; the list is in `crates/shell/alpheus-timer/src/poweroff/lockscreen.rs`, the folder read is `[timer] proc_dir`.

A power off that does not happen is not left to a log line either: the shutdown has already left
the chip and the warning when its command runs, so a command that cannot start or ends with an error
(a polkit refusal, an inhibitor, a missing program) would look, to the user, like a machine that
simply did not obey. Only a non-zero exit (or a failure to start) is a failure: an end by a signal
is the session's teardown reaching a power off that is happening. A critical notice, `Power off` with `Power off failed`, set apart from the rules
like the warning, says so, and the shutdown is not retried. The summary names the feature and the
body the outcome, as the captures' failures do. The command runs as a watched child whose pidfd the
event loop hears at its end (nothing polls), the way the recorder does, but started free (no
PDEATHSIG) and let run on when dropped: a custom command that ends the session before it returns,
a crash or a pending polkit prompt must never cancel a power off.

Date: 2026-11-24, amended 2026-11-25 · Source: tests `the_warning_comes_sixty_seconds_before_the_end`, `a_past_shutdown_warns_first_then_powers_off`, `a_warning_holds_only_if_the_wall_clock_did_not_outrun_the_monotonic_one`, `the_warning_is_a_sticky_critical_notice_with_a_cancel_action` (`crates/shell/alpheus-timer/src/poweroff/tests/`), `a_timer_change_never_touches_the_shutdown` (`crates/shell/alpheus-timer/src/focus/tests/timer.rs`), `the_shutdown_check_warns_then_powers_off_and_never_at_once`, `a_suspend_in_the_warning_minute_warns_again_and_never_powers_off_at_once`, `a_short_suspend_in_the_warning_minute_warns_again`, `a_shutdown_from_before_this_boot_is_dropped`, `no_poweroff_command_refuses_the_verb_and_drops_a_pending_shutdown`, `a_warning_waits_for_the_server_but_never_for_long` (`features/timer/app/tests.rs`), `power_off_failure_notice_words` (`crates/shell/alpheus-timer/src/poweroff/tests/`), `only_a_non_zero_exit_is_a_failed_power_off`, `a_power_off_still_running_is_released_never_killed_when_dropped`, `a_lock_inside_the_warning_minute_gives_a_fresh_minute_at_the_unlock`, `a_free_watched_program_outlives_its_launching_thread_and_a_watched_one_does_not` (`alpheus-common/src/exec/tests/system.rs`), `the_power_off_runs_the_configured_command_and_logs_no_command`, `a_locked_session_is_never_warned_or_powered_off_until_it_unlocks`, `the_lock_is_looked_at_only_when_a_step_is_due_or_a_warning_is_in_force`, `the_lock_is_sampled_only_while_the_warning_minute_runs` (`crates/shell/alpheus-timer/src/poweroff/tests/`), `the_known_lockers_are_told_by_name`, `a_running_locker_of_the_user_is_found`, `a_zombie_locker_holds_no_lock`, `another_users_locker_is_not_ours`, `only_numeric_folders_are_processes`, `an_unreadable_proc_is_not_locked` (`crates/shell/alpheus-timer/src/poweroff/tests/lockscreen.rs`), `the_shutdown_is_wired_through_one_path` (`tests/guardrails.rs`), `shutdown_warns_then_runs_poweroff`, `a_past_shutdown_at_start_warns_with_a_bubble_before_any_power_off`, `a_shutdown_due_while_locked_waits_for_the_unlock_then_warns`, `a_failed_power_off_shows_a_critical_notice`, `a_shutdown_and_a_timer_run_side_by_side` (`tests/headless_session.rs`)

### A typed text is one argv element and is never logged

An entry with `ask` takes what is typed in the box as an answer, not a filter, and hands it to `run`
as the one whole element `{text}`, as `{choice}` is: spaces, quotes, `;` or a leading `-` stay inside
that argument, and no shell is put in front. A leading `-` is still an option to the program it
reaches, so an entry of the user's own puts `--` before `{text}` (`run = ["ping", "--", "{text}"]`). `{text}` may not be the program, nor appear in `state`
or `choices_cmd`, and `ask` and `confirm` are refused together (the typed text is the
confirmation). The text can be a host or a path, and it is no place for a secret: the box shows it and the argv is
readable by every user in `/proc/<pid>/cmdline`. It is never in a log line, the history
(which keeps the entry and its fixed choice), a `{:?}` of the action, or another mode's query when
the prompt is left by a click.

Date: 2026-11-24 · Source: tests `the_typed_text_is_one_whole_argv_element`, `text_is_never_recorded_in_history_nor_shown_by_debug`, `a_built_ins_choice_is_recorded_under_its_key_and_its_text_never` (`crates/shell/alpheus-launcher/src/run/tests/perform.rs`), `invalid_rules_make_the_file_invalid` (`crates/shell/alpheus-config/src/tools/tests/validate.rs`), `a_typed_scan_target_never_shows_in_debug_output`, `an_empty_text_runs_nothing` (`crates/shell/alpheus-launcher/src/tools/nav/tests/tools_state.rs`), `a_mode_click_from_the_prompt_drops_the_typed_text` (`crates/shell/alpheus-launcher/src/state/launcher/tests/tools.rs`), `the_tools_logs_are_fixed_words` (`tests/guardrails_tools.rs`)

### The diagnostics tools run in the held terminal, and the scan's target is typed

The network scans, the USB events and the USB reset run in `terminal_hold`: the output stays
readable, and `sudo` (the UDP, OS and aggressive scans, the `modprobe` pair) asks for its password
there, so alpheus itself never runs as root and never sees a password. A scan's target, and the
ports of "Specific ports", are typed in the box through `ask`; each is one whole element, the target
comes after `--` (one starting with `-` is a host, never an option), and ports are digits, commas and
dashes only. The host discovery sweeps the subnet of the default route's interface, read from
`/proc/net/route` (nothing parses `ip`'s output), and only a local net from /16 to /30. The USB reset
asks a second Enter and its command is configurable (`[tools.builtin] usb_reset`, `[]` hides it). The
two shell scripts (the USB events' two streams in one terminal, the reset's chained `modprobe`) are
fixed, the reset's being only the default of its configurable command; nothing typed goes into them. A journal preset is no diagnostics tool of this kind:
it opens the control center on that preset (`alpheus --tab diagnostics --preset <slug>`) in
`launcher.toml`'s plain `terminal`, never through `[actions] open_tab`, whose command takes a tab and
nothing else.

Date: 2026-11-24 · Source: tests `each_scan_builds_its_nmap_command`, `a_target_starting_with_a_dash_is_a_host_never_an_option`, `only_digits_commas_and_dashes_are_ports`, `host_discovery_without_a_subnet_runs_nothing`, `no_default_route_no_connected_route_or_a_tiny_or_huge_net_is_no_subnet`, `the_usb_events_script_is_the_fixed_one` (`crates/shell/alpheus-launcher/src/tools/diag/tests.rs`), `each_scan_runs_in_the_held_terminal_with_its_target_whole`, `usb_reset_runs_the_configured_command_in_the_terminal_after_confirm`, `the_usb_events_run_the_fixed_script_in_the_held_terminal` (`features/tools/app/tests.rs`), `nmap_missing_hides_the_scan_entry`, `an_empty_usb_reset_hides_it` (`crates/shell/alpheus-launcher/src/tools/catalog/tests/catalog.rs`), `every_builtin_argv_stays_on_the_allowlist` (`tests/guardrails_tools.rs`), `a_diag_preset_entry_opens_the_tab_on_it` (`tests/headless_session.rs`)

### A system-bus signal is heard only when it is a broadcast

A signal with a destination (a unicast to the bar's unique name) is delivered whatever the match
rules say, and the system bus's default policy lets any local user send one: another user could
forge `InterfacesRemoved` or `PrepareForSleep(false)` and make the bar drop a Bluetooth device or
re-read every service. `next_signal` drops it before it reads it. (The session bus's codec drops the unicast portal and MPRIS signals the same way; it accepts a tray signal sent unicast, and requires only `NameAcquired` and `NameLost` to come unicast from the bus driver.)
No sender check is added on top: every service the bar listens to broadcasts, and a broadcast
reaches the bar only through a rule whose `sender=` the bus itself resolves to the name's current
owner, so a second table of owners kept by the bar would only copy the bus's own check.

Date: 2026-11-25 · Source: tests `a_unicast_signal_is_never_heard` (`crates/shell/alpheus-sources-dbus/src/wire/dbusrs_bus/tests.rs`), `a_unicast_signal_to_the_bar_is_never_heard` (`tests/dbus_private_bus.rs`, private bus), guardrail `d_bus_is_confined_to_sources_and_read_only`

### A Bluetooth removal is confirmed by a read

An `InterfacesRemoved` for a listed device is not taken as the device's word: the panel reads the
device once, as it does for an addition, and drops the row only when BlueZ no longer has the
object. A removal nobody confirms would end a pairing in progress, since the panel finishes the
action of a device that left the list and BlueZ's pending confirmation is then rejected. The signal
of a device the panel does not list reads nothing.

Date: 2026-11-25 · Source: tests `removed_device_goes`, `a_removal_the_service_denies_keeps_the_device` (`crates/shell/alpheus-sources-dbus/src/bluetooth/bt.rs`)

### Everything alpheus keeps resident fits in 15 MB at rest

With the menus closed, everything alpheus keeps in memory (bar, notifications, OSD, wallpaper)
fits in 15 MB. What opens on demand may exceed it while it is open and gives the memory back when it
closes. This replaces the 120 MB of the scope (`docs/SCOPE.md`, requirement 1): the measured
resident total was already near 15 MB, so the larger figure no longer constrained anything.

Date: 2026-11-26 · Source: `tests/memory.rs` (startup budget `STARTUP_MAX_KB`; the steady state is tightened by the measurement task of the Super+X overview plan)

### The Tools menu opens on a command panel; a letter runs only a tool whose capsule shows, never after `/` or Space nor from Mod+Space; a choice runs only once the user picks it

Super+X opens on a command panel: tabs (All, then each category), each tool on two lines with what it
does, a detail card for the selected one, and a letter that runs a tool in one key. The owner chose
this layout over a grid of category cards after seeing both drawn by the daemon: nothing is hidden
(All scrolls through every category), and each tool says what it does. A key that runs something
at once must never surprise, so a letter acts only on a tool whose capsule is drawn on screen: a tool
the open tab lists but has scrolled out of the pane starts the search with its letter, as a letter
without a capsule does;
`/` or Space start the search, and every letter after them is text; a held key never acts twice;
Mod+Space never shows the panel nor has live letters, since its users type to search. In the search,
no choice is picked by default: with a first chip picked, one Enter on Schedule shutdown would
schedule a 30-minute shutdown, and one on Network scan would start a sweep, actions the user never
chose. A chip is picked by ←/→, by a click on it (which runs nothing), or by a query whose every word
is a case-insensitive substring of the chip's own text (a fuzzy match could pick a chip the user never
aimed at); Enter on a row with chips and none picked opens its choices. Recent is read from the
launcher's existing history (no new file), so a tool run from Mod+Space counts too. The box is
sized once per open and keeps that size, so nothing jumps on the first key; one font size only, so
no second font is loaded. `[tools] panel = false` keeps the category list.

Date: 2026-11-26 · Source: tests `a_letter_runs_the_tool_its_capsule_shows`, `a_letter_of_a_tool_not_in_the_tab_starts_the_search`, `a_held_letter_space_or_slash_runs_and_types_nothing`, `a_mod_space_jump_into_tools_never_runs_a_letter`, `enter_without_a_picked_chip_opens_the_choices`, `a_click_on_a_chip_picks_it_and_runs_nothing`, `panel_off_keeps_today_s_root` (`crates/shell/alpheus-launcher/src/state/launcher/tests/tools.rs`), `a_chip_is_picked_only_by_words_found_in_its_text` (`crates/shell/alpheus-launcher/src/matching/tests/ranker.rs`), `tools_panel_slash_then_letters_search`, `tools_panel_tab_changes_the_tab` (`tests/headless_session/launcher.rs`); spec `docs/history/superpowers/specs/2026-11-26-superx-panel-design.md`

### Every part is measured, resident or not

Every change measures the RAM of every part it touches. The resident daemon has its memory suite
(`tests/memory.rs`) and its 15 MB budget; the parts started on demand, the control center (`alpheus`)
and `alpheus-launch`, now have release memory tests of their own, so a change to a shared crate
cannot grow them unseen. Their bounds are first bounds, about twice the highest of three runs, to
catch a doubling rather than a boot's drift; a growth bound reads anonymous memory. The figures
are recorded in `docs/measurements.md`, "Parts that are not resident".

Date: 2026-11-27 · Source: tests `the_control_center_stays_light_through_every_tab` (`crates/control/alpheus/tests/memory.rs`), `alpheus_launch_stays_light` (`crates/shell/alpheus-daemon/tests/launch_memory.rs`)

### Airplane mode blocks Wi-Fi, Bluetooth and WWAN through rfkill, and leaving it unblocks all three

The quick panel's airplane mode row runs one command, `rfkill block wlan bluetooth wwan`, and
leaving it runs `rfkill unblock wlan bluetooth wwan`. The three types are the radios a laptop
carries that the user expects airplane mode to cut; GPS, NFC, UWB and FM are left alone, so it is
never `rfkill block all`. Leaving does not remember which radios were on before: it unblocks all
three, as GNOME does, and a radio the user wants off stays one Space away on its own row. rfkill
is the one switch the kernel and both services follow: NetworkManager and BlueZ see the block and
the Wi-Fi and Bluetooth rows update through their existing feeds. Driving NetworkManager's
`WirelessEnabled` and BlueZ's `Powered` instead would take two services and two write
connections, and an adapter powered off is not a blocked radio; writing an
`RFKILL_OP_CHANGE_ALL` event to `/dev/rfkill` would take a raw device, `unsafe` and a fake device in
tests. The state is read from sysfs when the panel opens and 300 ms after a radio command: no
`/dev/rfkill` fd, watch or thread. A radio held off by a kill switch does not count, and when every
one is, the row says `hard blocked` and does nothing.

Date: 2026-11-27 · Source: test `airplane_toggle_runs_one_rfkill_for_the_three_types_and_nothing_when_hard_blocked` (`crates/shell/alpheus-quick/src/panel/tests/airplane.rs`), `airplane_state_from_sysfs` (`rfkill.rs`), `every_quick_command_stays_on_the_allowlist` (`tests/guardrails_quick.rs`), `quick::the_radio_rows_send_their_commands_and_leave_the_loop_at_rest` (`tests/headless_session/quick.rs`); spec `docs/history/superpowers/specs/2026-11-27-quick-radios-design.md` (owner decisions 1 and 2)

### The keyboard backlight steps through the device's own levels, and 0 is allowed

The keyboard backlight row moves one of the LED's own levels per ← or → on a keyboard with at most
ten (three on a ThinkPad: off, low, high), and the panel's step in percent of the maximum above that,
at least one level; the row shows a percentage of the maximum, and Space or Enter cycle 0 → max → 0.
A 5 % step like the screen's would move nothing on a keyboard with two lit levels. Unlike the
screen, which the panel never sets below 1 % (a black screen leaves no way back), 0 is allowed: an
unlit keyboard is a normal state, and the screen still shows the row to light it again.

Date: 2026-11-27 · Source: tests `kbd_backlight_steps_by_level_or_by_percent` (`kbd_backlight.rs`), `kbd_backlight_keys_clicks_and_the_wheel_ask_the_leds_class_command` (`crates/shell/alpheus-quick/src/panel/tests/kbd_backlight.rs`), `quick::the_radio_rows_send_their_commands_and_leave_the_loop_at_rest` (`tests/headless_session/quick.rs`); spec `docs/history/superpowers/specs/2026-11-27-quick-radios-design.md` (owner decision 3)

### The bar shows the fullest disk, the popup one block per path

With `[resources] disk_mounts` listing up to four paths, the bar's `disk` figure is the fullest of
them: one figure keeps the bar short, and the fullest is the one that needs watching. The popup has
one block per path, in the order written, named by the path cut from the left (its end tells two
mounts apart); with no list, the single block keeps its name `Disk` and measures `$HOME`. The
paths stay out of logs and config errors, which name an entry by its position: a mount's name can
be private.

Date: 2026-11-27 · Source: tests `the_bar_shows_the_fullest_disk`, `one_block_per_mount_and_monitor_row_follows`, `a_mount_block_is_named_by_its_path_left_truncated`, `no_mounts_keeps_the_disk_block_name`, `disk_mounts_rejects_bad_entries_without_naming_them`; spec `docs/history/superpowers/specs/2026-11-27-resources-gpu-design.md`

### Disks are read every `disk_interval` seconds, the last figures repeat between reads

A disk's fill changes slowly, so the disks are read on the first pass and then once
`[resources] disk_interval` seconds (15 by default) have passed, inside the existing resources
tick: no second timer, no thread. In between, every sample carries the last figures, so the graph
has no gaps. `statvfs` stays on the event loop (a timeout would need a thread), so a `disk_mounts`
path on a network filesystem (`nfs`, `nfs4`, `cifs`, `smb3`, `smbfs`, `sshfs`, `9p`, `ceph`,
`glusterfs`, `davfs`, `afs`, `lustre`, an untyped `fuse`, and every `fuse.*` type except the
local `fuse.gocryptfs`, `fuse.cryfs` and `fuse.encfs`: an unknown FUSE type may be served over
the network) is never `statvfs`-ed at all and shows `—`: a server that stops answering can never
block the bar (owner's decision, 2026-11-27). An automount point (`autofs` in mountinfo until it
is first accessed) is skipped as well, since a `statvfs` would mount the share there and then, on
the loop; a local automount, such as systemd's `/boot`, then shows `—` too. The filesystem type
is read once at start from `/proc/self/mountinfo`, the mount with the longest mount point
containing the path winning (the later line on a tie, a mount over another); the path is matched
by its text, never resolved, since resolving it could hang on that very mount, so a symlink to a
share is not followed, and a listed path holding a `..` is refused at load (it would be matched
against the wrong mount point). `$HOME`, used when the list is empty, is read whatever it lies on,
as before: a session whose home hangs has worse troubles than its bar. Paths are never logged.

Date: 2026-11-27 · Source: tests `disks_are_read_once_per_disk_interval`, `disk_mounts_statfs_only_the_listed_paths`, `a_network_mount_is_found_by_its_longest_mount_point`, `a_disk_mount_on_a_network_filesystem_is_never_statvfs_ed`, `disk_mounts_rejects_bad_entries_without_naming_them`; spec `docs/history/superpowers/specs/2026-11-27-resources-gpu-design.md`

### GPU usage comes from sysfs only; NVIDIA proprietary shows —

The `gpu` item shows usage from the card's own sysfs files, with no command and no library:
amdgpu's `gpu_busy_percent` and its VRAM figures, or Intel's idle residency (see "Intel GPU usage
is an idle-residency estimate, labelled active"). The card is picked among
`/sys/class/drm/card<N>` by the file name of its `device/driver` link (only links are read for the
pick); `amdgpu` first, then `i915` and `xe`, and any other driver never wins, so a DisplayLink
`evdi` card or NVIDIA's proprietary one is never read. `device/power/runtime_status` is read before
any usage file, and a sleeping card gives no figure (see "A GPU's usage is read without keeping it
awake"). NVIDIA's proprietary driver has no such file and no hwmon: its GPU shows `—` in the
popup and nothing on the bar. `nvidia-smi` would be a resident child or a process every tick, and
NVML a library loaded into the daemon; neither fits a bar that runs no command for its figures
(owner's decision, 2026-11-27). `gpu_metric` decides at start what is read (`auto`: usage when a card
offering it is found, else the temperature), so a metric not shown costs no read.

Date: 2026-11-27 · Source: tests `gpu_usage_reads_amdgpu_busy_and_vram`, `a_monitor_only_card_never_wins`, `gpu_nvidia_proprietary_gives_nothing_and_no_panic`, `a_suspended_gpu_is_not_read`, `gpu_metric_temp_reads_no_usage_file`, `gpu_metric_auto_prefers_usage_and_skips_the_sensor`, `the_resources_reader_never_logs_a_mount_an_interface_or_a_card` (`tests/guardrails.rs`); spec `docs/history/superpowers/specs/2026-11-27-resources-gpu-design.md`

### A GPU's usage is read without keeping it awake

Reading a GPU's usage file is not free for its power state, even when the card is awake: i915's
`rc6_residency_ms` and xe's `idle_residency_ms` take a runtime-PM reference for the read, and
amdgpu's `gpu_busy_percent` releases its own with `pm_runtime_put_autosuspend`, which marks the
device busy; the autosuspend timer (10 s on i915, `device/power/autosuspend_delay_ms`) restarts at
each read. Read every pass (2 s by default), a card that would fall asleep never does. So:

- `auto` picks only the card whose `device/boot_vga` reads 1, the one driving the panel; a hybrid
  laptop's discrete GPU is read only when `gpu_sensor` names its driver.
- `device/power/runtime_status` is read before any usage file: only `active`, `unsupported` or no
  such file lets the usage files be opened (`suspended`, `suspending`, `resuming` give no figure).
- The usage file is read at most once per the card's autosuspend delay and a second
  (`device/power/autosuspend_delay_ms`, read when the card is picked and again each time it
  wakes, so a delay changed while it slept is followed), the last figures
  repeating in between: the figure refreshes about every 11 s on Intel and 6 s on amdgpu, and the
  card can still fall asleep between two reads; once asleep it is no longer read. No readable delay,
  or a negative one (runtime PM off: the card never sleeps), reads every pass.
- In `both`, the temperature is read from the hwmon under that same card's device
  (`device/hwmon/hwmon<N>`), never another card of its driver, and follows the same rule; in
  `temp`, so does the hwmon of a secondary card named in `gpu_sensor`, including one absent at
  start (an eGPU plugged in later), spaced once it is picked.

Reading the connectors' power state to read faster while a display is lit was considered and left
out: alpheus never touches the screens' power, not even to read it ("alpheus never handles sleep or
the screens' power"). Never written: only `runtime_status`, `autosuspend_delay_ms` and `boot_vga`
are read beside the usage and hwmon files. Controller ruling, 2026-11-27 (to be confirmed by the
owner; reversible).

Date: 2026-11-27 · Source: tests `auto_picks_only_the_boot_vga_card`, `only_an_active_card_is_read`, `usage_is_read_once_per_autosuspend_delay_and_a_second`, `no_autosuspend_delay_reads_every_pass`, `both_skips_the_sensor_of_a_sleeping_card`, `both_reads_the_hwmon_of_the_gated_card`, `a_wake_reads_the_autosuspend_delay_again`, `temp_spaces_the_hwmon_of_a_named_secondary_card`, `temp_spaces_a_named_secondary_card_that_appears_later`; kernel `drivers/gpu/drm/i915/gt/intel_gt_sysfs_pm.c` (`get_residency`), `drivers/gpu/drm/i915/intel_runtime_pm.c`, `drivers/gpu/drm/xe/xe_gt_idle.c`, `drivers/gpu/drm/amd/pm/amdgpu_pm.c`, `include/linux/pm_runtime.h`

### Intel GPU usage is an idle-residency estimate, labelled active

Intel's drivers expose no busy percent in sysfs, and engine load needs the i915/xe PMU
(`perf_event_open`, `CAP_PERFMON` or root) or `intel_gpu_top` (a resident child): neither fits a
bar that runs no command and asks for no privilege. What sysfs gives any user is idle residency: i915's
RC6 residency (`gt/gt0/rc6_residency_ms`, else `power/rc6_residency_ms` on older kernels) and xe's
GT idle residency (`device/tile0/gt0/gtidle/idle_residency_ms`). Two readings give the share of
the time the GPU was idle; `gpu` shows 100 minus it, rounded and clamped, with a dim `active `
before the percent in the popup, because a GPU kept out of its idle state is not necessarily
loaded: the figure is time awake, not work done. The first pass after start, after a sleep or after
the counter goes back (a wrap of the 32-bit millisecond counter, or a reset) has no figure, like the
CPU's. The reads follow "A GPU's usage is read without keeping it awake" (once per autosuspend
delay and a second, about 11 s on i915). The xe tree is taken from the kernel's driver
(`xe_tile_sysfs.c`, `xe_gt_sysfs.c`, `xe_gt_idle.c`), not checked on xe hardware.

Date: 2026-11-27 · Source: tests `gpu_usage_from_rc6_is_one_minus_the_idle_share`, `busy_from_idle_clamps_and_refuses_a_counter_going_back`, `the_older_rc6_path_is_read_when_gt0_is_absent`, `a_suspension_drops_the_idle_baseline`, `xe_idle_residency_is_read_from_the_tile_tree`, `the_intel_estimate_reads_active`; spec `docs/history/superpowers/specs/2026-11-27-resources-gpu-design.md` (draft Q2)

### The keyboard layout comes from the compositor's own state, never from the keyboard

The keyboard layout's name and the bind mode are read from what the compositor connection already
gives: Mango's monitors snapshot (`keyboardlayout`, `keymode`, two more fields in a line already
parsed, the active monitor's), and Sway's IPC on the connections already open. Never `wl_keyboard`
(its events reach only the focused surface, and the bar never has focus), never evdev or
`/dev/input` (a key-logger by shape), never a `watch keyboardlayout` child of Mango's command-line
client (a resident process for one field). The fields are read only when a module asks
(`Needs::KEYBOARD`): otherwise a layout switch changes no published state: the compositor thread still reads the
snapshot, but it publishes nothing, so the main loop does not wake. The
Caps Lock and Num Lock indicators are left out: no source is both event-driven and private without
keyboard focus (see the spec).

Date: 2026-11-27 · Source: tests `mango_the_monitors_carry_keymode_and_keyboardlayout`, `mango_layout_comes_from_the_active_monitor`, `mango_without_keyboard_publishes_no_layout_nor_mode` (`crates/shell/alpheus-compositor/src/models/mango/tests.rs`), `a_layout_change_without_keyboard_publishes_nothing`, `a_layout_change_with_keyboard_publishes_it` (`crates/shell/alpheus-compositor/src/sessions/tests/mango.rs`), `keyboard_wanted_follows_needs` (`startup/run/tests.rs`); spec `docs/history/superpowers/specs/2026-11-27-osd-keyboard-design.md`

### Sway is asked for its inputs once per session, and only with the keyboard

The Sway source's messages are a fixed list, checked by `sway_writes_only_its_messages`. The
owner extended it on 2026-11-27 (decision 1 of that day) for the keyboard module, with two read-only
additions: `GET_INPUTS` (type 100, no payload), sent once at the start of each session, and a
second subscription that adds the `input` and `mode` events to the workspace and window ones. Both
are sent only when the keyboard is wanted (`Needs::KEYBOARD`); without the module the source sends
exactly what it sent before. The `input` event carries the keyboard's new active layout and the
`mode` event the mode's name, so neither costs a read: no `GET_INPUTS` after an event, no tree read
either, the last published state with the new layout or mode is published. Sway names no mode at
start (neither `GET_INPUTS` nor the tree says it), so none is shown until the first `mode` event.
With several keyboards, the first one with a layout name gives the start, and then the last one
that changed wins. Still never the command message nor any other request.

Date: 2026-11-27 · Source: tests `sway_writes_only_its_messages`, `compositor_requests_are_read_only` (`tests/guardrails.rs`), `keyboard_off_subscribes_to_two_events_and_never_asks_inputs`, `keyboard_on_subscribes_to_four_events_and_asks_inputs_once`, `an_input_event_updates_the_layout_without_reading_the_tree` (`crates/shell/alpheus-compositor/src/sessions/tests/sway.rs`), `sway_get_inputs_picks_the_first_keyboards_active_name`, `sway_no_mode_before_the_first_mode_event` (`crates/shell/alpheus-compositor/src/models/sway/tests.rs`)

### An OSD kind is opt-in and brings the source it reads

`[osd] kinds` lists the pills that show. The three levels (`volume`, `mic`, `brightness`) are on by
default, as before; the passive kinds (`bluetooth`, `dnd`, `profile`, `layout` and `track`) are
opt-in, so a pill at every Bluetooth or profile change is something the user asked for.
A kind brings the source it reads, as the module brought `pw-dump` (`OsdKind::needs`, added by
`modules::needs::needs_of` only with `osd` in `modules`): `bluetooth` the BlueZ domain, `profile`
power-profiles-daemon, `volume` and `mic` `pw-dump` and its OSD scope, `layout` the compositor's
layout (`Needs::KEYBOARD`; under Sway, `GET_INPUTS` and the input and mode events), `track` the
MPRIS players. No log line names a layout, a title or an artist. A list without `volume` and
`mic` therefore starts no `pw-dump` for the OSD, and without `brightness` the verb shows nothing.
`dnd` brings nothing and needs the `notifications` module instead: the flag is the server's, and
alpheus must hold the notification name for it to mean anything, so a `dnd` kind without the module
makes the file invalid rather than silently showing nothing. Each passive kind follows the sound
pill's rules (`osd::Passive`): the first state after its source (re)starts is the baseline, a 1 s
grace follows, a source going down takes a new baseline. Bluetooth shows on a power flip only,
never a device, and no pill or log line names a device or a profile.

Date: 2026-11-27 · Source: tests `osd_kinds_are_read_and_checked` (`crates/shell/alpheus-config/src/bar/tests/osd_config.rs`), `osd_without_sound_kinds_needs_no_sound`, `osd_kinds_bring_their_source`, `kinds_without_the_osd_module_bring_nothing` (`startup/run/tests.rs`), `passive_first_value_is_the_baseline`, `passive_a_source_going_down_takes_a_new_baseline`, `bluetooth_device_changes_do_not_show` (`crates/shell/alpheus-status/src/osd/tests/passive.rs`, `crates/shell/alpheus-status/src/osd/tests/kinds.rs`), `the_osd_logs_are_fixed_words` (`tests/guardrails.rs`); spec `docs/history/superpowers/specs/2026-11-27-osd-keyboard-design.md`

### A user binding replaces a module's default for that button only; a verb runs no new command

`[bindings.<module>]` in `bar.toml` changes one button of one module: `left`, `middle`, `right`,
`wheel_up` or `wheel_down`. A button left out keeps its default, so a binding never changes more
than it names, and an empty `[bindings]` changes no click byte for byte. A binding is either an
argument list, run through the executor as written with `{tab}` and `{output}` replaced as whole
arguments (never a shell string), or one of seven verbs: `none`, `popup`, `quick`, `open_tab`,
`launcher`, `dnd` and `mute`. A verb only reaches what the bar already does on some click, through
the same path (`open_tab` is `[actions] open_tab`, `mute` the volume module's own mute): it runs no
command of its own, writes nothing to the compositor and has no DPMS or idle action. A verb is
refused at load where what it acts on does not exist (`popup` on a module without one, `quick` or
`dnd` without their module). A best-effort list of sleep commands is
refused: an argv that names `suspend`, `hibernate`, `hybrid-sleep`, `rtcwake` or `zzz`, or
`systemctl` or `loginctl` then `sleep`; a suspend froze the DisplayLink dock, and the power rows
never offer one. `systemd-inhibit`'s `--what`, `--who` and `--why` are not read, so a keep-awake
inhibitor stays bindable. What any other command does is the user's choice. A refused binding's
message names the key, never the command. The workspaces and the tray take no binding: their
clicks are navigation. Prior art: waybar's `on-click` keys and i3status-rust's `[[click]]` arrays;
one table per module with one key per button leaves no duplicate to detect.

Date: 2026-11-27 · Source: tests `a_command_binding_runs_as_written`, `each_verb_resolves`, `an_unbound_button_keeps_today` (`input/tests/bound.rs`), `empty_bindings_change_no_click_byte_for_byte` (`input/tests/actions.rs`), `bindings_refuse_the_sleep_words` (`crates/shell/alpheus-config/src/commands/tests/button_bindings.rs`), `bindings_default_empty_and_tooltips_on` (`crates/shell/alpheus-config/src/bar/tests/button_bindings.rs`); spec `docs/history/superpowers/specs/2026-11-27-bar-actions-design.md` (owner's draft Q1, Q2)

### A tooltip spells out only what the bar draws (no SSID, device label or window class)

A module tooltip says in one line what the module's glyphs already show: the full date under the
clock, the volume's percent or `muted`, the network's link kind, VPN count and limits. It never
tells more than the bar draws. The bar never draws an SSID (`NetState` holds none), so the network
tooltip never shows one; on the same ground no sink or source label, no peripheral name, no window
class and no app name appear. The window title and the Bluetooth device are drawn (cut), so their
tooltip may show them whole, cleaned and capped like any application text. A tooltip's text is
taken when it shows and never refreshed while shown, and it is never logged. One top-level key,
`tooltips`, turns every tooltip off, the tray's included; `[tray] tooltips = false` still does.

Date: 2026-11-27 · Source: tests `tooltips_name_no_private_field` (`tests/guardrails.rs`), `the_network_tooltip_says_link_vpns_and_limits` (`input/tests/tooltips.rs`), `a_hostile_title_is_drawn_clean_and_capped`, `nothing_left_to_read_shows_no_tooltip` (`crates/shell/alpheus-daemon/src/features/tray/hover/tests.rs`), `tray::no_hover_timer_where_none_may_arm` (`tests/headless_session/tray.rs`); spec `docs/history/superpowers/specs/2026-11-27-bar-actions-design.md` (decision 7)

### Child tools run on the control center's own TTY; `terminal_hold` stays for the Tools menu's diagnostics

The control center now lives in a terminal window of its own (the managed window), so a child tool
(`wiremix`, `nmtui`, `bluetui`, `nmtui-edit`, a unit action) takes that window's TTY as the control
center gives its screen up: no second terminal, no `terminal_hold`. An interactive tool gives the
screen back as soon as it ends; a unit action prints its result and always waits for Enter (success
too), since the output would otherwise be wiped by the redraw. `launcher.toml`'s `terminal_hold` stays
for the Tools menu's diagnostics tools (the nmap scans, the USB events), which are Tools-menu actions
and not control-center ones.

Date: 2026-12-01 · Source: tests `a_unit_action_waits_for_enter_after_success`, `leave_run_restore_sequence`, `connections_runs_nmtui_edit_by_default`

### Deep tools run in one terminal window the daemon manages

The control center, the mixer, `nmtui`, `nmtui-edit`, the Bluetooth TUI and the Diagnostics actions are
terminal programs, and they open in one terminal window the daemon manages: `alpheus-surface`, the
layer-shell box that painted the control center's cells in pixels, is removed. The short gestures
(launcher, Tools menu, quick panel, bar popups) stay drawn natively, in one look.

- **One verb.** `center[ <tab>[ preset=<slug>| tool=<name>]]` on the launcher socket; every door sends it
  (`alpheus-launch --center`, `alpheus` without a TTY, the quick panel's `More…` and `Mixer…`, the
  Tools menu's tab entries, the bar's click). `alpheus-common` checks only the word shape (ASCII
  `a-z0-9-`, 1 to 24 bytes, no leading `-`); `alpheus` checks the meaning.
- **One window, one `Option<Managed>`.** The daemon starts `terminal` of `launcher.toml` with the app
  id `alpheus`, running `alpheus --managed <token>`, in a systemd scope when the user manager exists, as
  a free child (no death signal): the window outlives the bar. Its pidfd is the only thing on the loop:
  no thread, no timer, no polling, nothing once it is closed.
- **A press** starts the window when there is none, brings it to the front when it is not focused,
  closes it when it is focused and idle (SIGTERM to the process group the daemon started), and does
  nothing while a tool runs in it. A window is ours when its pid is the terminal the daemon started
  (the app id alone only on a compositor that gives no pid); a window the user opened is never focused
  nor closed. `foot` is the supported terminal; with `footclient` or a terminal outside the table each
  press opens a new window and nothing toggles.
- **Control channel.** Per window, `$XDG_RUNTIME_DIR/alpheus/center-<token>.sock` (served by the managed
  `alpheus` once per turn: a tab or tool switch) and `center-<token>.busy` (a flock held while a child
  tool runs; the daemon probes it with one `flock(LOCK_SH|LOCK_NB)` at the press). A request while a
  tool runs brings the window to the front and waits in the socket until the tool ends. After a daemon
  restart no old window is adopted: a new daemon never knows an old token.
- **Child tools run on the window's own TTY**, and come back to the TUI: an interactive tool at once,
  a unit action after Enter. `terminal_hold` stays for the Tools menu's diagnostics tools.
- **A command the user set is run as given** (`[quick] wifi_more`, `vpn_more`, `mixer`, `[actions]
  open_tab`); only the defaults change (`open_tab` defaults to `[]`, the managed window).
- **Colours.** For foot, the daemon writes `[colors-dark]` (the plain `[colors]` is deprecated in foot
  1.27 and warns in the window). An unknown terminal still opens the window; it may lose the app id or
  the theme, never the function.
- **Floating rules** for the app id `alpheus` are the compositor's business and are documented in
  `docs/compositors.md`; the Mango rule is not verified.

Why: the box kept a terminal's limits (a cell grid, frames in characters) without its strengths
(scrollback, selection, a real TTY for child programs) nor a native drawing's finish, and the deep
tools were opened as loose terminal windows that stacked and never closed. Replacing `nmtui` or
`wiremix` by native code is too large and is not wanted.

Date: 2026-12-01 · Source: `docs/history/superpowers/specs/2026-12-01-menus-unify-design.md`; tests
`a_child_that_ends_at_once_is_forgotten`, `no_child_no_window_is_ours`, `a_busy_focused_window_is_not_closed`,
`every_ask_survives_the_wire`, `no_daemon_starts_the_terminal_itself`

### The launcher's box is the panel's; `rows` caps the results

Every launcher mode opens in the command panel's box, sized once at open from the output (about 106
cells wide, at most 90 % × 80 % of it). `launcher.toml`'s `rows` no longer sizes the box: it caps how
many results the page lists. A menu with one mode (dmenu, the window switcher, the calculator,
`--password`, the history, the kill list) has no tab strip, so its box has no tab row and is a line
shorter, the rows below moving up. Match marks are computed for the visible page only (`Launcher::row_marks`),
at rank time and when the page moves, and dropped with the launcher.

Date: 2026-12-01 · Source: tests `the_launcher_box_is_the_panels_size`, `rows_caps_the_results_listed`, `a_one_mode_box_loses_the_tab_row`, `launcher_rows_mark_the_match`, `marks_follow_the_visible_page_only`

### Without window pids, the managed window is the focused `alpheus` one

On a compositor that names no window pids, `ours()` (`alpheus-settings`, `center/press.rs`) takes the focused toplevel of the
app id `alpheus`, so a window opened by the no-daemon fallback (`alone_argv`, same app id) could be
taken for ours and closed or focused by a press. Accepted: Sway, Hyprland, niri and Mango all give
pids, and a press then compares them with our terminal's. If it ever matters: give the fallback its own
app id, or let `Close` require a pid match.

Date: 2026-12-01 · Source: tests `a_window_with_a_foreign_pid_is_never_ours`, `without_pids_the_focused_one_of_two_windows_is_ours`

### The bar's 23 named styles are fixed combinations of internal parts

`style` takes one of 23 names; each is a fixed shape (where the bands are), surface (how the band is
filled) and decoration (what is drawn on or between the groups), mapped by `BarStyle::parts` and
read by consumers through the part, never the name. The parts are not `theme.toml` keys: every
combination would then be supported, the absurd ones included. `translucent`, near-identical to
`islands` in a render, becomes `ghost` (an outline and a veil, no blocks); the old name was refused from 0.4.6
and the Theme tab never wrote it. `powerline` and `underline` keep their names with repaired looks.
Under `powerline-round` the blocks with no hue (workspaces, launcher) alternate `pill_bg` and `raised`
as `powerline` does, not the accent: with the accent the active workspace vanished and two hueless
neighbours merged.

- **A shadow is never reserved.** It falls over the windows, as `floating`'s always did; the exclusive
  zone is the bar's height (6 px more under `notch`, whose surface starts at the top edge, so the
  compositor adds no margin above it) and the input region is the bar's rows.
- **Clicks in a gap reach the bar.** Between `islands` blocks, `float-islands` or `wings` bands and
  around `notch`'s tab the input region is one rectangle, not one per band, so a gap click lands on
  the bar's zone under it (and, under `notch`, the 6 px strip above the side bands takes clicks).
  `halo`'s glow is the one exception: it takes no input.
- **`opacity` is `ghost`'s alone**, the veil being half of it (0.4 by default) so that the default
  looks like the mockup.

Date: 2026-12-03 · Source: `docs/history/superpowers/specs/2026-12-02-bar-styles-design.md`; tests
`every_style_is_read_and_calm_is_the_default`, `translucent_is_no_longer_a_name`, `parts_of_the_old_styles`
(`theme/settings/tests.rs`); `a_retired_translucent_reads_as_calm_and_the_tab_writes_a_real_style` (`app/center/tabs/appearance/tests/appearance.rs`);
`raised_shadow_is_deeper_and_unreserved` (`placement.rs`);
`every_claimed_opaque_px_of_the_notch_is_painted_opaque`, `two_bands_leave_the_middle_transparent`
(`paint/tests/split.rs`); `a_click_in_the_halo_glow_does_nothing` (`bar_pointer.rs`);
`hueless_neighbours_stay_distinct_under_powerline_round` (`paint/tests/joins.rs`); headless
`float_islands_reserve_like_floating_and_a_gap_click_leaves_the_focus`,
`halo_places_windows_and_the_calendar_like_floating`

### The daemon draws the wallpaper itself

Replaces [the wallpaper setter that was alpheus's child](history/decisions-superseded.md#the-wallpaper-setter-is-alpheuss-child-replaced-new-first-and-ended-only-by-its-handle-it-dies-with-the-daemon-which-re-applies-the-last-choice-at-start), and the "no image decoder" of the first wallpaper spec (its decision 5, names only).

alpheus draws the wallpaper: one `Layer::Background` surface per output (namespace
`alpheus-wallpaper`, exclusive zone -1, no keyboard, empty input region), the `[wallpaper] color`
first, the image once decoded, covering the output (cover, centred, cropped). A set or a size change
starts one short-lived `alpheus-wallpaper` thread that decodes once (`png`, already a dependency;
`jpeg-decoder`, new, no default features, at the smallest IDCT scale that covers the largest
output) and hands the loop one frame per distinct buffer size, one at a time; the loop paints it
into a fresh shm pool, commits and frees it. Nothing is kept after the commit: no decoded image, no
scaled pixels, no resident thread, timer or source. The external setter, its child handle, its
pidfd source and its guardrail exception go. The owner chose to replace the setter rather than keep
it as an option (one path, less code); whoever wants swww's transitions runs it outside alpheus.
`set` and `restart` were accepted and ignored for one release (0.4.3); they are now refused as unknown keys (the rule of "A removed key warns for one release, then is refused").

The reason is a measurement, not taste (the throwaway prototype of the spec, measured against
swaybg 1.2.2): resident at rest 1.2 MB against 3.5 to 4 MB, peak while setting 35 MB (PNG) and 17 MB
(JPEG) against 64 to 65 MB, CPU to set lower or equal, zero at rest either way. The redo is kept
only if the same comparison on the real build, on pc-simu and the X230t, says the same (the plan's
last lot); otherwise it is dropped.

Two decisions of the owner, 2026-12-03, bound the decoders. A progressive JPEG allocates
full-resolution coefficient planes whatever the scale (up to 1.5 GB for 16384 x 16384), so its
coefficients are held to a 32 MB budget computed from the header, chroma at its subsampled size (`MAX_COEFFICIENTS`), refused
`TooLarge` above; a baseline JPEG peaks at about twice its decoded size. And `jpeg-decoder` starts
one short detached thread per component of an image above 128 x 128, with no public switch: accepted
on the condition that the memory suite measures what ten JPEG sets leave behind
(`anonymous_at_rest_after_jpeg_sets`, at most +512 KB anonymous over the session without
`[wallpaper]`). The decoder limits (16384 x 16384, 64 MB decoded) are checked before any allocation
and given to both decoders. The listed formats shrink to `png jpg jpeg`; WebP, BMP and GIF would
each be a dependency of their own, decided on a measurement.

Date: 2026-12-03 · Source: spec `docs/history/superpowers/specs/2026-12-03-wallpaper-drawn-design.md`; tests `the_wallpaper_spawns_nothing_but_then` and `the_wallpaper_logs_fixed_words_only` (`tests/guardrails.rs`), `a_fifo_is_refused_without_blocking`, `every_png_format_decodes_to_the_same_colour` (`features/wallpaper/decode/tests.rs`), `peak_while_setting_one_output`, `peak_while_setting_a_progressive_jpeg`, `anonymous_at_rest_after_jpeg_sets` (`tests/memory/wallpaper.rs`)

### One card on screen: a shared lock under the runtime directory

The polkit prompt, the keyring prompt and the pinentry are separate programs, each with a card that
takes the keyboard to itself; two at once would fight for the keys and stack two dims. Before it
maps its card, each takes an exclusive `flock` on `$XDG_RUNTIME_DIR/alpheus-card.lock` (created
0600, never through a symbolic link) and holds it while its card is mapped (`alpheus_card::screen::turn`):
the polkit prompt until it ends, the pinentry until it hides its card, asking again for the next
one. A program that finds the lock taken waits unmapped: one short thread blocks in `flock`, hands
the turn to the loop on a calloop channel and ends; when the lock is free no thread starts. A waiter
whose program went away drops the turn at once, so an abandoned wait never holds the next card back.
The kernel releases a lock when its holder dies, so a crashed card blocks nothing.

Why a lock and not a broker: the three programs are started by different parents (the polkit
resident, D-Bus activation, gpg-agent) and share nothing else; a file lock costs no process, no
socket and no timer, and its waiting is the kernel's, never a poll. A turn that cannot be asked for
(no runtime directory, no lock file) does not keep a card from showing: the lock is a courtesy
between alpheus's own cards, not a security boundary.

Date: 2026-12-05 · Source: spec `docs/history/superpowers/specs/2026-12-05-keyring-prompt-design.md` ("One card on screen across alpheus", the builder's call); tests `busy_lock_is_later_then_arrives`, `abandoned_wait_releases`, `lock_file_is_private` (`alpheus-card/src/screen/tests/turn.rs`), `two_prompts_never_show_together` (`tests/polkit_prompt_headless.rs`)

### The card asks for the keyboard only once the compositor has presented it

A card asked for while the screen is locked maps at once and waits under the lock: nothing detects
the lock (spec, "Screen locked"). `ext-session-lock-v1` says the compositor gives input to lock
surfaces only, but sway 1.12 focuses any mapped exclusive-keyboard overlay surface, lock or not
(`desktop/layer_shell.c`: map and `arrange_layers` call `seat_set_focus_layer` without checking the
lock). Mapped exclusive, the hidden card took the password typed for the lock screen and passed it
on to gpg-agent or gnome-keyring (`no_key_reaches_the_card_under_a_lock` showed `D typed`).

Dropping keys at the card until it was drawn was the first fix, and it is not enough: the focus
stays on the card, so the lock screen gets nothing and the user cannot unlock until the card goes
(five minutes for the keyring prompt and the pinentry, never for the polkit prompt). So the card
maps with no keyboard interactivity and asks for one frame callback; when the callback comes back
(the compositor has drawn the card) it sets `Exclusive` and commits, and sway re-arranges its layers
and focuses it. A locked compositor draws only lock surfaces and sends the callback after the
unlock, so the lock keeps the keys meanwhile. The key gate stays as a second barrier, for a
compositor that would focus even a surface that asks for no keyboard. One callback per mapping, no
timer, no poll, still no knowledge of the lock. A key pressed before the card's first frame is lost,
and no one types for a card they cannot see yet. Taking the keyboard brings a second configure at
the same size; it only commits, since drawing on it allocated a second buffer while the compositor
still held the first (+472 KB of PSS, found by the X230t run).

Date: 2026-12-05 · Source: tests `no_key_reaches_the_card_under_a_lock` (`tests/pinentry_headless.rs`), `card_hidden_while_locked` (`tests/keyring_prompt_headless.rs`), `the_lock_keeps_its_keys_while_a_card_waits` (`tests/polkit_prompt_headless.rs`), with the test locker `tests/common/locker.rs`, which records what its keyboard receives

### The keyring prompt's crypto: crypto-bigint, sha2 and aes; the rest by hand

gcr's prompter hands the password over in its `sx-aes-1` secret exchange: Diffie-Hellman over the
1536-bit IKE MODP group, HKDF-SHA256 to a 16-byte key, AES-128-CBC with PKCS#7 and a random IV,
base64 fields in a GKeyFile group. `alpheus-keyring-prompt` speaks it byte for byte as gcr and oo7 do
(`exchange/mod.rs` cites the sources), and three crates do the parts that must not be written by hand:

- `crypto-bigint` 0.7, default features off: the constant-time Montgomery `pow` on a 1536-bit
  integer, the modexp a hand-written bignum would get wrong or leak through timing.
- `sha2` 0.10, default features off (already in `Cargo.lock`): the SHA-256 under HMAC and HKDF.
- `aes` 0.8 with `zeroize`: the block cipher, constant time on CPUs without AES-NI (fixsliced), its
  round keys zeroed on drop. 0.8 shares `crypto-common` and `generic-array` with `sha2` 0.10.

What is a few lines over them is written in `exchange/mod.rs` and checked against vectors: CBC and
PKCS#7, HMAC-SHA256 and HKDF (one block of output; RFC 5869 case 3), base64 (RFC 4648), and the
key-file reading. `hkdf`, `hmac`, `cbc`, `base64` and `getrandom` would each be a crate for less
than their own tests; the random bytes come from the kernel's `getrandom` through `libc`, which the
workspace already has. The whole exchange is pinned by a reference exchange computed by an
independent implementation (Python integers and pyca/cryptography; the script is in
`exchange/tests.rs`) whose shared secret starts with a zero byte, and by oo7's own recorded vector.

Cost, stripped release with the workspace profile: `crypto-bigint` +32 KiB, `sha2` +16 KiB, `aes`
+12 KiB (each alone in a minimal binary); the whole exchange, with its formatting, +89 KiB over a
binary holding only a `Secret`; a clean release build of the three, +4 s. Eight crates enter
`Cargo.lock` (`crypto-bigint`, `ctutils`, `cmov`, `cpubits`, `aes`, `cipher`, `inout`, `zeroize`),
none of them in `alpheus-card`, `alpheus-polkit-prompt` or `alpheus-pinentry` (Global constraint;
guardrail in the plan's Task 12). PSS with a card up is measured with the program (Task 12).

Every key lives in a fixed buffer wiped with volatile writes on drop (the DH private key, the
shared secret and its bytes, HKDF's intermediate keys, the AES key, the padded plain text); the
public key and the ciphertext are not secrets. The private key, the shared secret's bytes and the
AES key are also `mlock`ed best effort, each on pages of its own (an `munlock` is per page and not
counted: a neighbour on the same page would unlock it), as the card's `Secret` is. What stays out
of reach: the temporaries inside crypto-bigint's `pow` and the SHA-256 state, both on the stack for
microseconds.

Date: 2026-12-05 · Source: spec `docs/history/superpowers/specs/2026-12-05-keyring-prompt-design.md` ("Secret transport `sx-aes-1`"); tests `reference_vector`, `oo7_vector_opens`, `hkdf_matches_rfc_5869_case_3`, `base64_matches_rfc_4648`, `keys_are_wiped_on_drop`, `the_keys_are_locked_in_memory` (`alpheus-keyring-prompt/src/wire/exchange/tests.rs`)

### The keyring prompt and the pinentry: two binaries over one card library, no application name, no checkbox, a 5-minute limit

The owner's aim was no GNOME left in the session: after the polkit agent, gcr's `gcr-prompter`
(the dialog gnome-keyring opens to unlock a collection) and `pinentry-gnome3` (gpg-agent's PIN
dialog, which links gcr) are the next pieces on screen. Replacing gnome-keyring itself is a later
design; this one replaces the two dialogs.

- **Approach A: a shared card library and two small binaries.** `alpheus-card` takes the card, field,
  `Secret`, drawing and layer-shell loop out of `alpheus-polkit-prompt`; the polkit prompt, the
  keyring prompt and the pinentry each depend on it and pay only for what they use. One binary with
  three modes would carry D-Bus and crypto in the polkit prompt for nothing; living inside the
  polkit resident would turn a few-times-a-day service into a permanent cost (and the prompter
  belongs on the session bus, the resident on the system bus).
- **No application name on the card.** gnome-keyring is the caller, not the application, and gcr
  passes nothing reliable about it; an invented name would be worse than none. gpg's own
  description is shown as gpg sends it.
- **No "unlock automatically" checkbox.** `choice-label` is never shown and `choice-chosen` is
  answered false: with autologin it cannot work, and the cache it stands for is a non-goal. In the
  same way the pinentry never reads or writes a passphrase cache, so `S PASSWORD_FROM_CACHE` is never
  sent, and it has no `SETNOTOK` key: the value is stored, a CONFIRM offers `Enter` and `Esc`, and
  gpg-agent treats a cancel as a refusal (a third button can come if a flow needs "Not confirmed").
- **A request lives at most 5 minutes from its arrival**, locked screen or not: one rule, not two,
  so an unattended card is cancelled too (gcr: the reply is "no"; pinentry: the timeout error, or a
  shorter `SETTIMEOUT`). One deadline per request, no periodic timer. Release builds cannot shorten
  it; the test override exists only under `debug_assertions`.
- **No lock detection.** Nothing asks whether the screen is locked: no module, no poll, no IPC with
  `alpheus-lock` (logind's `LockedHint` is unreliable, see its entry). The card maps at once without
  keyboard and takes it on its first frame ("The card asks for the keyboard only once the compositor
  has presented it"); sway 1.12 focuses exclusive overlays even under `ext-session-lock-v1`, which
  is why the keys are gated this way. The residual case: a card fully covered by another opaque
  overlay never gets a frame, so it stays keyless until its deadline (the polkit prompt: until the
  caller cancels). Not a regression, and not worth a lock detector.
- **One card on screen across alpheus**: see "One card on screen: a shared lock under the runtime
  directory"; the wait counts inside the 5 minutes.
- **After an answer the card stays mapped at most 3 seconds, `Esc` hides it at once.** A wrong
  password makes the caller ask again within that time and the same card is updated, without a
  remap; a card that stayed would hold the keyboard with nothing to answer (the lot-2 review found
  exactly that). Cost: a retry slower than 3 seconds (a slow card reader) maps the card again.
  Cancel and the deadline hide at once; only a positive answer keeps the grace.
- **Errors follow gcr's prompter, not its documentation.** Read in gcr's source, the prompter never
  sends `org.gnome.keyring.Prompter.InProgress` (its client raises it on its own timeout); it
  answers `org.freedesktop.DBus.Error.Failed` for a second `BeginPrompting`, a `PerformPrompt` from a
  caller that is not active or while its card already asks, and `.InvalidArgs` for an unreadable
  exchange or an unknown prompt type. Tests pin the names.
- **`PromptReady` replies are not awaited.** gcr ends a prompt when its `PromptReady` call gets an
  error and refuses `PerformPrompt` until the reply arrives; the keyring prompt waits on nothing. A
  prompt ends by `StopPrompting`, the caller leaving the bus or the deadline while a card asks. Cost:
  a client whose callback object vanished while its connection stays holds the prompter until its own
  `StopPrompting`.
- **Also `org.gnome.keyring.PrivatePrompter`.** gcr 3 ships an activation file for it too; removing
  gcr removes both, so a second service file points at the same binary, which serves both names
  through one queue (gcr runs the private one in a multiple mode; serializing is consistent with one
  card on screen).
- **The pinentry fails fast.** With no Wayland display it cancels at once and keeps serving; there is
  no curses fallback.

Not kept unless better: the comparison against `gcr-prompter` and `pinentry-gnome3` is the design's
acceptance (spec, "Cost and acceptance"), measured on the X230t on 2026-12-05: a quarter of
gcr-prompter's PSS, a fifth of pinentry-gnome3 with its prompter, the first frame three to eight
times sooner, nothing left after the card, and the real gnome-keyring and gpg answered through the
cards ([measurements](measurements.md#the-keyring-prompt-and-the-pinentry)). The polkit prompt had
grown by 472 KB of PSS in the same branch, a second buffer drawn on the configure that follows
taking the keyboard; once fixed it reads the merge base's figures again.

Date: 2026-12-05 · Source: spec `docs/history/superpowers/specs/2026-12-05-keyring-prompt-design.md`; tests `five_minute_limit`, `idle_exit`, `an_answered_card_hides_after_its_grace_then_shows_for_a_retry`, `escape_hides_an_answered_card` (`tests/keyring_prompt_headless.rs`), `errors_are_the_ones_gcr_sends` (`alpheus-keyring-prompt/tests/private_bus.rs`), `no_cache_status` (`tests/guardrails_keyring.rs`), `no_display_cancels_at_once` (`alpheus-pinentry/tests/no_display.rs`)

### The typed text passes through sctk

The cards (polkit, keyring, pinentry) keep the password in a `Secret`: a fixed, `mlock`ed buffer
wiped with volatile writes. Each character typed into it, though, comes from smithay-client-toolkit's
keyboard: sctk 0.21 runs xkb itself, builds `KeyEvent.utf8` as a `String`, hands the handler a clone
and keeps the original in its key-repeat state until the next press or release. The card wipes the
copy it receives once the key is read (`wipe_text` in `alpheus-card/src/screen/keys.rs`); sctk's copy and
the allocator's freed blocks are out of its reach.

The full fix is our own xkb state (keymap from `wl_keyboard`, keysym to UTF-8 into a stack buffer),
which means replacing sctk's keyboard and its repeat. Not done: the exposure is one character at a
time, in a process that is undumpable (`PR_SET_DUMPABLE` 0, `RLIMIT_CORE` 0, so other processes of
the user cannot read its memory), short-lived (one request, five minutes at most for the keyring
prompt and the pinentry), and the whole password only ever sits in the `mlock`ed `Secret`.

Date: 2026-12-05 · Source: test `wipe_text_zeroes_the_typed_text_in_place` (`alpheus-card/src/screen/tests/keys.rs`); sctk 0.21, the `mod.rs` of its `seat::keyboard` module

### A removed key warns for one release, then is refused

A key, value name or file format that leaves is accepted for exactly one release with one log line
per start naming the key and what replaces it (the key's name may appear in a log, never its value),
and the CHANGELOG says which version refuses it. The next release refuses it through the file's
existing unknown-key rule, with no per-key parser path: for `bar.toml` and `launcher.toml` the whole
file falls back to the defaults with one log line naming the key, for a colour file the theme's
invalid-file fallback with its warning. A silent alias with no end date is not allowed. A
compatibility path for a state that only existed before v0.1.0 (the first public tag) is removed
outright. Every key on a retired path is listed in `RETIRED_KEYS`.

Date: 2026-12-06 · Source: `RETIRED_KEYS` and test `each_warning_names_key_replacement_and_version` (`alpheus-config/src/retired.rs`, `alpheus-config/src/tests/retired.rs`)

### The charge limit goes through UPower, and alpheus reasserts it at start

alpheus keeps a laptop's battery below a full charge only through UPower's
`org.freedesktop.UPower.Device.EnableChargeThreshold`: no root helper, no udev rule, no write under
`/sys` (UPower drives the same files and would fight it). `[battery] charge_limit` is unset by default,
and unset means never touch: a user of GNOME, TLP or a script keeps their own limit. `true` turns the
limit on at start and after every reconnection to UPower (a new owner), `false` turns it off; the key
needs the `battery` module (the source of the readings), not `quick`. The Battery row shows the state
and the health even with the key unset; only the button needs `true`.

The full charge is one-shot: the button turns the limit off and sets a flag in the daemon's memory; the
first reading with every line power device `Online = false` (not the display device's `State`, which
reads pending-charge while a capped battery is still plugged in) turns the limit back on and clears the
flag. A second press (`Keep the limit`) undoes it. The flag survives a suspend (the first reading after
resume sees the unplug) and not a restart, and the start rule puts the limit back then: a limit left off
forever is the failure to avoid. No timer: an off-mains reading and the start are the only moments the
limit comes back. A refused call never loops: the start rule fires once per UPower owner, a refused
`false` clears the flag, and the log is the fixed word `battery: charge limit refused`. A refused `true`
(start rule, unplug rule or `Keep the limit`) would leave the limit off, so it earns one more `true`, at
the next reading on battery after the answer's own re-read: polkit refuses at resume while the session
is not yet active, and a percent later it answers. That try refused too, nothing more until a call goes
through or UPower has a new owner (owner's choice, 2026-12-08, at the branch's final review). With several
limitable batteries every one gets the call, and the row says `Limited` only when all are. The real
battery's and the line power's signals stay dropped (`upower_device_ignored`, a guard against a signal
storm): their properties are as fresh as the last re-read, which comes with each percent of the display
device and after alpheus's own calls.

The call is made on a short-lived acting connection of the D-Bus source (`crates/shell/alpheus-sources-dbus/src/battery/charge/act/mod.rs`), not the
panel's: the start and unplug rules run with the panel closed. Its socket is polled beside the bus's
by the same thread, so the thread never waits on polkit for the answer (libdbus 0.9's `Message` has no
"allow interactive authorization" flag, so the call cannot ask: a policy that wants a password refuses it
at once and it is logged as refused; the default `allow_active: yes` answers at once). Opening the
connection is the one blocking step, a single connect. It is made for a
call and closed once every call is answered, addressed to UPower's unique name with auto-start off; the
read connection stays read-only. Without the key it is not even registered with the bus's poll. The
detail follows the panel's other details (a `‹ Battery` header, Esc and ← go back) and closes when its
row goes.

Date: 2026-12-07 · Source: `crates/shell/alpheus-sources-dbus/src/battery/charge/mod.rs` (`Keeper`), `charge/act/mod.rs`, `panel.rs`; UPower 1.91.5

### A fraction of a row is a nudge in eighths, and a `Look` keeps the other modes as they were

The Super+X panel needs half a row and small gaps, which blank grid rows are too big for. Rows and shapes carry a vertical nudge in eighths of a row, rounded once for both the painter and the hit test so a click lands on what is drawn under it; a `Look` on the `Sheet` keeps the launcher's modes on today's drawing, and the card, whose rows would inherit the gaps, is an overlay. The details are on the feature page.

Date: 2026-12-07 · Source: `the_launcher_s_modes_keep_every_nudge_at_zero`, `every_drawn_tool_is_hit_where_it_is_painted` (`crates/shell/alpheus-launcher/src/view/tests/panel.rs`); `paint/tests/nudge.rs`

### The daemon's code is a folder per feature

Bluetooth, for one, was in seven files under three names, and 39 files lay loose at the root of the daemon: the owner got lost between files. New code is grouped by feature, not by technical trade, and the rest follows as it is touched: `src/features/<name>/` holds a feature's model, its D-Bus side, its panel, its chip, its configuration and its wiring under the same file names in every feature, and its submodules are private so that `mod.rs` is the only way in. A feature is one object in one field of `App`, and a feature returns a value for its host to act on instead of reaching into it. The layout and the rules are in `ARCHITECTURE.md`.

Why not crates in layers, as the owner's other program does: the features call each other and all go through `App`, so nearly everything would have to move at once, and a feature would stay spread over the layers. A folder per feature moves one feature at a time, and leaves a crate open for a feature that turns out to be isolated. Why ratchets: a count that only goes down keeps the files not yet moved from getting worse, with no sweep.

Date: 2026-12-11 · Source: review (the ratchets that held it were removed on 2026-12-29)

### Code is tidied when real work touches it

A feature moves to its folder in the first batch of the next real piece of work on it (one with a spec and a plan), and the work starts after. A new feature is born in the new layout. A small fix tidies only the functions it changes, and moves nothing. A move never shares a commit with a change, and changes no behaviour.

Why not one big move: it would touch most of the daemon at once, with every guardrail that names a file, for no behaviour at all, and nobody could review it. The ratchets hold the rest: a function over 60 lines must be listed with its length and only shrinks, `App` gets no new field or method, the daemon's root gets no new file.

Date: 2026-12-11 · Source: review (the ratchets that held it were removed on 2026-12-29)

### What the battery's move settled about the layout

The battery was the first feature moved, and it corrected the rules written before it. Its tests are a child module of the file they test, inline or in that file's folder (`crates/shell/alpheus-bar/src/layout/tests/battery.rs`), because a child module reaches its parent's private items, where a test beside the feature would force them `pub`. `App`'s field for a feature is typed with its full `crate::features::` path, because that is how `a_feature_s_object_is_not_counted` tells it from a field the ratchet must count. A method that needs the link, the tray or the bubbles (`battery_deliver` gives an alert to the notification server) stays on `App`, in the feature's `app.rs` beside the object, because moving it would make the object hold the server. A file that leaves a folder a guardrail scans by prefix joins the scan by name or by its new folder, because a moved file that no list names escapes the rule it was under; a guard that cannot find its file fails instead of skipping it. A tap shared by several features (`ChargeTap`) stays in `sources/`, with `Msg::Battery` and `Bar.battery` in `state.rs`, because they are the machinery and the state the others use, not the feature's.

Why write it down: the next feature to move follows the battery, and a rule that the pilot bent without a word would be bent again, or checked against the wrong thing.

Date: 2026-12-14 · Source: `the_charge_limit_logs_fixed_words` (`crates/shell/alpheus-daemon/tests/guardrails_charge.rs`)

### The data-control device has one owner

The clipboard history needs the compositor's data-control device, and a seat takes one. It lives in `features/clipboard/device.rs` (`DataDevice`: the manager's device, the read deadline's timer, the protocol bound), and `features/clipboard/control.rs` is still the only file that names the protocol. The device exists only while the history asks for it (`[clipboard] enabled`); with the history off nothing is bound, nothing is stored and nothing is read on a selection change. The wlr protocol is always asked at version 1, and the primary selection is never read.

Why one owner: one device per seat, one place naming the protocol, and the history's privacy rules (the sensitive hint, the own marker, the password quiet window, the 256 KiB cap) stay in one place. Voice was the device's second asker until it was removed; the owner stays as it is.

Date: 2026-12-15 · Source: tests `clipboard_off_drops_clipboard_app_and_its_history` and `clipboard_on_binds_the_clipboard_protocol_with_an_empty_history` (`features/clipboard/tests/device.rs`)

### A picked symbol is recorded in the history

Every pick key on a symbol row of the `:` prefix (Enter, Ctrl+Enter, Shift+Enter and Ctrl+C) records the pick in `launcher-history` as `sym:<symbol>`, through the same `remember` as an app, with the same bound and eviction. The bare `:` lists the recorded symbols, most used first, and a tie between two matching rows goes to the one used more. Nothing else is stored: never the query that found the symbol, never its name, and a calculator answer or any other copied text is still never recorded.

Why: a symbol is looked up again and again (the same arrow, the same heart), and a short list of the last ones saves the typing; the file already holds ids and numbers only, and a symbol is an id. It replaces the earlier rule that an emoji is never recorded, which the owner chose to drop: what the user picks is not what they typed.

Date: 2026-12-15 · Source: `a_picked_symbol_is_recorded_by_its_symbol_only`, `the_calculator_answer_is_never_recorded` (`crates/shell/alpheus-launcher/src/run/tests/perform.rs`)

### No popularity rank for emoji, until Unicode allows one

The `:` search has no popularity rank: `:heart` and `:coeur` do not put ❤️ first by how often people use it. The order inside a tier is the score bucket, the frecency of the symbols you picked, a shorter name, then the set and the table's order. If the Unicode Consortium grants written permission to ship its "Frequency of Emoji Use" figures, the rank goes after frecency and before the shorter name, bucketed from the 18 groups, with emoji past Unicode 12 and every Unicode-set row unranked.

Why: no source of a popularity order may be redistributed under alpheus's MIT licence. Unicode's "Frequency of Emoji Use 2019" is website content under the Unicode Terms of Use, which forbid redistribution without written permission, and the Emoji Sentiment Ranking is CC BY-SA 4.0, whose ShareAlike would reach the tables that carry it. The owner asked for the rank, then chose to ask Unicode first and ship none until the answer comes.

Date: 2026-12-15 · Source: none (the absence of a rank; `docs/history/superpowers/specs/2026-12-15-symbol-picker-design.md`, "Answered by the owner")

### The Nerd Fonts glyph names ship under their MIT licence

The `:` search carries the 10,615 glyph names of Nerd Fonts' `glyphnames.json` (v3.5.1): each glyph's identifier and code point, nothing else, no outline and no artwork. Nerd Fonts' own licence, MIT, is reproduced in `NOTICE`. The glyphs are listed only when a configured font family or fallback contains `Nerd Font` (or names one by the whole word `NF`, `NFM` or `NFP`), and no font is ever downloaded or bundled.

Why: the file sits at the repository's root, is generated by an MIT-licensed script, and carries no licence line of its own, so it is MIT. The names are taken from icon sets under CC BY 4.0, Apache 2.0, OFL and one "Unlicensed" set, and Nerd Fonts' audit does not say whether a bare identifier is covered; the owner read the caveat and chose to ship. The reading of the licence is in `docs/history/superpowers/notes/2026-12-15-nerd-glyphnames-licence.md`.

Date: 2026-12-15 · Source: `regenerate_the_nerd_table` (`crates/shell/alpheus-launcher-kit/src/symbols/tables/tests/nerd.rs`), `NOTICE`
### The Wi-Fi QR code is a program of its own

The QR code of the connected network is drawn by `alpheus-wifi-qr`, a separate binary shipped beside
the daemon, not by the daemon. It is rare (a guest, once in a while), it needs a password read through
`nmcli -s`, and a password in the resident process's memory is a password that stays there: the card's
process is undumpable from its first instruction, keeps the password in a locked buffer, and ends when
the card closes, so nothing of it outlives the 2 minutes the card may stay up. The daemon holds no
secret, no encoder and no new D-Bus member (`d_bus_is_confined_to_sources_and_read_only` is untouched):
its part is a `stat` for the program when the Wi-Fi detail or the Tools menu opens, and a `spawn` on a
request (`s`, a click on `share`, the Tools entry). The program asks `nmcli` for the password only after
the profile was read and judged shareable (an Enterprise or Enhanced Open network, or a password
NetworkManager does not keep, gives a message and no code, never a code with an empty or wrong
password), and it needs no polkit agent of its own: whether NetworkManager asks for the secret is
polkit's business ([the page](features/network.md#does-networkmanager-ask-polkit-for-the-password)). The
price is one more binary to package and one more process at the moment of use; the gain is a resident
daemon that cost nothing for it (measured equal to `main`, `docs/measurements.md`).

Date: 2026-12-15 · Source: `crates/guard/alpheus-guard-tests/tests/guardrails_wifi_qr.rs`, `crates/guard/alpheus-guard-tests/tests/wifi_qr_memory.rs`

### The QR encoder is a crate, not a copy

The code is encoded by `qrcodegen` 1.8 (Nayuki, MIT, `#![forbid(unsafe_code)]`, no dependency, no
feature), a dependency of `alpheus-wifi-qr` alone (`qrcodegen` is in no other crate's tree). Vendoring
its one 1,300-line file would give the same binary but break two rules: a production file over the
800-line ceiling (`size_ceiling.rs` takes no new entry), and workspace lints and `STYLE.md` applied to
code we did not write; we would also own Reed-Solomon and mask scoring, the bug-prone part. `qrcode`
pulls `image` by default and is about four times the size, `fast_qr` about nine. Measured:
the encoder adds 24,576 bytes (24 KB) to the 3.5 MB program, release build with and without it, back to back (`docs/measurements.md`). The encoder's output is pinned against `qrencode`'s matrix by a test,
with the mask forced to `qrencode`'s (the standard leaves the mask to the encoder; qrcodegen picks by
penalty, so production keeps its automatic mask and a second test checks it only differs where the two
mask patterns differ or in the format bits). Error correction Medium: a payload of about 100 bytes
stays at version 5 to 8, and Medium survives a screen's glare.

Date: 2026-12-15 · Source: `encodes_like_qrencode`, `the_automatic_mask_only_differs_by_the_mask` (`crates/guard/alpheus-wifi-qr/src/card/tests/code.rs`), `Cargo.toml`

### A portal opens only on a click, over http

When NetworkManager reports a captive portal (`Connectivity` 2), alpheus gives one bubble per episode
and opens the login page only when the user clicks the bubble (or the `Log in…` row): no automatic
browser, no key to enable one, because a page that opens by itself on every café Wi-Fi, in a
browser the user did not choose, is the behaviour people complain about, and a spawn costs nothing
at the click. The click is the bubble's `default` action, as the scheduled shutdown's `Cancel`: alpheus's
bubbles draw no buttons, and drawn action buttons would change every application's bubbles. The URL
is NetworkManager's own check address, taken only when it is `http://` (ASCII, no space or control
character, at most 512 bytes), else a fixed `http://nmcheck.gnome.org/check_network_status.txt`; never
`https://`, because a portal cannot answer TLS for another host and the plain request is what it
redirects to the login page. The bubble is given only while alpheus's own server holds the name (the key
does not start it), the episode ends only on full connectivity, offline or NetworkManager leaving the bus
(2 to 3 to 2 repeats nothing), and the re-check NetworkManager's own source provides is asked for once
when the Wi-Fi detail opens in portal or limited state, never on a timer. NixOS sets no check URI, so
`Connectivity` stays 0 there and the feature is silent; alpheus shows no hint (a nag at every start would
be noise), the page gives the setting. The log line is `portal: open`, never the URL.

Date: 2026-12-15 · Source: `the_portal_is_fed_from_three_places_and_spawns_only_on_a_click` (`crates/shell/alpheus-daemon/tests/guardrails_network.rs`), `crates/shell/alpheus-notify/src/portal/tests/episode.rs`

### A closed tab is set aside, not deleted

Ctrl+W on a tab with text asks once, then renames the tab's file to `notes-closed.txt`, one slot, and Ctrl+Shift+T brings it back as a new tab. A tab is closed with a key that sits next to Ctrl+Tab and Ctrl+T, and a note is the one thing the pad must never lose, so closing is undoable once instead of final. One slot, not a trash: a second closed tab replaces the first, which keeps the cost at one file and no listing, no limit to manage. The slot is replaced only when it is absent or a regular file of ours; if it is a link, a directory or someone else's, the close stops with `the closed tab could not be kept`, nothing moves, and the tab stays with its text. The tab is saved before it is set aside, and the later tabs are renumbered down one by `rename_private`, which never replaces, so a failed or interrupted renumbering can leave a hole or show one note under two names (the same text twice), and never loses one. A read-only tab cannot be closed (the pad would have to rename a file it does not own), and closing tab 1 next to a read-only tab 2 leaves an empty tab 1, whose file is free.

Why not delete, or a trash of several: a delete after a confirmation is still a delete, and a trash is a feature (listing, naming, emptying) the pad does not need; the slot answers the one accident, closing the wrong tab.

Date: 2026-12-15 · Source: `a_refused_slot_stops_the_close`, `close_sets_aside_and_renumbers`, `an_edited_tab_is_saved_before_it_is_set_aside`, `a_refused_file_keeps_its_number`, `a_failed_rename_leaves_holes_and_loses_nothing` (`crates/shell/alpheus-notes/src/disk/tests/switch.rs`), `notes_tabs_close_asks_and_sets_aside` (`crates/shell/alpheus-daemon/tests/headless_session/notes_tabs.rs`)

### Alt+digit reads the key's position

Alt+1 to Alt+9 go to a tab by the evdev code of the key (`KEY_1` to `KEY_9`, raw codes 2 to 10), with Alt held, Ctrl and Logo not held, Shift ignored. The keysym is not used: on an AZERTY layout the unshifted row above the letters gives `&é"'(-è_ç`, and the digits need Shift, so a shortcut by symbol would not exist for the owner's layout. AltGr is a level-three chooser, not Alt (`alt: false`), so it types as before (`@`, `#`). Ctrl+T, Ctrl+W and Ctrl+Shift+T stay by Latin keysym, which works with Caps Lock and on any layout that has Latin letters; Ctrl+Tab is `Tab` or `ISO_Left_Tab` with Ctrl+Shift.

Why: a shortcut that depends on which symbol a layout puts on a key moves with the layout, and the position of the digit row does not. The cost is that a layout that moves the row moves the shortcut; a compositor bind on Ctrl+Tab or Alt+digit takes the key before the pad, and Ctrl+Page Up and Down then work.

Date: 2026-12-15 · Source: `alt_digit_by_position`, `altgr_still_types`, `ctrl_t_w_by_latin_keysym` (`crates/shell/alpheus-notes/src/edit/tests/keys.rs`)

### Quick Look loads off the loop

Quick Look's reads (a thumbnail's decode, a text head, the mount table, the link walk of `through_remote`) ran on the event loop, so a spun-down or dying local disk froze the bar. They now run on one short-lived thread, `alpheus-preview` (`crates/shell/alpheus-launcher/src/files/preview/loader.rs`), started only while Quick Look is on and the selection names a file that is not loaded, and ending as soon as it has read. The owner approved this thread on 2026-12-16, against the plan's "no new thread".

One loader at a time, behind its own flag (`LOADER_RUNNING`, cleared before the result is delivered, as the scan's flags are): a request while one runs spawns nothing. Every request carries a generation; the result comes back as `Mail::Preview` and is adopted only if it is the latest request's and the pane still waits for it. A stale result is dropped and, if a request is waiting, starts the next load. The pane shows an ellipsis meanwhile, the mount table is read once per loader run, and the file's path is checked against it again at load time (a file that moved behind a network mount since the scan, or a table that cannot be read, gets no text head).

Why a thread and not a timer or a pidfd: the reads are plain blocking `read`s with nothing to wait on, and a stuck one cannot be cancelled; a thread is the only way to leave it behind. Why one at a time: a stuck disk holds one thread, not one per key. Cost: the threads at rest are unchanged (none with Quick Look off, the box closed, or nothing asked); one thread exists only while a load runs. The memory suite has no thread-count test that fits (it measures PSS), so this is the design's argument, not a measurement.

Date: 2026-12-16 · Source: `a_hanging_load_does_not_block_and_a_second_request_spawns_no_second_loader`, `a_stale_result_is_dropped_and_starts_the_waiting_request`, `a_result_for_the_same_file_of_an_older_request_is_stale_too`, `nothing_starts_with_the_preview_off_or_off_a_file`, `a_file_behind_a_mount_since_the_scan_gets_no_text_head` (`crates/shell/alpheus-launcher/src/files/preview/tests.rs`), `the_preview_loader_starts_only_behind_its_running_flag` (`crates/shell/alpheus-daemon/tests/guardrails_launcher.rs`)

### Recent files are read at each open, never indexed

The launcher lists GTK's `recently-used.xbel` and builds nothing of its own: the file is read on the scan thread each time the app launcher opens (Mod+Space), by a hand scanner with no XML dependency, and the entries live in the open box and die with it. No index file, no inotify watch, no cache between opens; a file saved while the box is open shows at the next open. Only `file://` entries are kept, at most `recent_files` (500 by default, 0 turns the whole feature off), and each local entry is `stat`ed on the scan thread, never on the loop. A mount table read from `/proc/self/mountinfo` marks the entries on a network or FUSE mount, which are never `stat`ed or read, and a link into such a mount counts as remote. Files do not enter `launcher-history`: a path is private, so a file row ranks by the xbel's own recency.

Why: the cost of the feature must be nothing while the box is closed (no thread, timer, descriptor or buffer), and a 200 KB read once per open is cheaper than anything that would keep an index fresh. The recent files come as their own delivery after the catalog, so the app list never waits on the xbel or a `stat`. The price is that a dead local mount can slow the scan thread, which the launcher already tolerates, and that a file saved while the box is open is missing until the next open.

Date: 2026-12-16 · Source: `reads_marks_and_stats`, `a_file_over_4_mib_is_not_read`, `an_xbel_on_a_remote_mount_is_not_read`, `a_link_into_a_remote_mount_is_remote` (`crates/shell/alpheus-launcher-kit/src/files/tests/recent.rs`), `a_stale_files_delivery_is_dropped_once_the_open_has_its_own` (`crates/shell/alpheus-daemon/src/features/launcher/host/tests.rs`), `the_launcher_files_pure_parts_have_no_panicking_path_and_log_nothing` (`crates/shell/alpheus-daemon/tests/guardrails_launcher.rs`)

### The query history is opt-in and kept apart from the frecency

`query_history` (0 by default, at most 200) keeps the searches that led to an action, for `Ctrl+R`, in `$XDG_STATE_HOME/alpheus/launcher-queries` (a 0600 file in a 0700 folder, one query per line, written atomically). `launcher-history`, the frecency, keeps ids and numbers only and stays so: typed text is private, and a guardrail pins that file's rule. With the key at 0 the file is never opened, read or written, so turning the key back to 0 does not delete an older file: it stays on disk, unread, and the user removes it by hand.

A query is kept only from an app-launcher open, in one of the five tabs, when an action ran on a result. Never: a query starting with a space or with any launcher prefix, one over 256 bytes, an empty one, a query that led nowhere (Esc), one whose action ran typed shell text, answered a script menu, copied a clipboard row, ran a Tools row or the calculator, and nothing from dmenu, `--password` or a script. The prefix rule compares the configured prefixes (`commands`, `windows`, `tools`, `files`, when not empty, on or off) whole, since `w ` and `@@` are not single characters, and the built-in ones (`?`, `/`, `~`, `:`, `$`, `"`, `=`) by their first character, so that a prefix switched off later cannot leave typed text behind and a name such as `wezterm` is still kept. A history file that exists but cannot be read is left alone, never replaced by one row; the recall sheet's filter is capped at 256 bytes.

Why not the frecency file: its guardrail ("ids and numbers only") is worth more than the convenience, and a second file lets the history be off while the frecency stays on. Why opt-in: the owner's choice; a search is what a person types about their own files.

The history is read and written on the loop, like the frecency `History`: a hung NFS state directory would stall `Ctrl+R`, as it would the frecency. A crash temporary (`.launcher-queries.<pid>`) whose pid was reused by a live process survives until that process ends.

Date: 2026-12-16 · Source: `keeps_table`, `off_creates_no_file`, `saved_0600_and_atomic` (`crates/shell/alpheus-launcher/src/state/queries/tests.rs`), `a_query_starting_with_a_prefix_character_is_never_recorded` (`crates/shell/alpheus-launcher/src/state/launcher/tests/files.rs`), `the_query_history_is_written_only_by_queries_rs`, `the_query_history_logs_a_fixed_word` (`crates/shell/alpheus-daemon/tests/guardrails_launcher.rs`)

### Open folder is one watched `gdbus`, and it falls back on `open`

"Open folder" asks the file manager to show the file selected through `org.freedesktop.FileManager1.ShowItems`. alpheus runs `gdbus call --session ... --timeout 2` as a watched child, through the executor: the loop hears the end on the child's pidfd, which exists only until `gdbus` ends, so nothing blocks, polls or keeps a connection. The bar's session-bus link is not used: it is open only when the tray, media, notifications or the portal need it, and the launcher would keep it open for good. The URI is re-encoded from the path, never taken from the xbel's href, so it holds no quote. The call is bounded by D-Bus's default reply timeout (about 25 s) plus its own 2 s; `gdbus` prints `Error: ...` and exits 1 on `ServiceUnknown` and on its own timeout (from GLib's `gdbus-tool.c`, from memory: no test runs `gdbus`), and the fallback, `open` of the parent folder in its scope (bare when the scope cannot start), is taken on any end but a clean exit 0, or when `gdbus` is missing or does not start. The file is then not selected. Dropping the call (the box closing) removes the watch and kills the child.

The pin: `show.rs` is the one file outside the capture code that may call `spawn_watched`, a row the owner approved on 2026-12-16 in the allowlist of `the_recording_signal_reaches_only_the_recorder_alpheus_started`, itself pinned to that one call by `open_folder_watches_only_gdbus`. A user's `[[file_actions]]` argv puts each placeholder in one whole element, so a path full of shell syntax is one argument; `{name}` and `{path}` may begin with `-`, so a program that reads options needs `--` before them (the docs say so).

Date: 2026-12-16 · Source: `exit_1_or_a_signal_runs_the_fallback`, `a_gdbus_that_does_not_start_opens_the_parent_at_once`, `a_scope_that_cannot_start_retries_the_fallback_bare`, `a_pending_call_is_given_up_with_its_watch_and_its_child` (`crates/shell/alpheus-daemon/src/features/launcher/show/tests.rs`), `open_folder_watches_only_gdbus`, `open_folder_stays_on_its_allowlist`, `a_file_row_stays_on_its_allowlist` (`crates/shell/alpheus-daemon/tests/guardrails_launcher.rs`), `the_recording_signal_reaches_only_the_recorder_alpheus_started` (`crates/shell/alpheus-daemon/tests/guardrails_captures.rs`)

### The control center asks the daemon only for what lives in the daemon

Every row of the quick panel has a place in the control center, by one of two paths. What a tool answers (`wpctl`, `nmcli`, `rfkill`, sysfs) the control center reads itself through its worker, with the panel's own argv builders moved to `alpheus-common`: it needs no daemon. What only the daemon knows (the battery's limit and its one-shot, the night light, the shield's devices, the portal state) goes through one verb on the socket and one bounded line-based body in `alpheus-ipc/src/wire/`. A section of the second kind shows `the alpheus daemon is not running` without the daemon (as Displays does) and `the alpheus daemon is older than the control center; restart it` with an older one, while the tool rows keep working. Why not read the daemon's state files from the window: a second reader would drift from the first and would have to repeat the daemon's checks (a file that is not ours, a value outside its bounds); why not tools for everything: the daemon's state is not in any tool. The daemon gains no thread, timer or poll for it: each verb is a free function answering from memory, and a tab that is not shown is never read.

Date: 2026-12-16 · Source: `crates/control/alpheus-center/src/backends/tests/shield.rs` (`shield_decodes_the_daemon_body`, `an_older_daemon_reads_as_older`, `no_daemon_reads_as_not_running`)

### The control center has no Suspend button

The control center's Power tab lists Lock, Log out, Reboot and Power off, and no Suspend: the button, `PowerAction::Suspend` and the `systemctl suspend` fallback are gone, and the center's test of allowed `systemctl` lines no longer names it. alpheus never handles sleep: the bar's menu and the quick panel have no suspend entry, and a `[[power.entry]]` row that names one is refused. The Suspend button was the one exception, on one surface only. The same change gives the three surfaces one question rule: Reboot and Power off ask (`Reboot?`, `Power off?`), Lock and Log out run at once.

Date: 2026-12-17 · Source: `no_suspend_anywhere_in_the_center` (`crates/control/alpheus-center/tests/guardrails.rs`), `only_reboot_and_power_off_ask` and `questions_use_the_action_words` (`crates/shell/alpheus-ipc/src/backends/power/tests.rs`), `logout_runs_at_once` (`crates/control/alpheus-center/src/app/center/tests/app.rs`)

### A confirmation card's Enter waits 0.4 s after the card has the keyboard

On a confirmation card (pinentry CONFIRM, the keyring prompt's confirm) Enter answers only as a fresh
press at least 0.4 s after the card took the keyboard or was asked again, and never as a key repeat
(`alpheus_card::screen::keys::held_back`). The Enter of a command typed in another window, landing as the
card appears, therefore cannot allow what the card asks; Escape (deny) works at once. It is the
power menu's `CONFIRM_AFTER`, measured against the instant of the keyboard's `enter`: no timer, no
redraw. Cards with a typed field are unchanged.

Date: 2026-12-17 · Source: tests `a_confirm_card_ignores_enter_until_it_has_had_the_keyboard_for_a_moment` and `a_repeat_never_answers_a_confirm_card`

### A bus peer never touches the shell's own notices

Between bus peers, `replaces_id`, the synchronous tag and `CloseNotification` work as the spec says,
with no ownership check (like mako and dunst): volume and brightness scripts start a new `notify-send`
per key press and replace the last bubble with `-r` or a tag, and each call is a new sender. What a
peer cannot reach is alpheus's own notices (battery, the power-off warning, the portal, ...): by id or
by tag it gets a new entry under a fresh id, and a `CloseNotification` on them is ignored. The shutdown
warning's click also checks, before the click is applied, that the id is the shell's own notice, so a
peer's entry never cancels the power off, and a peer's repeat never merges into one of the shell's.

Date: 2026-12-17 · Source: tests in `crates/shell/alpheus-session-bus/src/notify/tests/notifications.rs`, `a_peers_entry_carrying_the_old_warning_id_never_cancels_the_power_off` (`features/timer/app/tests.rs`), `a_peers_repeat_never_merges_into_the_shells_own_notice` (`crates/shell/alpheus-notify/src/notify/center/tests/intake.rs`)

### A window's class never stands for its app

A window's class is the app id its client chose: nothing proves it is the app of the same name. A window linked to an installed app through its class (or `StartupWMClass`, or the `Exec` binary) is still found by the app's name, but it takes none of the app's standing: no frecency, no typed-whole rank, a class score capped at the app's, and in a tie it comes after the App row, so Enter on the app's name launches the app. To reach the open window, go down one row or use the Windows mode. A window that matches the query by its own title ranks by that title, as before: if that scores better than the app's row, it ranks first. Its card shows the window's own class, never the app's name.

Date: 2026-12-17 · Source: `a_window_linked_to_an_app_by_its_class_ranks_below_the_app`, `a_window_cannot_pass_the_app_it_claims_through_its_class_or_frecency`, `a_class_that_matches_better_than_the_app_does_not_lift_the_window_over_it` (`crates/shell/alpheus-launcher/src/matching/tests/ranker.rs`), `the_window_card_shows_its_own_class_never_the_linked_apps_name` (`view/panel/tests/launcher.rs`)

### Every stream that records the microphone lights it

The microphone indicator lights for a link from an audio source to a `Stream/Input/Audio` where the
link is active or the stream runs. A stream that declares `stream.monitor`, `stream.capture.sink`, a
`node.link-group` or `node.passive` is no longer exempt: those properties are set by the client, so
trusting them let a recorder switch the indicator off. Such a stream is shown without an app name,
because its name is the client's too, and the ignore list (which matches names) cannot hide it. A
peak meter, a filter chain or a loopback therefore lights the indicator: accepted. A stream that reads
a playback sink's monitor links from a sink, not a source, and never counted. This replaces the
2026-10-16 rule that exempted meters, visualizers, filters and passive streams.

Date: 2026-12-17 · Source: tests `a_stream_that_declares_itself_a_meter_or_a_filter_still_lights_it_unnamed`, `a_declared_passive_stream_cannot_hide_behind_an_ignored_name`, `a_sink_monitor_is_no_microphone`; headless `privacy_a_meter_lights_it_unnamed`

### Saved settings live in the state directory and are written by the daemon only

What the control center changes goes to `$XDG_STATE_HOME/alpheus/settings.toml`, laid over `bar.toml`, `launcher.toml` and `theme.toml`, never into them: those files are often read-only links into the Nix store, and writing them would fight the tool that owns them. Only the daemon reads and writes the file (through `state_file`, owner-only, 16 KiB cap, once at start), the control center asks it over the socket, and a key that is not in the table of settable keys is ignored, so a hand-edited file cannot reach a command or a hook. Reset removes the key and your file's value, or the default, shows again.

Date: 2026-12-18 · Source: tests `an_unknown_key_is_ignored_and_counted_never_named`, `a_link_is_not_ours`, `a_file_over_16_kib_is_refused_and_kept` (`features/settings/tests/settings_app.rs`), `the_settings_file_is_written_only_through_state_file` and `launcher_config_is_loaded_only_through_the_overlay` (`tests/guardrails_settings.rs`)

### A bad saved value is dropped alone

At start the saved values are laid over `bar.toml` one key at a time, each kept only if the whole configuration still passes the checks. A key that fails stays in the file, reads `not applied` and is logged once by name; the others apply. A hand-edited `bar.toml` that no longer fits an old saved value, or an old file after an upgrade, must never send the whole configuration back to its defaults as an invalid `bar.toml` does.

Date: 2026-12-18 · Source: tests `one_bad_saved_value_is_dropped_alone_and_kept_in_the_file`, `saved_over_file_over_default_per_key` (`features/settings/tests/settings_app.rs`)

### A change that starts or stops a source restarts the daemon

Most changes apply in place. One that starts or stops a source or a thread that holds what it read at start (a module that needs the network, sound or battery reader, the on-screen display's pills, the power saver, the headset pause, the trusted Wi-Fi list, the charge limit) is asked first, then the daemon re-executes itself with the same pid, so a unit or a compositor's `exec` sees nothing end. The notification and clipboard histories are lost, an open launcher closes; the do-not-disturb state, the timer and the wallpaper come back from their files. The trusted Wi-Fi list and the charge limit restart even for a small edit because their threads keep what they read at start; making them live is possible later, at the cost of a channel to each thread.

Date: 2026-12-18 · Source: tests `a_module_wired_at_start_restarts_the_bar`, `a_trusted_wifi_list_is_read_by_the_network_thread_so_a_change_restarts`, `the_charge_limit_is_kept_by_the_battery_thread_so_a_change_restarts` (`alpheus-settings`, `settings/tests/class.rs`); headless `a_restart_applies_the_saved_modules_once_with_the_same_pid`

### Appearance writes theme.toml when it can, else the settings file

The Appearance tab's theme, mode, style and module colours go to `theme.toml` as before when it can be written, and to the settings file's `[theme]` table when it cannot (a read-only store link); the opacity always goes to the settings file. One resolver lays the saved keys over `theme.toml` in every resolve so the daemon, the control center, the cards and the lock screen agree; precedence is saved, then the file, then the default. When the file is written, the keys it took are reset in the settings file so the choice just made is the one in effect.

Date: 2026-12-18 · Source: tests `saved_theme_rows_are_tagged_saved_and_r_resets_them` (`app/center/tabs/appearance/tests/saved.rs`), `the_theme_reader_opens_with_o_nofollow` (`tests/guardrails_settings.rs`); headless `a_saved_theme_key_is_in_effect_at_once_without_a_watch_event`

### "Reload the bar" restarts the daemon in place when no command is set

The Tools menu's "Reload the bar" is always there: with `[tools] reload` unset the daemon starts itself again, the same program with the same pid (the Settings restart), so a fixed `bar.toml` applies with no supervisor and no command of one's own; the bubble of an invalid `bar.toml` points at it. `reload = []` used to hide the row: a newcomer who fixed a typo had no way to apply it short of restarting a process they never started by hand. `[tools] hide = ["reload"]` hides it, as any row. It asks for a second Enter: a restart drops the notification and clipboard histories, and once used the row sits in Recent under a reflex Enter.

Date: 2026-12-20 · Source: tests `reload_with_no_command_restarts_the_daemon_in_place` (headless `tools.rs`), `builtin_argv_is_only_the_configured_command` (`tools/app/tests.rs`)

### A Tools row that cannot run shows dim with its reason

A Tools row whose program is missing or whose setting is off (a capture tool, Wallpaper, Clipboard) stays in the menu, dim, with what it needs in place of its description, and Enter leads to the tab that turns it on or says the reason: hidden, a person could not tell what alpheus lacks from what their machine lacks. It replaces the rule "each shown only when it can work". A row that waits on a state, the compositor, a module or the person's own command still hides (a module off is said on its Settings page).

Date: 2026-12-19 · Source: tests `each_dim_row_says_why` (`tools/catalog/tests/dim.rs`), `enter_on_a_dim_row_with_a_place_runs_that_tab` (`tools/nav/tests/dim.rs`)

### A setting's own row says why it is idle, and the palette lists every setting

A row that cannot act now (its module is not in `modules`, no `[shield]`) stays on its page, dim, tagged `inactive`, with the reason and what to add on the hint line: never hidden, so a person can find out why. The command palette lists every setting by its label and lands on its row (the Appearance keys on that tab).

Date: 2026-12-18 · Source: tests `a_long_value_leaves_its_tag_whole` (`views/tests/settings.rs`), `a_setting_chosen_in_the_palette_lands_on_its_row_on_its_page` (`app/center/tabs/settings/tests/land.rs`)

### One password buffer

The card (polkit, keyring, pinentry, Wi-Fi QR), the lock and the quick panel's Wi-Fi field each held their own copy of the same buffer, with three strengths: only the lock's and the card's sat on a page of their own, only the lock read a wire into it, only the panel's was not locked. `alpheus_common::secret::Secret<N>` is the strictest of them, generic over its capacity (at most one page, checked at compile time): `N` bytes on pages of their own, allocated aligned to the running kernel's page size and as long as whole pages (a 4 KiB x86 kernel or a 16 KiB Asahi one: a moved `Secret` moves a pointer, a dropped one never unlocks another's page; the cost is one page per buffer, 4 KiB or 16 KiB, locked), `mlock`ed best effort, wiped with volatile writes after each use and on drop, no `Clone`, no `Debug`, no `PartialEq`. Each program names its size: the card 510 (polkit's helper `fgets`), the lock 1 024 (its wire), the panel 256. The Wi-Fi panel's password is now locked in memory as the others are, a refusal changing nothing and logging nothing there; the lock still says once per process, in its own word, when it is refused. The panel's `Field` prints a fixed word for the password, ignores it in equality, and copies it only through `push`, into a page of its own.

Date: 2026-12-21 · Source: tests `a_secret_owns_a_page_of_its_own`, `dropping_a_secret_leaves_the_other_locked`, `a_refused_mlock_never_stops_the_buffer` (`alpheus-common/src/secret/buffer/tests.rs`), `the_secret_types_cannot_be_printed` (`alpheus-lock/tests/guardrails.rs`), `the_polkit_password_stays_in_its_buffer`, `the_wifi_password_goes_to_stdin_only_and_is_wiped_after`

### A released keyboard is retired, then dropped after the dispatch

SCTK's keyboard, bound with repeat on the loop, keeps its repeat timer's calloop token in the `wl_keyboard`'s user data, and that data's `Drop` removes the token from the loop. The token stays there after the timer ran out (SCTK only replaces it at the next repeating key). A released `wl_keyboard` lives on in wayland-backend's object map until the compositor's `delete_id`, which the Wayland source reads in calloop's `before_handle_events`, while calloop borrows its sources: if the map held the last reference then, the `Drop` re-borrows them and panics (the RefCell is already borrowed), which poisons wayland-backend and aborts the bar (the crash of 2026-10-06 and 2026-10-09, after a launcher or popup close). So a released keyboard is never just dropped: `Retired` (in `alpheus-surface`) holds a clone, and once no one else does (the map let go, the repeat timer's closure is gone), drops it after `dispatch` returns.

One case SCTK 0.20 gives no handle on: a keyboard lost (seat capability or seat removed) while a key repeats on a live surface, with no `leave` first. Its repeat stops only at that key's release, a `leave`, or the surface dying, and a released `wl_keyboard` gets no more events: the timer then repeats (`App::key_event`, sent nowhere once nothing is open) until the focused surface goes, and its closure keeps this keyboard retired until then. SCTK exposes neither the timer's token nor a way to clear the repeat.

Date: 2026-10-09 · Source: tests of `retired.rs` (a real loop proves both the hazard and the drain), `a_released_keyboard_is_retired_then_dropped_after_the_dispatch`

### Popups and overlays are asks answered in the same pass; the keyboard request, the repaint and the overlay exclusion are derived; Prepare runs before Close

A feature asks the host to open or close a popup or an overlay and is answered, `Opened` or `Refused` with its body back, by the refresh that ends the same loop pass; it never closes the others, requests the keyboard or paints on its own. The host reads what is shown, closes what an ask excludes, and derives the keyboard request and the repaint from the facts. The steps run in a fixed order: `Prepare` (every fallible part of opening) before `Close`, so a popup that cannot open closes nothing; a close is the owner's flush, the drop, then the owner's `closed`. The launcher's kept keyboard after a close is unchanged.

Behaviour changes of the pilot, each deliberate: the keyboard bind and release, and the quick and calendar open and close, happen at the end of the pass, not at the call. Two opens in one pass: the last wins and the earlier is refused, with its body back. A tooltip is refused, closing nothing, over the selector and the picker as well as over the launcher and the notepad. A repaint asked over a popup closed in the same pass is dropped.

Fix round P4 of the pilot, each deliberate too. The launcher and the notepad make their shared-memory pool before the host closes anything, so a failed overlay open closes nothing (a pool is the one fallible part they have; the layer surface's creation is not fallible in the toolkit). Every owner call of the loop (Prepare, Open, the keyboard, the paint, the answers' owners) runs under a guard: a panic in Prepare refuses the ask, in Open refuses it and drops the half-made popup, in the others costs that step. Asks are ranked inside a pass: a tooltip never replaces another ask (it is refused, `Outranked`, its body back), `hover_fire` leaves a waiting ask alone, and Prepare withdraws a tooltip whose pointer left (`Withdrawn`); its owner is cleared whenever its ask is replaced. A quick panel whose ask another ask replaced, unless a panel did, runs `quick_closed` (no leaked tap, sound scope or shield listing). After the answers are routed the loop refreshes again while the owners left asks, three rounds at most, so a resumed panel's repaint or close happens in the pass. A repaint and a close carry the popup kind their owner meant and are dropped when another kind is shown. A keyboard the seat removes is logged "keyboard lost", not "keyboard released". A pass cut by the step bound lets go of what Prepare made; a close whose owner's flush panicked still tells the owner `closed`.

Batch B1a, each deliberate. The notepad, the selector and the picker open through the host as overlay asks, as the launcher does, and their "close the others" lines are gone: the host closes the popup, then every overlay shown, with the reasons each owner always had (`Replaced`; a popup `Launcher`). Their shared-memory pool is made first, so a selector or a picker whose pool fails no longer closes the launcher, the pad or a popup on its way out (the selector and the picker used to close them before making it); a selector or a picker still open when a new one is asked is closed `Replaced` as before. The surface lookup routes a scrim's scale change and a scrim's keyboard focus loss to the launcher's and the pad's own checks: the first is ignored there (only the box has a scale), the second closes as the box's does (a scrim takes no keyboard focus, so it is not observable).

The `Replaced` close reason (from B1a). A selector or a picker still open when the host closes it for another ask is closed with `Replaced` (`SelectClose::Replaced`, `PickClose::Replaced`), where a popup or overlay closed by the user or the owner keeps `Cancelled`: the owner of a replaced capture ends its flow as it did when the opener closed it by hand, and nothing is cancelled twice.

Batch B1b, each deliberate. The media, notification panel, power, privacy, resources and timer popups and the tray menu open as asks, not in one call: what they start once shown (the media tick, the panel's mark-read, the power menu's debounce, the timer's `Seen`) runs on the answer `Opened`, in the same loop pass, not inside the click; a refused open starts none of it (the panel leaves the count on the bell as before, the menu ends its session and logs "tray: the menu could not open"; a menu a later ask replaced is that ask's to end). The `--power` and `--timer` verbs answer `Done` before the popup is up, as `--quick` always did. A second `--power` that reaches the daemon while the first open still waits in the pass is ignored as inside the debounce (the host says an ask waits). The quick panel's answer runs its resume, then the Bluetooth and shield syncs, then the Wi-Fi and VPN taps and its timer (the taps and the timer came before the Bluetooth sync). A popup closed in the pass it was asked in is closed after it opened, as before. The calendar's handlers and the five `*_shown` helpers left `App`. The host rests: a loop pass that asked nothing, closed nothing, repainted nothing and changed no surface runs no refresh and routes no answer (a flag, `Host::touch`, set by every ask and by the owners where a popup or an overlay is installed or dropped; the facade sets it after an overlay's answer so its keyboard follows). `module_toggle` and `module_closed` stay on `App`: they call owners that need the loop handle, the shield and the session bus.

Date: 2026-12-22 · Source: `shell/host/tests.rs` (every sequence of up to four ops, the named cases)

### One session bus, one fan-out

`SessionConn` (`crates/shell/alpheus-session-bus/src/conn/session_conn/mod.rs`) owns the one session-bus connection and every client on it (the tray's watcher, host and menu, the portal's follower, the media module, the notifications server, the failed-units count); `startup/bus/` opens it at the first client that needs it, with or without the tray module, and never reconnects it. One `bus_output` fans out what it delivers, in the order of `BUS_ORDER` (`startup/bus/order.rs`, test `bus_order_is_the_documented_order`). The old `Tray` and `SessionLink` each owned a connection and a fan-out (`tray_output`, `link_output`).

Behaviour changes of batch N1, each deliberate. A closed bus is handled first, as the link's fan-out did, not after the portal's mode as the tray's did: it drops the connection, so every later step (the icons, the menu, the refreshes) sees the final state; the only visible difference is the order of two log lines when a mode change and a close arrive in one batch. The log lines keep their words ("on the tray's session bus" when the tray module carries the connection, "on the bar's session bus" otherwise; the portal says nothing of a close the tray carried), because the headless suite reads them. The link's clients are now started like the tray's: their first calls are flushed and what the flush drained is routed at once, not left for the next read. A signal reaches the notifications server, then the media module, then the failed-units count (the tray's order; the link's put the count before the media, and the two claim disjoint signals). One timer and one deferred-idle claim serve the whole bus, where the tray and the link had one each. With the tray module on and its bus unavailable, nobody gets a bus, as before; with it off, the first client opens it, as before.

Date: 2026-12-22 · Source: `startup/bus/tests.rs`, the `*_private_bus` suites (one `SessionConn` carries each client with or without the tray), `guardrails::answers_left_by_the_settle_rounds_are_routed_from_an_idle`

### One door for a notice, one sync per pass

`NotifyService` (`features/notify/service/`) is the one door a notice goes through to the server; `notify_act`'s tail (the bubbles' sync and the panel's refresh) is no longer run after each change but once per loop pass, when the service says `changed` (`main_loop`, guarded: a panic there logs and the bar goes on). The server stays in `SessionConn` (it answers the bus); the service takes the `BusApp` handle, never `App`.

Behaviour changes of batch N2, each deliberate. The bubbles and the panel now follow at the end of the pass, not inside the call that changed them: three notices posted in one event give one bubble sync and one panel refresh, and a click's own effects (the owner's answer, the action it runs) happen before the bubbles are redrawn, not after. What the server kept (its view, its bubbles) is routed by the pass itself, once, not by an idle callback queued per change (an idle queued after the dispatch would wait for the next event). The host applier's and the panel's mark-read go through the same door, so they too mark the pass changed (one more bubble sync and panel repaint when the panel opens; nothing visible). A notice is refused by the service (answered 0, nothing changed) when the name is not held, a second line behind each feature's own `serving` check; the log words of those checks are unchanged. A click on a notice with an owner is routed by its owner, kept as the live notice of that owner only: the shutdown's warning is answered by any click (as before), the portal's page opens only when the click ran the `default` action (as before); a notice an owner replaced has no owner any more, so a late click on it does nothing. The battery's alert is logged before it is posted, not after.

Round Nc (fixes after the N1 and N2 review), each deliberate. (1) One sync per pass for real: the `Bubbles` and `Panel` steps of `BUS_ORDER` only mark the service changed (`mark_bubbles`, `mark_panel`); `App::notify_pass` reads the mark last and syncs once, so a bus output's bubbles and panel now follow at the end of the pass, not inside the fan-out; each bus step is guarded (a panic loses that step, not the others). (2) The loop does not block while an idle callback is queued (`dispatch(Some(0))`, at most 8 in a row) and runs the pass again after the settle, so a panel the settle opened has its `notify_act` and media calls synced at once, and the bus's deferred or ready routing is not left for the next event. (3) `NotifyService` lives in `BusApp` (`bus.notify`), takes the `SessionConn`, never `BusApp`; `Host` and `BusUser` moved to `session_bus::hosting` so failed, notify and appearance no longer name `crate::startup`; the `notify_post` router is gone (callers use `self.bus.post`); a ratchet counts the features naming `crate::startup` (7 files, 1 each), only down. (4) Battery is a leaf: the root maps its `Out` in `on_bar_message` and in the bus's notifications step; the battery alert held back for want of a server now goes out after the failed-units and portal ones, not before. Figures after Nc: `APP_METHODS` 395, `APP_FREE_FNS` 134, I1a 375 (72 files), I1b 108 accesses and 38 deep paths, `crate::startup` in features 7.

Date: 2026-12-22 · Source: `features/notify/service/tests/service.rs` (`one_sync_per_pass`, the name not held, a click routed to its owner, a late click), `guardrails_notify`

### The feed order is one constant, each feeder guarded

`FEED_ORDER` (`startup/route/mod.rs`) is the order in which one `Mail::Bar` message reaches its ten readers (the quick panel, the OSD, the hooks, the privacy indicators, the battery, the automatic behaviours, the portal, the launcher's windows flag, the bar, the failed-units notice). Each position carries the reason found in the code's comments, or says "order kept as found, reason not recorded" (battery, auto, portal, compositor). `route::feed_order_is_the_documented_order` pins it; `route::a_panicking_feeder_skips_only_itself` pins that each feeder runs under its own panic guard, as a `BUS_ORDER` step does.

Behaviour changes of batch N3, each deliberate. A feeder's panic now loses that feeder's reading of the message (logged as `launcher error in bar feed`, the place only), where it used to unwind through `on_bar_message` and lose the bar's own handling too. The user manager's failed-units read for `Msg::UnitsRead` runs after the bar applied the message, not before (the bar does nothing with that message: `Bar::apply` answers false). Smart audio's read of the players no longer goes through `mpris_do`: it is a read through `BusApp::read_players`, with no flush and no bus sync after it (a read sends nothing). The OSD's sound and passive readings are one `heard` on the OSD's object.

Date: 2026-12-22 · Source: `startup/route/tests.rs`, `guardrails` (`on_bar_message_feeds_the_battery_alerts`, `hooks_read_a_message_before_the_privacy_feed`, `the_privacy_timer_is_bar_level_and_fired_before_due`), `guardrails_network`, `guardrails_auto`.

### The five module popups are leaves; a refused ask undoes what its leaf built

The calendar, resources, power, timer and media popups keep their state in their feature's object (`CalendarApp`, `ResourcesApp`, `PowerApp`, `TimerApp`, `MediaApp`) from the ask to the close; `PopupBody` names them by a unit variant. A key, a press, a tick or a refresh answers the feature's own small `Out` (`CalendarOut`, `ResourcesAction`, `PowerAction`, `TimerAction`, `MediaAction`), which the root maps in one `match`. The players, the figures, the config and the clock come in as arguments. `App` gained no field: the calendar's and resources' leaves live in `Popups` (the ratchet leaves no room for a field), reached only through its routing methods.

Timers: each leaf keeps its own calloop timer (`TimerApp`'s two deadlines, `PowerApp`'s, `MediaApp`'s tick), armed by `DeadlineTimer::sync_opt` only while there is a deadline. A leaf's `deadline()` is not read in the host's `refresh`: the host has no calloop handle and no reason to wake, a derived read would add a pass at rest for nothing, and a sync call already sits where a deadline changes. Nothing was added: no timer, no thread, no poll.

Behaviour changes of batch L1a, each deliberate. (1) A refused ask of a module popup now runs that module's closed hook (the quick panel keeps its own rule; the notification panel and an ask replaced by one of its own kind are left alone), so what the leaf built for the body is dropped; before, the body was dropped with the refusal. The media and timer hooks therefore also run once on a refusal: a `popup_closed` to the player service and a re-sync of a deadline that was not armed, both no-ops at rest. (2) The timer's flush folded into its `closed` hook: the Timer row's length is kept there, after the popup is gone, instead of just before. (3) `power menu shown (...)` is logged by `PowerApp::opened`, in the same place and words. (4) A media popup opens only if `Players` has a shown player, checked in the leaf (the same race guard). Log words are unchanged.

Date: 2026-12-22 · Source: `features/{calendar,resources,power,timer,media}` leaf tests, `guardrails` (the timer, power, media and privacy closes read in the source)

### The quiet features are leaves (batch L1b)

Do-not-disturb, the displays, the failed-units notice, the configuration errors and Shield mode keep their state and their transitions on their own object and answer a small `Out`, which the root carries out (`startup/route/outs.rs`, `startup/route/shield.rs`). The clipboard is not a leaf yet: its offers, pipes and data device need far more from the root than a few arguments (the design cases are in the plan's L1b note). `auto_run` stays on `App`: the feed still calls it, and it needs the media consumer and the service. `hooks_msg` is retired; `osd_passive` stays for media and notify. The calendar-in-`Popups` shortcut of L1a was not repeated: no leaf was hidden in another feature's object, and `App` gained no field.

Behaviour changes, each deliberate. (1) Shield: effects of one step run after the step, in order, instead of in the middle of it (the view, the timer and automatic Shield read the model once the step is done, so they see the final state); a picker that finds nothing blocked replies Done to its client before the "nothing blocked" bubble is posted, not after. (2) The failed-units bubble is built by the notice and posted by the root; the log word `failed: notice` is written when the notice answers, before the bubble is posted (it used to be after). (3) Do-not-disturb's state directory is held by `DndApp` (a `PathBuf` read once at start) instead of being read at each change; a test gives its own. Log words are unchanged; `hooks_msg` is gone with its last caller, so the guardrail that counts the hooks' entry points reads six.

Date: 2026-12-22 · Source: `features/{dnd,displays,failed,config_errors,shield}` leaf tests, `guardrails` (`the_dnd_tick_fires_before_checking`, `every_dnd_change_goes_through_dnd_apply`, `the_hooks_are_fed_where_state_changes`), `ratchets`

### One mapper per leaf, one fixed answer for Shield (batch L1c)

The sites that dispatch (socket, mail, timers, popups) call the leaf's field and give its `Out` to the feature's single `map_<feature>` on `App`; the pass-through entries (`dnd_verb`, `shield_start`, `displays_done`, ...) are gone. The hosting decision of the user manager's count (`failed::start_plan`), the bell's condition (`dnd::muted_bell`), the displays' reply-or-wait (`OutputsApp::answer`), the view comparison (`ShieldApp::published`) and the writes to the quick panel's Shield detail (`ShieldPanel::told`) are the leaves' or the panel's own. Shield answers one fixed `Out` (merged: a repeated publish or timer is asked once) instead of a list.

Behaviour changes, each deliberate. (1) Shield: a failed worker start is queued on the loop's mail as a failed report and handled on the next turn, not inside the step that spawned it; without a mail channel (never in a running loop) nothing is queued and the switch's own deadline judges it. (2) Shield: each step of an answer runs under its own panic guard; a panic loses that step only. (3) Shield: when one event both reads the flag and judges a failed switch, automatic Shield hears the refusal before the flag's edge, and hears the edge once (it used to hear it, then a second call with no edge). (4) Shield: two waiting pickers open one picker; the other client's connection closes unanswered. (5) A Shield verb with no Shield configured answers "not configured" for any request kind (it never receives another kind). (6) The dnd timer's callback is the leaf's `sync_end` closure in `map_dnd`; `fired` still runs before the clock check.

Date: 2026-12-22 · Source: `features/{shield,dnd,failed,quick}` tests.

### Feature-object fields of `App` are counted apart (owner's decision, 2026-12-23)

The visibility ratchet of `wayland/app/mod.rs` counted every non-private field, so the fields typed `crate::features::..` (a feature's object held by `App`) filled the room that wire and handle fields need, and two leaves (`CalendarApp`, `ResourcesApp`) would have stayed inside `Popups` to stay under 70. The ratchet now counts those fields apart: `FEATURE_FIELDS` (per file, `wayland/app/mod.rs` 31, three other files 1 each) only goes down, at the end of the restructuring, when a feature is reached through one field; `PUB_FIELDS` keeps the wire and handle fields and `wayland/app/mod.rs` is re-baselined from 70 to 39, also only down. The two leaves above get their own `App` fields as the owner allowed, which raises `FEATURE_FIELDS` of `wayland/app/mod.rs` to 33 once, in the commit that adds them.

Date: 2026-12-23 · Source: review (the ratchet that held it was removed on 2026-12-29)

### Asks between features travel as an `Out` (batch A1: privacy, auto, notify)

Privacy, auto's Shield switch and notify's do-not-disturb verbs no longer lend another feature's leaf to a closure: the caller's leaf answers a value naming the request and the root's mapper delivers it (`map_privacy`, `map_auto`, `map_notify_verb` [today `map_notify`] in `startup/route/outs.rs`), once, at the entry. `Privacy::changed` answers `Out::Changed { follow, sharing }`; `carry_out` runs the commands and leaves `Ask::{Bubble, Shield, Player}` in order; `notify::verb` answers `VerbOut::{Reply, Dnd, Clear}`. Auto's Shield result comes back in the mapper: `self.shield.switch(on)` is mapped (`map_shield`), then its `Result` goes to `AutoApp::shield_started`. The panel's do-not-disturb row is the `--dnd toggle` verb, through `map_notify_verb`. `CalendarApp` and `ResourcesApp` have their own fields on `App` and the popup routing calls them there (the owner's decision above).

Behaviour changes, each deliberate. (1) Auto: the Shield switches, the players' controls and the bubbles of one batch of orders are carried out after its commands, in the order of the orders; before, a Shield switch ran in the middle of the commands and the bubbles came last. (2) The panel's do-not-disturb row goes through the verb path: it toggles as `--dnd toggle` does, and the `panel: do not disturb on|off` line reads the state back from the notifications center instead of the leaf. (3) A notifications verb is answered by the leaf as a value (`VerbOut`) and the clock is read at the entry, not inside the leaf. Log words are unchanged.

Date: 2026-12-23 · Source: `features/{privacy,auto,notify}` leaf tests, `guardrails` (`privacy_changed_follows_sharing_for_dnd`, `the_privacy_timer_is_bar_level_and_fired_before_due`, `the_hooks_are_fed_where_state_changes`)

### Asks between features travel as an `Out`, second half: the launcher and the quick panel (batch A2)

The launcher's Shield picker and the quick panel's asks of Shield and do-not-disturb no longer lend a leaf to a closure (`with_shield`, `with_dnd` are gone). The launcher's entries (`launcher_key`, `launcher_pointer`, `activate`) return `launcher::Out::ShieldPicked { ids, reply, pending }`; `map_launcher` asks Shield and answers the waiting client. The panel's entries return a `quick::Out`, one ask each, mapped once by `map_quick`: `Open { watched, panel_open, open }` (Shield's view is made fresh, then the root runs the open's second half, `quick_open`), `Shield(ask, view)`, `FailedDue`, `Forget`, `ToggleDnd`, `Refresh`. `quick_key`, `quick_pointer`, `quick_toggle`, `quick_closed` and `quick_verb` return it; `quick_tick`, a calloop callback, maps its own; `map_quick_verb` [today folded into `quick_verb`] serves the socket and the tools menu as `map_notify_verb` [today `map_notify`] does. The host's answer `Opened` and the popup applier map the panel's too. `DndApp::toggle` is the row's switch.

Behaviour changes, each deliberate. (1) The Shield picker: the box is closed first, then Shield is asked and the client answered; before, Shield and the client came first and the box closed after. (2) The read of the blocked devices the panel wants (`read_wanted`) is asked of Shield at the end of each entry the root maps and after a Shield publish, no longer inside every repaint: the repaints of the night light, the gamma control and the do-not-disturb mapper (`quick_refresh`, which keeps its name for them) leave a read pending until the next entry; none of them can start one. (3) `launcher_pointer` no longer answers whether the surface was its own: nobody read it. (4) The Shield row's repaint (`bar.shield == before`) and the `quick: do not disturb on|off` line are the mapper's. Log words are unchanged.

Date: 2026-12-23 · Source: `guardrails_shield` (`the_asks_of_the_panel_and_the_launcher_reach_shield_through_the_root`), `DndApp::toggle`'s test

### The panel's do-not-disturb row toggles like the quick row; the mappers route (batch Ac)

One path for the do-not-disturb row: the notifications panel's row and the quick panel's row both end in `notify::Out::DndToggle(who)`, which `map_notify` carries out with `DndApp::toggle` (the log word keeps its prefix, `panel:` or `quick:`). The verb path of A1 (`--dnd toggle` through `notify::verb`) is not the row's: it was gated by the `notifications` module list, so a click on the panel could be refused quietly, and its log line read the state back from the server (`off` while the server was down). That reverses behaviour change (2) of batch A1 (a technical decision, no visible change on a configuration that lists the module). `verb` takes the configuration (the module check is the leaf's) and `map_notify` is the one mapper of the notifications (`map_notify_verb`, `map_quick_verb` are folded into it and into `quick_verb`); the three verb entries (socket, tools menu, the quick detail) pass the clock and the configuration they already held.

The quick mapper no longer decides: `Out::after_shield` says whether the Shield row repaints (the view did not move), `QuickApp::then` says the read of the blocked devices comes once an arm asked nothing, and `map_quick` loops on the follow-on `Out` until `Nothing`. Behaviour change: `quick_verb` and the seven asks that `quick_action` answered and its callers dropped (the timers, the Bluetooth answers, the wifi and vpn news) now reach `map_quick`, so a Shield or do-not-disturb ask made there is no longer lost; the `read_wanted` tail runs for them too. Auto's Shield switch goes through `ask_shield` (`startup/route/shield.rs`), which the auto tests now call as well: a refusal comes back to the machine, an answer is mapped; the machine hears nothing on success, as before.

Date: 2026-12-23 · Source: `startup/route`'s `ask_shield` (auto `shield_tests`), `quick::app::tests` (`a_shield_ask_repaints_only_when_the_view_did_not_move`, `the_chain_keeps_an_ask_and_ends_with_nothing_without_a_panel`), `ratchets::map_routing`, `guardrails` (`the_asks_reach_their_leaf_and_the_answer_comes_back`)

### The OSD is a leaf; the wallpaper's events and the pad's key follow (batch L2a)

`OsdApp` (`features/osd/app/`) owns the trigger memory, the hide timer and what the surface must do: `heard`, `show`, `verb` and `expire` answer `osd::Out` (`Row`, `Drop`, `Nothing`) and `place` decides create, update or move from the facts it is given; `App::map_osd` routes it and `osd_row` and `osd_create` stay glue (the layer surface, the pool and the region need the compositor, the layer shell, the shm, the outputs, the queue and the fonts: six handles, and a kit that bundles them would be a root in disguise). The bell's view and the active player reach the OSD through `osd_hear`, in the mapper file, because a direct `self.osd` access from the media and notify files would raise I1b by two. The wallpaper's configure, scale change, refresh and the decode thread's mail are `Wallpaper` methods answering `wallpaper::Out::Run` (the thread to start); their hosts guard them (the guardrail now pins the guards at the hosts). The pad's key is `NotesApp::key`, answering the `NotesOutcome` the glue already applied.

No behaviour changes: the same log words, the same order of effects. Two harmless differences: the OSD's hide timer is synced after every answer, `Nothing` included (a compare, no wake-up), and the pad's timer is synced after an unmapped key as it is after any other.

Date: 2026-12-23 · Source: `osd::app::tests`, `wallpaper::app::tests` (`a_set_that_waited_for_a_backdrop_starts_at_the_refresh`), `notes::tests`, `guardrails` (`the_wallpaper_hooks_are_guarded`)

### The selector and the picker are leaves (batch L2b)

`SelectSurface` and `PickSurface` own the decisions of the two capture overlays: a key, a pointer event, a configure, a scale change, a theme repaint, a lost output or focus, a close. Each answers a `#[must_use]` `SelectOut` or `PickOut`; the hosts call the leaf under their own guard (`select_guarded`, `pick_guarded` now take a closure answering the `Out` and map it), and `map_select` and `map_pick` give the host its touch, the memory back and the capture its answer. Surface creation (`select_open`, `pick_open`) stays listed glue (compositor, layers, shm, outputs, qh and the fonts: no kit). The paint of the picker is `OpenPick`'s. No behaviour changes: the same log words in the same order, the same order of effects (the host is touched and the pages given back after the surface is dropped and before the capture is told; the guardrails pin it at the mapper). One harmless difference: a panic in a picker entry point still closes it and answers the flow a failure, but the close is mapped before the answer through the mapper, where it used to be inline. The OSD keeps `osd_hear` for the bell's view and the active player: the chain from `media_pin` and `bell_without_server` up to their entries is four hops (the popup's key arms, the notify panel's four paths), too long for this batch; it is a counted transition, not a settled shape.

Date: 2026-12-23 · Source: `select_app::tests` and `pick_app::tests` (`the_models_state_is_a_redraw_or_a_close`, `only_the_release_of_space_is_an_input`, `a_closed_selector_answers_nothing_to_any_entry`), `guardrails_captures` (`a_picker_never_outlives_its_capture`, `the_picker_frame_is_kept_only_while_the_picker_is_open`)

### Voice was removed

Voice (read aloud and dictation) is no longer part of alpheus: the `[voice]` section, the `--read` and `--dictate` options of `alpheus-launch`, the socket verbs `read`, `dictate`, `voice-settings` and `voice-set`, the control center's Voice tab and its `tab_10` key, the Tools rows and the reading pill are gone. Why: the weight of the project. Voice was about 6,000 lines in the daemon, a tab of the control center, a family of socket verbs and a second client of the clipboard's data-control device, for a feature that is off on most machines; the owner decided on 2026-12-23 that alpheus is lighter without it.

What is left on purpose: a `[voice]` section in `bar.toml` is dropped and the rest of the file is kept and applied, and one error is reported the usual way (the log, the bubble of a wrong file under the title `bar.toml: a section is ignored`), with the fixed words `the voice feature was removed: delete the [voice] section, line N`, so a person learns why instead of having keys ignored in silence. It is not an error of the whole file, as it first was: the owner's own `bar.toml` held the section, and a removed feature must not cost a bar all its settings. Any other unknown section still discards the file. The verbs are unknown requests and the options unknown options, as any other; a `voice.max_seconds` in the settings file is counted with the unknown keys; a state file left in `$XDG_STATE_HOME/alpheus/voice` is never read.

Date: 2026-12-23 · Source: the owner's decision; the tests of the `[voice]` error in the configuration's loader

### A command from a file is an Argv, checked where it is read

A command a file gives (`bar.toml`, `launcher.toml`, `config.toml`) is read as an `Argv`: a list of
strings, not empty, with a program that is not blank and no NUL anywhere. A file that breaks this is
refused at load (defaults and a message), where before the checks differed from key to key and some
commands failed silently at the click. The one exception: a bad `run` in `[[diagnostics.checks]]`
drops that check alone. The error gives the line, no longer the key's name, and never quotes the
value. A command whose placeholders are filled is checked again. A program that starts with a dash
is not refused.

Date: 2026-12-29 · Source: the owner's decision (one rule everywhere, the line rather than the key);
the tests of `crates/core/alpheus-common/src/exec/argv/`

### Calendar world clocks and local `.ics` agendas are read on open only

`[clock] zones` parses system TZif files in pure Rust without mutating `TZ` or adding a timezone
crate, and `[clock] calendars` reads local `.ics` files or folders in read-only mode with strict
size, file-count and depth caps and no network (external tools such as `vdirsyncer` own syncing).
Both are loaded only when the calendar popup opens and dropped when it closes, so disabled or closed
calendars cost zero memory, zero threads and zero wake-ups; world clocks refresh while open on the
existing bar clock tick, and no zone label, file path or event title ever reaches the log.

Date: 2026-12-31 · Source: tests `tzif_v2_resolves_transitions_and_posix_dst_footer`, `directory_loader_expands_tilde_reads_nested_ics_and_skips_symlinks_and_non_ics`, `world_clocks_render_below_grid_and_refresh_only_on_change`, `agenda_marks_event_days_shows_selected_day_and_handles_navigation_and_click`, and `agenda_navigation_click_and_clock_tick_repaint_only_when_changed`

Status: awaiting confirmation at the trial

### Named notification actions and live filtering live in the panel only

Bubbles stay minimal with no buttons, and the panel holds both the inline named-action picker (`→`,
or `Enter` on a live entry with named actions and no `default`) and live case-insensitive substring
filtering over app, summary and body (typing in the panel; `Esc` clears the filter before closing).
Both live strictly on `Panel` while it is open and are dropped at close (zero resident memory, zero
config keys, zero log lines carrying filter text or action labels).

Date: 2026-12-31 · Source: tests `named_actions_open_on_right_or_enter_without_default_and_invoke_the_chosen_key` and `typing_filters_history_and_escape_clears_before_closing`

Status: awaiting confirmation at the trial

### Notepad search lives in the help row and never adds a row or logs a query

`Ctrl+F` draws `/ <query>` and the match count (`1/3`, or `0/0` in the warning colour) in the
notepad's existing help row, highlights the active match with the selection band and other matches
in the accent colour, works on read-only tabs, and exits on `Esc` before closing the pad. The
search state lives on `Notes` while open and is dropped on close, so closed pads hold nothing and
no query text ever reaches the log.

Date: 2026-12-31 · Source: tests `ctrl_f_finds_case_insensitively_wraps_and_works_read_only`, `ctrl_f_prefills_from_single_line_selection_and_handles_unicode_case_folding` and `find_draws_the_search_bar_and_highlights_matches`

Status: awaiting confirmation at the trial

### Hiding the bar destroys its layer surfaces instead of keeping empty ones

`alpheus-launch --bar hide` (or `toggle` when shown) removes every bar `LayerSurface` instead of
leaving zero-height or transparent surfaces attached to outputs. Destroying the surfaces guarantees
the compositor reclaims every exclusive zone, dismisses any bar-anchored popup, disarms any hover
tooltip timer, shrinks the SHM pool back to its floor, and skips bar repaints while hidden; hot-plug
and compositor `closed` restores stay suppressed until `--bar show|toggle` places fresh surfaces on
every connected output.

Date: 2027-01-01 · Source: tests `bar_visibility_verb_transitions_and_is_idempotent`, `the_bar_verb_round_trips` and `alpheus_launch_parses_bar_visibility`

Status: awaiting confirmation at the trial

### The `value` hint draws one clamped progress row in the bubble only

When a notification carries an integer `value` hint (such as `notify-send -h int:value:65`), the
decoder clamps it to `0..=100` (ignoring non-integer types without failing `Notify`) and the bubble
renders one extra progress-bar row (`━`/`─` + right-aligned percentage) in the accent colour (or
urgent when critical). Replacing by id or `x-canonical-private-synchronous` tag updates the bar in
place, while untagged notifications with different percentages do not merge into one another; the
history panel stays two rows per entry and no hint value is ever logged.

Date: 2027-01-01 · Source: tests `value_hint_is_read_as_an_integer_and_clamped_to_percent`, `a_value_hint_draws_a_progress_bar_row` and `value_updates_replace_by_tag_and_do_not_merge_different_percentages`

Status: awaiting confirmation at the trial

### Media seek uses relative MPRIS `Seek` gated on `CanSeek` and resyncs `Position`

Both keyboard seeking (`←`/`→` for ±5 s on the progress row) and clicking the progress bar in the
media popup and the notifications panel's media card send MPRIS `Seek(i64)` (computed as `target -
position_now` for bar clicks), gated on the player's `CanSeek` property, followed by one
`Get Position` resync so players that do not broadcast `Seeked` still update immediately. Relative
`Seek` avoids relying on `mpris:trackid` object paths that browser players sometimes omit or
malform, adds one allowlisted method (`Seek`), and costs zero memory, zero timers and zero calls
when unused.

Date: 2027-01-01 · Source: tests `time_row_seeks_with_arrows_and_click_only_when_can_seek` and `seek_requires_can_seek_and_resyncs_position`

Status: awaiting confirmation at the trial

### Snippets live in a separate `snippets.toml` read on open under the `;` prefix

User text snippets are stored in `$XDG_CONFIG_HOME/alpheus/snippets.toml` (`[[snippet]]` with
`name`, optional `key` and `text`) rather than inside `launcher.toml`, and are read once per
app-launcher open (64 KiB / 256 entries cap) and dropped when the box closes so they cost zero
resident memory and need no file watcher. The `;` prefix is claimed only when at least one valid
snippet is loaded; `{date}`, `{time}`, `{datetime}` and `{uuid}` expand in a single pass on
activation (`Enter`/`Ctrl+C` copy on stdin, `Shift+Enter` types via `type` after closing the box),
and neither snippets nor `;` queries ever enter `launcher-history`, `launcher-queries` or the log.

Date: 2027-01-01 · Source: tests `parses_valid_snippets_and_normalizes_newlines`, `expands_all_placeholders_in_one_pass`, `semicolon_prefix_is_claimed_only_when_snippets_are_loaded` and `semicolon_queries_are_never_kept_in_query_history`

Status: awaiting confirmation at the trial

### `--notes-append` appends directly to the active tab and saves synchronously

`alpheus-launch --notes-append TEXT|-` appends cleaned UTF-8 text (up to 4 KiB per call, `-`
reading standard input) as a new line of the active notepad tab without opening the pad — or, when
the pad is already open, updates the live pad and saves synchronously before replying `Done` so a
full pad, read-only file, unsaved recovery buffer or disk error always reaches the caller as exit 2.
All writes stay on `alpheus-notes::disk::store` (atomic `0600`, `O_NOFOLLOW`, 64 KiB cap) and no
appended text is ever logged.

Date: 2027-01-01 · Source: tests `append_text_joins_cleanly_and_enforces_cap`, `append_to_active_targets_current_tab_and_refuses_read_only_files`, `notes_append_round_trips_and_enforces_bounds` and `notes_append_sends_inline_or_stdin_text`

Status: awaiting confirmation at the trial

### Notes undo history is bounded in memory and dropped on close

The quick notepad keeps an in-memory undo/redo stack (`Ctrl+Z`, `Ctrl+Shift+Z` / `Ctrl+Y`) capped
at 64 steps and 512 KiB with typing/deleting coalescing, plus line-level editing (`Alt+↑`/`Alt+↓`,
smart `Tab`/`Shift+Tab`, `Ctrl+Shift+K`) and mouse selection (drag, Shift+click, double/triple-click).
Everything lives on `OpenNotes`/`Notes` and is dropped on tab switch or close so the pad still holds
zero resident memory when closed.

Date: 2027-01-01 · Source: tests `coalesces_typing_breaks_on_boundary_and_redoes`, `undo_and_redo_coalesce_typing_and_revert_edits`, `indent_unindent_move_lines_and_delete_line` and `mouse_drag_double_click_and_triple_click_select_text`

Status: awaiting confirmation at the trial

### Notes checklists, inline Markdown, folding and Math Notes stay 100 % plain text

Checklist sorting (`Ctrl+Shift+S`), checklist progress counts (`done/total ✓`), bullet/numbered list
continuation (`- `, `* `, `1. `), Markdown marks and inline highlights (`` `code` ``, `#tag`, URLs),
collapsible headings (`Ctrl+.`, rendered as a right-aligned `▸ +N` badge with zero column shift) and
inline Math Notes (`Ctrl+=`, reusing `alpheus-launcher-kit::calc` with up to 32 local variables from
lines above) never add proprietary markup to the note file on disk and add zero resident memory,
zero threads and zero dependencies.

Date: 2027-01-01 · Source: tests `sort_checked_moves_done_to_bottom_and_keeps_children`, `evaluates_with_local_variables_from_lines_above`, `highlights_code_tags_and_urls_without_false_positives` and `toggle_fold_hides_section_rows_and_unfolds_on_find_or_edit`

Status: awaiting confirmation at the trial

### Notes sidebar, pins and contextual palette stay zero-resident and within the nine-tab store

The collapsible 2-pane notebook sidebar (`Ctrl+\`, adaptive `96×20` layout falling back to compact
`60×14` below 72 columns), global cross-note search (`Ctrl+Shift+F` with smart filters `All`, `★`,
`☑` and hierarchical `#tag` pills), persistent pinning (`Ctrl+Shift+P`, stored in `notes-pins` and
remapped when tabs renumber) and the `Ctrl+K` contextual actions palette (including removing checked
items and copying the whole note) stay on the nine-tab `state_file` store, hydrate note bodies only
while the sidebar is open, and release everything when the pad closes so idle cost stays zero.

Date: 2027-01-01 · Source: tests `pins_persist_and_remap_on_close_and_sidebar_hydrates`, `sidebar_toggle_global_search_filter_and_select`, `palette_filters_and_runs_remove_checked_and_copy_whole` and `notebook_sidebar_layout_render_hit_and_palette`

Status: awaiting confirmation at the trial

### Notes wiki links, screen-sharing redaction, clipboard Send-to-Notes and `--tag` stay zero-resident

Internal `[[Note Title]]` links (`Ctrl+O`, `Ctrl+click`, or `Ctrl+K`) resolve case-insensitively
against open tabs or seed a new tab with `# Title` without adding external commands or markup;
active screen sharing from `privacy` adds a `● sharing` warning badge and redacts non-current
sidebar previews; the launcher's clipboard history (`Ctrl+K` → *Send to Notes*; `Ctrl+Enter` stays the pin)
bridges to `notes_append` in the daemon by entry id (never exposing raw clipboard text to
`Activation` or logs, keeping leaves decoupled); and `alpheus-launch --notes-append --tag TAG`
formats `#TAG` on the client without changing the IPC wire protocol.

Date: 2027-01-01 · Source: tests `wiki_link_spans_and_lookup`, `follow_link_jumps_to_existing_or_creates_new_note`, `render_with_privacy_shows_sharing_badge_redacts_sidebar_and_styles_wiki_links`, `a_key_runs_what_the_list_says` and `notes_append_sends_inline_or_stdin_text`

Status: awaiting confirmation at the trial

### Only a one-line clipboard entry is typed

Typing an entry (`Shift+Enter`, or `Ctrl+K` → *Type*) sends each line break as an Enter: with a
terminal focused, a piece copied from a web page would run as commands, with nothing asked. An
entry holding a line break, a trailing one included, has no *Type*, and `Shift+Enter` copies it as
`Enter` does. The daemon looks at the whole text again before typing it.

Date: 2027-01-02 · Source: the owner; tests `the_clipboard_lines_ask_the_daemon_by_id`, `a_row_tells_any_line_break_apart` and `typing_waits_for_the_box_to_close_and_records_nothing`

Status: decided

### The default bar is calm: three zones, and a fixed block that never moves

The default style is `calm` (a new style; `flat` is unchanged), with neutral module colours and a
centred clock. Its spacing groups by zone, not by `GroupKind`: two blank cells between two modules of
the left, the moving zone or the fixed block, three between zones, no separator and no block. Modules
that come and go sit left of the fixed block, so the elastic title takes their room and nothing to
their right moves; the values of the fixed block have one width under every style. The VPN count and
the peripheral batteries left `network` and `battery` for modules of the moving zone, `vpn` and
`peripherals`.

Two choices are the owner's. A muted volume reads the crossed speaker and `—` padded to the
percentage's width, not `muted`, which was a cell wider and moved the icon. Nothing is inserted into
a `modules` list, hand-written or saved: without `vpn` the network draws the VPN badge as before,
without `peripherals` the battery draws the peripherals, so an unticked module stays unticked and
nothing is lost.

Two more, from the renders. The blanks of a fixed width follow the value instead of preceding it:
the number sits next to its icon. On a narrow screen `calm` drops everything else it may, the
moving zone included, before any module of the fixed block; the other styles keep the one order.

Date: 2027-01-02 · Source: tests `calm_spaces_by_zone`, `the_fixed_block_never_moves`,
`a_network_without_a_vpn_module_draws_the_badge` and
`a_list_without_the_split_modules_keeps_their_drawing_in_the_parent`

Status: awaiting confirmation at the trial
