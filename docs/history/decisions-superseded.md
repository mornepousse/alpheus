# Superseded decisions

These entries were decisions once and are no longer: each was replaced by the entry named in its
"Replaced by" line. They are kept whole, as history. `docs/decisions.md` lists only current decisions.

### A tab opens through `[actions] open_tab`, else in the terminal

Replaced by: "A tab opens in the managed window unless `[actions] open_tab` is set"

A built-in for a control center tab runs `[actions] open_tab` with `{tab}` replaced by the tab's name, when
its program is on the `$PATH` of the open. When it is not, it runs the launcher's terminal with
`alpheus --tab <name>`. When neither program is there, the box says `program not found` and stays open
(the launcher's own rule for a missing program). An empty `open_tab` never reaches
this point: `bar.toml` refuses it. Why the terminal is the fallback is not recorded.

Date: 2026-11-21 · Source: tests `a_tab_opens_through_open_tab_or_the_terminal` and `a_tab_with_no_program_to_open_it_names_the_open_tab_program_else_the_terminal`; headless `tools_tab_builtin_runs_open_tab_or_falls_back`

Status: superseded

### The daily core is polished, and no more system pieces are replaced

Replaced by: the polkit, lock, keyring and wallpaper entries ("One card on screen: a shared lock under the runtime directory"; "The keyring prompt and the pinentry: two binaries over one card library, no application name, no checkbox, a 5-minute limit"; "The daemon draws the wallpaper itself")

alpheus works on what is used every day (the bar, the launcher, notifications, the control center,
centralised settings, finishing touches) and stops taking over system pieces: the lock screen, the
portal's file chooser and settings backend, the screensaver. The lock screen was written and
reviewed but left unmerged; the file chooser was dropped during its design. A new feature must
serve the core, not extend alpheus into another piece of the system.

Date: 2026-10-11 · Source: docs/SCOPE.md; the scope rule of CONTRIBUTING.md

### The control center becomes its own layer-shell program

Replaced by: "Deep tools run in one terminal window the daemon manages"

The control center is launched on demand as its own layer-shell program, outside the resident
daemon, for isolation and for the resident budget. It reuses the daemon's grid and painter through a
shared crate. A command that needs a terminal still opens one.

Date: 2026-11-26 · Source: `alpheus-paint` (the shared crate), `crates/alpheus-surface/src/surface/` (the program); the next entries say how

### The wallpaper setter is alpheus's child, replaced new-first and ended only by its handle; it dies with the daemon, which re-applies the last choice at start

Replaced by: "The daemon draws the wallpaper itself"

alpheus never draws a wallpaper: it starts the user's own setter (swaybg, wbg, `swww img`) with the
chosen file as one argument, as a watched child of the daemon started on the event loop's thread,
so the setter's parent-death signal is the daemon's own and it goes with the bar. A new setter
starts first and the old one is dropped only once the new one runs (a one-shot only once it exits
0), so the screen never flashes empty and a setter that cannot start leaves the wallpaper as it was.
The only way a setter ends is the drop of the handle alpheus holds, which kills that child's own
process group and reaps it: alpheus never signals, searches by name or reads a PID of a process it
did not start, so a swaybg started by the compositor is left alone (the feature page says to remove
it). Since the setter dies with the daemon, the daemon applies the remembered name again at start,
without `then` (the colour files it writes are already there). With `remember = false` nothing is
written to disk; `--wallpaper next` then steps from the name the running daemon last applied.
Rotation is an external timer calling `--wallpaper next`: the daemon keeps no timer for it.

Date: 2026-11-27 · Source: tests `the_wallpaper_ends_only_the_setter_it_started` (`tests/guardrails.rs`, owner decision 9), `a_restart_drops_only_the_old_handle_after_the_new_one_started`, `a_one_shot_setter_succeeds_only_on_exit_zero` (`wallpaper/setter/tests.rs`), `the_remembered_wallpaper_is_applied_at_start_without_then`, `next_without_remember_steps_from_the_name_last_applied` (`wallpaper/app/tests.rs`), `wallpaper_setter_dies_with_the_daemon`, `tools_wallpaper_replaces_the_setter` (`tests/headless_session.rs`), `at_rest_no_wakeups_with_a_wallpaper_setter`, `wallpaper_setter_replaced_50_times_no_growth` (`tests/memory.rs`); spec `docs/history/superpowers/specs/2026-11-27-wallpaper-design.md`

### The control center paints its ratatui buffer on a layer surface through the shared painter

Replaced by: "Deep tools run in one terminal window the daemon manages"

Without a terminal (a key binding, a launcher entry) the control center opens as a centred layer-shell
box on the Overlay layer, so it no longer needs a terminal emulator to exist. It draws once: the
`App` and `ui/` are the terminal's, unchanged, and a ratatui backend turns each cell into pixels with
`alpheus-paint`, the fonts and primitives the bar uses, so there is one drawing and one font path. One
instance at a time: a `flock` in `$XDG_RUNTIME_DIR/alpheus` and a Unix socket beside it, so a second
start toggles the box or switches its tab; the lock alone tells a live socket from a stale one. The
box repaints in full, only when a turn changed a cell or the window needs it (a configure, a scale
change): damage tracking would add state for an 87 by 26 grid that costs one pass. The colour table
(ratatui colours and modifiers to the theme's RGB) lives with the surface (`colors.rs`), not in the
painting core, because only the surface knows ratatui. A tool that needs a terminal (the per-app
mixer, a unit's restart) opens in the launcher's terminal and the box hides meanwhile.

Date: 2026-11-28 · Source: tests `a_wide_symbol_spans_two_cells`, `a_stale_socket_without_the_lock_is_replaced`, `the_surface_turn_is_the_terminal_turn`, `center_surface_at_rest_wakes_at_most_once_per_turn` (`tests/center_memory.rs`); guardrail `the_terminal_binary_does_not_carry_the_surface`

### The control center is two programs: `alpheus` execs `alpheus-surface` when it has no TTY

Replaced by: "Deep tools run in one terminal window the daemon manages"

`alpheus` is the terminal version and links no Wayland; with no TTY it execs `alpheus-surface`
(installed next to it, same PID, so a bar's child or a service sees one process). Linking the surface
into one binary cost the terminal version +0.94 MB of PSS at start for code it never runs; the split
leaves +72 KB (layout). A terminal (a TTY on standard input and output, and a controlling terminal) always wins over
the environment, so a `WAYLAND_DISPLAY` inherited over SSH does not open a box; the controlling
terminal keeps a compositor started from a VT, whose bound children inherit the VT as stdio, from
running the terminal version invisibly there (owner-approved 2026-11-29).

Date: 2026-11-28 · Source: tests `the_terminal_binary_does_not_carry_the_surface`, `a_tty_runs_the_terminal_even_with_a_wayland_display`, `a_terminal_needs_a_tty_on_both_streams_and_a_controlling_terminal`; `docs/measurements.md`

### On the surface, Esc on Home closes the box; a held Esc never does

Replaced by: "Deep tools run in one terminal window the daemon manages"

The box has no terminal around it to close, so `Esc` at the root (Home, no overlay, no search) closes
it, as `q` does. A key repeat is passed to the `App` as a press but never closes: a held `Esc` that goes
back through the screens must not end on a close.

Date: 2026-11-28 · Source: tests `escape_closes_the_box_only_at_the_root`, `a_repeat_of_escape_never_closes_the_box`

### A tool's terminal opened from the surface survives the box; a hidden box waits without a timer

Replaced by: "Deep tools run in one terminal window the daemon manages"

A terminal opened for a tool is started free (no death signal, its own process group), released and never
signalled: closing the box by any way leaves it open, like a terminal opened by hand. While it runs the
box is hidden (window and buffers dropped), the loop has no timer, and the tab's refresh is held, so
waiting costs nothing; its end, a second start, a stop signal or a display trial's deadline wakes it.

Date: 2026-11-28 · Source: tests `closing_releases_the_running_terminal_without_a_signal`, `a_hidden_loop_has_no_timer_unless_a_trial_counts_down`, `a_hidden_app_does_not_refresh_its_tab`; headless `center_closing_the_box_leaves_the_tool_running`

### The surface's focus loss, the "Restarted" toast, a second tool and the frame colour are implementation choices

Replaced by: "Deep tools run in one terminal window the daemon manages"

Focus loss does not close the box; a unit action run through the terminal re-reads the tab without a
"Restarted" toast (the surface does not see `systemctl`'s status); a second tool request waits silently
while one runs; the box's frame takes the launcher's border colour. The owner confirmed the focus loss,
the missing toast and the frame colour at the trial (2026-11-29); the silent wait of a second tool is
still to be confirmed.

Date: 2026-11-28 (confirmed in part 2026-11-29) · Source: tests `a_unit_s_terminal_that_ends_refreshes_without_a_toast`, `a_second_tool_waits_for_the_first`
Status: awaiting confirmation at the trial for one part, the silent wait of a second tool; the rest is settled

### The microphone lights for a recording stream, never a meter or a filter

Replaced by: "Every stream that records the microphone lights it"

The microphone indicator lights for a link from an audio source to a `Stream/Input/Audio` where the
link is active or the stream runs. It is not lit for a stream that is a meter (`stream.monitor`, such as
pavucontrol's), one that reads a sink's monitor (`stream.capture.sink`, the visualizers), a member of
a `node.link-group` (filter chains, loopbacks and echo cancellation, which forward sound and do not
record) or a passive stream.

Date: 2026-10-16 · Source: tests `the_microphone_is_a_source_linked_to_a_recording_stream` and `meters_visualisers_filters_and_passive_streams_never_light_it`; headless `privacy_a_meter_never_lights_it`

Status: superseded
