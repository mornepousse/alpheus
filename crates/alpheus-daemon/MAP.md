# alpheus-daemon: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                   alpheus-daemon: the resident daemon (`alpheus-demon`) and the client that talks to it (`alpheus-launch`)
  main.rs                  The `alpheus-demon` binary: one call into `startup::run`, whose answer is the exit code
  bar_pointer.rs           A pointer event on a bar, handed to the band's geometry (`alpheus_bar::input::pointer`)
  lock.rs                  One daemon at a time: an exclusive `flock` held for as long as the daemon lives
  appearance/              The desktop's light or dark preference: the portal followed on the session connection, and the mode published
    portal.rs              The desktop's light/dark preference (see docs/features/themes.md)
  features/                The daemon's features, one folder each
    config_errors.rs       Configuration errors said on screen, once: the object that remembers what was said (`model/`)
    auto/                  The automatic behaviours of the desktop: the glue of one pure machine per behaviour
      app/                 The automatic behaviours' wiring on the daemon, one machine fed per message
        night/             The night light's wiring: the schedule's glue to the clock and the gamma controls
          request.rs       What the panel and the socket ask of the night light: its row, its body on the wire, the verb
      gamma/               The only file that speaks `zwlr_gamma_control_manager_v1`: one gamma control per output
        ramp.rs            The gamma table of a colour temperature, written to an anonymous file for the compositor to read
    battery/               The battery: what UPower says of the laptop and its peripherals
      app.rs               The battery's wiring on the daemon: power readings in, alerts out to the notification server
    calendar/              The calendar popup: the month it draws (`alpheus-popups`, `calendar/`) and the feature's object on `App`
      app.rs               The calendar popup as a leaf: the month on screen, and an `Out` for a press, a key or the wheel
    captures/              Captures: the daemon takes screenshots natively
      capture_mail.rs      What reaches the loop from a capture
      lost.rs              What the compositor took from an open capture overlay (selector or picker), and why it closes
      app/                 The captures on the daemon's state: the verbs, the flow's steps and the frame
        children.rs        The capture's watched children: the external tool started and judged
        deliver.rs         A capture's result handed on: the colour's value, or the frame given to the worker thread
        flow.rs            The capture's flow carried out on the daemon, from the verb to the frame answered
        record.rs          The screen recording on the daemon: the recorder started on the capture's output
      pick_app/            The colour picker's layer surface: the focused output frozen, with a zoom lens on the pointer
        paint.rs           The picker's overlay pixels: the lens, the swatch and the colour card laid over the frozen frame
        pick_close.rs      `PickClose`, why the colour picker closed: a fixed word for the log, an answer for the capture
        pick_surface.rs    The open colour picker, or none: what `App` holds, and what the loop's handlers ask of it
      screencopy/          The only folder that speaks `zwlr_screencopy_manager_v1`: one output captured into one shm buffer
        capture_done.rs    `CaptureDone`, what a capture's answer is handed to
        capture_error.rs   `CaptureError`, why a capture gave no frame
        frame_data.rs      `FrameData`, the user data of one screencopy frame: the state of its capture
        manager.rs         `Screencopy`, the bound screencopy manager: it asks for one frame of an output
        pending_frame.rs   `PendingFrame`, a frame asked for and not yet answered
        transform.rs       An output's transform, as the frame's maths name it
      select_app/          The area selector's layer surface: a live dim over the focused output, the rubber band and keys
        open_select.rs     What one open area selector holds (its layer surface, its frames and its selection), and how it draws itself
        select_surface.rs  The open area selector, or none: what `App` holds, and what the loop's handlers ask of it
    center/                The managed control-center window, the daemon's half: the terminal it starts and ends
      app.rs               The managed window on the daemon: the `center` verb answered and the terminal's pidfd watched
      run.rs               The managed window's one terminal: started, focused, closed or switched on a press
    clipboard/             The clipboard history (docs/features/clipboard.md), the Wayland side
      app.rs               The clipboard history on `App` (docs/features/clipboard.md)
      control.rs           The only file that names a data-control protocol: ext-data-control-v1, else wlr-data-control
      destroy.rs           `DestroyOnDrop`: what is taken is destroyed on drop, even in a panic, unless it was handed on
      device.rs            The data-control device under its own owner (docs/decisions.md, "The data-control device has one owner")
      history_edit.rs      What the launcher's edits and the CLI's verb do to the history itself: ids and replies only
      offer_data.rs        `OfferData`, the types an offer announced so far, kept on its proxy as they arrive
      reading.rs           `Reading`, the one pending read of an offer, and the steps the loop takes on its pipe
      slot.rs              `Slot`, a place for at most one pending value, and the swap that tears the old one down
    displays/              The displays: the screens' layout through the compositor's output-management protocol, profiles on hotplug
      actions.rs           The controller's actions run: configurations sent, lines logged, the try's answer and the accepted profiles
      app.rs               The displays' wiring on the daemon's state: the output manager's events, the controller, the replies
      links.rs             `DisplayLinks`: which heads are DisplayLink screens, read from the DRM folder once per new head
      profiles_file.rs     `InvalidFile`: displays.toml read within bounds, and the one log line an invalid file is due
      wlr.rs               The only file that speaks `zwlr_output_manager_v1`: heads and modes, and a configuration applied
    dnd/                   Do-not-disturb: the mode's model (`model`) and the glue that keeps its file, its end and the bell
      app/                 `DndApp`, do-not-disturb on the daemon's state: the one object that holds it
        end.rs             The end of a timed do-not-disturb: the Unix time a requested end falls at, and how long to wait for it
    failed/                The failed-units module: the notice's rule (`model/`) and where the user manager's count starts
      start.rs             Where the user manager's count of failed units starts
    hooks/                 The event hooks' pure half: which events exist, when each one fires, and what it hands to the hook
      app.rs               The event hooks' wiring: it hands each change to the pure model, and starts the command of the hook that fires
      bt_change.rs         `BtChange`, what changed on the Bluetooth side
      capture_kind.rs      `CaptureKind`, the three things the privacy indicators watch
      event.rs             `Event`, one change a hook may run for, and the variables it hands to the hook
      fire.rs              `Fire`, what to run for an event: the argv and the variables
      hook_id.rs           `HookId`, the thirteen events a hook may be set on: its key, what it reads, what it needs
      vars.rs              The variables a hook is handed: their names, the ones an event leaves unset, and how a value is cleaned
      verdict.rs           `Verdict`, what `Hooks::fire` decides about one event
    launcher/              The application launcher: layer-shell surfaces built at open and freed at close
      host/                The launcher as one feature: its socket requests, bar button, catalog and windows
        action.rs          What a request asks of the launcher
        decide.rs          What a socket request does to the launcher, decided purely from what is open
        open.rs            What an app launcher's open reads before it shows: the model's own inputs and the history file
        opened.rs          What the open launcher shows
        scan_mail.rs       The open launcher's scan, as mail: how the deliveries start and where each one lands
        scan_rules.rs      When a scan's deliveries are for the open launcher, and when a refused scan shows as an error
        script_owner.rs    Who a script session answers
        windows.rs         The compositor's windows as the launcher lists them, and when an open launcher takes them
      show/                Open folder: the file shown in the file manager, and the file's URI for a user action
        slot.rs            The pending call's slot: what its end and a newer call do to it
      surface/             The launcher's Wayland side, kept thin: one centred `Overlay` surface and a scrim per output
        closing.rs         The answer to a waiting client when the launcher closes without a choice
        draw.rs            The box's draw: the frame the model renders, painted into the box's buffer and committed
        events.rs          What the open launcher does when its surfaces change
        frame_batch.rs     `FrameBatch`, the switches' draws coalesced into one per frame
        layout.rs          The box's layout: its cells and the refit inside an imposed size
        open.rs            The steps of `launcher_open` and of an activation
        opening.rs         The small decisions around an open: the order of a failed pool, the history path, the scan's `$PATH`
        out.rs             What the launcher's entries ask of the other features: an `Out` the root maps once
        outcome.rs         Three answers of `launcher_outcome_inner` that need no more than the app
    media/                 The media module's glue: the feature's object on `App`
      app.rs               The media module's wiring: the bar's view, the popup's opening, its actions, and its 1 s tick
      media_app.rs         `MediaApp`, the media module as a leaf: the popup's state and its redraw tick
    notes/                 The quick notepad: a hidden pad that `alpheus-launch --notes` toggles
      app.rs               The pad as one feature of the `App`: the toggle and its guard
      paste.rs             Ctrl+V: reads the compositor's selection through the pad's data device, bounded by `CAP`
      surface.rs           The pad's Wayland side, shaped like the launcher's: one centred layer surface and a scrim per output
    notify/                Notifications' glue: it serves them on the bus, draws them and opens the panel
      app.rs               The notifications module on the daemon's state: the server's start, the bell and Clear all
      bubble_ctx.rs        What the notification bubbles paint with, borrowed out of `App` for the length of one call
      bubbles_surface.rs   The notification bubbles' Wayland side: the layer surface, its buffers, the pointer and the expiry timer
      closes.rs            `Closes`, what the compositor closing the bubbles' surface leaves behind: one reopen per stack
      panel_app.rs         The notification panel's wiring: opened from the bell, repainted after each change
      panel/               The notification panel: what it shows, how its selection moves, and what a key or a press on it asks for
        chosen.rs          What is selected in the notification panel, by what it is
        item.rs            What the notification panel lets the selection rest on
        panel_action.rs    What a key or a press on the notification panel asks for
      service/             The notification service: the one door a bubble goes through, and the facts around it
        changed.rs         What a pass must sync: the bubbles, the panel, or both
        click.rs           The click that comes back to the owner of a notice
        types.rs           What the notification service hands around: a notice's owner and how a notice is posted
    osd/                   The on-screen display: its model (`alpheus-status`, `osd/`) and the feature's object on `App`
      app/                 The OSD's leaf: the trigger memory and the pill's hide timer
        surface.rs         The OSD's Wayland side: the pill's surface and how a row reaches it (the leaf is `app/mod.rs`)
    portal/                The captive portal's glue: it carries out the orders of the machine
      app.rs               The portal on the daemon: what the machine ordered, carried out
    power/                 The power menu: its rows and keys (`alpheus-popups`, `power/`) and the feature's object on `App`
      app.rs               The power menu's wiring: opens the menu, passes it keys and the pointer, runs its entries
      power_app.rs         The power menu as a leaf: the menu itself, its question timer and when the verb opened it
    privacy/               The privacy indicators: their model (`alpheus-status`, `privacy/`) and the feature's objects on `App`
      app.rs               The privacy indicators' wiring on the bar: the feed, the off-delay's timer and the popup
      camera_app.rs        The camera devices' wiring on the bar: the watch on the event loop, the debounce and the scan
      privacy_app.rs       The privacy indicators' off-delay on the daemon: one timer, the bar's
    processes/             The kill list's glue (docs/features/tools-menu.md): the pure half lives in `launcher::processes`
      app/                 The kill list's wiring on the daemon's state: opening the list, its second sample, the signal
        signaller/         `RealSignaller`, the kill list's signaller: a pidfd pins the process whose start time was read
          pidfd.rs         What `pidfd_open(2)` answered, and the word an errno becomes in the box
    quick/                 The quick settings panel: its model (`alpheus-quick`), the panel's object on `App` and what runs its commands
      bt_app.rs            The quick panel's acting Bluetooth connection, on the event loop: its whole life
      spawn.rs             How the quick panel starts a command: never waiting, one log line of fixed words
      app/                 The quick settings panel's wiring: it opens the panel and feeds it what the daemon knows
        act.rs             The open quick panel at work: keys, the pointer and the actions carried out
        center.rs          The panel's `More…` and `Mixer…` rows that open the managed window
        open.rs            The quick panel's open: the click or the verb that toggles it, and where it opens
        out.rs             What an entry of the panel asks of the other features: a small `Out` the root maps once
        wifi_follow.rs     The Wi-Fi attempt that outlives the quick panel, so a failed new profile is still deleted
    resources/             The resources popup: the rows it draws (`alpheus-popups`, `resources/`) and the feature's object on `App`
      app.rs               The resources popup's wiring: opens the popup, repaints it on each tick, runs `Monitor…`
    settings/              The settings the control center saves, held in memory and laid over `bar.toml` at start
      app.rs               The control center's settings verbs: what `settings`, `check`, `set`, `reset` and the rest answer
      applied.rs           `Applied`, how a saved change reached what is running
      arm.rs               `Arm`, the function that arms the clock's source for a period
      clock_tick.rs        The clock's one source on the loop and the period it was armed for
      apply/               One function per page that carries a saved change to what is running; each answers how far it got (`Applied`)
        auto.rs            The Automations page's changes, carried to what is running
        bar.rs             The bar page's changes, carried to what is running
        launcher.rs        The launcher page's changes, carried to what is running
        notify.rs          The notify page's changes, carried to what is running
        theme.rs           The theme page's changes, carried to what is running
    shield/                Shield mode's glue: it runs its commands and answers its verbs
      app/                 Shield mode's own state: the model, the configuration, the timer, who waits for a read
        leaf.rs            Shield mode's transitions, without the daemon's state: each answers one `Out`
        out.rs             What the root does after a Shield transition (`startup/route/shield.rs`)
        step.rs            One thing the root carries out after a Shield transition (`Out::steps`)
    timer/                 The focus timer: its model, popup and shutdown countdown (`model/`) and the feature's object on `App`
      app/                 The focus timer's wiring: everything that ties the pure timer (`mod.rs`) to the running daemon
        controls.rs        The timer's controls: the socket's verb, the popup's toggle and actions, the middle click
        scheduled.rs       The scheduled shutdown's wiring: the choice, the step due, its warning, the power off and its end
        state.rs           What the timer's state does on its own, handed the few things it reads
    tools/                 The Tools menu's glue: built-in and user entries behind the launcher's tools mode
      join.rs              The hook points of the Tools menu for the clipboard, the shield and the diagnostics tab
      app/                 The Tools menu's wiring on the daemon's state: the catalog's `Context` and the built-ins replayed
        binds_disk.rs      The Keybindings level's disk: which dialect reads the session's compositor
        commands.rs        `Commands`, what a built-in that spawns runs, and the argv each built-in comes to
        context.rs         `Join`, the answers of the features built beside the menu, and the catalog's `Context` made of them
        scheduler.rs       `Scheduler`, the order in which the Tools menu's reads run: one job at a time, the choices first
    tray/                  The status-notifier tray's wiring on the bar
      app.rs               The tray's state on the daemon: the frame request that serves its dirty properties
      bridge.rs            The bar's side of the tray: what the bar does with what the tray reports, and what it asks of it
      menu_app.rs          The tray menu on the bar: asked for by an icon, opened in a popup, patched, acted on and ended
      hover/               The tooltip's delay, pure: which icon or module the pointer rests on and since when
      menu/                A tray item's menu as the bar draws it: rows of cells inside a pixel frame
        render.rs          The tray menu's size in cells and its drawing as a boxed surface
    wallpaper/             The wallpaper picker's pure part: the config, the folder's listing and the name guard
      surface.rs           A backdrop: the background layer surface of one output, showing the colour or a frame
      app/                 The wallpaper on the daemon's state: a backdrop per output and the short-lived decode thread
        choice.rs          The name the daemon applies on its own: the remembered one at start, the folder's next one
        thread.rs          The decode thread's body: each frame made and mailed, the loop's go awaited, `Done` sent whatever way it ends
      decode/              The wallpaper's decoder: a PNG or JPEG file to one XRGB8888 frame per buffer size, cover-and-crop
        format.rs          The samples of a decoded pixel
        from_jpeg.rs       The JPEG decoder: the scaled decode and the bound on a progressive file's coefficient planes
        from_png.rs        The PNG decoder
        image.rs           The decoded image and its cover-and-crop to a buffer size
        refused.rs         Why a file gives no wallpaper, and the limits a header is held to
        size.rs            The size of a buffer
      job/                 The wallpaper thread's scheduler: pure bookkeeping, no thread and no clock; one decode at a time
        intent.rs          A name to decode and what for
        purpose.rs         What a decode is for, and what its end leads to
        view.rs            A backdrop as the scheduler sees it, and the sizes a set of them still lacks
  shell/                   What every feature of the daemon shares and none owns: the guard, an overlay's plan, the socket
    debounce.rs            How long after an overlay opens a second press of its key is the same press again, not a close
    guard.rs               `guarded`: a panic inside an entry point is logged by its place and swallowed, never the bar's end
    overlay.rs             What the overlays (the launcher's box, the notepad) share beyond `alpheus_paint::overlay`
    host/                  The popup and overlay host: what is asked in a loop pass, applied in order by the refresh that ends it
      apply.rs             The refresh: the steps of the host run through an `Applier`, every owner call guarded
      ask.rs               What may be asked of the host
      facts.rs             What is shown right now, as the host reads it
      kind.rs              What a popup is, for the rules between kinds
      popup_ask.rs         An ask to open a popup
      refusal.rs           Why an ask was refused
      step.rs              The host's steps: what `next_step` yields over the facts and the asks
      types.rs             The small types of the host's protocol: an ask, what it can close, and its answer
      wanted.rs            Who wants the keyboard, as the host last asked for it
    popup/                 The bar's popups: an `xdg_popup` on the bar's own layer surface, drawn as rows of cells
      applier.rs           The root's applier: the host's steps (`shell/host`) over the owners' own calls
      held.rs              The keys down on the bound keyboard, and when it may be released
      input.rs             `Input`, how a popup takes input
      key_route.rs         `KeyTo`, who gets a key, and the key a grabbing popup reads from an event
      keyboard.rs          The keyboard the launcher, the notepad and the grabbing popups share
      kinds.rs             What the generic popup code calls for one module popup: a `match` on the kind
      menu_body.rs         `MenuBody`, the tray menu an open popup holds
      open.rs              Opening a popup, in two steps: `popup_prepare`, then `popup_show`
      pointer.rs           The pointer on an open popup: each body's answer to a motion, a press or a wheel turn
      popup_body.rs        `PopupBody`, what a popup shows
      popup_close.rs       `PopupClose`, why a popup closed
      place/               Where a popup goes, and the compositor's say in how its keyboard grab is made
        hyprland.rs        What the bar does differently on Hyprland while one of its popups grabs the keyboard
        placement.rs       Where a popup goes: its positioner's rectangle under the cells it hangs from
      popups/              The popup host as one object, one field of `App` (`App::popup`)
        paint.rs           Painting the open popup: its rows into a buffer of its own
      verb/                `alpheus-launch --popup <module>`: a bar module's left click from a key
        click.rs           `Click`, what the left click of a `--popup` word's module does, and the cells it hangs from
    socket/                The daemon's side of the launcher socket, owner-only and read without blocking
      conn.rs              `Conn`, one accepted connection of the launcher socket, read without blocking
      limits.rs            The launcher socket's limits: how long a request and a reply may take, how many connections are read at once
      pending.rs           `Pending`, a dmenu client waiting for its answer, and the bounded reply that closes a connection
      progress.rs          `Progress`, how far the read of a connection's request is
      server.rs            `Server`, the launcher's listening socket: bound owner-only, its peers checked by uid
      glue/                The launcher socket's side of the event loop: the listener and each connection on calloop
        cap.rs             The cap on the connections in flight: the count and the refusal past `MAX_CONNECTIONS`
  sources/                 The compositor's session thread, started and described; the sessions and the readers are in the L3 crates
    compositor.rs          Compositor event sources: a read-only connection that publishes the normalized state
  startup/                 Assembling the daemon and taking it down: `run` is the assembly, the loop and the stop
    feed.rs                The flags that keep the bar to one redraw per loop pass: a message only raises one, and `after_dispatch` draws
    mail.rs                `Mail`, what the other threads send the event loop through its one channel
    shield.rs              `[shield]` once the config directory is known (moved out of `startup/run/mod.rs`, unchanged)
    wanted.rs              What the configured modules ask the daemon to start
    windows_feed.rs        `WindowsFeed`, the flag that feeds an open launcher its windows once per loop pass
    bus/                   The session bus on the daemon: the one connection every client rides (`BusApp`)
      order.rs             The order of the session bus's fan-out: one constant, one test (`bus_order_is_the_documented_order`)
    route/                 The order a `Mail::Bar` message reaches the features: one constant, one test
      outs.rs              What the quiet leaves answered, mapped by the root: one `map_<feature>` per leaf
      shield.rs            What Shield mode answered, carried out by the root
    run/                   Assembling the daemon, and taking it down again
      build.rs             What `run` builds before the loop runs: the plan the configuration asks for, and the fonts
      pass.rs              The loop's passes: `main_loop` dispatches until a stop, a restart or the end of the session
      read.rs              What `run` reads at start-up: the saved settings over bar.toml, launcher.toml's wallpaper, the theme
      start.rs             What `run` starts once the loop exists: the modules that live on it, then the threads that feed it
      stop.rs              How the daemon stops: the exit code, the grace a signal leaves the loop, and the shutdown
  watch/                   Hot reload of the theme: one inotify instance on the config directory, one fd in the loop
    app.rs                 The watch in the daemon: started with the loop, drained on the loop, and what a theme change does to `App`
    reload.rs              What a reload of the theme resolves and what it changes in the bar's shape
    scan.rs                What one batch of inotify records says: which target a record is about, folded into one `Batch`
    watches/               `Watches`, the one inotify instance and its two targets: the config directory and the Shield flag's
      arm.rs               Arming one target: its directory, or its parent while the directory does not exist
  wayland/                 The Wayland side of the bar: one layer-shell surface per screen, and the pointer
    binder.rs              One way to bind a global, from the start's `GlobalList` or, later, from the `App`'s registry
    buffers.rs             The bar's shared-memory buffers: the pool's size and when it shrinks
    find.rs                Finding one item among many by its identity: a bar among the surfaces
    surface_id.rs          Whose surface is this? One lookup over each owner's own `owns*`
    app/                   `App`: the one object the loop dispatches on, with the state of the bar, of the seat and of every feature
      build.rs             Building `App`: the globals bound in their order, then the object itself
      globals.rs           The bound-globals glue: the shared-memory and registry handlers of `App`
      loop_hooks.rs        What the loop asks of `App` once per pass: the deferred redraw and the launcher's windows
      surface/             One bar's surface on its output, and what happens to it: placed, configured, drawn, closed, restored
        damage.rs          `Damage`, which pixels of a bar's buffer the compositor must read again after a frame
        layer.rs           The compositor and layer-shell callbacks of the bar's surfaces
        outputs.rs         The output handler: an output added, updated or gone, and what each surface kind does about it
        placing.rs         Placing the bars: a bar's layer-surface placement, applied on creation and on a restyle
        restore.rs         Which outputs the bar is restored on after the compositor closed its surface
        surfaces.rs        A bar surface's life on its output: placed when the output appears, dropped when it goes
    input/                 The seat and the pointer: which seat the bar follows, a press, the wheel and the hover
      clicks.rs            The pure decisions of a press on the bar: the launcher button and a tray menu
      hover_app.rs         The pointer's resting place on the bar, on the daemon: what `Hover` tracks
      pointer.rs           The pointer on the bar and on its popups: presses, the wheel and the hover (tooltips)
      seat.rs              The seat callbacks: the pointer and keyboard follow the bar's own seat, and only that one
```
