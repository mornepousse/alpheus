# How Wayland bars and desktop shells are built: a deeper study for alpheus-shell

Date: 2026-12-22. A read-only study for `docs/superpowers/specs/2026-12-23-alpheus-shell.md`. It follows
`2026-12-21-study-wayland-projects.md` (called **W** below) and does not repeat it. W covered niri,
cosmic-comp, the shapes of the ironbar `WidgetContext` and the ashell `Action`, and the Waybar `AModule`.
This note covers process models, lifetimes, reload, testing, lightness, and what the authors themselves
say. Each project was read from a shallow clone of its default branch on this date. A path below is
relative to the root of that clone. An issue is cited as `repo#N`, at `https://github.com/<repo>/issues/N`.

| Project | Repository | Commit read |
|---|---|---|
| ironbar | github.com/JakeStanger/ironbar | `e2ba4134d6f9` |
| ashell | github.com/MalpenZibo/ashell | `ddefdc8c7525` |
| Waybar | github.com/Alexays/Waybar | `5be86bc23f09` (2026-12-11) |
| eww | github.com/elkowar/eww | `48f5aa8b379a` |
| quickshell | github.com/quickshell-mirror/quickshell (mirror of git.outfoxxed.me) | `9b0f339b1905` |
| AGS | github.com/Aylur/ags | `bbee2f18939f` |
| astal | github.com/Aylur/astal | `c1d07137bdda` |
| HyprPanel | github.com/Jas-SinghFSU/HyprPanel | `1961ba86ad5a` |
| cosmic-panel | github.com/pop-os/cosmic-panel | `52b13c3c7d4c` |
| cosmic-applets | github.com/pop-os/cosmic-applets | `645a6341f90a` |
| nwg-panel | github.com/nwg-piotr/nwg-panel | `f5925b096837` |
| i3status-rust | github.com/greshake/i3status-rust | `63e07dc2d3e6` |
| yambar | codeberg.org/dnkl/yambar | `abeffbd9a9fd` |

A file is at `https://github.com/<repo>/blob/<commit>/<path>`. yambar's are at
`https://codeberg.org/dnkl/yambar/src/commit/<commit>/<path>`.

## Summary: the five findings that matter most

1. **The real cost of hot reload is teardown, not parsing.** ironbar#1645 (open) shows that closing a
   bar never stops what its modules started. Controller tasks are never aborted, `Rc` cycles keep the
   receivers alive, and `Script::run` `mem::forget`s the sender that would stop its scripts. After "~30
   suspend/resume cycles ironbar used ~16% of a core and had 31 copies of the same watch script". The
   reporter lists module-level hot reload (`Bar::apply_diff`) among the paths that leak. eww's reload
   closes and reopens every window and clears all state (`crates/eww/src/app.rs:566-586`). Its users ask
   to keep dynamic content across a reload (eww#1250) and to turn hot reload off because it makes the
   windows blink (eww#1300). The draft reads `bar.toml` once and avoids this whole class of bug.
2. **One process per applet costs coupled failure, not only memory.** cosmic-panel#655 counts "247
   SIGABRT coredumps from `/usr/bin/cosmic-applets` over about three months … one core per running
   applet, every time the panel died". The panel owns each applet's stderr pipe and its Wayland
   socketpair. cosmic-applets#1621 shows that one notification-applet process per display means
   per-display state that never syncs. Quickshell's FAQ is plain: "Using a process per widget will use
   significantly more memory than using a single process" (https://quickshell.org/docs/guide/faq).
3. **Instantiating per output multiplies what a module costs.** Waybar builds every module once per bar
   (`src/bar.cpp:770` `factory.makeModule` inside `Bar`, one `Bar` per output at `src/client.cpp:149`),
   and 24 module headers own `SleeperThread`s, 28 in all (the battery module has 3). ironbar runs
   `create_bar` once per monitor, and each bar spawns its own controllers (`src/modules/mod.rs:376`).
   cosmic starts one applet process per display (cosmic-applets#1621). Feature state should exist once
   per shell. Only views exist per output.
4. **Waybar now has the most complete compositor-level test suite of any bar.** `test/smoke/README.md`
   runs headless sway or labwc under ASan. It injects pointer input through `wlr-virtual-pointer`, fakes
   D-Bus services with python-dbusmock on a private bus, fakes sysfs with umockdev, and fakes `/proc` with
   bubblewrap. A five-minute soak fails if RSS, file descriptors, threads or children grow
   (`soak.sh:3-20`), and a **coverage tripwire** fails when a module in the factory is not classified
   (`coverage.sh`). Everyone else tests parsers at most: ironbar has 62 `#[test]`, ashell 149, eww 20,
   cosmic-panel 0, and quickshell 9 QTest files.
5. **The toolkit sets the floor, and authors have rewritten whole projects to escape theirs.** ashell
   uses 40 to 100 MiB "almost all … used by `iced`" (ashell#239), and 150 to 200 MB in 0.7 (ashell#529).
   eww's daemon "starts at 49 megs" (eww#794). Quickshell's build doc says jemalloc must stay on "as it
   will mask memory fragmentation caused by the QML engine" (`BUILD.md:82-85`). AGS has been rewritten
   twice. HyprPanel was archived for a Rust rewrite, citing "Coupling to external runtime frameworks" and
   "Performance (GJS being largely single-threaded)" (HyprPanel#1193). alpheus's 10.2 MB PSS is an
   order of magnitude below every GUI-toolkit shell studied.

## 1. Process model, with figures

| Project | Processes | Threads and runtime | Memory figures found (none from a controlled benchmark) |
|---|---|---|---|
| ironbar | 1 (GTK4) | multi-thread tokio, so one worker per core (`src/main.rs:561-566` `new_multi_thread`), plus the GTK main loop | no published figure found; ironbar#1645: 2.7% of a core after a restart vs ~16% after leaks |
| ashell | 1 (iced on layer shell, `wgpu` + `tiny-skia`, `Cargo.toml:88-96`) | tokio; the generic compositor service opens a **second Wayland connection** on a `spawn_blocking` thread (`src/services/compositor/generic.rs:37-44`) | 40 to 100 MiB (ashell#239); >200 MB RSS in a VM, 150 MB idle per a maintainer (ashell#529) |
| Waybar | 1 (gtkmm) | a thread per module, often more (28 `SleeperThread` members in `include/modules`) | ~68 MB RSS at launch on FreeBSD (forum report: https://forums.freebsd.org/threads/can-you-use-wayland-with-a-simple-window-manager.81606/) |
| eww | 1 daemon + a CLI client per command | GTK3 main thread, a multi-thread tokio runtime on its own thread (`crates/eww/src/server.rs:164-175`), and a second runtime for script vars (`script_var_handler.rs:34`) | "starts at 49 megs … grows to 400" with `for` (eww#794) |
| quickshell | 1 per config (`qs -c`), with a crash-reporter fork that relaunches it (`src/crash/handler.cpp:148-156`) | Qt (QML engine, scene-graph render loop) | no first-party figure. A fork (Dux) reports idle 372 → 224 MiB after leaving Quickshell (https://linuxiac.com/dux-desktop-2-2-drops-quickshell/) |
| AGS v3 / astal | 1 GJS process per instance; `ags run` again sends a request to it (`docs/guide/app-cli.md:104-140, 208-210`) | GJS, single-threaded (HyprPanel#1193) | AGS#549: memory grows with `Utils.interval`, crash at ~770 MB |
| HyprPanel | 1 (on AGS/astal) | as AGS | HyprPanel#1147: config edit spikes RAM to 15 GiB; HyprPanel#171: 100 notifications freeze the machine |
| cosmic | panel + **one process per applet per panel per display** (multicall `cosmic-applets/src/main.rs:10-36`; spawned with `WAYLAND_SOCKET` at `cosmic-panel-bin/src/space/wrapper_space.rs:462`) | each applet is a full libcosmic/iced app | cosmic-applets#1237: minimize applet "1.5+ GB per instance"; #1442: leaks ~3.5 MB per window |
| nwg-panel | 1 (Python, GTK3) | GLib loop, plus `threading.Thread`s for the volume and swaync watchers (`modules/controls.py:145`, `notifications.py:113`), plus executors spawning scripts | none found |
| i3status-rust | 1 (writes JSON to swaybar) | **`new_current_thread`** tokio (`src/main.rs:48`), with blocking threads capped | none found (issues are about the memory *block*) |
| yambar | 1 (C) | **one thread per module** (`bar/bar.c:297-311` `thrd_create`), plus the bar thread (`main.c:343`) | none found; README claims "polling is only done when **absolutely** necessary" |

Startup time: no project publishes one. The only related figure is from AGS. Its `ags run` bundles the
TypeScript with esbuild at each start (`cli/lib/esbuild.go`), so startup includes a compile.

What the processes buy, from the cases above. A process boundary gives crash isolation only when
supervision is designed for it. cosmic got the opposite: the panel dies, and every applet aborts in a
burst (cosmic-panel#655). A boundary also splits state that users expect to be one (cosmic-applets#1621).
Quickshell's answer to crashes is a fork that relaunches the whole shell, not isolation.

## 2. Module and state architecture

**ironbar** (beyond W). The shared state is two registries. The first is `Clients`, lazily created
service singletons (`src/clients/mod.rs`). The second is **ironvars**, global string variables
(`src/ironvar.rs:51-58`). Each ironvar is a `broadcast` channel that is created on the first subscribe and
is reachable from config, IPC and Lua. A module is `Module<W>`: `spawn_controller` (an async task) plus
`into_widget` and `into_popup` (`src/modules/mod.rs:297-320`). The GTK4 port moved popups from a separate
window to "the native GTK popover widget" (CHANGELOG v0.18.0, `aa130d1`). There are 51 cargo features,
one or more per module (`Cargo.toml:63+`), so code that is not wanted is not compiled. That works at
build time only.

**ashell** (beyond W). Services implement `ReadOnlyService { update, subscribe() -> Subscription }` and
`Service { command(...) -> Task }` (`src/services/mod.rs:28-48`). A module's subscription exists only if
the module is in the config, so a module that is not configured runs nothing. There are two bus
connections, not one: `zbus::Connection::session()` is called separately in `services/mpris/mod.rs:400`
and `services/tray/dbus.rs:56`.

**Waybar**. Each module is a GTK widget with its own threads. A thread wakes the GTK side through
`CoalescingDispatcher` (`include/util/SafeSignal.hpp:87`). Modules do not share state. Each compositor
module opens its own IPC client.

**eww**. All state is a **scope graph** of variables (`crates/eww/src/state/scope_graph.rs`). Windows
inherit from the global scope, and widgets re-render when a variable they reference changes. Data comes
from `defpoll` (runs `/bin/sh -c` every interval: `config/script_var.rs:41-43`,
`script_var_handler.rs:171-176`) and `deflisten` (a long-lived `sh -c` whose stdout lines are values,
`script_var_handler.rs:239-251`). One good idea: script vars that no open window references are
**stopped** (`app.rs:401-404` `currently_unused_globals`). This derives "nothing at rest" from what is in
use. Pain points: the `for` widget grows memory and latency on every update (eww#794, #664). The
`:visible` updates of a closed revealer are lost (eww#1451). eww is still on gtk3-rs, which is no longer
maintained (eww#1077: "gtk4 layershell seems to still be _very_ hacky").

**quickshell**. Everything is QML objects in one engine. State is shared through `Singleton`s ("only one
instance, and is accessible from any scope") and per-screen trees come from `Variants`
(https://quickshell.org/docs/guide/introduction). The introduction warns that a `Process` and a `Timer`
per window "makes the bar less efficient than it could be". Keyboard focus is a declared property,
`WlrLayershell.keyboardFocus` (`src/wayland/wlr_layershell/wlr_layershell.hpp:46-107`), not a
request/release pair. Popups are `PopupWindow` with an anchor (`src/window/popupwindow.cpp`). Services
(MPRIS, tray, notifications, PipeWire, polkit, greetd) are C++ QML types. The notification server
registers `org.freedesktop.Notifications` only when its QML type is instantiated
(`src/services/notifications/server.cpp:117`). Memory advice is to wrap trees in `Loader`/`LazyLoader`
so they are "create[d] only when needed, and destroy[ed] when not needed" (FAQ).

**AGS / astal**. astal holds the backends as Vala/C libraries, one per service, shared through GObject
introspection (`lib/` has apps, battery, bluetooth, mpris, network, notifd, tray, wireplumber, ...). Each
library is a `get_default()` singleton. astal's notifd **queues for the bus name and acts as a proxy to
the current owner** meanwhile (`lib/notifd/src/notifd.vala:11-13, 185-188`). The frontend's reactivity
is `createState`/`createBinding`/`createPoll` accessors. They replace v1's `Variable`, which had an
explicit `.drop` (`docs/guide/migration-guide.md:95-118`). AGS's remote control is a `requestHandler`
over the instance's D-Bus name (`app-cli.md:117-140`).

**HyprPanel**. A TypeScript app on astal. Status that has no service is polled with `BashPoller` or
`FunctionPoller` (`src/lib/poller/`): the CPU, RAM, storage, netstat, hypridle and hyprsunset modules all
default to `pollingInterval: opt(2000)` (`src/configuration/modules/config/bar/*/index.ts`), and the
recording status runs `screen_record.sh status` on a timer
(`src/components/menus/dashboard/shortcuts/helpers.ts:88-94`).

**cosmic-panel / applets** (beyond W). The panel is the Wayland server of its applets and passes layout
facts as environment variables (`COSMIC_PANEL_NAME`, `_OUTPUT`, `_SIZE`, `_ANCHOR`, ...:
`space/wrapper_space.rs:392-429`). An applet reaches its own popups only through the panel's
compositor.

**nwg-panel**. Python modules on GTK3, timers through `GLib.timeout_add`, and executors that spawn the
user's scripts (`modules/executor.py:256`). Some controls shell out per action (`pactl ...` with
`shell=True`, `modules/controls.py:1005`).

**i3status-rust**. Each block is a future on **one thread**. A block talks to the bar only through
`CommonApi`: `set_widget`, `hide`, `set_error_with_restartable`, sent as `Request`s on an unbounded
channel, plus an `update_request: Arc<Notify>` (`src/blocks.rs:262-300`). A newer **`BlockPlan`
contract** (`src/block_plan.rs:1-31`) makes each block declare every output, format and icon before it
runs. Publishing anything undeclared fails, so what a block can show "cannot drift from what the block
actually renders". There is no Wayland: swaybar owns the surface.

**yambar**. Modules produce **tags** and particles render them (`README.md:45-55`). Each module is
`struct module { run, content, refresh_in, abort_fd, lock }` (`module.h:9-31`). `run` blocks in `poll()`
on its own fds plus `abort_fd` (`modules/clock.c:120`), and the bar is asked to `refresh`
(`bar/bar.c:167`). Modules can also be built as shared-object plugins (`plugin.c`).

## 3. Config and reload

| Project | Hot? | How | What it costs them |
|---|---|---|---|
| ironbar | yes, config and CSS | `notify` watcher → `ConfigDiff` → per bar `Reload` (recreate) or `Update(diff)` (`src/config/hot_reload.rs:16-175`, `diff.rs` 185 lines); falls back to a full `Ironbar::reload` when the icon settings or the monitor keys change (`:79-82`, `:166`) | 494 lines of reload code; leaks every replaced module (ironbar#1645, above). The maintainer adds that clients "are not torn down by a reload", and he is refactoring each client for that |
| ashell | yes | inotify subscription (`src/config.rs:2308-2342`) → `refresh_config` (`src/app.rs:184-288`) sends `ConfigReloaded` to each module; custom modules `reconfigure(prev, cfg)` | ~100 lines, two tests on whether listen data is kept (`app.rs:1169, 1195`) |
| Waybar | style only (`reload_style_on_change`, `src/client.cpp:399-408`); config by SIGUSR2 | SIGUSR2 → `Client::reset()` quits the GTK app, and `main` loops `do { client->main() } while (reload)` (`src/main.cpp:113-133, 249-252`) | a "reload" is a full in-process restart; the lifecycle smoke tier exists because teardown is "where the exit-time crashes live" (`test/smoke/README.md`) |
| eww | yes, debounced 500 ms (`server.rs:210-249`) | stop every script var, clear the scope graph, reopen every window (`app.rs:566-586`) | all dynamic state lost (eww#1250); blinking, and a request to disable it (eww#1300); extra windows opened on reload (eww#1295) |
| quickshell | yes, the core feature | a new `EngineGeneration` per reload; `Reloadable` objects match their predecessor by tree position or by `reloadableId` and take its state; a visible `ProxyWindowBase` keeps its Wayland window (`src/core/reload.hpp`, `src/window/proxywindow.cpp:67-86, 195`) | a whole C++ subsystem; fixes in each release: input masks after reload, sockets vanishing, loaders broken after reload, a crash when reloading during an async load (`changelog/v0.2.0.md:62-66`, `v0.3.0.md:41,61`, `v0.3.2.md:15`) |
| AGS v3 | no | `ags run` again is a request to the running instance | none; restart to apply |
| HyprPanel | yes, config.json and CSS (`src/lib/options/configManager/index.ts:110-140`, `src/style/utils/hotReload.ts`) | the file monitor must be recreated after each write "because the file system monitor can become invalid when the file is replaced" | HyprPanel#1147: editing the colours "exhausted [16 GB] within 20 seconds" |
| cosmic | yes, through cosmic-config watches (`cosmic-panel-bin/src/config_watching.rs:100`) | a change of applet size or minimize role **restarts the applet process** (`space/applets.rs:228-266`) | reload by process restart |
| nwg-panel | no; it restarts | re-executes `nwg-panel -c … -s …` (`main.py:205-226, 1226`), also after display events, debounced by `restart-delay` (default 500 ms) | simple; the panel blinks once |
| i3status-rust | no; SIGUSR2 re-execs | `execvp` of itself (`src/main.rs:78-110`); `--doctor` runs each block once and diagnoses the config (`src/doctor.rs:1-20`) | none; keeps the pid |
| yambar | no | restart | none |

The pattern: projects whose authors kept reload cheap re-exec (i3status-rust, nwg-panel) or restart
in-process (Waybar). Diffing configs into a live object graph (ironbar, eww, HyprPanel) produced the
leaks and state loss above. Quickshell is the one project where reload works well, and it is the product
itself, built as a subsystem (`Reloadable`, generations, window retention).

## 4. What the authors say went wrong or right

- **AGS**: "Ags was rewritten from scratch and unfortunately everything changed drastically, you will
  have to rewrite your projects from the ground up" (`docs/guide/migration-guide.md:168-171`). Astal's
  history note: moving to Vala libraries made AGS v2, but "I mistakenly included frontend abstractions in
  Astal, which turned out to be a misstep … the initial JSX implementation wasn't well-suited for GTK4",
  which led to Gnim and AGS v3 (`astal/docs/guide/introduction.md`, "History"). Lesson: keep backends free
  of UI, or one UI change rewrites both.
- **HyprPanel**: archived for Wayle, a Rust rewrite. The author lists configurability, no installable
  binary, "Coupling to external runtime frameworks that can fall out of sync with the shell",
  "Performance (GJS being largely single-threaded)", theming that "would not scale" and "No cohesive
  design system" (HyprPanel#1193; README "Project Status": "GJS (even with TypeScript) just isn't a good
  systems language", "hacky dbus scripts"). For Wayle he built services first, "modular,
  self-contained, reactive, and usable by any Rust project", then picked GTK4 with Relm4. He rejected iced
  and Qt for lack of "a plug-and-play layer-shell story" (same issue).
- **eww**: the maintainer has little time and refuses default widgets because they "would basically
  just result in _less_ creativity" (eww#970). He calls the `for` widget "sadly known to have a few
  issues" (eww#794). He blames high CPU on a position-keeping loop "fighting with i3" (eww#384). He calls
  GTK4 layer shell not viable yet (eww#1077).
- **ironbar**: the leak design in ironbar#1645 proposes "Each bar gets a cancellation token, and each
  module a child token", which is a lifetime tree the original design lacked. The CHANGELOG lists whole
  rewrites: the "tray: complete client rewrite" (v0.15.0, `004ea76`) and "workspaces: rewrite module to
  fix several small issues" (v0.17.0, `fa6f27d`). It also has a `// TODO: Don't like this - need some
  serious refactoring` on `WidgetContext` (W). A "battery: add mock client" test feature
  (`battery.test`, `Cargo.toml:184`, `src/clients/upower/test_client.rs`) is its first fake service.
- **ashell**: memory is "almost all … used by `iced`" (maintainer, ashell#239). A contributor reports "a
  memory leak at least with the modules that I was playing around with" (ashell#529). ashell patches
  softbuffer so that the tiny-skia fallback honours alpha (`Cargo.toml:142-147`).
- **Waybar**: the leaks are per module (privacy module "up to 20 GB", Waybar#3981, a gtkmm
  `make_managed` misuse; mpris with interval 0, #4987; wireplumber, #2041). The smoke suite's coverage
  tripwire exists because "the slider/backlight crash class (#5179) slipped by" (`test/smoke/coverage.sh:1-9`).
- **cosmic**: see Summary 2. The #655 reporter found that the panel owning the applets' stderr turns a
  Wayland disconnect into "a fatal panic" in every applet.
- **quickshell**: the FAQ is against a process per widget, and the build doc calls for jemalloc against
  QML fragmentation (above). It also added a `DropExpensiveFonts` pragma against fonts that "cause lag
  and excessive memory usage if many variants are used" (`changelog/v0.3.0.md:46`).

## 5. Testing without a compositor

| Project | Unit | Without a compositor | With a headless compositor |
|---|---|---|---|
| Waybar | 63 Catch2 `TEST_CASE`s in `test/utils/` (format, sleeper thread, CSS reload, ...) | fake compositor IPC servers that replay a session for hyprland, niri, mango and wayfire (`test/smoke/fake_ipc.py`, `ipc.sh`); dbusmock fakes on a private bus (`dbus.sh`); umockdev sysfs (`hardware.sh`); bwrap with a fake `/proc` (`procfs.sh`) | sway or labwc with `WLR_BACKENDS=headless` (`lib.sh:21-64`); golden screenshot with `grim`; virtual pointer and keyboard; output hotplug with `swaymsg create_output` (`lib.sh:160-164`); AT-SPI asserts robust to fonts; config fuzz of about 400 cases; LSan, TSan; soak |
| i3status-rust | 238 `#[test]` | `--doctor` live check | n/a (no surface) |
| ashell | 149 `#[test]` | none | none |
| ironbar | 62 `#[test]`, mostly parsers | `battery.test` mock client; `test-configs/*.corn` for manual runs | none |
| eww | 20 `#[test]` (`state/test.rs`, parsers) | none | none |
| quickshell | 9 QTest files (`src/core/test`, `src/window/test/popupwindow.cpp`, `src/io/test`) | none | none |
| cosmic-panel / applets | 0 / 4 `#[test]` | none | none |
| nwg-panel | 3 pytest files (`tests/`) | none | none |
| yambar | config tests only (`test/full-conf-good.yml`, `no-bar.yml`) | none | none |
| AGS, astal, HyprPanel | 0 found (HyprPanel: 0 `*.test.ts`) | none | none |

## 6. Lightness: at rest

No project publishes wake-ups at rest. What the code shows:

- **Polling by default**: HyprPanel polls six modules every 2 s and shells out for some of them. eww's
  `defpoll` forks `/bin/sh` every interval. Waybar's threads sleep on intervals. nwg-panel's executors
  spawn scripts.
- **Event-driven by design**: yambar waits in `poll()` on fds per module. i3status-rust runs all blocks
  on one thread. Quickshell's `SystemClock` has a precision setting, and minutes "improve battery life"
  (introduction page). ironbar aligns the clock tick to the precision of its format (CHANGELOG `d9e2171`).
- **Costs that show up only over time**: ironbar#1645 (CPU grows with each reconnect); ashell#529
  (constant CPU with a log loop in the network service); cosmic-applets#1442 (3.5 MB per window).
  Waybar's soak test is the only automated guard against growth.

## 7. The draft design, point by point

### One process

**Supported by the evidence.** Quickshell's FAQ, the cosmic failures (#655 coupled crashes, #1621 split
state, #1237/#1442 per-instance leaks multiplied) and the draft's own estimate (§3.10, +6 to 12 MB) all
point the same way. Quickshell's relaunching crash handler and i3status-rust's `execvp` show the other
half: one process is safe when a fault can **restart it whole**, quickly, with the same pid. The draft
has the guard (§2.3) and `exec_self` (§2.11). **Add**: cite cosmic-panel#655 in §3.10 as the measured
case against the boundary. Also state that a detached child (§2.4 rule 3) must never share stderr or a
Wayland socket with the shell, which is the #655 mechanism.

### Many crates

**Supported, with one warning from astal.** ironbar is splitting out `ironbar-core` and
`ironbar-ipc-types`. Wayle (HyprPanel#1193) and astal both put services in libraries without UI. But
astal's author calls putting "frontend abstractions" in the shared library a "misstep" that forced the
v3 rewrite. **Take**: the `vocab` and feature crates hold decisions and data only, no `alpheus-paint`
type and no layout. A test can pin that a feature crate does not depend on the paint crate, if the
draft's §6 does not already. **Avoid**: cargo features per module as the lightness mechanism (ironbar's
51 features). alpheus decides at run time from `Plan::of(&config)`, which is what users of a packaged
binary get.

### Leaves with an `Out` answer

**Strongly supported by ironbar#1645, a case W did not have.** ironbar's module leak is a *reference
cycle*: `setup_receiver` holds senders through `Rc<Popup>` → button → closure, and `Rc<Bar>` → window →
tree. A leaf that holds no handle to the host and returns `Out` by value cannot form that cycle. That is
the strongest argument for §2.3/§2.4. Two refinements:

1. **A lifetime for each leaf's work.** The ironbar fix is "each module a child token". In the draft a
   leaf owns no task, but it does own children (`Children` handle, §2.4 rule 3), deadlines (§2.10) and bus
   watches. When a leaf is disabled or its surface closes, `Core` must drop all of them, and a test should
   check it. eww's `currently_unused_globals` is the derivation form: work that nothing references is
   stopped in the refresh pass. Suggest a `SyncDeadlines`-like step, or an invariant test: "a leaf with no
   shown surface and no module in the `Plan` holds no child, no armed topic, no bus match".
2. **Declared outputs.** i3status-rust's `BlockPlan` declares every output and icon before running, and
   publishing anything undeclared fails. This matches the draft's closed `Out` enums. It goes further for
   the *bar cells* a leaf may emit: a declared set makes `--check`-style inspection possible without
   running the leaf.

### One session-bus owner

**Supported. Others pay for not having one.** ashell opens two session connections (mpris, tray) and a
second Wayland connection for one service. astal gives each library its own singleton. ironbar's clients
are not torn down on reload (#1645 comment). **Take** astal notifd's rule, which the draft already has in
§2.8 ("queues behind another server and never replaces it"): act as a client of the current owner while
queued. Quickshell registers the notification name only when the server object exists. That is the
draft's `Plan`-driven start, and should stay so.

### Popup host

**Supported.** ironbar's GTK4 port moved popups into one native popover mechanism (v0.18.0). Quickshell
declares keyboard focus as a property of the surface. ashell's explicit `request_keyboard`/`release` is
the bug class W flagged. Nothing found argues against the draft's derived `Facts` and its one-overlay
rule. **Add** from Waybar's suite: one test where a tooltip stays shown while its module updates, and one
where a popup or tooltip reopens after another bar's popup on a second output (`test/smoke/README.md`,
interaction tier). Both are cases Waybar had regressions in.

### Config read at start

**Strongly supported.** Every project that diffs configs into live objects paid for it: ironbar's 494
lines and leaks, eww's lost state and blinking, HyprPanel's 15 GiB spike, quickshell's subsystem and the
fixes in each release. The cheap projects re-exec. The draft already has `exec_self` that keeps the pid.
**Take**:

1. Make "apply config" a re-exec, the i3status-rust model: a socket verb or SIGUSR2 → validate the new
   file first → `exec_self`. The re-exec costs one start, about the 1 s grace, and it blinks once, as
   nwg-panel does. In return there is no reload code and no state-transfer bug. State that must survive
   (notes, notification history, clipboard pins) is already saved for a restart.
2. Validate before re-exec: a `--check` that parses `bar.toml` and prints problems. i3status-rust's
   `--doctor` is the model, but without its live run, which "performs real work: network requests,
   command execution, D-Bus calls" (`src/doctor.rs:13-14`). That would break alpheus's session-safety
   rules.
3. Theme hot-reload through one inotify instance (§2.11) is fine. It repaints and creates or destroys no
   object, the one kind of reload that worked everywhere (Waybar's `reload_style_on_change`). Keep its scope
   to colours and shape, and keep the guard test that nothing watches `bar.toml`.

## 8. What to take, and what to avoid

**Take**

- A **coverage tripwire** like Waybar's `coverage.sh`: every feature folder or `Leaves` field must be
  classified in the headless suite as rendered, faked (private bus, fake `/proc`), or skipped with a
  reason. A new feature cannot escape the suite silently. It fits §6's "the set is empty" ratchets.
- **Soak with growth checks**: Waybar samples RSS, fds, threads and children per cycle and fails on
  growth after warm-up (`soak.sh`). alpheus's memory suite checks leaks by anonymous memory. Adding
  **fds, threads and child count** and an output-hotplug and suspend churn loop would catch ironbar#1645's
  class. sway headless supports `create_output` (`lib.sh:160-164`).
- **Fakes at the system edge**: dbusmock services that vanish and return (`dbus.sh`), bwrap with a fake
  `/proc`, fake compositor IPC that replays a session (`fake_ipc.py`). alpheus already has
  `*_private_bus` tests and `proc_dir`. The "service vanishes and returns" case is worth porting to each
  bus client.
- **Hostile input caps**: Waybar refuses an oversized `RegisterStatusNotifierItem` and a dbusmenu with
  20000 entries (`tray.sh`). Check alpheus's tray and menu caps against both.
- **Work stopped by reference, not by command** (eww), and a **lifetime tree** for what a leaf started
  (ironbar#1645's fix).
- **Restart as reload** (i3status-rust, nwg-panel, Waybar in effect).

**Avoid**

- A process per applet or per output (cosmic), and per-output copies of feature state (Waybar, ironbar,
  cosmic#1621).
- Threads per module (Waybar, yambar) and multi-thread runtimes sized to the core count (ironbar, eww).
  i3status-rust shows that a bar runs fine on one thread.
- Polling a shell command for status that has an event source (HyprPanel's 2 s `BashPoller`s, eww
  `defpoll`).
- Diffing hot reload of the main config (ironbar, eww, HyprPanel).
- Shared libraries that carry UI abstractions (astal's "misstep").
- Duplicate connections: a second session bus or a second Wayland connection per service (ashell).

## Open questions (not settled by the sources)

- No project publishes wake-ups at rest or startup time. alpheus's own figures (4 wake-ups in 5 s, about
  1 ms to the launcher's first frame) cannot be compared with anything measured.
- No first-party RSS figure exists for ironbar, quickshell, AGS v3 or a single cosmic applet. Measuring
  them here would mean running GUI shells in a headless compositor. That was not done (no code, no runs).
