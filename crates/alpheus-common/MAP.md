# alpheus-common: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                   alpheus-common: the foundation the TUI and the daemon share, with no display dependency
  paths.rs                 alpheus's directories, shared by the TUI and the daemon
  temp_path.rs             A test's own temporary directory, removed when its guard drops
  text.rs                  Text from outside (a unit's description, a journal message) made safe for a terminal cell
  backends/                One interface (trait) per domain; v1 implementation = existing tools called through the injectable executor
    daemon.rs              The daemon's socket as the control center's backends use it: one request, one reply
    env.rs                 `Env`, the environment a configured path's `$VAR` is read from
    error.rs               `BackendError`, the failure of a backend as its tab shows it
    result.rs              `BResult`, what a backend answers, and the commands run for one through the executor
    set.rs                 `Backends`, every backend of the control center, and the system set built on the tools
    airplane/              Airplane mode: the radios' soft-blocks read from rfkill, and the command that changes them
      sys.rs               `SysAirplane`, the airplane switch on the rfkill tree and the `rfkill` tool
    battery/               The battery's charge limit and one-shot full charge, asked of the alpheus daemon
      client.rs            `DaemonBattery`, the client of the daemon's `battery` verbs
    bluetooth/             Bluetooth: bluetoothctl
      adapter.rs           `Bluetooth`, the adapter and its devices as the control center reads and drives them
      device.rs            `BtDevice`, a Bluetooth device as `bluetoothctl` lists it
      rules.rs             The Bluetooth rules the control center and the bar's panel both apply, decided once
      status.rs            `BtStatus`, the adapter's power and the devices connected to it
      unblock.rs           `UnblockWait`, what to do after a read of the adapter while an unblock is waited for
    brightness/            Internal screen brightness: brightnessctl (backlight class)
      ctl.rs               `BrightnessCtl`, the screen brightness read and set with `brightnessctl`
    diagnostics/           Diagnostics: systemd's own tools read through `Executor::capture`, plus the report's clipboard program
      check_result.rs      `CheckResult`, a declared check's outcome
      journal_read.rs      `JournalRead`, what a journal read brought
      no_poke.rs           `NoPoke`, the poke of a control center with no daemon wired
      poke.rs              `DaemonPoke`, the daemon asked to re-read its failed-units count
      poke_answer.rs       `PokeAnswer`, what the daemon answered to a `failed-refresh`
      socket_poke.rs       `SocketPoke`, `failed-refresh` on the daemon's owner-only launcher socket
      systemd.rs           `SystemdTools`, the diagnostics read through systemd's own tools, each read bounded
      unit_action.rs       `UnitAction`, what the Diag tab may do to a user unit
    displays/              Displays, asked of the alpheus daemon over the launcher's owner-only socket
      client.rs            `DaemonDisplays`, the client of the daemon's `outputs` verbs
    energy/                Energy: profile (powerprofilesctl) and "Keep awake", the toggle of bar.toml's `[quick] keep_awake`
      power_profiles.rs    `PowerProfiles`, the profiles through `powerprofilesctl` and the two toggles `[quick]` configures
      profiles.rs          `Profiles`, the power profiles `powerprofilesctl` lists and the active one
    kbd/                   The keyboard backlight of the control center's Home tab: the LED read, a level set
      sys.rs               `SysKbd`, the keyboard backlight read from sysfs and set with `brightnessctl --class=leds`
    network/               Network: NetworkManager via nmcli ("terse" mode -t)
      connection.rs        `Connection`, an active connection as `nmcli` lists it
      nm_cli.rs            `NmCli`, the network read and changed with `nmcli`, and the parsers of its terse outputs
      status.rs            `NetStatus`, the Wi-Fi radio's state and the active connections
      vpn_profile.rs       `VpnProfile`, a saved VPN or WireGuard profile
      wifi/                The control center's Wi-Fi list: `nmcli` read as a bounded, ordered list, and what Enter runs
        enter.rs           `Enter`, what Enter does on a network of the list
        enter_owned.rs     `WifiEnterOwned`, what Enter on a network runs through the executor
        security.rs        `WifiSecurity`, what a network asks of the person who joins it
      wifi_enter/          What Enter does on a Wi-Fi network, decided once for the control center and the bar's panel
        kind.rs            `EnterKind`, what Enter does on a network, and the one decision of it
    night/                 The night light of `[auto]`, asked of the alpheus daemon: its state, and the switch
      client.rs            `DaemonNightLight`, the client of the daemon's `night-light` verbs
    notifications/         Do not disturb: read from the file the daemon keeps, changed by asking the daemon
      client.rs            `DaemonDnd`, do-not-disturb through the daemon: its file to read, its socket to ask
      dnd_state.rs         `DndState`, what the daemon's do-not-disturb file says
    portal/                The captive portal's `Log in…`, asked of the alpheus daemon: it opens the page as the bubble's click does
      client.rs            `DaemonPortal`, the client of the daemon's `portal login` verb
    power/                 Session power
      action.rs            `PowerAction`, the four session actions, their labels and the questions two of them ask
      keep_awake.rs        `KeepAwake`, a `[quick]` toggle: the command that flips it and where its state is read
      perform.rs           `Power`, the session actions and the power menu's rows as a backend performs them
      raw_toggle.rs        `RawToggle`, a `[quick]` toggle as bar.toml writes it, and the daemon's checks of it
      session_commands.rs  `SessionCommands`, what the control center reads of bar.toml's `[quick]` and `[power]`
    settings/              The settings, asked of the alpheus daemon: what the Settings tab shows and changes
      client.rs            `DaemonSettings`, the client of the daemon's `settings` verbs
      verdict.rs           `Verdict`, what a change of a setting would do, said before it is made
    shield/                Shield, asked of the alpheus daemon: its blocked devices, the switch, and allowing one
      client.rs            `DaemonShield`, the client of the daemon's `shield` verbs
    sound/                 Sound: wpctl (PipeWire / WirePlumber)
      node.rs              `AudioNode`, an output (sink) or an input (source) as `wpctl status` lists it
      node_ref.rs          `NodeRef`, the target of a volume change
      status.rs            `AudioStatus`, the outputs and the inputs of `wpctl status`
      volume.rs            `Volume`, a node's level and whether it is muted
      wpctl.rs             `WpctlSound`, the sound read and changed with `wpctl`, and its two parsers
  center_control/          The control channel of the managed control-center window: a socket and a lock file
    busy.rs                `Busy`, the lock a managed window holds while a child tool runs, and the daemon's question
    send.rs                A request sent to a managed window, never waiting: a nonblocking connect and one write
    server.rs              `Server`, the socket a managed window serves: one short line per connection, from our own user
    show.rs                `Show`, what the daemon asks a managed window, and its one-line wire form
    token.rs               The token that names a window's socket and lock, and the private directory that holds them
  config/                  The settings read from the user's files that more than one program shares
    font.rs                The bar's `[font]` table: the type the daemon parses
    retired.rs             Keys that are on their way out, one table so the policy has a single place to read
    toggle_state.rs        Whether a configured toggle (keep-awake, night light) is on, read from its `state` setting
    toml_errors.rs         A refused TOML file's error: its line, its quoted values hidden
    center/                Optional configuration: ~/.config/alpheus/config.toml
      check.rs             `Check`, a health check declared in `config.toml`
      commands.rs          `CommandsConfig`, `config.toml`'s `[commands]` table
      diagnostics.rs       `DiagnosticsConfig`, `config.toml`'s `[diagnostics]` table, and its bounds
      keys.rs              `KeysConfig`, `config.toml`'s `[keys]` table
    power_menu/            `[power]`: the ⏻ menu's own settings and their check, shared by the daemon and the center
      entry.rs             `PowerEntryConfig`, one `[[power.entry]]` row
    terminals/             The launcher's two terminal commands, read alone from launcher.toml without linking the daemon
      window.rs            The managed window's command line: the terminal given an app id and, where it takes them, the theme's colours
  diagnostics/             Pure parsers and validators for the Diag tab, from systemd's tools' output to small typed values
    analyze.rs             `systemd-analyze blame`, parsed: one unit per line, with systemd's own time span
    crashes.rs             `coredumpctl list --json=short`
    env.rs                 `systemctl --user show-environment`: `NAME=value` lines
    journal.rs             `journalctl -o json`: one JSON object per line
    names.rs               What may become an argument: a unit name and a journal cursor, checked before any command line
    show.rs                `systemctl show` on several units, parsed: `key=value` blocks separated by an empty line
    units.rs               `systemctl list-units --failed --output=json`
    query/                 A journal read as a typed query, and the one place that turns it into `journalctl` arguments
      preset.rs            `Preset`, the tools menu's named journal filters
      priority.rs          `Priority`, the journal's severity filter
      scope.rs             `Scope`, the manager a unit belongs to
    report/                The bug report: a short text built from a fixed list of fields and nothing else
      crash.rs             `ReportCrash`, a crash as the bug report lists it
      error.rs             `ReportError`, a journal error as the bug report lists it
      host.rs              `HostFacts`, what the bug report and its redactions know of this machine and this user
      restart_loop.rs      `ReportLoop`, a unit restarting in a loop as the bug report lists it
      unit.rs              `ReportUnit`, a failed unit as the bug report lists it
      utc.rs               The bug report's times, in UTC
      redact/              The redaction half of the bug report: exact strings replaced first, then shapes
        addresses.rs       The address shapes themselves: boot ids, MACs, UUIDs, IPv4 and IPv6, each as a length from a position
        commands.rs        The commands of sudo, pkexec and doas lines, replaced whole: their arguments can hold anything
        emails.rs          The e-mail shape: a local part, `@` (or systemd's `\x40`) and a dotted domain, unit instances left alone
        exact.rs           The exact strings of the redaction: replaced in any case, or as whole words
        shapes.rs          The scan for address shapes: where one may start, and which look-alikes it leaves alone
  displays/                Displays: shared types (mode, scale, an output's setting) and application plans
    active.rs              `Active`, the setting of an enabled output, and its rotation's label
    mode.rs                `Mode`, a display mode, its refresh rate rounded to the hertz
    output.rs              `Output`, an output known to the compositor, and the short names shown for a list of them
    plan.rs                `Plan`, a change of the outputs described step by step
    scale.rs               `Scale`, an output's scale in thousandths
    step.rs                `Step`, one output's change
    geometry/              Geometry (pure, no call): relative placements ↔ absolute coordinates
      align.rs             `Align`, how a screen lines up along its reference's side
      error.rs             `GeoError`, a geometry refusal with its reason
      placed.rs            `Placed`, a screen already laid out, and the placements deduced from a layout
      placement.rs         `Placement`, where a screen is put: the origin, beside another, or at coordinates
      relation.rs          `Relation`, the side of its reference a screen sits on, and the position that gives
    profiles/              Display profiles: ~/.config/alpheus/displays.toml
      file.rs              The shape of `displays.toml` and its passage to and from the profiles
      matching.rs          `ProfileMatch`, which profile fits the plugged-in outputs
      plan.rs              `ProfilePlan`, the change that applies a profile to the plugged-in outputs
      screen.rs            `ProfileScreen`, one screen of a profile
    wire/                  The text a displays snapshot and a desired state travel in, between the daemon and the TUI
      status.rs            `Status`, what the daemon can say of its displays
      trial_end.rs         `TrialEnd`, how a trial of a displays change ended
      trial_state.rs       `TrialState`, where a trial of a displays change stands
  dnd/                     Do-not-disturb as the daemon and the control center share it: the choices offered and the state file's text
    choices.rs             The six do-not-disturb choices the quick panel and the control center's Home tab offer
    file.rs                The do-not-disturb state file's text: empty, `until <unix>` or `sharing`
  exec/                    Injectable command executor: the ONLY point through which alpheus launches a system tool
    capture.rs             The reading half of a capture: where a read is cut, how it stops, and the loop that reads
    error.rs               `ExecError`, a failure that happened before a command gave any output
    executor.rs            `Executor`, the one point through which a program is started, and the most it writes to one
    output.rs              `Output`, the result of a command run to completion
    path_dirs.rs           The directories of `$PATH`: absolute entries only, in order, each once
    scope.rs               Where a program the user asked for is started: in its own systemd scope, or bare
    stream.rs              `Stream`, the standard output of a long-running command, read as it comes
    system.rs              `SystemExecutor`, the real executor: its `Executor` methods and the process-group signals they rely on
    watched.rs             `Watched`, a program started by `spawn_watched` and held until it is reaped
    watched_child.rs       The handle of a watched program (`spawn_watched`): its pidfd, its reaped end, its pipes
    argv/                  `Argv`, a command line checked once: a program that is not blank, its arguments, no NUL
      de.rs                The reading of a command from a file: a list of strings, refused in fixed words
      error.rs             `ArgvError`, why a list of words is not a command, in words that never hold one of them
      fill.rs              Filling the placeholders of a command
      override.rs          `Override`, a command that has a default: left to it, turned off, or replaced
    captured/              `Captured`, a command's standard output read by `capture`; how it ended and its limits beside it
      end.rs               `CaptureEnd`, how a capture ended
      limits.rs            `CaptureLimits`, what a capture reads at most and for how long
    fake/                  Fake executor for tests: programmed responses, logged calls
      child.rs             `FakeChild`, one child of the fake's `spawn_watched`: what it was started with and what was done to it
      env_call.rs          `EnvCall`, a `spawn_with_env` as the fake recorded it
    spawn/                 How `SystemExecutor` starts a child and waits for it: pipes read, detached starts, watched starts
      collect.rs           The wait of `SystemExecutor::run`: a child's two pipes and its pidfd, read in the calling thread
      detached.rs          The detached starts of `SystemExecutor`: with an environment, with a standard input
      pre_exec.rs          What a child runs between fork and exec: signals unblocked, and the second fork of a detached start
      start_watched.rs     The start of a watched program by `SystemExecutor`: its child, its pidfd, its output file
  files/                   The user's files: read so that nothing blocks or grows without bound, replaced in one go
    read.rs                A file read without blocking and without growing past a cap
    replace.rs             A user's file replaced in one go: a link to it stays a link, and no temporary file is left
  launcher_ipc/            The launcher's wire protocol, shared by `alpheus-launch` (client) and `alpheus-demon` (server)
    client.rs              The client's side of the socket: one request, one reply, under a deadline
    decode.rs              Reading the protocol: the server's `RequestDecoder` and the client's `decode_reply`
    dmenu_flags.rs         `DmenuFlags`, the flags of a dmenu request
    encode.rs              Writing the protocol: a request's and a reply's bytes, every free text made one bounded line
    error.rs               `IpcError`, why a message was refused
    limits.rs              The protocol's fixed words, its size caps and how long a client waits
    lines.rs               A dmenu body cut into lines the way fuzzel does, each with its number
    reply.rs               `Reply`, what the daemon answers
    request.rs             `Request`, what a client asks the daemon over the launcher socket
    scrub.rs               Zeroing a buffer or a string that held dmenu lines, whole allocation included
    socket.rs              The launcher socket's name and its path: built here, so the client and the server cannot drift
    verbs/                 The launcher protocol's verbs, one enum per feature, each with its words and its parsing
      capture.rs           `CaptureVerb`, `--capture`'s verb
      dnd.rs               `DndVerb`, `--dnd`'s word
      dnd_end.rs           `DndEnd`, when a timed do-not-disturb ends, and its shortest and longest
      night_set.rs         `NightSet`, `night-light`'s word
      osd.rs               `OsdVerb`, `--osd`'s word
      popup.rs             `PopupVerb`, `--popup`'s verb
      quick.rs             `QuickVerb`, `--quick`'s verb
      settings.rs          `SettingsVerb`, the control center's settings verbs
      shield.rs            `ShieldVerb`, `--shield`'s verb
      timer.rs             `TimerVerb`, `--timer`'s verb, and the shortest and longest countdown
      wallpaper.rs         `WallpaperVerb`, `--wallpaper`'s verb
      center/              `CenterAsk`, `--center`'s request, and the shape its words must have
        then.rs            `CenterThen`, what `center` asks for after the tab
  local_time/              Local time with no dependency: a wall clock to a Unix time, and the local date, formatted
    clock.rs               The local time and the strftime-style formatting the bar and the lock use, with no dependency
    wall_clock.rs          The next instant the local clock reads a given time, as a Unix time
  polkit_request/          The request the polkit agent hands its prompt, and the byte format that carries it
    decode.rs              `DecodeError` and the reader of the byte format: every size is capped and checked as it is read
    identity.rs            `Identity`, a user or a group polkit lets authenticate
    probe.rs               `HelperPaths`, where polkit's authentication helper may be found, and the probe that fills it
    request.rs             `Request`, what polkit asked for, the caps of its byte format and its encoding
  process/                 What the process does to itself and learns of where it runs
    compositor.rs          Which compositor the session runs, from its environment variables
    harden.rs              The process's protections against dumps, as plain syscalls
    shutdown.rs            Clean shutdown on signal, shared by the TUI and the daemon
    terminal.rs            Whether the process runs in a terminal
  radios/                  The sysfs readers of the radios and the keyboard backlight, shared by the panel and the center
    quick_argv.rs          The exact command lines of the quick panel's radio, backlight, Wi-Fi and VPN rows
    sysfs.rs               The two checks the sysfs readers share: a plain directory entry name and a small number
    kbd_backlight/         The keyboard's backlight, read from sysfs: the first LED's brightness and its maximum
      reread.rs            `KbdReread`, a re-read of the LED the panel shows
    rfkill/                The radios' kill switches, read from the rfkill tree of sysfs
      airplane.rs          `Airplane`, what the airplane mode row shows
      kind.rs              `Kind`, the radio types airplane mode switches
      radio.rs             `Radio`, one kill switch as sysfs gives it
  secret/                  A password's only home: its locked buffer, and the wipe of any bytes that held one
    buffer/                `SecretBuffer`, a password's only home: N bytes on a locked page of their own
      page.rs              The page a password buffer owns: whole pages of the running kernel, allocated aligned to them
  settings/                What the control center can set in the daemon's configuration, as one table of keys
    keys/                  The table of keys the control center can set: one `const`, read by both sides
      class.rs             `Class`, what applying a key's change costs
      file.rs              `File`, the user's file a key belongs to
      page.rs              `Page`, where a key is drawn, with its slug on the socket and its title
      widget.rs            `Widget`, how a key is edited, with its bounds
  theme/                   Colours: 16 named roles and 7 named hues shared by the daemon and the TUI
    color_file.rs          A colour file's text read into `Roles`: the 16 roles required, a missing hue derived from the accent
    contrast.rs            WCAG 2 contrast: relative luminance and contrast ratio
    hues.rs                `Hues`, the seven named hues, and their names in field order
    mode.rs                `Mode`, which half of a theme is in effect
    mode_file.rs           The light/dark mode in effect, as the daemon publishes it for the TUI in a file
    rgb.rs                 `Rgb`, a 24-bit colour, and its `#rrggbb` form
    roles.rs               `Roles`, the 16 named roles and the hues beside them, and their names in field order
    saved.rs               The theme keys saved in the settings file, read-only, laid over theme.toml
    presets/               Compiled-in themes: fifteen families, each a dark half and usually a light half
      classic.rs           The nine families from official palettes, as `Roles`, one const per half
      own.rs               The six alpheus designs, as `Roles`, one const per half
    settings/              theme.toml, and the resolver that turns it and the wallpaper colour files into `Roles`
      mode_setting.rs      `ModeSetting`, `mode` in theme.toml, and the mode in effect once the portal has answered
      module_colors.rs     `ModuleColors`, `module_colors` in theme.toml: how much of each module takes its hue
      resolved.rs          `Resolved`, the settings and the colour files turned into `Roles`, with the lines its fallbacks say
      source.rs            `ThemeSource`, `theme` in theme.toml: a preset or the wallpaper's colour files
      theme_settings.rs    `ThemeSettings`, what theme.toml says once read: the source, the mode, the overrides, the style
      style/               `BarStyle`, `style` in theme.toml: the bar's look, named, and the parts each name is made of
        decoration.rs      `Decoration`, the decoration part of a style
        family.rs          `Family`, the Theme tab's three lines of styles
        parts.rs           `StyleParts`, the three parts a style is made of
        shape.rs           `Shape`, the shape part of a style
        surface.rs         `Surface`, the surface part of a style
  wire/                    The bodies of the control center's feature replies, between the daemon and the center
    fields.rs              `Fields`, the `key value` lines of a body, each key known and seen once
    lines.rs               `Lines`, a body read line by line, each line within its cap
    value.rs               The values of a field: the fixed words and the plain number, read and written
    battery/               The `battery` reply's body
      info.rs              `BatteryInfo`, what the `battery` reply says of a battery that can take a charge limit
    night/                 The `night-light` reply's body
      state.rs             `NightState`, how the night light is held: by the clock, or on or off until a minute
    settings/              The bodies of the control center's settings replies, between the daemon and the center
      origin.rs            `Origin`, where a settings row's value comes from, and its word on the wire
      row.rs               `Row`, one settable key as the daemon holds it
    shield/                The `shield-devices` reply's body
      blocked_device.rs    `BlockedDevice`, a device Shield blocks, as the `shield-devices` reply lists it
```
