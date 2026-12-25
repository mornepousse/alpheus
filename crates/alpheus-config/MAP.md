# alpheus-config: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                     Every config struct and its parser
  wallpaper.rs               `[wallpaper]`: the table, its checks and the colour it reads
  bar/                       `bar.toml`: every setting of the daemon, read once at start
    bar_config.rs            `BarConfig`, what `bar.toml` gives once read and checked
    errors.rs                The words of a configuration error: its line, its values hidden, and what the screen says
    keys.rs                  The keys of `bar.toml` the control center reads and sets: `get_key` and `set_key`
    module_id.rs             The bar's modules: the name `modules` spells, and the few facts the checks of `[bindings]` read
    needs.rs                 The sources a module asks for, as plain flags
    raw.rs                   `Raw`, what `bar.toml` holds section by section, and the one place the checks run
    stale.rs                 A saved value that was not applied
  commands/                  The sections of `bar.toml` for what the bar runs
    actions_config.rs        `ActionsConfig`, the `[actions]` section, and its check
    auto_config.rs           `[auto]`: which automatic behaviours are on
    binding.rs               `Binding`, what one bound button does: a command or a verb
    button_bindings.rs       The button bindings of `[bindings.<module>]` and their checks
    captures_config.rs       `[captures]` and `[shield]`, with their checks
    hooks_config.rs          `HooksConfig`, the `[hooks]` section, and its check
    night_light_config.rs    `NightLightConfig`, the hours of `[auto.night_light]`
    place.rs                 `Place`, where the machine is for the automatic rules
    shield_auto.rs           `ShieldAuto`, the `[auto.shield]` table
    shield_config.rs         `ShieldConfig`, the `[shield]` section, and its check
    verb.rs                  `Verb`, a built-in action a button can be bound to
  launcher/                  launcher.toml, optional, read at each open of the launcher
    file_action_config.rs    `FileActionConfig`, one `[[file_actions]]` table
    files_config.rs          The recent files' keys of launcher.toml: `recent_files`, `query_history` and `[[file_actions]]`
    launcher_config.rs       `LauncherConfig`, what launcher.toml gives once read and checked
    prefixes.rs              The `[prefixes]` table of launcher.toml: the keys that switch the launcher's mode
    saved.rs                 launcher.toml with the launcher keys the control center saved laid over it
    skin_tone.rs             The `:` picker's keys of launcher.toml: `type` and `skin_tone`
    source_config.rs         The `[[sources]]` tables of launcher.toml: menu scripts whose lines the launcher searches
  modules/                   The sections of `bar.toml` that say what a module of the bar shows
    battery_config.rs        `[battery]`: how the peripherals show, when the laptop warns, the charge limit
    battery_visibility.rs    `BatteryVisibility`, when the peripherals' batteries show
    clock_config.rs          `ClockConfig`, the `[clock]` section
    failed_config.rs         `FailedConfig`, the `[failed]` section
    keyboard_config.rs       `KeyboardConfig`, the `[keyboard]` section
    media_config.rs          `MediaConfig`, the `[media]` section, and its check
    network_config.rs        `[network]`: the program that opens a captive portal's login page
    passive.rs               `Passive`, how the tray draws an idle item
    privacy_config.rs        `PrivacyConfig`, the `[privacy]` section
    tray_config.rs           `TrayConfig`, the `[tray]` section, and the check of its icons
    workspaces_config.rs     `WorkspacesConfig`, the `[workspaces]` section
    resources/               `[resources]`, `[media]`, `[privacy]` and `[failed]`
      gpu_metric.rs          `GpuMetric`, what the GPU figure measures
      resource_item.rs       `ResourceItem`, one figure the resources module shows
  notify/                    The sections of `bar.toml` for what is announced: `[notifications]`, its rules and `[osd]`
    notifications_config.rs  `[notifications]`, its rules and `[osd]`
    notify_rule.rs           `NotifyRule`, one rule of `[[notifications.rules]]`
    osd_config.rs            `OsdConfig`, the `[osd]` section, and its check
    osd_kind.rs              `OsdKind`, one kind of event the OSD shows
    rule_action.rs           `RuleAction`, what a notification rule does
    rule_urgency.rs          `RuleUrgency`, the urgency a notification rule sets
  panels/                    The sections of `bar.toml` for the panels that open: quick settings, the timer, the displays, the clipboard
    clipboard_config.rs      `ClipboardConfig`, the `[clipboard]` section
    displays_config.rs       `DisplaysConfig`, the `[displays]` section
    quick_config.rs          `[quick]` and `[power]`, with their checks
    timer_config.rs          `[displays]`, `[hooks]`, `[timer]`, `[clipboard]` and `[keyboard]`
    timer_idle.rs            `TimerIdle`, what the timer module shows when no timer runs
    toggle.rs                The two toggles of the quick panel, by name
    toggle_config.rs         `ToggleConfig`, one toggle of the quick panel as the file writes it
  tools/                     The `[tools]` tables of launcher.toml: their structure, validation and bounds
    builtin_commands.rs      `BuiltinCommands`, the commands of the built-in entries
    category_config.rs       `CategoryConfig`, one `[[tools.category]]` table
    entry_config.rs          `EntryConfig`, one `[[tools.entry]]` table, and how its letters are read
    limits.rs                The bounds and the fixed words of `[tools]`
    tools_config.rs          `ToolsConfig`, the `[tools]` table
    validate.rs              The checks of `[tools]` (`validate`) and its bounds applied (`bounded`)
```
