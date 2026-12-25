# alpheus-center: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                        The `alpheus` crate: the terminal control center (sub-project 1, see docs/SCOPE.md)
  fuzzy.rs                      A small fuzzy search for the command palette and the lists' filter
  app/                          The control center's `App` and everything that changes it: `center/`
    center/                     The control center's state and logic: the `App` that every input changes
      commands.rs               What a command, a toggle, Enter and the adjust keys do to the app and the worker's queue
      navigation.rs             Which tab is shown and which item has the focus: switching tabs, moving the focus, the search
      pending.rs                The actions sent to the worker and not yet answered, and the reads they hold back
      refresh.rs                The rule that decides what is read again and when: the clock tick, the focus, the failed domains
      sliders.rs                What the slider rows show: a slider's value, mute and label, and the audio node behind it
      input/                    What a key or the pointer does to the `App`: the key table applied, the mouse, the palette
        keys.rs                 The keyboard: which part of the `App` a key press goes to, and what the keys mean there
        mouse.rs                The mouse: a click, a drag or a wheel turn, looked up in the regions recorded when the screen was last drawn
        palette.rs              The command palette (Ctrl+P): what matches the typed query, and running the chosen entry
      run/                      The real program: the terminal, the worker thread, the event loop and the external tools
        control.rs              `Control`, the managed window's control socket and its busy flag
        flow.rs                 `Flow`, whether the loop goes on, and one turn of it
        foreground.rs           A command that takes the window for itself, with a prompt of its own
        front.rs                `Front`, what the loop needs from the terminal
        managed.rs              The managed control center (`alpheus --managed <token>`), served over a control socket by the daemon
        options.rs              `Options`, the command line of the control center, parsed
        terminal.rs             The terminal front: ratatui's drawing and crossterm's input in the control center's own window
        updates.rs              What the worker's answers do to the `App`
      tabs/                     Each tab's own state and what its rows do
        bluetooth.rs            The Bluetooth tab's items: the switch, the paired devices, and the button that opens the tool
        home.rs                 The Home tab's items: two sliders, three or four switches and the energy profile
        power.rs                The Power tab's items: the charge limit button when the daemon offers it, then one button per session action
        sound.rs                The Sound tab's state: which outputs and inputs it lists, and what choosing one does
        appearance/             The Theme tab's state and logic: the theme list, the choices made on it and the write of them
          focus.rs              `Focus`, the row of the Theme tab that has the focus
          input.rs              What the keys and the clicks do on the Appearance tab: move the cursor, step a row, apply a click
          open.rs               What the Appearance tab reads when it is shown
          saved.rs              What the Appearance tab does with the daemon's settings, when `theme.toml` cannot take a choice
          write.rs              What the Appearance tab writes to theme.toml on Enter, and what `Dirty` says about it
        diagnostics/            The Diag tab's state: what `systemctl`, `coredumpctl` and the health checks last said
          compositor_health.rs  `CompositorHealth`, the compositor the health read found
          diag_item.rs          `DiagItem`, a row of the Diagnostics tab
          health_inputs.rs      `HealthInputs`, what the health rows are made from, and the rows
          health_read.rs        `HealthRead`, what the health section reads from the session, and its one read
          health_row.rs         `HealthRow`, one line of the health section
          overview.rs           The Diag overview's rows, the views opened over it, and what Enter or a click on a row does
          reads.rs              What the Diag tab asks of the worker, and what it does with the answers: the reads, F5, the health rows
          section.rs            `Section`, one block of the Diagnostics tab: its data and whether it is folded
          units.rs              What the Diag tab does to a unit: restart or reset it, run a system unit's action, report the outcome
          view.rs               `View`, what the Diagnostics tab shows in place of its list
          wayland_health.rs     `WaylandHealth`, whether the Wayland socket of the environment answers
        displays/               The Displays tab's state and logic: profiles, outputs, their settings panel and the trial
          keep.rs               `Keep`, the "Keep these settings?" dialog
          night.rs              The Displays tab's night light row, cycled with ←/→ and sent as `night-light auto|on|off`
          outputs.rs            The outputs the Displays tab knows, and switching one on or off
          panel.rs              The settings panel's draft and the "Save current" dialog: plain data, no logic
          placement.rs          The Displays tab's placement, pure: how a choice reads, which panel fields show, the output labels
          profile_bar.rs        The Displays tab's profile bar: moving along it and applying a profile
          save.rs               Saving the screens as they are now as a profile: the name entry, the replace question, the file
          save_dialog.rs        `SaveDialog`, the dialog that names a profile to save
          trial.rs              `Trial`, a trial in progress: applied, not kept yet
          trial_flow.rs         The Displays tab's trial: sending a plan, the "Keep these settings?" box and its answer
          follow/               How the Displays tab follows the daemon: its reads, the worker's answers and the countdown
            answers.rs          What the Displays tab says and does when the worker answers a try, a keep or a revert, and as time passes
            reads.rs            What the Displays tab does with the daemon's reads: the outputs, how its trial stands, a queued profile
          settings_panel/       The settings panel of an output: its fields, its choices, opening it and editing it
            edit.rs             Editing the open settings panel: moving between fields, changing a value, the mode search, Apply
            open.rs             Opening the settings panel of an output, the modes and references it offers, and its draft's plan
            panel_field.rs      `PanelField`, a field of an output's panel
            place_choice.rs     `PlaceChoice`, where an output goes when it is placed
        journal/                The journal view of the Diag tab, as state: the request, the entries held and the follow
          entries.rs            What the journal view holds and shows: the entries kept, the filter, the scroll window
          held.rs               `Held`, one entry held with its text folded for the filter
          keys.rs               What the keys and the wheel do on the journal view: filter, unit picker, priority, follow, scroll
          load.rs               `Load`, what the journal's view is waiting for
          picker.rs             `Picker`, the list a journal filter is picked from
          reads.rs              What the journal view asks of the worker and does with its answers: open, tick, reread, take
          scroll.rs             `Scroll`, where the journal's view stands in its entries
        network/                The Network tab's items: the Wi-Fi switch and the button that opens the network tool
          airplane.rs           Airplane mode in the Network tab: the first row, the same switch as the quick panel's
          shield.rs             The Network tab's Shield section: a switch and, while Shield is on, the USB devices it blocks
          vpn.rs                VPN profiles in the Network tab, one item each
          wifi.rs               The Wi-Fi list of the Network tab: the networks in range, one item each, and `More…`
        report_views/           The boot report and the bug report: two read-only views of the Diag tab
          boot_read.rs          `BootRead`, the two reads of the boot view
          boot_view.rs          `BootView`, the boot times shown in the Diagnostics tab
        settings/               The Settings tab's state: four pages of the daemon's saved settings
          land.rs               The palette's settings: one entry per key, named by its label
          lists.rs              The lists of the Settings tab: a sub-list of rows under the key's own, saved whole after each change
          night.rs              The night light's group on the Automations page: one row that opens on its fields, by mode
          picker.rs             The picker of `Add a rule…`: the apps of the notification history, newest first, then `Other…`
          reset_target.rs       `ResetTarget`, what a reset of the Settings tab clears
          rows.rs               What a row of the Settings tab shows and what a step of it sends, as pure functions
          rules.rs              The per-app rules of the Notifications page as a list of rows
          setting_item.rs       `SettingItem`, a row of the Settings tab
          settings_answer.rs    `SettingsAnswer`, what the daemon answers to a `SettingsOp`, and the one call
          settings_op.rs        `SettingsOp`, a change the Settings tab asks the daemon for
          tab.rs                `SettingsTab`'s methods: load a reply, rebuild the rows, change page, read a row, list the items
          act/                  The Settings tab's `App` methods: keys, the worker's replies, resets
            keys.rs             What the keys do on the Settings tab: change page, activate, toggle, adjust a row
            reset.rs            What the Settings tab does to reset a row or a page, and to show a page as TOML
            updates.rs          What the Settings tab does with the worker's replies: rows, answers, the end of a change, the tick
          edit/                 The two boxes of the Settings tab: the text box and the read-only view of a page's TOML
            target.rs           `Target`, what a text box of the Settings tab edits
            toml_view.rs        `TomlView`, the settings file shown as text
          pages/                The four pages of the Settings tab: which rows each shows
            automations.rs      The Automations page's rows: the page's keys as `generic` makes them, plus a few of its own
            bar.rs              The Bar page's rows: the table's keys of the page, as `generic` makes them
            launcher.rs         The Launcher page's rows: the table's keys of the page, as `generic` makes them
            notifications.rs    The Notifications page's rows: the bubbles' keys, the rules, the failed-units notice, the OSD's
  input/                        Keys turned into actions: a chord, and the table that says which action it is
    chord.rs                    `Chord`, one key with its modifiers, written and read as text ("ctrl+p", "shift+tab", "f1")
    keymap.rs                   The key table: which key press is which `Action`
  look/                         The control center's look: its colours, the shape of its controls, and the theme file the Theme tab writes
    entry.rs                    `Entry`, one line of the Theme tab's list: the wallpaper, then every preset under its display name
    shape.rs                    `Shape`, how the controls are cut: the bar's `style` of theme.toml, read for the control center
    theme.rs                    The control center's theme: the shared resolver's answer as ratatui colours
    theme_file.rs               The Theme tab's data and its one write: the theme list, and `theme.toml`'s lines edited in place
    writable.rs                 `Where` a choice of the Theme tab is kept: theme.toml when it may be written, else the daemon's settings
  run/                          The program: the tools a tab hands the terminal to
    tools/                      Opening an external tool inside the control center's own window
      crossterm_screen.rs       `CrosstermScreen`, the real screen, driven through crossterm
      hand_over.rs              The hand-over itself: the screen given up, the tool run, the screen taken back
      launcher.rs               `Launcher`, what runs a program in the foreground
      newt.rs                   The colours newt tools open with, unless the user set their own
      process_launcher.rs       `ProcessLauncher`, the real launcher: the program run and waited for, Ctrl+C kept from the control center
      screen.rs                 `Screen`, the terminal the control center gives up and takes back
    worker/                     The worker thread: the one place that runs the backends while the program is up
      diag_read.rs              `DiagRead`, one read the Diag tab asks for
      diag_result.rs            `DiagResult`, what a Diag read gave
      domain.rs                 `Domain`, one thing the worker reads, and the tabs that show it
      env.rs                    `Env`, the environment the health checks read, given to the worker and never read by it
      fetch.rs                  The reads: one domain, or one Diag read, read through the backends
      op.rs                     `Op`, one action the worker runs, and the domains it touches
      perform.rs                One action run through the backends
      request.rs                `Request`, what the `App` asks the worker
      update.rs                 `Update`, what the worker answers
  state/                        The plain data every part of the control center reads: the tabs, the items, what is open, what was read
    data.rs                     `Data`, what the worker has read
    labels.rs                   The words of the control center's actions, and the domain each read answers, kept out of `mod.rs`
    loadable.rs                 `Loadable`, a value the worker may not have read yet
    search.rs                   `Search`, the list filter
    status.rs                   `Status`, the last message, error and warning
    tab.rs                      `Tab`, one of the nine tabs
    tab_spec.rs                 The per-tab facts that are plain data: one `TabSpec` row per `Tab`, in tab order
    toast.rs                    `Toast`, a message that goes away
    intent/                     What the user asks for: a key's intent, a command, a tool to open
      action.rs                 The control center's vocabulary: tabs, intents (`Action`), commands (`Command`), tools, palette entries
      command.rs                `Command`, what a key, a click or the palette makes happen
      external.rs               `External`, a tool opened in the control center's window
    item/                       `Item`, what can be focused in a tab
      slider_id.rs              `SliderId`, which slider
      toggle_id.rs              `ToggleId`, which switch, and its label
    overlay/                    `Overlay`, what is open over the tab
      asked.rs                  `Asked`, what a confirmation asks about
      confirm.rs                `Confirm`, the open confirmation
      palette.rs                `Palette`, the open command palette: its query and the selected row
  ui/                           The control center's frame and the controls every tab draws with
    controls.rs                 The rail layout's controls: hued headings, knob gauges, ON/off switches and glyph buttons
    digits.rs                   The block digits of Home's dashboard clock, a 3×5 font drawn three cells tall with half blocks
    draw.rs                     Bounded writes into the terminal buffer: `put`, `clear`, `centered` and `truncate`
    hit.rs                      The clickable regions: what the drawing records and what the mouse looks up
    hit_map.rs                  `HitMap`, the regions of one drawn screen: what the drawing records and the mouse looks up
    ink.rs                      The theme's shape (the bar's `style`) applied to the control center's controls
    overlays.rs                 The overlays and the corner messages: help, the command palette, the power confirmation, and the toasts
    rail.rs                     The rail layout's frame: a left rail of tabs, a header and the shortcut keycaps
    render.rs                   The control center's drawing: `render` paints the whole screen from an `App`
    row.rs                      The body of a tab, drawn as rows: one focusable item per row, headings and lists around it
  views/                        Each tab drawn: its rows or its own screen, and the keys it names at the foot
    bluetooth.rs                The Bluetooth tab's rows and its shortcut hints (the shortcut bar, or the keycaps row in the rail)
    journal.rs                  The journal view of the Diag tab, drawn: a header, a state row, and the entries
    power.rs                    The Power tab's rows and its shortcut hint
    report_views.rs             The boot report and the bug report of the Diag tab, drawn
    sound.rs                    The Sound tab's rows and its shortcut hints (the shortcut bar, or the keycaps row in the rail)
    appearance/                 The Theme tab's drawing: the theme list, the preview of the one under the cursor, the choice rows
      preview/                  The Appearance tab's preview, drawn in cells: a mini bar and a mini menu of the previewed theme
        blocks.rs               `Block`, one module of the miniature bar, and the runs of text it is made of
        mini.rs                 The miniature bar in blocks: its bands, its caps and each block drawn in the style chosen
    diagnostics/                The Diag tab's overview and the confirmation of a unit action, drawn
      lines.rs                  The Diag overview's lines, built from what the worker read
      overview.rs               The overview drawn: a `Pen` puts each line in the cells and leaves its clickable regions
    displays/                   The Displays tab's drawing: the profile bar, the scaled map, the output rows and the three boxes
      dialogs.rs                The Displays tab's dialogs: keep or revert, the panel of one output, the profile to save
      map.rs                    The map of the enabled screens, scaled into a grid of cells
      output.rs                 The row of one output: its columns, and which one gives up its room first
    home/                       The Home tab as a dashboard: a clock, a greeting, a card per setting, tiles, connections and devices
      cards.rs                  The dashboard's cards: a slider, the keyboard backlight, the energy profiles, the connections and the devices
      clock.rs                  The dashboard's clock: block digits, the date, the greeting and the summary
      local_time.rs             `LocalTime`, the wall-clock time and date the dashboard shows
      tile.rs                   The dashboard's tiles: a switch drawn as a block, filled with its hue when on
    network/                    The Network tab's rows and its shortcut hints (the shortcut bar, or the keycaps row in the rail)
      shield.rs                 The Network tab's Shield section, drawn: its rows and one blocked device's line
    settings/                   The Settings tab's drawing: a page rail, then the page's rows with their values and hints
      picker.rs                 The rules' picker: the apps of the notification history, then `Other…`
```
