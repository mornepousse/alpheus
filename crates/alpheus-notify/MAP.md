# alpheus-notify: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                  The notifications family's pure halves, one module per leaf
  dnd.rs                  Do-not-disturb as a model: on or off, with an end when timed, and a flag saying a screen capture turned it on
  config_errors/          Configuration errors said on screen, once (docs/features/bar.md, "When a file is wrong")
    config_errors_app.rs  `ConfigErrorsApp`, what is still to be said of the configuration's errors, and what was
    out.rs                What the configuration errors answer to the root: a bubble through the service, or nothing
  failed/                 The failed-units module's pure half: the total of the two managers' counts, and the notice's rule
    notice.rs             `Notice`, when the failed units' notice goes and what it says
    out.rs                `Out`, what the failed units' notice answered
  notify/                 The notifications' pure half: the centre, a notification's text, the bubbles' layout and what a click does
    activation.rs         `BubbleClick`, what a left click on a bubble does
    bubbles.rs            The notification bubbles' layout: each shown notification as a boxed set of rows
    close_reason.rs       `CloseReason`, the reason `NotificationClosed` carries
    effect.rs             `Effect`, what the D-Bus side must emit, and its form on the wire
    entry.rs              `Entry`, one notification as the bubbles and the panel show it
    notice_tabs.rs        The tab a click on one of the shell's own notices opens
    shown.rs              `Shown`, one bubble to draw
    text.rs               A notification's text beyond the decoder's clamp: the glyph of a category and the name of an app
    timeouts.rs           `Timeouts`, how long a bubble stays: by its urgency and the app's own choice
    center/               The notification server's model: what a client sent, cleaned and capped, and which of it shows
      closing.rs          How a notification ends: closed, invoked, removed or cleared
      flood.rs            The centre's guards against a flood: the token buckets and the demotions
      intake.rs           How the centre takes a notification in: the rules, the ids, replacement and merging
      queue.rs            The bubbles that show, in their order, and their expiries
      served.rs           The centre as the server on the bus is given it (`Centre`)
      settings.rs         How the control center's settings reach a running centre (`reconfigure`, `apps`)
  portal/                 The captive portal (`docs/features/bar.md`, the network module), as a pure machine
    episode.rs            `Portal`, the machine that gives one bubble per portal episode
    login.rs              The login page's address and the bubble that offers it
    order.rs              `Order`, what the portal's machine asks its wiring to do
```
