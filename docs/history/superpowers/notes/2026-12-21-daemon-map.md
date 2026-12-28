# The daemon, upstream to downstream (2026-12-21)

A read-only map of `crates/alpheus-daemon` on `refactor/architecture-pass` at ca486475, made before redesigning `App`. Paths are relative to `crates/alpheus-daemon/src`. Counts come from greps over non-test code and are approximate where a method name collides with another type's.

## 1. Upstream: where input comes from

**The loop** (`startup/mod.rs`). `run()` (:309) builds `App` (`build_app` :475), inserts the Wayland source (:523), then `insert_core_sources` (:558), `start_modules` (:614), `start_sources` (:661), the socket watch, `hooks_started`, `start_guard` (:723). `main_loop` (:751): each `dispatch` is followed by `after_dispatch` (one bar redraw if `dirty`), `after_dispatch_windows`, the deferred draws of launcher, notes, select and pick, `popup.drain_retired`, `restore_pending`.

**The `Mail` channel** (`startup/mod.rs:87`, handled at :563-578).
- `Mail::Bar(Msg)` goes to `App::on_bar_message` (:195), which fans out in a fixed order: `quick_take`, `osd_sound`, `osd_passive`, `hooks_msg`, `privacy_feed`, `battery_feed`, `auto_feed`, `portal_feed`, `note_compositor_message`, then `on_message` (`startup/feed.rs:46`: `Bar::apply`, sets `dirty`), then `failed_*` and `quick_refresh`.
- Senders of `Msg`: the compositor threads (`sources/mod.rs:199`: hypr, niri, mango, sway), the sound thread (`pw-dump`, `sources/sound.rs`), the system D-Bus thread (`sources/dbus/mod.rs:280`: NM, UPower, BlueZ, ppd, units), the guard thread (`Mail::Stop`).
- Other variants: `Catalog`, `Entries`, `Files`, `Preview` (launcher scan and preview threads, `launcher_scan_mail`); `ToolState*`, `ToolChoices` (tools reader, `tools_*`); `Shield` (`shield_mail`); `Capture` (`capture_mail`); `Wallpaper` (decode thread, `wallpaper_mail`).

**Timers.** The clock is a calloop `Timer` (`clock_source` :542): `on_message(Clock)`, `dnd_check_clock`, `timer_check_clock`, `night_tick`. Resources is a timer reading /proc and /sys (:595, `resources_tick`). About 24 `DeadlineTimer`s, one per feature object.

**Wayland.** One `delegate_dispatch2!(App)` (`wayland/mod.rs:658`). Handlers in `wayland/{pointer,layer,outputs,seat,globals}.rs`, `shell/popup/keyboard.rs:191`, `shell/popup/mod.rs:609`. Raw `impl Dispatch` for App: displays wlr (`features/displays/wlr/mod.rs:228-363`), gamma (`features/auto/gamma/mod.rs:269`), clipboard data-control (`features/clipboard/control.rs:594`), data-device (`features/notes/paste.rs:183`), screencopy. Every handler fans out by hand through "owns X? then `X_guarded`" chains over five overlay kinds (launcher, notes, select, pick, wallpaper). A bar press: `bar_press` → `click` (`wayland/mod.rs:598`) → `bound_click`, `module_popup_at`, `set_dnd`, `mpris_do`, `launcher_open_tools`.

**Control socket.** `shell/socket/mod.rs` (`Server` :97, `Conn` :181, `Pending` :260); `shell/socket/glue/mod.rs`: `watch_launcher_socket` (:115) → `watch_connection` (:227) → `answer` (:160). `route` (:326) has 20 routes, each a `*_verb`/`*_request` on App or a free function; the rest goes to `launcher_request` (`features/launcher/host/mod.rs:360`).

**Session bus** (no thread, driven by the loop). Either the tray connection (`start_tray`, `startup/mod.rs:241` → `tray_readable` → `tray_output`, `features/tray/bridge/mod.rs:33`) or `link.rs` (fd :451 → `link_readable` → `link_output` :477). Both outputs fan out identically: `portal_said`, `media_view`, `notify_view`, `failed_user`, `bubbles_sync`, `media_popup_refresh`, `panel_refresh`, then `*_sync`. The notifications server, MPRIS and the portal live inside whichever connection exists.

**Other fd sources.** inotify (`watch/mod.rs:446` → `theme_changed`, `shield_readable`; `bar.toml` is not reloaded). Camera inotify (`features/privacy/camera_app.rs:95`). Child processes and pipes: capture, center window, voice engine, timer shutdown, clipboard read pipe, notes paste, launcher files show, dmenu client check. The Bluetooth act fd (`features/quick/bt_app.rs:138`), the displays watch.

## 2. The middle: how state is held

`App` (`wayland/mod.rs:178-335`) has 67 fields; 31 are typed `crate::features::`.

| Group | Fields |
|---|---|
| Wayland handles (19) | registry, outputs, seats, shm, compositor, layers, pool, surfaces, pointer, wheel, hwheel, seat, data_devices, viewporter, qh, last_press, awaiting_configure, pending_restore, opaque_scratch |
| Shared services (10) | bar, roles, theme, fonts, exec, loop_handle, mail, stop, dirty, windows_dirty |
| Session bus | tray, link |
| Popup and hover | popup, hover, menu |
| Launcher, loose | launcher, launcher_generation, scan_started |
| Feature objects (~30) | dnd, notes, select, pick, capture, wallpaper, center, media, bubbles, battery, auto, voice, settings, portal, config_errors, failed_notice, hooks, shield, osd, quick, power, tools, processes, timer, privacy, camera, displays, clipboard, screencopy, units_tap |

Code on `App`: 431 methods in 52 `impl App` blocks, plus 161 free functions over `&App`/`&mut App` (grep `fn \w+\([a-z_]+: &(mut )?App`; the ratchet's own count is 144).

Popup host: `PopupOps` (`shell/popup/mod.rs:268`, five hooks: toggle, key, pointer, flush, closed), the `POPUPS` table (:288, 8 rows), `popup_open` (`open.rs:103`), `popup_paint` (:456), `popup_close` (:462). The keyboard is shared with the launcher and the notes.

## 3. Downstream: outputs

- Bar: `after_dispatch` → `redraw_now` (`wayland/mod.rs:671`) → `redraw_all` → `draw` (`wayland/surfaces.rs:89`): `Bar::grid` → `Fonts::paint_bar` → `painter::opaque_rects`, skipped when the grid is unchanged.
- Other surfaces, each drawn by its feature: launcher, notes, select and pick, osd, bubbles, voice pill, wallpaper, popup.
- Commands through `Arc<dyn Executor>`; `exec` is used in 16 features.
- Notifications: `notify_act` (`features/notify/bubbles_surface.rs:144`) has 21 call sites in 9 features.
- D-Bus replies through the tray or link connection; socket replies through `reply_guarded`; 445 log sites.

## 4. Where coupling concentrates

| Hub | Calling features |
|---|---|
| `notifications()` | 9 (exact) to 15 (loose) |
| `popup_close` | 14 |
| `popup_open` | 10 |
| `popup_paint` | 10 |
| `notify_act` | 9 |
| `launcher_guarded` | 9 |
| `tray_output`, `mpris_do` | 6 each |
| `notes_guarded`, `launcher_close` | 6 each |

| Field | Features | References |
|---|---|---|
| bar | 31 | 189 |
| loop_handle | 24 | 75 |
| exec | 16 | 33 |
| popup | 16 | 104 |
| qh | 14 | 31 |
| fonts | 12 | 42 |
| outputs | 11 | 47 |
| dirty | 11 | 22 |

39 two-way pairs through App methods, 18 of them between features (auto–shield, battery–notify, captures–launcher, captures–notes, dnd–notify, dnd–quick, failed–tray, launcher–notes, launcher–processes, launcher–shield, launcher–tools, media–notify, media–tray, notify–osd, notify–portal, notify–timer, notify–tray, quick–shield). The `PAIRS` ratchet sees only `crate::features::x` paths, so 15 of these are invisible to it. Heaviest directed edges: wayland→captures 14, launcher→tools 13, wayland→launcher 12, wayland→notes 10, startup→captures 9, shell→launcher 9.

## 5. The code against `docs/ARCHITECTURE.md`

- The `draw/` folder of the target layout does not exist; bar drawing is still at the root.
- "One field per feature": 36 of 67 fields are not feature objects; the launcher is three loose fields.
- "A feature does not reach into its host": features call `popup_*`, `launcher_guarded`, `notify_act` freely; 39 two-way pairs against 16 listed.
- `layout.rs` is a folder; the session bus has two owners (`router.rs` and `link.rs`) with the same fan-out.
- `shell/` "is never a feature's state", yet `shell/popup` holds the popup's state, the keyboard and the dispatch table.

## The five facts that matter for a redesign

1. Two fan-out points route everything: `on_bar_message` feeds ~10 features in a fixed order, and `tray_output`/`link_output` duplicate one fan-out for every session-bus event. Most feature-to-feature coupling is ordering hidden there.
2. No surface registry: every Wayland handler asks each of five overlay kinds "owns X?" by hand.
3. Features talk through `App`, which hides the dependency graph: ~592 functions on App, 18 two-way feature pairs the ratchet cannot see.
4. The notification server is a service with no handle of its own; seven features need the whole `App` only to post a bubble.
5. A few shared resources dominate (`bar`, `loop_handle`, `exec`, `qh`, `fonts`, `popup`, 12 to 31 features each).
