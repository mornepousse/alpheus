# alpheus-status: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs               The pure halves of four status leaves: battery, media, privacy and the on-screen display
  battery/             The battery's alert: the thresholds crossed while discharging, and one alert as plain data
    alert.rs           One low-battery alert, as `BatteryAlerts` gives it: plain data behind accessors
    battery_alerts.rs  Low-battery alerts, pure: one alert per threshold crossed while discharging
  media/               The media players as the bar and the popup show them: the title, the position and the popup
    position.rs        A player's position now, computed from its last reading, and a duration as a clock
    title.rs           The media module's model: the MPRIS players, which one is active, and what the bar and the popup show
    popup/             The media popup's content: its rows, its keys, its mouse map and the rule for its redraw tick
      chosen.rs        `Chosen`, what the popup's selection points at, kept across changes
      line.rs          `Line`, one row of the media popup
      media_action.rs  `MediaAction`, what a key or a press on the media popup asks the daemon to do
  osd/                 The on-screen display's pure half: the trigger rules, the pill and its row
    display.rs         The on-screen display's model: when a change shows the pill, and what the pill says
    heard.rs           `Heard`, what a sound message means for the OSD
    pill.rs            `Pill`, what the on-screen display says, and its fixed words for the log
    rows.rs            The pill's one row, drawn for each kind of pill
    watch.rs           `Watch`, the sound's trigger rules: which change of the default sink or source shows a pill
    passive/           `Passive`, the trigger memory of a value that has no level to move
      kinds.rs         `Kinds`, the passive kinds' trigger memories and what each source's message means
      track_watch.rs   `TrackWatch`, the trigger memory of the track that plays
  privacy/             The privacy indicators' pure half: the model, its popup, and the camera read outside PipeWire
    holders.rs         `Holders`, what the model does to one indicator: hold an app, merge two, drop the ignored names
    ignoring.rs        `Ignoring`, a capture without the ignored names
    indicators.rs      The privacy indicators' model: which apps hold the microphone, the camera or the screen
    render_popup.rs    `RenderPopup`, the privacy popup's rows: one heading per shown indicator, then its apps
    camera/            A camera opened outside PipeWire: who holds a `video*` device, and what a device event means
      camera_watch.rs  `CameraWatch`, the inotify instance on the device folder and on each of its video nodes
      record.rs        `Record`, what one inotify record of the device folder means
```
