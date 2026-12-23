# Inventory for `alpheus-shell`: the core (2026-12-23)

Scope: the loop and everything that enters or leaves it. No feature in detail (a feature appears only
where the core must treat it specially). Source of truth: `crates/alpheus-daemon` at main 2db909e0.
Paths are relative to `crates/alpheus-daemon/src` unless they start with `crates/` or `docs/`;
`decisions.md` means `docs/decisions.md`, cited by heading.

Marks: **REUSE** = already a pure part (path given); **REWRITE** = glue that belongs to the old `App`;
**ASK** = open question for the owner (collected in section 18).

Reading the "if forgotten" column: each is a failure a rewrite will not notice in a unit test; most
are noticed only by the headless suite, the memory suite, or the owner on a real session.

## 0. The five rules most likely to be lost

1. **A panic never reaches the bar.** Every call from the loop into an owner is guarded
   (`shell/guard.rs` `guarded`, the `*_guarded` wrappers, the `FEED_ORDER`/`BUS_ORDER` per-step
   guards, `reply_guarded`, `guarded_progress`); an owner's panic closes that owner's surface by its
   own fail path. The release profile must unwind (`the_release_profile_unwinds_so_guarded_can_catch`).
2. **Ownership of a surface is decided before any guard** (`wayland/surface_id.rs`): a panic inside an
   overlay must never make a bar's configure/scale/closed look "handled".
3. **A released `wl_keyboard` is retired and dropped after the dispatch**
   (`startup/mod.rs:main_loop` -> `popup.drain_retired()`; decisions "A released keyboard is
   retired..."). Dropping it inside calloop's dispatch re-borrows the sources and aborts the bar
   (crashes of 2026-10-06 and 2026-10-09).
4. **`closed` on a bar surface only marks the output; the restore happens after the whole batch**
   (`restore_pending`, `wayland/restore.rs`), bounded to one restore per output until a configure
   lands. Otherwise: a remove+place pair per hotplug, or an endless restore loop against a compositor
   that keeps closing.
5. **Nothing resident, nothing at rest.** Every timer, thread, fd, keyboard or surface is armed only
   while it has work, and the allowlist table of `nothing_resident_while_the_launcher_is_closed`
   (`tests/guardrails.rs:1115`) fails any new one without a reason. A rewrite that "just adds a tick"
   fails `at_rest_no_wakeups` (<= 4 wake-ups in 5 s, 0 on the sound and D-Bus threads).

Next in line: the signals are blocked before any thread (section 4); the panic hook is installed first
and never prints a message; logs carry fixed words only; the launcher keeps its keyboard after a close.

## 1. Process model and start order

`startup/mod.rs:225 run()`. The order is load-bearing; each line says why.

| # | Step | Rule / reason | Source | If forgotten | Mark |
|---|---|---|---|---|---|
| 1 | `log::install_panic_hook()` | First, before any thread: a panic anywhere logs thread and place, never the message (a message can quote a note, a query, a password). Backtrace only when `RUST_BACKTRACE` asks. | `log.rs:90`; `the_panic_hook_is_installed_before_anything_else` (`tests/guardrails.rs:4513`); `panic_hook.rs` | Private text in the journal. | REUSE `log.rs` |
| 2 | `limit_malloc_arenas()` | `M_ARENA_MAX=2` and `M_MMAP_THRESHOLD=128 KiB`, before any thread. Fixed threshold: blocks >= 128 KiB are mapped alone and unmapped on free (a 3.6 MB capture frame otherwise stays resident). `RAYON_NUM_THREADS=1` is set in `build_app`, also before threads (an `unsafe set_var`). | `startup/mod.rs:304`; decisions "Large blocks are always mapped on their own"; `at_rest_no_wakeups_after_a_screen_capture` | +1-5 MB PSS after captures; one arena per thread; one rayon thread per core. | REWRITE (same calls, same place) |
| 3 | `shutdown::block_signals()` (SIGTERM, SIGHUP, SIGINT) | Before any thread, so all inherit the mask; only the guard thread `sigwait`s. Failure = exit 1. | `alpheus-common/src/shutdown.rs`; `exec_self_unblocks_the_signals_first`, `stop_signals_blocked` (`startup/tests.rs`) | A signal kills a random thread / the default action runs; after `exec_self` the new image cannot be stopped (mask survives `execv`). | REUSE `alpheus-common::shutdown` |
| 4 | `lock::acquire($XDG_RUNTIME_DIR/alpheus-demon.lock)` | `flock(LOCK_EX\|LOCK_NB)`, 0600, pid written; "already running (pid N)" only on `EWOULDBLOCK`, any other error says its kind word. The kernel drops it at process end: nothing stale. Exit 1. | `lock.rs`; `only_one_daemon_at_a_time` (`tests/headless_session.rs:231`) | Two bars; a stale lock that blocks the next start; a permission error read as "already running". | REUSE `lock.rs` |
| 5 | Bind the launcher socket (`Server::bind`) right after the lock | The lock proves no other daemon owns it, so a leftover file is stale and is `remove_file`d. Real `$XDG_RUNTIME_DIR`, never a `/tmp` fallback (`paths::runtime_dir`). A failure is **not fatal**: logged, "the bar runs without a launcher". The `Rc<Server>` is owned by `run`; the loop holds a `Weak`. | `shell/socket/mod.rs:112`; `shell/socket/glue/mod.rs:30`; `launcher_socket.rs` (`a_stale_file_is_replaced`, `a_stale_socket_left_by_a_dead_listener_is_replaced`) | Cannot restart after a crash; or a bound socket that keeps the file alive after `run` returns, so the next start sees a live-looking path. | REUSE `shell/socket/mod.rs` |
| 6 | `load_settings()` | `bar.toml` (absent = defaults, silent; unreadable/invalid = defaults + one warning, kept apart for a bubble), `launcher.toml`'s `[wallpaper]`, the saved settings laid over `bar.toml` key by key, the theme resolved with **no portal** (mode auto starts dark). Warnings logged one line each; the theme line logged. | `startup/mod.rs:332`; `config/mod.rs:461` `BarConfig::load`; `features/settings/mod.rs`; `tests/config_errors.rs` | An invalid `bar.toml` kills the bar instead of falling back; the warning never shows on screen. | REWRITE the call site; REUSE `config/` and `settings/{file,overlay}` (pure) |
| 7 | `Plan::of(&config)` | Derived **once before the config moves into the bar**: seconds in the clock format, `Wanted` (sound, D-Bus domains, resources, tray, media, notifications, failed), sound scope, privacy, keyboard-wanted, camera roots, resources config. A module that is not shown costs no thread, child, timer or connection. | `startup/mod.rs:361`; `startup/wanted.rs`; `modules/mod.rs` `Needs`; `startup/tests.rs` (`only_the_sources_the_modules_need`) | A resident source nobody uses; the 15 MB budget fails. | REUSE `startup/wanted.rs` + `modules` (pure) |
| 8 | Executor: `NonBlocking(SystemExecutor::new(2 s))` | The one executor; `run` is refused (it would freeze every bar on every screen), logged with the REFUSED line. | `nonblocking.rs`; `the_only_system_executor_is_wrapped_in_non_blocking` | One blocking `run` on the loop freezes all screens. | REUSE `nonblocking.rs` |
| 9 | `build_app`: fonts, `Connection::connect_to_env`, `registry_queue_init`, `Bar::new`, `App::new` (binds), event loop, `WaylandSource` | Fonts first (no fonts = exit 1). No Wayland = exit 1, logged word. Bar's `module_colors` and `style` set from the theme **before the first paint**. `state.mail = Some(tx)` last. Clipboard line started and seat attached here. | `startup/mod.rs:391` | First paint in the wrong shape; a feature that needs `mail` or the loop handle at construction gets None. | REWRITE |
| 10 | `insert_core_sources` (mail channel, resources timer) and `clock.start` | A refused source = exit 1, logged. Clock is `Timer::immediate` then `next_tick`; resources timer only with the module. | `startup/mod.rs:477`, `458` | No clock; resources polls at rest. | REWRITE; REUSE `alpheus_common::local_time::clock::next_tick` |
| 11 | `start_modules` | Order: theme watch (one inotify fd), camera watch (only with `privacy`), `start_tray` (**first client of the one session bus**), `start_media`, failed units (`start_failed` or `failed_user_never`), DND load (only with notifications), `timer_load`, `start_notifications`, stale capture/voice file cleanup, mode-file path, `follow_portal_if_auto`, `publish_mode`, **`theme_changed()` last**. | `startup/mod.rs:540`; `the_startup_theme_is_resolved_again_after_the_watch_and_the_portal` (`tests/guardrails.rs:2343`) | The portal start sees no bus and gives up for the session; a colour file matugen wrote between the first read and the watch is never applied. | REWRITE |
| 12 | `start_sources` | Compositor thread always; sound thread if wanted (with the `SoundTap` shared with the quick panel); the D-Bus thread if any domain wanted, with the Wi-Fi / VPN / Bluetooth / units taps built only with the quick panel and their domain. A tap that fails to build logs one fixed line and the feature runs without it. | `startup/mod.rs:587` | Panel rows that never refresh; a thread at rest with the module off. | REWRITE |
| 13 | `wallpaper_at_start` | After loop and mail exist. Off = nothing read. | `startup/mod.rs` | Wallpaper decode thread has no mail to answer. | REWRITE (feature) |
| 14 | `watch_launcher_socket`, then `hooks_started()` | **A `started` hook may call `alpheus-launch`, so the socket is watched first.** | `hooks_start_after_the_launcher_socket_watch` (`tests/guardrails.rs:4133`) | The hook's first `alpheus-launch` gets "daemon absent" (exit 3). | REWRITE |
| 15 | `start_guard(signals, tx)` | The guard thread is started last and is the only thread that receives signals. Failure = exit 1. | `startup/mod.rs:649` | See section 4. | REWRITE; REUSE `shutdown::watch` |
| 16 | `main_loop` | Section 2. | | | REWRITE |

## 2. The loop (one pass)

`startup/mod.rs:690 main_loop`: `while !stop && !settings.restart`.

1. `event_loop.dispatch(timeout, state)`. `timeout = Some(0)` while an idle callback is queued
   (`bus.idle_queued()`), at most `MAX_IDLE_SPINS = 8` times in a row, else `None` (block). Reason:
   calloop runs only the idles queued before its `dispatch_idles`; a blocking dispatch would leave
   one queued by the last pass until the next event (`dispatch_timeout`; test
   `the_loop_does_not_block_while_an_idle_waits`). The bound keeps a self-requeuing callback from
   spinning. **If forgotten:** answers kept by the bus wait for an unrelated wake-up (seconds late),
   or the loop spins.
2. A dispatch `Err` ends the loop: `end_of_session` (EPIPE/ECONNRESET found by walking `source()`
   all the way down, because calloop nests errors) -> exit 0; anything else -> exit 1
   (`end_of_session_traverses_calloop_nesting`, `exit_code_dispatch_failure_returns_1`,
   `compositor_crash_is_an_end_of_session_exit_code_0`, headless). No reconnect, ever. **REUSE** the
   function (`end_of_session`, `exit_code`, `ending` are pure).
3. `after_dispatch`: one bar redraw if `dirty`, then flush the OSD pill if its row changed. Callbacks
   only raise `dirty`; **a callback never draws** (`startup/feed.rs`, trait `DeferredRedraw`; tests
   `a_burst_of_messages_redraws_only_once`, `the_osd_is_drawn_once_per_pass_with_or_without_a_bar_redraw`).
   **REUSE** `startup/feed.rs`.
4. `after_dispatch_windows`: the launcher's window list is fed once per pass if any
   `Msg::Compositor` arrived (`WindowsFeed`; `a_burst_of_compositor_messages_feeds_the_launcher_once`).
   niri sends bursts: feeding per message re-ranks and refilters every time.
5. Deferred draws, each under its guard: the launcher's draw that found both buffers busy (`redraw_due`),
   the notepad, the selector, the picker. **Before** the settle so a draw that panics has its fail
   path seen by this pass's keyboard request.
6. `notify_pass()` (first), `host::settle(state, route_answers)`, `notify_pass()` (second). Two,
   because what the settle changes (a panel it opened, a bubble it acted on) must sync in this pass,
   not the next event's (`startup/bus/mod.rs:190`; decisions "One door for a notice, one sync per
   pass").
7. `popup.drain_retired()` (section 9), then `restore_pending(qh)` (section 7), always last, "after
   the whole batch".

`Mail` (`startup/mod.rs:87`): `Bar(Msg)`, `Catalog`, `Entries`, `Files`, `Preview`, `ToolState`,
`ToolStatesDone`, `ToolChoices`, `Shield`, `Capture`, `Wallpaper`, `Stop`. The channel is a calloop
`channel`; `Event::Closed` also stops the loop. Rules of any queue (`ARCHITECTURE.md`, end of "The
host"): collapse repeats; a gone target is a no-op; never drop silently; FIFO, an answer joins the
tail. A scan's `Catalog` is adopted when `generation` matches **or** the open launcher has no catalog
yet (a reopen racing a running scan; `catalog_is_current`, `features/launcher/host/mod.rs:~245`).
Senders treat `send(..).is_err()` as "the bar stopped" and end their thread (`tx.send(..).is_ok()`
closures in `start_sources`). **Mark:** the channel and the loop order are REWRITE; the per-variant
adoption rules belong to the features (out of scope here).

## 3. Timers, idles, fds at rest

| Source | Armed when | Period | Source |
|---|---|---|---|
| Clock | start, always | to the next minute (+ 20 ms margin), or second if a format has `%S`; re-armed in place if a settings change flips the period, new source first so a refusing loop keeps the old clock | `clock_source` (`startup/mod.rs:458`), `features/settings/clock_tick.rs` (REUSE), `next_tick` (`alpheus-common/src/local_time/clock/mod.rs:183`) |
| Resources | only with the module | `interval` s; reader rebuilt on this same timer after a settings change, never a second timer | `startup/mod.rs:511` |
| ~24 `DeadlineTimer`s | one per feature that needs a time, **one calloop timer at the earliest deadline while there is one, none otherwise** | - | `alpheus-surface/src/deadline.rs` (REUSE) |
| Session-bus deadline | only while a call is pending (2 s each at most) | - | `startup/bus/mod.rs:292,313` |
| Socket request deadline | per connection, removed once read | 2 s | `shell/socket/glue/mod.rs:~280` |
| Socket listener resume | only after an `accept()` error | 1 s | `resume_listener_later` |
| Idle callbacks | the bus queues them for deferred answers (`deferred_queued`, `ready_queued` claimed once each: `claim`) | - | `startup/bus/mod.rs:313,395` |
| fds | Wayland, mail channel, listener, one per connection being read, theme/shield inotify, camera inotify (privacy), session bus (level-triggered, removes itself when the connection is gone), a child's pidfd | - | `nothing_resident_while_the_launcher_is_closed` table |

The clock rides a clock-skew fix: a `Msg::Compositor` or `Msg::Resources` also applies `Msg::Clock(now)`
(`dispatch_msg`, `startup/feed.rs:19`), because the monotonic timer stops during suspend and can lag a
minute; a wake-up that exists anyway fixes it. **If forgotten:** a stale clock after resume. Timed DND
and the focus timer are re-checked on the clock tick by the wall clock for the same reason
(`clock_source` body; `the_clock_rechecks_a_timed_dnd`, `the_dnd_tick_fires_before_checking`,
`tests/guardrails.rs:2358-2369`). Mark: REWRITE; the contract is the `at_rest_no_wakeups*` suite.

## 4. Signals, stop and the guard thread

| Rule | Detail | Source |
|---|---|---|
| Signals blocked everywhere, read on one thread | The guard thread `sigwait`s; no handler in any other thread, so a stop is one path. | `shutdown.rs`; `start_guard` (`startup/mod.rs:649`) |
| Stop = flag + mail + watchdog | Guard: `STOP=true`, `Mail::Stop`, then `shutdown::watch(STOP, FINISHED, grace, 20 ms, exit(128+sig))`. The loop sets `FINISHED` at the very end of `shut_down`. The 20 ms step in the watchdog thread is the only polling in the daemon and it exists only after a signal. | `startup/stop.rs:26`, `alpheus-common/src/shutdown.rs` `watch` |
| Grace | 1 s; **3 s while a recording runs** (`GRACE + record::STOP_LIMIT`): the recorder gets SIGINT and up to 2 s to finish its file. `record::LIVE` is read when the signal arrives. | `shutdown_grace`; `the_shutdown_grace_covers_the_recorders_stop_while_recording` |
| Exit codes | 0 clean stop or end of session; 1 cannot start (already running, no Wayland, no fonts, signals, loop refused a source, guard thread) or dispatch failure; 128+sig when the watchdog forces. | `docs/cli.md` "Signals", "Exit code"; `ending` |
| Restart is not a stop | `settings.restart` ends the loop; `ending` gives `Restart` only if no dispatch failure and no stop/session end was asked meanwhile ("a stop asked while a restart was pending wins"). `main` calls `exec_self` **after** `run` returned, so lock, socket and Wayland connection are closed and `shut_down` ran: `execv("/proc/self/exe", argv)` keeps the **same pid** (a unit or compositor `exec` sees nothing end), unblocks the stop signals first, fails to code 1. | `startup/stop.rs:81`, `main.rs`; decisions "A change that starts or stops a source restarts the daemon", `a_restart_applies_the_saved_modules_once_with_the_same_pid` (headless) |

**If forgotten:** SIGTERM while recording truncates the file; restart without unblocking leaves the new
image unstoppable; a restart racing a stop restarts a daemon the user just told to die.
Mark: REUSE `alpheus-common::shutdown`, `startup/stop.rs` (pure functions); the thread and flag
wiring REWRITE.

## 5. Shutdown order

`startup/stop.rs:26 shut_down`. All guarded (a bug must not turn a clean stop into a crash):

1. Close the launcher (`CloseReason::Close`): a waiting script gets `Cancelled` (exit 1), not a cut connection.
2. Close the notepad (saves what was typed, even after a failed autosave: `shutting_down_closes_and_saves_the_pad`, `notes_sigterm_saves_an_edit_younger_than_the_autosave`).
3. Cancel the selector and the picker (nothing is copied).
4. `capture_shutdown`: close a tool, SIGINT a recording (<= 2 s), post its notice - **before the executor kills its commands and before the app goes** (`the_shutdown_ends_the_recording_before_anything_goes`).
5. Displays: a trial left open is restored before the flush (`the_displays_are_restored_before_the_app_is_dropped`).
6. `exec.stop_running()`: kills every registered child with its group and refuses new ones (the `pw-dump` stream, a source's capture, a waiting Shield action). The sound source may log one `sound source down` just before `shutdown`: accepted.
7. Wipe the clipboard history (pins too: `the_clipboard_shutdown_wipes_pins_too`).
8. `drop(state)` (surfaces destroyed), then `drop(launcher_server)` (**the socket file goes now**, not with the loop, whose sources can keep each other alive through `LoopHandle` clones), `conn.flush()`, `FINISHED=true`, log `shutdown`.

`Core`'s field order is the drop order (handle, loop, qh, conn, tx, app last). Children die with the
daemon by `PR_SET_PDEATHSIG` + own process group even on SIGKILL
(`pw_dump_dies_with_the_daemon`, `pw_dump_ends_with_a_clean_shutdown`; `alpheus-common/src/exec/system.rs`).
**If forgotten:** a recording lost, a stale socket, a leaked `pw-dump`, a left-over gamma ramp or
output trial, an unwiped clipboard history. Mark: REWRITE the sequence; the contracts above are the spec.

## 6. Configuration: load, reload, saved settings

| Item | Rule | Source |
|---|---|---|
| `bar.toml` | **Read once at start. Never watched, never re-read.** Applying a change = "Reload the bar" (Tools menu; with `[tools] reload` unset the daemon restarts itself in place, same pid) or a daemon restart. | `docs/cli.md` "Configuration"; decisions "Reload the bar restarts the daemon in place..." |
| Invalid / unreadable | Whole file falls back to defaults, one warning (`bar.toml invalid: <parser message>`, `bar.toml unreadable: <kind word>`), also said on screen once (`features/config_errors`). Unknown keys are errors (`RETIRED_KEYS`: a removed key warns for one release, then is refused). Duplicate modules, `height` not in 12..=64, empty clock format or workspace command are errors. | `config/mod.rs:461-500`; decisions "A removed key warns for one release..."; `tests/config_errors.rs` |
| `theme.toml`, `colors*.toml` | **Live**: one inotify instance on the config dir (no thread, no timer), re-resolved once per dispatch (drain every record first), repaint only if roles changed or shape moved; if the dir does not exist its parent is watched; symlinked config dir noted in one line; inotify unavailable = read at start only. The Shield flag is a second watch descriptor in the **same** instance. | `watch/mod.rs`; `the_theme_and_camera_watches_only_read` |
| Theme resolution | One resolver (`resolve_dir`) shared with the TUI, the lock and the cards; precedence saved > file > default; a bad input falls back one line at a time and a reload **keeps the previous colours**. The theme is resolved again last at start. | `alpheus-common` `theme::settings`; decisions "A bad theme input falls back one line at a time...", "Appearance writes theme.toml when it can" |
| `launcher.toml` | Read at **each open**, with saved launcher values over it (not watched). | `features/launcher/host/mod.rs` `read_config` |
| Saved settings | `$XDG_STATE_HOME/alpheus/settings.toml`, written only by the daemon through `state_file`; read once at start; keys outside `settings::keys::KEYS` are ignored and named; a value that no longer passes is dropped alone, logged once by key name, stays in the file; `base` (the config bar.toml gave) is held so a Reset has a source. `Applied::{Now, AtNextStart, Restart(why)}`. | `features/settings/mod.rs`; decisions "Saved settings live in the state directory...", "A bad saved value is dropped alone" |
| Portal / mode | mode auto starts **dark** until the portal answers; the portal rides the one session bus, never a second connection, never retried. | `start_modules`; `appearance/mod.rs` |
| Mode file | `$XDG_RUNTIME_DIR/alpheus/mode` for the TUI; written at start (dark) and rewritten when known. | `start_modules` |

**If forgotten:** a hot-reload that re-reads `bar.toml` fights the saved-settings overlay and the
`Plan` (sources are chosen once); skipping the "keep the previous colours" rule blanks the bar on a
half-written matugen file. Mark: REUSE `config/`, `features/settings/{file,overlay,class,clock_tick}`,
`watch::{scan,fresh,shape_change,reload_settings}`; the wiring REWRITE. **ASK Q1** (hot reload).

## 7. Wayland: registry and globals

`wayland/mod.rs:406 Bindings::bind`, `bind_core`.

| Global | Rule | If forgotten |
|---|---|---|
| `wl_compositor`, `zwlr_layer_shell_v1`, `wl_shm` (+ first 64 KiB `SlotPool`) | Required; each failure names its missing global in the log; exit 1. | Silent bar-less run. |
| `wp_viewporter` | Optional (`bind_one 1..=1`): without it the launcher has no click-outside scrim (logged at open). | Launcher unusable without it, or crash. |
| `xdg_wm_base` (`XdgShell`) | Optional: without it no popup (menus, tooltips, calendar); the bar is unaffected, one line "popups unavailable". | Bar fails to start on a compositor without xdg-shell. |
| screencopy | Bound as a global only; nothing allocated until a capture. | Resident buffers. |
| `zwlr_output_manager_v1` | **Bound only with the `displays` module.** (`the_manager_is_bound_only_when_enabled` family; `outputs_protocol_only_in_wlr_rs`) | A protocol the config did not ask for. |
| data-control (`ext_` then `zwlr_` v2), gamma control | Bound only when wanted (`Wants::of(config)`, `[auto]` night light), through `Binder` (`wayland/binder.rs`), which serves **both** the start's `GlobalList` and the later `RegistryState` so a feature switched on at run time binds identically. | A live setting that works only at start. |
| `wl_output`, `wl_seat` | `OutputState`, `SeatState` via sctk `registry_handlers![OutputState, SeatState]`; late globals (hotplug) arrive through the registry handler. | No hotplug. |
| `wl_data_device_manager` | `ok()`, for the notepad's paste. | |
| Hyprland detection | Asked of the **compositor on the other end** (`hyprland_*` globals in the registry), never the environment: an inherited `HYPRLAND_INSTANCE_SIGNATURE` would mistake sway for Hyprland. Decides `bar_exclusive_during_grab` (section 10). | A nested sway under Hyprland breaks menu input. |

Protocol-name confinement is enforced by text guardrails: `outputs_protocol_only_in_wlr_rs`,
`screencopy_only_in_screencopy_rs`, `data_control_only_in_control_rs`, `output_power_management_never_appears`,
and `dpms` is a forbidden word (`the_daemon_only_reads_from_the_compositor`). Mark: REWRITE `Bindings`;
REUSE `wayland/binder.rs` shape; keep the guardrails.

## 8. Wayland: outputs, hotplug, scale, transform, bar surfaces

| Event | What the daemon does | Rules and edge cases | Source | If forgotten |
|---|---|---|---|---|
| `new_output` | Tells auto (gamma), the launcher (a scrim, if open), the notepad, the wallpaper; then `place` the bar. | An output whose name/size is unknown yet is placed with an empty name and as "wide"; `update_output` fixes it later. | `wayland/outputs.rs:16`, `wayland/surfaces.rs:28` | Hot-plugged screen without a scrim: click outside the launcher does nothing there. |
| `place` | `Layer::Top`, namespace `alpheus-bar`, anchor TOP\|LEFT\|RIGHT, placement from the style (`Placement::for_output`: margin, size, exclusive zone, input region), `KeyboardInteractivity::None`, commit; log `bar placed on <connector>` (connector name only, never make/model). Surface keeps `configured=false`, `width=0` until configure. | The input region is the bar only under floating, the whole surface otherwise. | `wayland/placing.rs:15`, `placement.rs` | Clicks on the shadow area; keyboard stolen. |
| `update_output` | If the placement for the new size differs (`tab` reads logical width: no inset on a narrow output) re-place first so the draw below never paints at the old size; if the **name** changed, store it, drop `last`, redraw, re-hover. | The name arrives or changes after the fact: **never look a bar up by name**, always by surface identity (`position_by`; `popup_close_and_output_gone_find_their_parent_by_identity_never_by_name`, `hover_fire_finds_its_bar_by_surface_identity_never_by_name`). | `outputs.rs:32` | Workspaces of the wrong screen; a popup closed by the wrong bar. |
| `output_destroyed` | Order: auto, launcher (`output_gone` -> close `OutputGone`), notepad, selector/picker (`Lost::OutputGone`), wallpaper, bubbles, OSD, voice pill, then remove the bar, then forget it in `awaiting_configure` and `pending_restore` ("bounded memory: no output forgotten per session"). | A bubble/OSD on a vanished output moves elsewhere (`an_unplugged_output_holding_the_bubbles_brings_them_back_elsewhere`, `osd_the_pills_own_output_going_away_drops_it`). | `outputs.rs:44` | Dangling surfaces; unbounded vectors across plug cycles. |
| `remove(i)` | A popup hanging from the bar goes **first** (its parent must outlive it); drop the surface; log `bar removed from`; **shrink the pool** if clearly oversized (a 4K screen's peak must not stay: `target_pool`, `shrink_pool_if_needed`); if the tray's frame request was on this bar, re-ask on another; if the keyboard focus was on it, `forget_focus` + deferred release. | Not by `is_alive`: `closed` still holds the layer surface until it returns. | `wayland/surfaces.rs:61`; `a_bar_removed_while_escape_is_down_releases_the_keyboard` (headless) | Protocol error "popup parent destroyed"; stuck `Exclusive` bar; PSS never returns after unplug. |
| Layer `closed` (bar) | `remove(i)`; **mark** `pending_restore` iff the output is still known and not already pending/awaiting configure (`should_restore_once`). `restore_pending` runs after the batch: `pending_restores` keeps only outputs still known then; each goes to `awaiting_configure` and is `place`d. | Compositors close the surface without destroying the output (restore expected) or both in the same batch, `closed` first (restore would be torn down at once). A looping compositor must not make a restore loop. | `wayland/layer.rs:77`, `wayland/restore.rs`, `wayland/mod.rs:568`; tests `should_restore_once_bounds_repeated_closures`, `pending_restores_*` | See rule 4 of section 0. |
| Layer `configure` (bar) | `apply_configure(size)` -> first configure of this surface lifts `awaiting_configure`; `draw(i)`; `hover_module_moved()`; **`tray_sync()`** (frame requests that came before any bar had a buffer). | `still_placing`: after a re-placement the bar holds its paint until the compositor answers; **only the first configure after a placement can keep the hold, and only if its height equals the previous placement's** (`placed_from`); the second always ends it, so a compositor that refuses the resize cannot freeze the bar. A placement of the same surface height holds nothing. | `wayland/surfaces.rs:11`, `wayland/placing.rs`, `wayland/mod.rs:105-125`; decisions "A restyle that moves the bar waits for the compositor's configure" | Bar painted at the old size under the new margin; or a bar frozen forever. |
| `draw(i)` | Skipped unless configured, width != 0, not placing. Grid computed for the surface's column count; **skipped if the grid equals the last drawn** (`s.last`); buffer chosen by `plan_buffer` (reuse the free one, grow, or wait if both busy; resize on size change); paint; opaque region sent only when it changed (a failing region is logged once per outage: `first_failure`, and the claim is cleared so it retries); `set_buffer_scale`, damage, attach, commit. | A failed buffer attach keeps `last` unset so the next pass retries. | `wayland/surfaces.rs:108`, `wayland/buffers.rs`, `wayland/tests.rs` | A repaint per event on an idle bar; compositor blends what is opaque. |
| Scale | **Integer** `scale_factor` from `wl_output` info (initial) and `scale_factor_changed` (per surface, routed by `SurfaceId`): bar sets `scale`, drops `last`, redraws, re-hovers; every other surface kind has its own arm. Buffers allocated at `width*scale`. | **`transform_changed` is a no-op**: transform is ignored. No `wp_fractional_scale` is bound. | `wayland/layer.rs:12-72` | **ASK Q4.** |
| Pool | One shared `SlotPool` for the bars (64 KiB at start), grown on demand, **recreated smaller when clearly oversized**; every surface's cached buffers are cleared on recreation (a buffer matches its pool by identity). | | `shrink_pool_if_needed` | PSS after an unplug. |

Surface lookup (section 15) precedes all of this. The bars' own structure (`Surface`: output, name, layer,
width, scale, configured, placement, placing, placed_from, answered, last, buffers, opaque,
opaque_failing) is REWRITE; the pure decisions (`should_restore*`, `pending_restores`, `still_placing`,
`placed_from`, `drawable`, `plan_buffer`, `target_pool`, `buffer_size`, `position_by`) are REUSE in
`wayland/restore.rs`, `wayland/mod.rs`, `wayland/buffers.rs`.

## 9. Wayland: seat, keyboard, pointer

### Seat (`wayland/seat.rs`)

- `self.seat` = the **first** seat announced; only that seat is "ours" (`tracks_seat`): a keyboard or
  pointer on a second seat is ignored, and another seat losing its keyboard must not forget ours.
- `new_capability(Pointer)` creates the pointer once, with the theme cursor on its own surface
  (`get_pointer_with_theme`); failure = one line, no pointer. `remove_capability(Pointer)` drops it.
- `new_capability(Keyboard)` on our seat: the notepad attaches its data device, then `keyboard_acquire`
  (binds only if something wants it: **at rest nothing is bound**; a keyboard appearing while the
  launcher or a grabbing popup is open - a virtual keyboard, a USB one - is bound now).
- `remove_capability(Keyboard)` and `remove_seat` -> `popup.lose_keyboard()`: the object goes **now,
  whoever wants it**, with its modifiers (a Ctrl held then must not stick to the next keyboard); logged
  `keyboard lost`, never `released` (`a_keyboard_the_seat_removes_is_logged_lost_not_released`).
  `remove_seat` also detaches the clipboard seat.
- Known SCTK gap: a key repeating when the keyboard is lost with no `leave` first keeps repeating until
  its surface dies (decisions "A released keyboard is retired...", second paragraph).
- Mark: REWRITE; REUSE `tracks_seat`, `Keyboard`'s decision functions (below).

### Keyboard (`shell/popup/keyboard.rs`, `held.rs`; decisions "The launcher keeps its keyboard after a close")

| Rule | Detail | Source / test | If forgotten |
|---|---|---|---|
| Who wants it | An overlay is shown (launcher, notepad, selector, picker) or a **grabbing** popup is shown. Derived once per pass by the host (`Facts::wants_keyboard`), not commanded by features. | `shell/host/facts.rs`, `step.rs` `keyboard_step` | Keyboard bound at rest (116+ KB, Compose table) or unbound while typing. |
| Bound with repeat on the loop | `keyboard_with_repeat(seats, qh, seat, loop_handle, callback)`; the callback sets `repeat=true` around `key_event` (the quick panel lets only arrows repeat; the power menu only moves); a repeat is told from a press at one place. | `the_keyboards_own_repeat_is_told_from_a_press`; `held_key_repeats_only_to_move...` decisions | A held Enter confirms a reboot. |
| Launcher keeps its keyboard after a close | `Wanted::{No, LauncherOnly, Other}`; transition `LauncherOnly -> No` emits **no** release (the Compose table is parsed once per session, ~116 KB, 3 ms CPU per open saved: owner chose CPU over RAM 2026-12-03). A popup's close, a capture, the notepad, a launcher panic and a keymap change while closed still release it. A dead key left half typed (`composing`) drops the kept keyboard at the next open (SCTK never resets compose). A daemon whose launcher never opens binds nothing. | `shell/host/wanted.rs`; `a_keymap_change_releases_the_kept_launcher_keyboard`, `at_rest_no_wakeups_with_the_launcher_keyboard_kept` (`tests/memory/small_features.rs`), `a_dead_key_left_pending_does_not_reach_the_next_open` | Super+X reopen goes over the 5 ms spike line (`cpu/tools.rs`); or the Compose table is re-parsed at every open. **ASK Q6 (confirm still wanted).** |
| `update_keymap` -> `keyboard_release()` | wlroots sends the keymap to every bound keyboard when the seat's active one changes and SCTK recompiles it: a kept keyboard is dropped here, after that one compile; no-op while wanted (the first keymap arrives at bind). | `keyboard.rs:284` | A recompile at every layout change. |
| Release decision | `release_decision(wanted, keys_down, focus_alive)`: wanted -> `Keep`; a key is down **and the focus surface is alive** -> `Defer` (until key-up or `leave`); else `Now`. A dead focus (the launcher's box, a Hyprland popup) already stops SCTK's repeat and may never deliver the key-up, so release at once. Under a grab on sway/niri the focus is the bar's own live layer surface, which would repeat forever. | `shell/popup/held.rs:74` (REUSE) | Phantom repeat of the key that closed a popup. |
| `enter` / `leave` | `enter` records the held keys (their release must not look like another key's) and the focus; `leave` clears keys and focus, then routes by `surface_id`: launcher -> close `FocusLost`; notepad -> close `FocusLost`; selector/picker -> `Lost::FocusLeft`; bars, popup, small surfaces: **close nothing**. Then the deferred release runs. | `keyboard.rs:235` | Launcher open forever after alt-tab; or a popup closing on every focus flicker. |
| Release / retire | A released `wl_keyboard` (v>=3: `release()`) is held in `retired` and dropped by `drain_retired()` after the dispatch. Before v3 the backend keeps it. | rule 3 of section 0; `retired.rs` tests prove hazard and drain with a real loop | Abort of the whole bar. |
| Key routing | `key_event`: selector first, picker second, then `key_to(launcher_open, notes_open, popup_grabbing)`; the selector/picker are never open with another overlay (they close them as they open). Entry points never call the launcher except through `key_event` and the guarded wrappers. | `keyboard_entry_points_go_through_key_event_and_bind_no_launcher_call`, `seat_and_keyboard_handlers_guard_their_launcher_calls` | A panic in a key handler kills the bar. |
| Interactivity during a grab | Bar's layer surface goes `Exclusive` while a grabbing popup is open **except on Hyprland** (section 10); a verb-opened quick panel (`Input::Keys`, no grab) makes it `Exclusive` on every compositor and restores it on close. The popup remembers the parent surface by identity to reset it. | `shell/popup/mod.rs:182`; decisions "A verb-opened quick panel takes the keyboard without a grab" | Keys never reach a popup on sway; on Hyprland < 0.56.2 every click inside a menu closes it. |

### Pointer (`wayland/pointer.rs`, `bar_pointer.rs`)

- `pointer_frame` loops over the events; each is routed by `surface_id` (decided outside any guard) to an
  exhaustive `match`: launcher, notepad, selector/picker (also set the crosshair cursor), wallpaper
  (**no input region: ignored**), voice, bubbles, OSD (**empty input region: an event there is a bug,
  logged `osd: a pointer event reached the pill`**), popup, else the bar.
- Bar: `Enter` sets the default cursor and starts a hover; `Motion` -> hover; `Leave` stops both wheel
  accumulators and cancels the hover; `Press`, `Axis`.
- `bar_press` order: remember `(serial, time, position)` in `last_press` (xdg grabs need the press
  serial; a menu's dbusmenu `Event` uses the click's own time); cancel the hover; **a click on the bar is
  a click outside the launcher and the notepad: close both** (reason `ClickOutside`), remembering
  whether the launcher was open so the same press does not reopen it through the launcher button; clear
  `menu.last_icon` on a press that hits no icon (a late failed `Activate` must not open a menu for an
  earlier press); compute `only_closes` (a menu's own icon: the opening button or any right click only
  closes, `closes_own_menu`, `closed_recently`) and `popup_only_closes` (`done` raced the press: a press
  right after the compositor dismissed the popup only closes, never reopens); if a popup is open and
  the press is not on its own module's second click, close it (`OutsideClick`); end a pending menu ask;
  clear `recently_closed` **after** the close; then the tray gesture, else `click`.
- Tests: `a_press_right_after_a_race_closed_popup_only_closes_too`,
  `a_press_on_a_module_right_after_its_popup_was_done_does_not_reopen_it`,
  `a_launcher_button_click_toggles_unless_this_press_just_closed_it`,
  `closes_only_with_the_opening_button_or_a_right_click` (`wayland/tests.rs`).
- Wheel: one accumulator for the bar, one horizontal (tray only), one **per popup, reset at every open**
  (a half-scrolled notch must not carry across). Touchpad end-of-gesture flushes.
- Click -> command: only through `click`, on an allowlist (`every_click_on_a_full_bar_stays_on_the_allowlist`,
  `every_click_only_runs_the_workspace_command`; `actions/mod.rs`). A user binding replaces a module's
  default for that button only (`every_user_binding_runs_as_written`).
- Bar events are **band-relative** (`bar_pointer`): the floating style's shadow rows are not the bar.
- Mark: REWRITE the handler; REUSE `actions/` (click to command), `closes_own_menu`, `closed_recently`
  if they stay pure.

## 10. The popup host, overlays, the surface lookup

Already pure and tested: **REUSE `shell/host/`** (`Host`, `Facts`, `Step`, `Wanted`, `refusal`, `ask`;
Wayland-free; 749 lines of tests). The applier (`shell/popup/applier.rs`, `shell/host/apply.rs`) and
`Popups` are the Wayland side: REWRITE, to the host's contract.

The contract (`docs/ARCHITECTURE.md` "The host", invariants I2-I6, I10, I11):
- Asks, not commands: `ask_open`, `ask_close`, `repaint`; applied by the refresh that ends the same pass;
  answered `Opened` or `Refused` **with the body back** exactly once; a second open ask in a pass
  supersedes the first (answered `Refused`).
- Steps in this order: **Prepare (every fallible part, nothing torn down) -> Close (owner's flush with
  state, drop, owner's `closed`) -> Open -> Keyboard -> Paint**. A refused prepare closes nothing. The
  one failure left after the close is the compositor's popup request: refused, old popup gone.
- Exclusion: at most one overlay; a grabbing popup never with an overlay (it closes the launcher/notepad
  as a "click outside", the capture overlays as `Replaced`); a **tooltip is refused, and closes nothing,
  while the launcher or notepad is open**; an overlay closes any popup and every other overlay; a
  non-grabbing popup only replaces a popup.
- Bounded: `MAX_STEPS = 8`; at the bound, release builds log a fixed word, refuse the ask, drop what
  `prepare` made, then run closes and releases only, so a grab is never left behind.
- The host rests: `settle` returns at once unless something asked/closed/repainted/changed what is
  shown/left the keyboard out of step (`Host::touch`); a ratchet reads the touch sites.
- Facts are **read from the owners each step**, never stored (no second copy of "what is shown").
- Every owner call from the refresh is guarded; a panic closes that feature's surface by its fail path
  (`launcher_fail` takes the launcher, **then** releases the keyboard, then returns early:
  `launcher_fail_takes_the_launcher_then_releases_the_keyboard_then_returns_early`).
- An overlay makes its pool **before** it closes anything (`an_overlay_makes_its_pool_before_it_closes_anything`):
  an allocation failure must leave what was shown. Scrims are created **before** the box so it stacks
  above them (`scrims_are_created_before_the_box_so_it_stacks_above_them`).
- A popup close is flush -> drop -> closed (`a_popup_close_is_flush_then_drop_then_closed`); a failed
  close still tells the owner `closed` (`a_failed_close_still_tells_the_owner_closed`); a closing
  tooltip resets its owner (`popup_close_resets_tooltip_owner_for_a_closed_tooltip`).
- Popups are `xdg_popup`s on the **bar's layer surface** (`get_popup` before the first commit),
  positioned by an `xdg_positioner`, painted into a pool of their own dropped whole on close (a `SlotPool`
  never shrinks). `done` from the compositor -> `popup_close(Dismissed)` if it is ours. A popup is never a
  layer surface (the layer arms return). The tooltip: neither grab nor keyboard, asked last in a pass and
  withdrawn with its pointer (`a_tooltip_asks_last_and_is_withdrawn_with_its_pointer`).
- Verb debounce: a second popup/Toggle verb within **250 ms** of the open that created it is ignored but
  answered `Done`: some compositors re-fire a press bind (Hyprland) on release (`shell/debounce.rs`
  `TOGGLE_DEBOUNCE`; REUSE; `a_toggle_within_the_debounce_window_is_ignored_but_still_acked`).
- Overlay layers: the launcher, notepad scrims etc. are layer surfaces; **the OSD and the bubbles are on
  the Overlay layer** (above a fullscreen window) with an empty input region for the OSD
  (`the_osd_and_the_bubbles_are_created_on_the_overlay_layer`). The bar is `Top`.

The surface lookup (`wayland/surface_id.rs`; I7): `surface_id(&WlSurface) -> Option<SurfaceId>`, asking
each owner's `owns*` in the order `ASKED` (launcher, notes, select, pick, wallpaper, voice, bubbles, osd,
popup), the bars last (the only scan, `bar_index`). No stored registry. Handlers for scale, `closed`,
`configure`, pointer and keyboard `leave` translate first, then one exhaustive `match`, so a new kind of
surface that forgets a handler fails to compile. **REUSE** `identify`/`ASKED`/`SurfaceId` shape;
`surface_id_agrees_with_owns`, `every_surface_id_has_an_arm`. `wayland/outputs.rs` and `seat.rs` are not
surface callbacks and have no chain.

## 11. The session bus: owner, `BUS_ORDER`, `FEED_ORDER`

`SessionConn` (`session_bus/conn.rs`) is the **one** session connection, whether or not the tray is on.
Opened once, by the first client that needs it (`open_bus`, `bus.tried = true` whatever happens),
**never reconnected** (decisions "A closed session bus is never reconnected": a retry loop would wake
the bar at rest). No thread: dbus-rs non-blocking, its fd level-triggered on the loop, the source
removes itself when the connection is gone. Clients: tray (its host and watcher), media, notifications,
portal, failed units (`follows_portal`, `media()`, `notifications()`, `failed()`). Startup order of
clients is part of the contract (section 1, step 11). When the bus closes, each client that had it logs
**one** fixed line (the portal says nothing when the tray had it) and the connection is dropped.

`BUS_ORDER` (`startup/bus/order.rs`, REUSE; test `bus_order_is_the_documented_order`): Closed, Portal,
Media, Notifications, UserUnits, Bubbles, TrayIcons, MenuGone, MenuClosed, MenuOpen, MenuChanged,
MediaPopup, Panel, Sync. Recorded reasons: Closed first (every later step sees the dropped connection);
Bubbles after Notifications; **MenuClosed before MenuOpen** (a close and an open can arrive in one batch
and an open handled first would let the old request's close end the new one). Others "as found, reason
not recorded". Each step runs only if `BusStep::wanted(out, menu_open)` and under its own guard
(`a_panicking_step_skips_only_itself`). `Sync` last arms the deadline timer and queues the idle callbacks
for answers the connection kept.

`FEED_ORDER` (`startup/route/mod.rs:54`, REUSE; `feed_order_is_the_documented_order`): Quick, Osd, Hooks,
Privacy, Battery, Auto, Portal, Compositor, Bar, Failed. Recorded reasons: **Quick first** (takes a sound
message's sink list and a Wi-Fi/Bluetooth/VPN state so the bar never keeps them); **Osd before the bar
keeps the message** (its triggers compare with the previous one); **Hooks before Privacy** (a source
going down must be known when the indicators it clears reach `hooks_capture`); Privacy after Hooks; Bar
after all feeders; **Failed after Bar** (settles the system count once the bar applied `Msg::Units`). The
quick panel is refreshed at the end only if Quick took something. Each feeder is guarded
(`a_panicking_feeder_skips_only_itself`).

`NotifyService` (`features/notify/service/`) is the one door for a notice: holds no connection and no
`App`; `post`/`act` take the `SessionConn`; sets `changed`; `notify_pass` runs twice per loop pass and
syncs bubbles and panel once from what was marked (`take_changed` is read **last** so a panic while
routing keeps the change). Queues behind another notification server and never replaces it.

If forgotten: a second connection (a thread/fd at rest), a reconnect storm, an OSD that compares with
the wrong previous value, hooks that fire for the state a source going down cleared, a tray menu that
closes the new request. Mark: REUSE the two order constants and the pure `BusOutput`/`BusStep`/`Feeder`
types; REWRITE `BusApp`/`bus_output` glue. **ASK Q7** (two owners today: `router.rs` and `link.rs` per
the 2026-12-21 map; the target text says one, check it is one in the new crate).

## 12. The socket and its verbs

Server (`shell/socket/mod.rs`, REUSE; pure of calloop). `$XDG_RUNTIME_DIR/alpheus-launcher.sock`
(`launcher_ipc::SOCKET_NAME`), magic `alpheus-launcher/1`.

| Rule | Value | Source / test |
|---|---|---|
| Owner only | mode 0600, `SO_PEERCRED` uid must equal ours (not even root); mismatched or unreadable peer = logged, not accepted, listener stays level-triggered. | `peer_allowed`; `only_the_same_uid_is_allowed` |
| Bind | `remove_file` stale path, bind, chmod 0600, nonblocking; Drop unlinks. The `$XDG_RUNTIME_DIR` (0700) is what makes the bind-to-chmod window harmless. | `Server::bind`; `bind_makes_an_owner_only_socket_removed_on_drop` |
| Limits | `MAX_HEADER` 256, `MAX_PROMPT` 1024, `MAX_DMENU_BYTES` 4 MiB, `MAX_LINES` 100 000, `MAX_ERROR` 512; shield body 16 KiB, feature body 8 KiB. | `alpheus-common/src/launcher_ipc/mod.rs:34-52` (REUSE) |
| Connections | at most `MAX_CONNECTIONS = 8` at once; the 9th gets `Error("too many connections")` and is closed. | `glue/mod.rs:51` |
| Request deadline | 2 s from **accept** (not from the first byte) to a whole request, one timer per connection removed when read; on expiry `Error("request deadline passed")`. A hung-up reply to a deadline-taken connection is a no-op (`slot.take()`). | `REQUEST_DEADLINE`; `glue/mod.rs:236-300` |
| Reply | blocking write bounded by `REPLY_TIMEOUT` 200 ms **in all**, then shutdown both ways so the client sees EOF now; a chosen dmenu text (`--password`) is zeroed after encoding. | `finish` |
| `accept()` errors | EMFILE, ENFILE, ENOBUFS... keep the listener readable: **Disable** it and re-enable after 1 s with a one-shot timer (never at rest); logged once until accepting works again. ECONNABORTED/WouldBlock/Interrupted are not errors. | `drain_listener`, `resume_listener_later` |
| Memory | a dmenu request that buffered >= 1 MiB (or a refused/expired big one) calls `release_memory()` (`malloc_trim`) once consumed, not for small ones (it walks the heap); worst case 8 x 4 MiB. | `releases_memory_once_consumed`, `RELEASE_AFTER` |
| Guards | `conn.read()` runs under `guarded_progress` (a decoder bug fails that connection with `"internal error"`), replies under `reply_guarded`. | `glue/mod.rs:104-112` |
| Pending dmenu | a dmenu client's connection is kept as `Pending`; `hung_up()` is POLLHUP/POLLERR/POLLNVAL only - **a half-close is not a hang-up** (the client still waits); a dead client closes the launcher (`dmenu_client_killed_closes_the_launcher`). | `Pending::hung_up` |
| Timeouts a client waits | 2 s default, 7 s `outputs try`, 4 s shield status/devices, none for dmenu and the Shield picker. | `Request::reply_timeout` |

Verbs (`shell/socket/glue/mod.rs:335 route`, exhaustive over `Request`; `adding_a_request_variant_must_update_this_exhaustive_match`,
`tests/guardrails.rs:992`). Anything not in the table goes to the launcher. Every verb is answered
**before the launcher's guard**: a launcher panic closes the launcher, and these are not the launcher's.
Replies are `Reply::{Done, Chosen, Index, Cancelled, Busy, Error, Outputs, Shield, Battery, NightLight,
ShieldDevices, Voice, Settings, Restart}`. An older daemon refuses a newer verb as unknown.

| Request (CLI) | Routed to | What it does and replies |
|---|---|---|
| `Toggle`, `Close`, `Calc`, `Windows`, `Clipboard`, `Tools`, `Binds`, `Kill` | launcher (`launcher_request` -> `decide`) | `Done` first, then the action (replies before the open so `alpheus-launch` returns at once). `Toggle` open->close unless within 250 ms of the open (ignored, still `Done`). `Calc`/`Clipboard`/`Tools`/`Binds`/`Kill` toggle their own mode with the same debounce and **replace** anything else open. `Windows` opens the switcher (previous window selected) or steps to the next if it is open (debounced against a press-bind refire). `Clipboard` with the history off / `Binds` with no dialect for this compositor -> `Error(why)` **before** `decide`, so nothing open is replaced. `Close` closed = `Done` no-op. |
| `Dmenu{prompt,lines,flags}` | launcher | While a script menu is open -> `Busy`; else replaces whatever is open (`Replaced`), keeps the connection as `Pending`; reply later: `Chosen(text)`, `Index(Option<usize>)` (typed text matching no line = `None`, the client prints -1), or `Cancelled` (Escape, toggle, close, focus lost, output gone, daemon stop, client gone). |
| `Dnd(On\|Off\|Toggle)`, `DndOn(end)`, `ClearNotifications` | notify | `Done`; DND ends on the wall clock; `DND_MIN_SECS` 60 .. `DND_MAX_SECS` 86 400. |
| `Osd(Brightness)` | osd | Reads the backlight once and shows the pill; `Done` even with the module off or no backlight. |
| `Quick(verb)` | quick | Toggles the panel (at the volume row with `sound`); `Done` even with the module off (nothing opens). |
| `Popup(verb)` (12 verbs) | popup host | A module's left click from a key; `Done`, or `Error` when the module is not on the bar; 250 ms debounce. |
| `Timer(verb)` | timer | `Done`, or `Error` when `timer` is not in `modules`; countdown 1..86 400 s, scheduled shutdown. |
| `Notes` | notes | Toggles the notepad: `Done` always (the pad is no module). |
| `Power` | power | Toggles the power menu: `Done`, or `Error` without a `[quick]` session command. |
| `ClipboardClear` | clipboard | `Done`, or `Error` when the history is off. |
| `FailedRefresh` | failed | Re-reads counts now; `Done`, also with the module off. |
| `Outputs`, `OutputsTry(desired)`, `OutputsKeep`, `OutputsRevert` | displays leaf | `Outputs(snapshot)`; `Try` keeps the connection until the compositor answered, `Done` or `Error`; `Keep`/`Revert` `Done`. |
| `Shield(on\|off\|toggle\|status\|allow)`, `ShieldDevices`, `ShieldAllowId(n)` | shield leaf | `Done`; `status` -> `Shield(text)`; `allow` picker waits for the person (`Cancelled` on Escape); devices -> `ShieldDevices(body)`. |
| `Capture(verb)` (10) | captures | `Done`, also when the selector could not open (the failure is a notice). |
| `Wallpaper(Next)` | wallpaper | `Done` once the image was asked of the daemon; `Error` when `[wallpaper]` is off or the folder has no image. |
| `Read(verb)` (8), `Dictate(Toggle\|Cancel)`, `VoiceSettings`, `VoiceSet(..)` | voice | `Done`, or `Error` naming why (off, nothing being read, dictation running); `Voice(body)`. |
| `Center(ask)` | center | Starts, focuses, closes, or switches a tab of the managed terminal window; `Done`. |
| `Battery`, `BatteryAsk(bool)` | battery | `Battery(body)`; `full`/`keep` -> `Done` or `Error` why. |
| `NightLight`, `NightLightSet(Auto\|On\|Off)` | auto | `NightLight(body)`; `Done`. |
| `PortalLogin` | portal | Opens the captive portal page as the bubble's click does; `Done`. |
| `Settings(verb)` | settings | `Settings(body)`; `Restart(why)` for a check of a change that restarts the bar; `Done` / `Error`. |

Mark: **REUSE** `shell/socket/mod.rs`, `launcher_ipc` (client and daemon share the wire; the CLI
`alpheus-launch` depends on `alpheus-common` only), `decide`/`Action`/`Opened` (`features/launcher/host/mod.rs:123`,
pure); the connection/accept/deadline glue is REWRITE but its list above is the contract.
**ASK Q5** (socket and lock names while both daemons exist).

## 13. Compositor backends

Detection (`alpheus-common/src/compositor.rs:52`, REUSE): the first variable that is **set and non-empty**
decides, in the order `SWAYSOCK`, `HYPRLAND_INSTANCE_SIGNATURE` (needs `XDG_RUNTIME_DIR`; rejects `..` and
anything with `/`), `MANGO_INSTANCE_SIGNATURE` (an absolute socket path, **re-read at each session**
because it embeds the compositor's pid: `the_mango_path_is_read_again_at_each_session`), `NIRI_SOCKET`.
**An unusable value gives no compositor, never the next variable** (a nested session inherits several).
No compositor: one line, the bar shows "-" where workspaces would be, no thread backoff (`start` sends
`None` once and returns).

All four are **read-only** and confined to `sources/`: fixed request lists pinned by
`compositor_requests_are_read_only`, `mango_writes_only_its_request_lines`, `sway_writes_only_its_messages`;
sockets opened only under `sources/` (`compositor_sockets_opened_only_in_sources`); the CLIs of the
compositors are forbidden words. The one write alpheus makes toward a compositor is the configured
workspace command (`[workspaces] command`, default `alpheus-wm workspace`) through the executor, on click
or wheel.

| | Transport | Reads | Notes |
|---|---|---|---|
| Sway | i3 IPC on `$SWAYSOCK`: one SUBSCRIBEd connection (workspace, window; + `input`, `mode` only with the keyboard module), one for GET_WORKSPACES / GET_TREE read at start and once per event burst (a zero-timeout `poll` only drains the burst) | workspaces, window, toplevels (`id:<con_id>`) | Tree bounded: 64 workspaces, 512 windows, 64 levels; reply > 4 MiB ends the session. `GET_INPUTS` once per session, only with the keyboard module; no mode until the first `mode` event; first keyboard with a layout name starts, last that changed wins. |
| Hyprland | `$XDG_RUNTIME_DIR/hypr/$SIG/.socket2.sock` event stream + `.socket.sock` four fixed read requests at start and after a structure event | workspaces, window, toplevels (`address:0x..`), screencast events | No keyboard layout. Screencast release counts after a 1 s hold (+0.5 s off-delay): niri 0. A Hyprland press bind re-fires on release (debounce, section 10). |
| niri | `$NIRI_SOCKET`, the single request `"EventStream"` | workspaces, window, toplevels (`id:N`), cast events | Sends several lines at once: one redraw per pass, windows feed once (section 2). No keyboard layout. |
| Mango | two connections on the socket, one request line each; the thread blocks in one `poll` on both, no timeout | one JSON snapshot per change: one workspace per (output, tag), empty inactive tags hidden; active output's client for the title; `keyboardlayout`, `keymode` of the active monitor | Bounds: 16 outputs, 32 tags per output, 512 clients, line <= 1 MiB; a focus history kept by the daemon orders the window list. |

Supervision (`sources/mod.rs:supervise`, REUSE): runs the blocking `session`, publishes each state,
publishes `None` ("-") on **every** outage, then sleeps `Backoff` (1 s doubling to 30 s; reset after a
session that published >= 2 times, or 1 time and lasted 10 s). Logs `<name> source down: <word>` on the
first outage and after each recovery only. A panic inside the session is caught and treated as an
outage (`panic`); a `SourceGuard` on the thread publishes `None` if the thread itself panics outside
`supervise`. `send` returning false (loop gone) ends the thread. Thread: 256 KiB stack, named. No poll
with a timeout anywhere. Backends have **no panicking path** (`the_mango_and_sway_backends_have_no_panicking_path`,
`the_media_files_have_no_panicking_path`); `compositor/mod.rs` `too_deep` rejects nesting > 90.

The normalized model (`compositor/mod.rs` `CompositorState`: workspaces, window, toplevels, casting,
cast_hold, layout, mode; `workspaces_of(output)` falls back to all workspaces when an output has none)
is the only thing the rest of the daemon sees. A class never stands for an app (decisions "A window's
class never stands for its app"); the kill list gets the compositor's pid from kernel peer credentials
of a connection made and dropped at once (`sources/peer/`), on the loop.

Features that the compositor changes (support matrix in `docs/compositors.md`): keyboard layout/mode
(Sway, Mango only), screencast privacy (PipeWire for all, plus the compositor's events for Hyprland and
niri), keybindings sheet (Sway, Mango config files only), displays tab (needs `zwlr_output_manager_v1`;
only Sway's tested, headless), night light (`zwlr_gamma_control_v1`), idle inhibit left to the
compositor's own config. Mango and Sway are the daily ones; Hyprland and niri are supported against
fakes and recorded streams only.

Mark: **REUSE** `sources/{mod,hypr,niri,mango,sway/}`, `compositor/*`, `alpheus-common::compositor`.
**ASK Q3** (Hyprland and niri stay?).

## 14. Other threads and sources that feed the loop

| Thread | Rules | Source |
|---|---|---|
| `guard` | section 4. | `startup/mod.rs:649` |
| `compositor` | section 13. | |
| `sound` | one `pw-dump -m -N -R` child, the only command the daemon keeps running (`the_only_stream_is_pw_dump_monitor`); a `Scope::Bar` vs `Scope::Osd` filter decides what publishes (a mic or label change wakes nothing without an OSD kind); privacy graph only when built for it. Dies with the daemon (PDEATHSIG, group). | `sources/sound.rs`, `pipewire/` |
| `D-Bus` (system) | one connection, blocks, **read-only**, called through the owner's unique name (never the well-known one: activation could start the service); only a **broadcast** signal is heard (a unicast one is dropped); two named exceptions: UPower `StartServiceByName` once at start if the battery is wanted and has no owner (`start_service_by_name_names_upower_alone`), and Bluetooth's acting connection (`bt_act`). Domains: Network, Bluetooth, Battery, Power, Units, started only if wanted. | `sources/dbus/`; `d_bus_is_confined_to_sources_and_read_only`; decisions "A system-bus signal is heard only when it is a broadcast" |
| font thread | cosmic-text's rayon, `RAYON_NUM_THREADS=1`. | `build_app` |
| short-lived | launcher scan (one per open), `alpheus-preview`, `alpheus-tools`, `alpheus-shield`, `alpheus-capture`, `alpheus-wallpaper`, command pipe readers; each ends after delivering. | `docs/ARCHITECTURE.md` "Threads" |

At rest, every module on: **six threads** (loop, guard, compositor, font, sound, D-Bus), asserted <= 12
with transient reapers (`at_rest_no_wakeups`, `tests/memory/startup_tray.rs:402`). No source ever polls
with a timeout.

## 15. Panic guards (the full list a rewrite must keep)

| Where | Guard | On panic |
|---|---|---|
| Every owner call from the host's refresh | `guarded`, `launcher_guarded`, `notes_guarded`, `select_guarded`, `pick_guarded`, `clipboard_guarded` | Log `launcher error in <what>` (the same line for every owner: **"launcher error in"**, a fixed word, not renamed), close that feature by its fail path. |
| Every `Mail::Bar` feeder | `through(FEED_ORDER)` | skips that feeder only |
| Every bus step | `through(BUS_ORDER)` | loses that client's update only |
| Socket | `guarded_progress`, `reply_guarded`, the launcher's `launcher_request` | fails the connection / closes the launcher |
| Wayland handlers | per-surface-kind guards after `surface_id` | feature closes; a bar's event never looks handled |
| `notify_pass` | `guarded("notify refresh")` | loses this pass's sync |
| Shutdown | each step guarded | a clean stop never becomes a crash |
| Source threads | `supervise` + `SourceGuard` | `-` and backoff |
| Whole process | `install_panic_hook` | thread and place only; `RUST_BACKTRACE` frames only |

The message of a panic is never logged: `guarded_with` drops the payload, the hook prints location only
(`a_panic_inside_guarded_returns_none_and_is_logged`, `the_installed_hook_logs_the_place_never_the_payload`).
Mark: REUSE `shell/guard.rs`, `log.rs`; keep the wrappers' semantics.

## 16. Logging rules (`log.rs`, decisions "Logs carry fixed words and numbers only")

- One function, `log::write(&str)` -> stderr, prefix `alpheus-demon: `; `writeln!` with the result
  ignored so a closed stderr (EPIPE after `journalctl -f`) never kills the daemon
  (`write_survives_a_real_epipe`). `eprintln!` is forbidden in production code
  (`eprint_forbidden_outside_tests`).
- A line carries **fixed words and numbers only**. Never: an SSID, a password, a command or argument
  list, an app, a track or artist, a device name, a monitor's make or model (a connector name `DP-1` is
  allowed), an address or object path, a VPN profile name, the launcher's query, note or clipboard text,
  a MIME list, a panic payload, a unit name, a USB device name or id, a flag file's path, an OS error's
  own text. Use `kind_word`, `error_word` (walks the `source()` chain), `exec_word`.
- Four owner-approved exceptions (2026-11-24): the connector name in `bar placed on` / `bar removed
  from`; the config parser's message for `bar.toml` and `launcher.toml`; the user's own labels for
  launcher sources and sensor patterns; UPower's validated D-Bus error name.
- Enforced by `no_log_line_names_a_program_an_error_text_or_a_panic_payload` (reads every production
  line, short list of lines formatted for a non-log reader) plus one guardrail per feature
  (`the_shield_logs_name_nothing`, `the_vpn_logs_name_no_profile`, `hook_logs_carry_fixed_words_only`,
  `the_osd_logs_are_fixed_words`, `the_bluetooth_logs_name_no_device`, `the_camera_logs_name_no_process`,
  `clipboard_logs_only_fixed_words`, `the_wallpaper_logs_fixed_words_only`, `the_settings` log guardrail in
  `tests/guardrails_settings.rs`...). **A new log line follows its feature's guardrail.**
- Lines the tests wait for (headless harness `wait_for`): `bar placed on <connector>`, `bar removed from
  <connector>`, `launcher socket ready`, `shutdown`, `end of session`, `already running`,
  `source down`, `sound source down`, `keyboard released (n retired)` / `keyboard lost (n retired)`,
  `compositor: <name> ($VAR)`, `theme: <name>, <mode>`. A rewrite that renames these breaks the harness
  and the owner's habits; treat them as an interface.
- Frequency rules: source outages log on the first outage and after each recovery only; a failing
  opaque region is logged once per outage; accept errors once until recovery; an unnamed output reads
  as a fixed fallback (`log_text_readable_fallback_for_an_unnamed_output`).

## 17. Budgets the shell is held to

| Budget | Value | How it is held | Source |
|---|---|---|---|
| Startup PSS | < 15 MB ("never raised"; report with `startup_pss_per_source`) | `startup_pss_per_source` (release) | `tests/memory.rs:49`; decisions "Everything alpheus keeps resident fits in 15 MB at rest". Real: ~10-11 MB at start. |
| Steady PSS | < 15 MB after ~8 000 events and 5 plug cycles, growth <= +1 MB over warm-up, comes back within +/-2 MB of the start (the owner's loose "< 30 MB" is a ceiling, not the test) | `pss_under_budget_and_stable` | `tests/memory/startup_tray.rs:227-266`. Real: 11.3-12.7 MB. |
| Wake-ups at rest | <= 4 in 5 s for the whole daemon, **0** on the sound thread and the D-Bus thread, nothing spinning (`assert_no_spin`); a `source down` log fails it | `at_rest_no_wakeups`, plus one `at_rest_no_wakeups_after_*` per feature (launcher cycle, kept keyboard, capture, kill list, tools, tooltip, theme, shield...) | `tests/memory/startup_tray.rs:402`, `tests/memory/*.rs` |
| Threads at rest | six; `<= 12` with transient reapers; a thread appearing at rest fails (`rest_cost`) | | same file |
| No thread leak | across system-bus restarts | `no_thread_leak_across_system_bus_restarts` | `tests/memory/startup_tray.rs:585` |
| Per-gesture CPU | **burst per loop pass <= `SPIKE` 5 ms** (Super+X first open alone in `KNOWN_SPIKES`); total budget = `max(2 x median, median + 20 ms)`: start 25 ms, theme change 21, output plug 21, unplug 21, 20 notifications 28, quick open 22, Wi-Fi detail 25, launcher open 2 000 lines 24, typing 28, volume key held 25, Super+X open 37 / reopen 29, wallpaper 4K PNG 131 / JPEG 80 (on its own thread; loop thread ~3.5 ms) | `tests/cpu/*.rs`, `tests/cpu.rs` (release only, `nice -n 19`, memory lock) | `docs/measurements.md` "CPU budgets (2026-12-01)" |
| Binary | size ceiling per production and test file (a file over its ceiling fails); functions over 60 lines listed | `tests/size_ceiling.rs`, `tests/ratchets.rs` | |
| Method | every change measures RAM of every part it touches (resident daemon and non-resident `alpheus`, `alpheus-launch`, tools), back to back against a base commit built in its own target dir | `docs/measurements.md` "Method"; decisions "Every part is measured, resident or not" | |

Memory-shaping rules a rewrite must carry over (they are why the figures hold): arenas capped at 2,
mmap threshold 128 KiB; one `SlotPool` per surface family recreated smaller when oversized; a popup's
pool dropped with it; source threads at 256 KiB stack; `release_memory()` (`alpheus_paint::memory`,
`malloc_trim`) after big socket requests and after closes of big surfaces; **everything an open feature
holds is dropped on close** (`nothing_resident_while_the_launcher_is_closed`); caches are capped
(`alpheus-paint` glyph caches).

## 18. Open questions for the owner

| # | Question | Context | Recommendation |
|---|---|---|---|
| Q1 | **Config reload.** Today `bar.toml` is read once and applying a change is a restart (`exec_self`, same pid) or "Reload the bar"; only the theme files are live. Does `alpheus-shell` stay with read-once + in-place restart, or watch `bar.toml`? | A hot reload must re-derive the `Plan` (sources are chosen once) and re-run the saved-settings overlay; `Applied::Restart` already exists for source-changing edits. | Keep read-once + in-place restart (cheapest, no new fd, no drift between the overlay and the file); a watch costs an inotify descriptor and a reload path for every feature. |
| Q2 | **Product-visible behaviour of the old core a rewrite could silently change**: the `Applied::{Now, AtNextStart, Restart}` classification of every setting, "a restart loses the notification and clipboard histories", "launcher.toml read at each open". Keep all as is? | Listed in `features/settings/class/`. | Keep: they are the contract the control center and `docs/configuration.md` describe. |
| Q3 | **Compositors.** Mango and Sway are the daily ones; Hyprland and niri are supported against fakes only, and the owner retired Hyprland on the 3 machines (2026-10-30). Does `alpheus-shell` keep all four backends? | They are already pure leaves (`sources/*`, `compositor/*`), so keeping costs nothing in the new crate; the cost is the Hyprland-specific popup rule (`bar_exclusive_during_grab`) and press-bind debounce, which live in the host. | Keep all four backends (reuse as is) and keep the two Hyprland rules; drop them only on your word. |
| Q4 | **Output scale and transform.** Today: integer `scale_factor` only, `transform_changed` ignored, no `wp_fractional_scale`. Same in the new shell? | A fractional-scale output renders at the next integer and is scaled by the compositor. | Keep integer scale (lightness; nothing asked otherwise), but note it in `docs/decisions.md` as a decision rather than an omission. |
| Q5 | **Names while both daemons exist.** Lock `alpheus-demon.lock`, socket `alpheus-launcher.sock`, binary `alpheus-demon`, log prefix `alpheus-demon:`. The new binary cannot run beside the old one on the same session if it keeps them (it would be refused as "already running"), and `alpheus-launch`, the TUI and the lock talk to that socket. | Tests use a disposable sway and temp `XDG_RUNTIME_DIR`, so tests are unaffected; the owner's live session is. | Keep the wire (`alpheus-launcher/1`) and the lock/socket names (the shell replaces the daemon, never runs beside it on a session); choose the binary's name at switch-over; never run the new one on the owner's session before then. |
| Q6 | **The launcher keeps its keyboard after a close** (owner chose CPU over 116 KB on 2026-12-03). Still wanted in the new design? | It is the one allowed resident exception (nothing resident rule 3) and the reason `Wanted::LauncherOnly` exists. | Keep. |
| Q7 | **One session-bus owner.** The 2026-12-21 map found two owners (`router.rs` and `link.rs`) with the same fan-out; the target text and `BusApp` say one `SessionConn`. Confirm the new crate has exactly one and that the tray is a client, not an owner. | `BUS_ORDER` was written to unify them (the link's order was kept). | One owner, tray as a client. |
| Q8 | **Exit codes and restart.** 0/1/128+sig and the `exec_self` same-pid restart are part of `docs/cli.md`. A supervisor (the owner's NixOS unit) depends on them. Keep identical? | | Keep identical. |
| Q9 | **Log lines the harness waits for** (section 16) as an interface. Freeze them? | | Freeze; the headless suite is the only regression net for the core. |

## 19. What is already pure (reuse as is) - summary

| Path | What |
|---|---|
| `crates/alpheus-common/src/shutdown.rs` | blocked signals, `sigwait`, the watchdog |
| `crates/alpheus-common/src/compositor.rs` | detection, Mango path re-read |
| `crates/alpheus-common/src/exec/` | `Executor`, `SystemExecutor` (own group, PDEATHSIG, `stop_running`), `FakeExecutor` |
| `crates/alpheus-common/src/launcher_ipc/` | the wire: `Request`, `Reply`, encoder/decoder, verbs, limits, the client |
| `crates/alpheus-common/src/local_time/clock/mod.rs` | `next_tick`, `has_seconds`, formatting |
| `crates/alpheus-common/src/theme/` | `resolve_dir`, saved, settings, mode file |
| `crates/alpheus-surface/src/{deadline,keys,retired,grid,boxed,paint}` | `DeadlineTimer`, keys, `retired` keyboard drop, grid, boxes |
| `crates/alpheus-paint/src/` | fonts and capped glyph caches, pixel primitives, `memory::release_memory` |
| `src/lock.rs`, `src/log.rs`, `src/nonblocking.rs`, `src/shell/guard.rs`, `src/shell/debounce.rs` | single-instance lock, log and hook, executor wrapper, panic guard, 250 ms debounce |
| `src/shell/socket/mod.rs` | `Server`, `Conn`, `Pending` (no calloop) |
| `src/shell/host/` | the Wayland-free host state machine |
| `src/shell/popup/held.rs` | `release_decision`, `KeysDown` |
| `src/sources/mod.rs`, `src/sources/{hypr,niri,mango,sway}`, `src/compositor/` | supervision, backoff, the four sessions and their parsers |
| `src/startup/{wanted,feed,stop}.rs`, `src/startup/route/mod.rs` (`FEED_ORDER`), `src/startup/bus/order.rs` (`BUS_ORDER`) | what is wanted, the deferred-redraw traits, exit code/grace/ending, the two orders |
| `src/wayland/{restore,binder,surface_id}.rs`, the pure fns of `wayland/mod.rs` (`still_placing`, `drawable`, `tracks_seat`, `position_by`), `wayland/buffers.rs` (`plan_buffer`, `target_pool`) | restore bounds, bind helper, surface identity, placement hold, pool planning |
| `src/features/settings/{file,overlay,clock_tick}.rs`, `src/config/` | saved settings, config parsing and checks |
| `src/features/launcher/host/mod.rs` `decide`, `Action`, `Opened` | the launcher verb table |

Everything else in the core (`startup/mod.rs`, `wayland/mod.rs` handlers, `App`, the applier,
`Popups`, `BusApp`, the route mappers) is **REWRITE**: it is the wiring of 67 fields and 431 methods the
owner is leaving, and the contracts above (not the code) are what to carry over.
