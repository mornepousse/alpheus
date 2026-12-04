# CPU spikes: audit notes

Date: 2026-12-01. Plan: `docs/superpowers/plans/2026-12-01-cpu-spikes.md`. Spec:
`docs/superpowers/specs/2026-12-01-cpu-spikes-design.md`.

Notes on the pieces alpheus does not own, measured by the CPU suite (`tests/cpu/`). They are advice
for the owner: nothing here edits a configuration. Every figure is pc-simu, release, one run per
variant unless said.

## hyprlock

Measured with `cpu::outside::hyprlock_lock_and_unlock`: hyprlock 0.9.6 started on a disposable
headless sway (one 1280 x 720 output) with a copy of the owner's configuration, locking, then
unlocked by SIGUSR1. **The renderer there is Mesa's software one** (no GPU, EGL warns that it finds
no driver): CPU time is therefore an upper bound of what a GPU machine spends on the CPU, and the
relative figures between variants are the useful part. On the X230t the cost is its own GPU and
CPU; it has not been measured there (to do by hand, in a nested sway, by the owner).

The variant rows were made by hand: the test's copy of the configuration in the runtime directory
was edited (one setting at a time) and the test run again; the committed test runs only the first row.

| Variant of the configuration | CPU to lock | CPU of the locked screen per 2 s | PSS locked | CPU of the unlock |
|------------------------------|-------------|----------------------------------|------------|-------------------|
| as it is (screenshot background, 3 blur passes) | 404 and 411 ms (bursts 136 and 191 ms) | 1,250 ms | 199 MB | 465 and 477 ms (burst 16 to 22 ms) |
| 1 blur pass | 395 ms | 1,238 ms | 199 MB | 472 ms |
| 0 blur passes | 424 ms | 1,242 ms | 199 MB | 466 ms |
| no password field | 396 ms | 1,179 ms | 197 MB | 454 ms |
| `fade_on_empty = false` | 397 ms | 1,257 ms | 199 MB | 467 ms |
| a 4K image instead of the screenshot (3 blur passes) | 2,334 ms (burst 1,795 ms) | 1,285 ms | 236 MB | 849 ms |
| a 4K image, 0 blur passes | 2,337 ms (burst 1,795 ms) | 992 ms | 235 MB | 849 ms |
| `animations { enabled = false }` added (two runs) | 402 ms | 1,252 and 1,258 ms | 199 MB | 39 ms |

What it says:

- **Locked, hyprlock draws every frame**: about 60 frames a second, 1.25 s of CPU every two
  seconds (62 % of one core in software GL), whatever the configuration. No variant moves
  that figure by more than about a fifth (the largest drop: a 4K image with no blur, 992 ms). Its resident
  memory is 200 MB, most of it Mesa and the textures. A screen locked for hours is the cost to
  look at; the settings below cannot remove it.
- **Blur passes**: no effect with the screenshot background (0, 1 and 3 passes read the same, within
  noise), about a quarter of the locked cost with a 4K image (992 against 1,285 ms). Keep the
  passes as they are, or lower them only if you change the background to an image.
- **Screenshot**: the cheapest background by far. Replacing it by a 4K image costs one
  1.8 s burst on the lock (the image is decoded in one go, on hyprlock's only rendering thread: the
  lock appears late) and 37 MB more resident. If you want a picture, take one at the panel's size.
- **Fade**: `fade_on_empty` (the password field's fade) is invisible in these figures. The lock and
  unlock animations are not: turning hyprlock's `animations` off cuts the unlock's CPU from about
  470 to 39 ms and changes nothing else. The wait itself (about 2.4 s to lock, 2.5 to 3 s to be
  gone after the signal) stays the same with or without the animations, so it is something else
  (software GL start and stop); it is not measured on a GPU.
- The configuration sets `grace` in `general`: hyprlock 0.9.6 reports that option as unknown
  (`general:grace`), it may belong to a newer release or to another section. Check against the
  version that ships on the machines.

## polkit agent

Owner's request (2026-12-01): what does `polkit-gnome-authentication-agent-1` cost, as a step towards
leaving the GNOME pieces, and what would an agent of our own take. Read-only study: nothing was
signalled, attached to, registered on the system bus or installed.

### Measured: the running GNOME agent on the X230t

Machine: the X230t (i5-3320M, NixOS, 100 clock ticks per second). Date: 2026-12-02, about 22 h after
login. The agent runs as a systemd user service (`app.slice/polkit-gnome-authentication-agent-1.service`),
polkit-gnome 0.105 against polkit 127.

| What | Figure |
|---|---|
| CPU at rest, 10-minute window (600.02 s wall) | 2 ticks = 20 ms (utime 26→27, stime 7→8): 0.003 % of one core; at one-tick resolution, "a few wake-ups" |
| CPU since start (22 h 14 min) | 0.35 s (27 utime + 8 stime ticks): about 16 ms per hour |
| Threads | 6 |
| RSS | 28.1 MiB (28 748 kB) |
| PSS | 17.3 MiB (17 751 kB): 7.2 MiB anonymous, 9.8 MiB file, 0.4 MiB shmem |
| Anonymous (private, the part only this process pays) | 7.2 MiB (7 352 kB) |
| Distinct shared libraries mapped | 71 |
| Store closure (`nix path-info -rS`) | 296.7 MiB, of which the agent itself is 0.4 MiB |

The libraries it maps are a whole GTK 3 desktop stack for one dialog that is shown a few times a
month: gtk+3 and gdk-3, pango, cairo, harfbuzz, fontconfig, freetype, gdk-pixbuf, the at-spi2 bridge
(atk, atk-bridge, atspi), the X11 client libraries (libX11, xcb, Xi, Xrandr, Xinerama, Xcursor,
Xcomposite, Xdamage, Xfixes, Xext, Xrender) next to wayland-client, epoxy, dconf and gvfs GIO modules,
tinysparql with sqlite, json-glib, libxml2, plus polkit's `libpolkit-agent-1` and
`libpolkit-gobject-1`. The heaviest paths of its closure are gtk+3 (43.6 MB), icu4c (40.1 MB),
glibc (35.1 MB), iso-codes (23.7 MB), systemd-minimal (21.2 MB) and glib (16.1 MB). All of them are
already in the X230t's system closure for other programs, so removing the agent frees no disk; it
frees the 7.2 MiB of anonymous memory and the agent's share of the file pages.

Reading: at rest it costs no CPU worth counting; its cost is memory, about 7 MiB private and 17 MiB
PSS, resident all session for a rare dialog. Upstream is archived (GNOME GitLab `Archive/policykit-gnome`,
last release 0.105, 2011; Arch calls it "Legacy polkit authentication agent for GNOME",
<https://archlinux.org/packages/extra/x86_64/polkit-gnome/>); distributions keep it alive with patches.

### How the password reaches PAM on this machine

polkit 127 runs on the X230t with the socket-activated helper: `polkit-agent-helper.socket` listens
on `/run/polkit/agent-helper.socket` (`Accept=yes`, mode `srw-rw-rw-`) and starts
`polkit-agent-helper-1 --socket-activated` as a root service per connection. There is no setuid
wrapper in `/run/wrappers/bin` and the store copy of the helper is not setuid (`-r-xr-xr-x`).
polkit's own `libpolkit-agent-1` tries the socket first and falls back to
`/run/wrappers/bin/polkit-agent-helper-1` (strings of the library). Consequence: an agent that does
not link `libpolkit-agent-1` from polkit ≥ 127 must speak the socket form itself, or it cannot
authenticate on this machine. polkit 127's NEWS lists the setuid-free socket helper as a highlight
(<https://sources.debian.org/src/policykit-1/127-2/NEWS.md>); some distributions broke agents that
spawned the setuid path themselves
(<https://discuss.cachyos.org/t/subject-cosmic-auth-failing-polkit-agent-helper-1-missing-suid-bit-on-cachyos/20587>).

### Alternatives

Closures from the X230t's pinned nixpkgs (the `system` registry entry, polkit 127), queried from
`https://cache.nixos.org` without downloading. "Added" is what is not already in the X230t's system
closure (4 675 paths): Qt 6 and KDE Frameworks are already there for other programs, which is why
the Qt agents add little disk. Runtime memory of the alternatives was not measured (nothing started).

| Agent (nixpkgs attr, version) | Toolkit | Closure | Added on the X230t | Maintenance | Wayland |
|---|---|---|---|---|---|
| polkit-gnome (`polkit_gnome`, 0.105), current | GTK 3, C | 296.7 MiB | 0 | Upstream archived; 0.105 from 2011 | GTK 3, works, X11 libs mapped anyway |
| mate-polkit (`mate-polkit`, 1.28.1) | GTK 3, C (+ ayatana indicator) | 297.7 MiB | 0.3 MiB | MATE, maintained | GTK 3, same stack as today |
| cmd-polkit (`cmd-polkit`, 0.3.0) | none of its own: talks JSON lines over stdin/stdout to any command (rofi, fuzzel, a script) | 296.4 MiB (its store references include gtk3) | 0.1 MiB | Small, active (<https://omarcastro.github.io/cmd-polkit>) | Whatever the front-end is |
| soteria (`soteria`, 0.3.1) | GTK 4, Rust (relm4, zbus 5) | 989.7 MiB | 6.5 MiB | Active, small (<https://github.com/imvaskel/soteria>) | Native GTK 4; knows `/run/polkit/agent-helper.socket` (`socket_path` in its binary) |
| lxqt-policykit (`lxqt.lxqt-policykit`, 2.4.0) | Qt 6 Widgets, polkit-qt | 775.0 MiB | 1.7 MiB | LXQt, maintained | Qt 6 Wayland |
| hyprpolkitagent (`hyprpolkitagent`, 0.1.3) | Qt 6 QML + KDE Frameworks, gstreamer | 1.6 GiB | 1.3 MiB | hyprwm; 0.2.0 exists upstream (<https://archlinux.org/packages/extra/x86_64/hyprpolkitagent/>) | Native, Hyprland-oriented, needs hyprland-qt-support |
| polkit-kde-agent-1 (`kdePackages.polkit-kde-agent-1`, 6.6.6) | Qt 6 QML + KDE Frameworks | 1.1 GiB | 0.4 MiB | KDE Plasma, maintained | Native |
| pantheon-agent-polkit (`pantheon.pantheon-agent-polkit`, 8.0.2) | GTK 4 + libadwaita + granite | 998.5 MiB | 1.9 MiB | elementary, maintained | Native |

Not in nixpkgs, noted as prior art only: mini-polkit (a small C agent reading the password from
stdin, meant for rofi or dmenu) and the cmd-polkit front-ends rofi-polkit-agent and fuzzel-polkit-agent
(<https://github.com/czaplicki/rofi-polkit-agent>, <https://codeberg.org/autune/fuzzel-polkit-agent>).

What to expect at run time (expected from the toolkits, **not measured**: no candidate was started):
a Qt 6 QML agent (hyprpolkitagent, polkit-kde-agent) loads QtQuick and KDE Frameworks for one dialog
and is not expected to be lighter than today's GTK 3 agent; mate-polkit is the same GTK 3 stack under
a maintained name; soteria (GTK 4) trades GTK 3 for GTK 4. cmd-polkit has no window of its own (its UI
is a command started only when a prompt is due), but its store references include gtk3 (checked
2026-12-02 against the binary cache), so whether its resident process maps GTK is open. The figure
that settles it is the same `smaps_rollup` read on a candidate started by the owner in his session.

### The minimum an agent needs

From the D-Bus interfaces (<https://polkit.pages.freedesktop.org/polkit/eggdbus-interface-org.freedesktop.PolicyKit1.AuthenticationAgent.html>,
<https://freedesktop.org/software/polkit/docs/latest/polkit-agents.html>) and polkit 127's agent library:

1. **System bus, register.** Call `org.freedesktop.PolicyKit1.Authority.RegisterAuthenticationAgent`
   (`/org/freedesktop/PolicyKit1/Authority`) with the subject `("unix-session", {"session-id": <id>})`,
   a locale and the object path where the agent exports its interface. One agent per session:
   registration fails while another agent holds the session, so a swap means stopping the old one
   first. `UnregisterAuthenticationAgent` on exit.
2. **Export `org.freedesktop.PolicyKit1.AuthenticationAgent`.** `BeginAuthentication(action_id,
   message, icon_name, details, cookie, identities)` (signature `sssa{ss}sa(sa{sv})`) is a method
   whose reply is held until the attempt ends: reply empty on success, the error
   `org.freedesktop.PolicyKit1.Error.Cancelled` when the user dismisses. `CancelAuthentication(cookie)`
   is called by polkitd when the caller goes away; the dialog must close.
3. **Identity choice.** `identities` lists `unix-user` (and possibly `unix-group`) entries: with
   `wheel` admins it can be several users. A minimal prompt picks the current user when listed,
   otherwise the first, and lets the user switch.
4. **The helper, not the agent, checks the password.** The agent connects to
   `/run/polkit/agent-helper.socket` (or, on an older polkit, spawns the setuid
   `polkit-agent-helper-1`), sends the chosen user name and the cookie, then runs a line protocol:
   the helper writes `PAM_PROMPT_ECHO_OFF <prompt>`, `PAM_PROMPT_ECHO_ON`, `PAM_ERROR_MSG`,
   `PAM_TEXT_INFO` lines, the agent answers prompt lines with the typed text, and the helper ends
   with `SUCCESS` or `FAILURE` (strings of `libpolkit-agent-1`). The helper, running as root, reports
   the result to polkitd (`AuthenticationAgentResponse2` requires uid 0); the agent then returns from
   `BeginAuthentication`. The exact handshake order of the socket form is to be read in polkit's
   `polkitagentsession.c` at design time. soteria implements this in Rust over zbus and is the
   closest code to read.

What an alpheus prompt would reuse:

- D-Bus: alpheus does **not** depend on zbus; it uses dbus-rs over libdbus (workspace `Cargo.toml`),
  already holds a system bus connection on its D-Bus thread (NetworkManager, UPower, BlueZ), which
  today only subscribes and exports nothing. The object-server code exists on the **session** bus (the
  tray's StatusNotifierWatcher, `session_bus/watcher.rs`). Exporting the agent interface on the system
  bus costs no new dependency but is new work; a held method reply on that blocking thread is the
  point to design.
- A keyboard-exclusive layer-shell surface: the launcher (`launcher/surface.rs`), the popups
  (`popup.rs`) and the notes surface already take the keyboard exclusively; a password line with
  masked echo is a small variation.

What it would add:

- the agent's object and its registration on the system bus, with the session id from logind;
- the helper socket protocol (a Unix stream, a few lines of text), with the password kept out of every
  log line and buffer zeroed after use (guardrails: no action id, user name or prompt text in logs);
- an identity picker for multi-admin machines;
- interaction with the session lock: a layer-shell overlay is not shown above an
  `ext_session_lock` surface, so a prompt that arrives while hyprlock holds the screen must wait or be
  cancelled, and a prompt must not steal the keyboard from a fullscreen game without a visible
  surface;
- the cost model: inside the resident daemon it adds nothing at rest beyond a registered object
  (no thread, no timer), which is the only way it beats cmd-polkit; but it makes alpheus a system
  piece, against the 2026-10-11 refocus.

### Recommendation for the owner

1. **Now, a swap in nixos-config (his change):** drop polkit-gnome. If he wants a ready dialog,
   **mate-polkit** is the zero-risk swap but is the same GTK 3 weight; **soteria** is the maintained,
   Wayland-native, polkit-127-aware choice (GTK 4, 6.5 MiB added on disk, memory to measure). The
   option expected to be lightest is **cmd-polkit with a fuzzel or rofi front-end**: no window of
   its own, the prompt only exists while asked (expected, not measured; its package references
   gtk3, see above). Avoid the Qt/KDE agents (hyprpolkitagent,
   polkit-kde-agent, lxqt-policykit) on the X230t: QtQuick and KDE Frameworks for one dialog.
2. **Later, if he decides to:** an alpheus agent is feasible with what the daemon already has
   (system bus, object server, exclusive keyboard surface); the new work is the helper socket
   protocol, identity choice and the lock interplay. A middle path that keeps alpheus out of the
   system role: `alpheus-launch` as the front-end command of cmd-polkit (JSON lines on stdin and
   stdout), which needs no system bus code in alpheus at all. Either way it is the owner's call, for
   a later design session.

## Heavy gestures

Task 16. Where the CPU of the gestures with the highest burst, then total, goes. Figures are the
CPU suite's (pc-simu, release, `docs/measurements.md`, "CPU budgets (2026-12-01)"); the frames are
one `perf record` of one run of each gesture.

### Method

- The hook: `CPU_PERF=1`, read by the CPU suite's sampler only (`tests/common/cpu.rs`, `perf_gate`).
  Before and after the measured gesture the test prints `cpu-perf: daemon pid N, before: touch FILE`
  and waits for that file (`$TMPDIR/cpu-perf-<before|after>-<pid>`, polled every 50 ms). A file, not
  stdin (not usable under cargo test) and not a FIFO (a `touch` is all an ssh session needs, and a
  script can do it). `perf record -p <pid>` is attached before the first touch and stopped
  before the second.
- A daemon start is recorded from its first instruction: `ALPHEUS_DEMON_UNDER_TEST` points at a
  two-line `sh` script that waits for the same `before` file (`$$` is its PID, kept by `exec`) and
  then `exec`s the daemon; perf, attached to the PID while the script waits, follows the exec.
- Command: `perf record -q -e cycles:u -F 20000 --user-callchains --call-graph dwarf,16384 -p <pid>`.
  **`--user-callchains` is required** on pc-simu (`perf_event_paranoid` 2, perf 7.2.8): without it
  `-g` or `--call-graph dwarf` with `cycles:u` fails with "Failure to open event". Build:
  `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=false`, in its own
  `CARGO_TARGET_DIR`; no `Cargo.toml` change.
- What perf does not see: **user space only** (`cycles:u`): page faults, `mmap`, syscalls and
  the kernel side of `fork` are missing, so a profile's burst is shorter than the suite's (the Super+X
  burst: 4.5 ms in the profile against 5 to 8 ms measured). `perf record -p` also follows the
  children (the `sh` scripts the Super+X panel runs; the tables below count the daemon's own
  threads only). Percentages are of the burst's samples, inclusive, read from `perf script`
  (the longest run of one thread's samples without a gap over 0.4 ms).

### Super+X panel open (16.8 ms total, burst 8.1 ms)

Two bursts on the main thread, in the order they happen:

1. **4.5 ms in the profile**, the `Request::Tools` handler (`request_now` → `launcher_open`):
   - 59 % `keyboard_acquire` → sctk `get_keyboard_with_repeat` → `xkb_compose_table_new_from_locale`:
     `parse_file`, `lex`, `xkb_keysym_from_name`, `strcmp`: **the Compose file of the locale is parsed
     at every launcher open**, because `keyboard_release` drops the keyboard (and sctk builds the
     table inside the keyboard) each time the launcher closes.
   - 27 % `tools_builtin_states` → `quick::state::read` and `known_builtin_states`: `statx`,
     `theme::settings::read_capped`, `process_running` (a `/proc` scan), on the main thread, inside
     the request.
2. **2.3 ms**, `launcher_draw` on the first `configure`: 49 % `paint_boxed` → `Fonts::glyph` → swash
   `scale_outline_impl` → skrifa **TrueType hinting** (`hint::engine::Engine::run`, the bytecode
   interpreter): every glyph of the panel rasterized for the first time (a cold glyph cache).

Suspected cause: the Compose table is a per-open cost by design (the keyboard is released to
free its memory). Proposed fixes, by gain:

| Fix | Gain | Cost | Visible |
|---|---|---|---|
| Keep the `wl_keyboard` bound between launcher opens (or only release it after a long idle, which needs a timer: not wanted) | 2.7 ms of the first burst, every open after the first | RAM of the Compose table held at rest: **not measured**, to measure first (`smaps` of the daemon with and without); the release logic and its guardrail tests change | No (same keys, same repeat) |
| Hinting off for the panel's glyphs, or a pre-rendered glyph atlas for the digits and ASCII | most of burst 2 (2.3 ms), 7 to 12 % of every gesture that draws | none in RAM for "off"; a few KB for an atlas | **Hinting off changes the rendering of the text** (sharpness at small sizes): the owner's call |
| `tools_builtin_states` after the first frame instead of before it | about 1.2 ms off burst 1 | code only | Maybe: a toggle shown "unknown" for one frame; look before deciding |

#### 2026-12-03: the first open on the X230t (after Lot 5, Lot 6 measurement)

Figures, X230t (i5-3320M), release, `super_x_panel_open_cpu` on `08d3961a`, 15 runs over two
sessions: burst 5.4 to 17.1 ms, **bimodal** (about 6 to 8 ms, or 10 to 17 ms; median of the
Lot 6 runs 15.1 ms), total 27 to 40 ms. The reopen on the same binary: burst 5.8 to 10.8 ms, total
25 to 33 ms. pc-simu: burst 6.3 ms (open), 5.0 ms (reopen).

What the test's seat is: the open test runs on a seat **without a keyboard** (no virtual keyboard is
created), so no `wl_keyboard` is bound and no Compose table is parsed (`a42b66b9`); the reopen test
holds a virtual keyboard, and its first open binds it, so only the second open is measured. The open
test therefore measures what a first open costs without the keyboard: the request and the first
frame.

Profile (`perf record -e cycles:u -F 20000 --user-callchains --call-graph dwarf,16384 -p <pid>`,
six captures, the 15.6 ms run read here; a profile is about 1.3 times a run, perf's own overhead):
the main thread has two pieces, back to back in the bad runs:

1. `Request::Tools` in `request_now`, about 2.6 ms: `LauncherConfig::load` (`read_to_string`,
   `toml::de::parser::parse_document`: 9 % of the burst, the launcher.toml of 40 entries parsed at
   every open), `tools_catalog`, `tools_builtin_states` (`quick::state::read`, 3 %).
2. `launcher_draw` on the first `configure`, about 9 ms against 3 ms for the reopen's: **a cold
   glyph cache**. `Fonts::paint_boxed` (36 %) → `Fonts::glyph` → swash `scale_outline_impl` → skrifa
   `FreeTypeScaler::load` → TrueType hinting `Engine::run` (33 %, bytecode interpreter), and
   `Fonts::shaped_at` → cosmic-text `Buffer::shape_until_scroll` → `shape_fallback` / harfrust
   (15 %): every glyph of the panel is shaped, hinted and rasterized once, the first time.

Cause: the reopen is cheap because the glyph and shape caches are warm; the first open pays for the
whole panel's glyphs. The burst is bimodal because the two pieces (about 6 ms and about 8 ms on the
X230t) merge into one burst when sway's `configure` answers within the sampler's gap, and split into
two bursts of 6 to 8 ms when it does not. A merged run is 13 to 17 ms.

Fixes and what each costs:

| Fix | Gain | Cost | Visible |
|---|---|---|---|
| Hinting off for the glyphs (the DISABLE_HINTING flag of the cache key) | tried locally, not kept: 3 runs each back to back on the X230t, open burst 5.4 to 9.7 ms on the base against 7.4 to 12.8 ms with it, total 31 to 38 ms against 31 to 36 ms: **no gain a run can show** | none | yes (text rendering), and the owner's call of 2026-12-02 keeps hinting |
| Warm the glyph and shape caches before the first open (after the first bar paint, or at the first idle) | moves 6 ms (X230t) out of the open | resident RAM for the panel's glyphs held at rest (bounded by `MAX_CACHE`, not measured), and the same work added to the start's burst (3.9 ms on pc-simu today) or a deferred step; the owner's "RAM not raised" and "no timer" lines | no |
| Draw the panel in two frames (chrome, then the entries) | splits the 13 to 17 ms burst into two | one more frame and a changed look at the open | yes |
| Cache the parsed `LauncherConfig` by mtime | about 1.2 ms (X230t) of piece 1 | the parsed config resident (tens of KB) | no |
| Record the gesture in `KNOWN_SPIKES` with the owner's written decision | none | none | no |

None of the invisible fixes brings the merged burst under 5 ms on pc-simu without raising resident
RAM or adding work at start: the stop rule of Task 17 applies, no code change.

### Daemon start, 3 outputs (8.5 ms total, burst 6.5 ms)

The profile is of `startup::build_app` and the first paint; the burst is 9 ms wall in the
profile (user space) on the main thread:

- 54 % `build_app` → `Fonts::from_dir` → `fontdb::load_fonts_dir` → `load_font_file` →
  `parse_face_info`, `canonicalize`, `munmap`: the **inventory parses every file** of the font
  directory (`ALPHEUS_POLICES`: 100 files, DejaVu Sans Mono and all the JetBrains Mono Nerd Font
  weights, 230 MB mapped), and keeps four. 16 % are `canonicalize` (a `readlink` per path component).
- 13 % first `paint_bar` → `Fonts::glyph` → hinting (as above).
- 14 % the dynamic linker (`_dl_relocate_object`): the process image, not ours.

Proposed fix: before parsing, keep only the files whose name starts with a wanted family (a
glob on `DejaVuSansMono*`/`JetBrainsMonoNerdFont*`, or the family name with spaces removed), the
rest never opened. About 4 ms of the 9, so the burst falls from 6.5 to about 3.5 ms. Cost: about
20 lines in `alpheus-paint/src/fonts.rs`; a font whose file name does not match its family falls
back to the full scan. Visible: no (the same faces are kept). It runs once, at login: the
least pressing of the five.

### Launcher typing `entry-1999` (7.2 ms total, burst 2.6 ms) and `:smile` (6.3 ms, burst 3.0 ms)

The burst is **not the typing**. 32 % (typing) and 34 % (`:smile`) of the samples, and 80 % of the
longest burst, are `SeatHandler::new_capability` → `keyboard_acquire` → the same
`xkb_compose_table_new_from_locale`: `wtype`, which drives the test, creates a virtual keyboard,
the seat announces its capability again, and the daemon re-binds its keyboard and parses the Compose
file. A real user meets it when a keyboard is plugged in or a virtual keyboard appears (an input
method, `wtype`), rarely. Same fix as above (keep the keyboard): it removes it.

What the typing itself costs: 0.4 to 0.7 ms per key, each in `launcher_key` → `Ranker::rank`
(2,000 entries): 14 % of the samples in `ranker::finish`, 10 % in `fold` (`to_lower_case` on both
sides of every `folded_eq` comparison), 21 % in `launcher_draw` → `paint_boxed`. Proposed fix:
lowercase each entry once when the list is built (or compare ASCII bytes with
`eq_ignore_ascii_case` when both sides are ASCII). About 0.1 to 0.2 ms per key, nothing over one
frame. Visible: no. Cost: one more `String` per entry (about 10 to 30 KB for 2,000 entries, to
measure) or none for the ASCII path. `:smile`: 14 % `rank_emoji` (`CharSearcher::next_match`, a
substring search over the emoji table at each key); no fix proposed, 0.1 ms a key.

### Twenty notifications (7.6 ms total, burst 0.9 ms)

No burst: 0.4 ms per notification. 36 % `bubbles_draw` (25 % `bubbles_sync`), of which 21 %
`Fonts::glyph` and 12 % hinting `Engine::run` (glyphs of "Message N" rasterized before the cache
holds them), and 21 % the D-Bus read/dispatch in libdbus (`_dbus_connection_read_write_dispatch`,
header and body validation of the incoming message). Same lever as above for the glyphs (hinting
off or an atlas): the owner's call. Nothing else worth a change: the total is a regression
guard, not a spike.

### Ranking of the fixes by gain

1. Keep the keyboard bound between opens: removes the biggest slice of the Super+X burst (2.7 of
   4.5 ms), the whole typing and `:smile` bursts (3 ms) and the burst a keyboard plug causes. RAM
   to measure first. Not visible.
2. Font inventory by file name: about 4 ms of the 9 ms start. Not visible. Login only.
3. Glyph hinting off or atlas: 2.3 ms of the Super+X first frame and a third of the notification
   and launcher draw time. **Visible (text rendering): owner's call.**
4. Super+X states after the first frame: about 1.2 ms. Maybe visible (one frame).
5. Ranker comparison without lowercasing per compare: 0.1 to 0.2 ms a key. Not visible.

None of the five brings a burst under the 8 ms line by itself except 1 on the launcher gestures; the
Super+X burst needs 1 and 3 or 4 together.

### Output unplug: who moves HEADLESS-1 to (0, 0)?

**The daemon does; sway does not.** Evidence (a scratch test on pc-simu, not kept: the daemon run with
`WAYLAND_DEBUG=1` through `ALPHEUS_DEMON_UNDER_TEST`, sway's `get_outputs` read every 50 ms):

- Sway leaves HEADLESS-1 at (1920, 0) from the unplug to t = 461 ms, and at (0, 0) at t = 512 ms.
- The protocol log shows, at exactly the end of the debounce (500 ms after the head's `finished`):
  `create_configuration`, `enable_head`, `set_mode`, **`set_position(0, 0)`**, `set_transform`,
  `set_scale`, **`apply()`**, then sway's `position (0, 0)` event.
- Cause: `geometry.rs` shifts every layout so that its top-left corner is (0, 0), so the profile
  "Alone" (`placement = { x = 1920, y = 0 }` for a lone screen) is the target (0, 0), not (1920, 0).
  The head is at (1920, 0) after the unplug, so `is_noop` is false and `evaluate` takes the
  `Some(t)` arm, a real `send` (and `note_auto(true)`: it counts towards the 3 automatic applies
  per set per minute). The `is_noop` arm's comment ("nothing sent"), `drive.rs:132` and
  `memory/res_priv_disp.rs:525-526` describe a case (the head already where the profile puts it) that
  this fixture never reaches.
- The `is_noop` branch is itself right: `send` returns no `Action::Send` when the targets change
  nothing (`send_as`'s `noop`), so "returns `self.send(...)`" is how it records the profile as
  applied without sending.
- Consequences for Task 17, none for the daemon's code: (a) `drive::hotplug`'s wait for (1920, 0)
  after the unplug is satisfied within 3 ms, before the debounce, so it does not wait for the
  apply: wait for (0, 0) with no trial instead, and correct the three comments; (b) from the
  fourth cycle of a minute the unplug set `{HEADLESS-1}` hits `too_many_applies`, so the apply is
  skipped (and a skip line logged) and the head stays at (1920, 0): the memory suite's hotplug
  cycles are faster than that, so check that a cycle past the third still ends where it should;
  (c) the `Output unplugged` budget (0.2 ms, wait 2.5 ms) is measured with the apply included.
