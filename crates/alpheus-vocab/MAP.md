# alpheus-vocab: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                Data that two crates both need and neither owns: types, constants and tiny accessors
  media/                What the bar shows of the active player, and what a click asks it
    control.rs          `Control`, what a click or a key asks the active player
    media_view.rs       `MediaView`, what the bar shows of the active player
  notify/               The notifications' vocabulary: what a client asks the server to show, and what the bell shows
    action.rs           `Action`, one action a notification offers
    incoming.rs         `Incoming`, what a client asks the server to show, and the tags of the daemon's own notices
    notify_view.rs      `NotifyView`, what the bell shows
    urgency.rs          `Urgency`, how urgent a notification is
  popup/                What every popup names: where it hangs, how it is placed and which module opens it
    anchor.rs           `Anchor`, where a popup hangs on the bar
    module_popup.rs     The bar modules whose left click toggles a popup of their own
    overlay_kind.rs     `OverlayKind`, the surfaces that take the screen alone
    placement.rs        The parameters of the popup's `xdg_positioner`, in logical pixels
    popup_kind.rs       What a popup is, for the rules between kinds
  power/                The battery as the bar paints it: what UPower said of the laptop and its peripherals
    battery.rs          `Battery`, the laptop's battery as UPower reads it, and the full battery's glyph
    charge.rs           `Charge`, what the battery is doing
    charge_limit.rs     `ChargeLimit`, UPower's charge limit of the laptop's battery, with its health
    peripheral.rs       `Peripheral`, a device with its own battery known to UPower
    peripheral_kind.rs  `PeripheralKind`, what a device with its own battery is
    power_state.rs      `PowerState`, what UPower said of the laptop and its peripherals
  privacy/              The privacy module's words: one indicator, and what is captured right now
    capture.rs          What is captured right now: the three indicators of the privacy module, and their glyphs
    indicator.rs        One privacy indicator: the apps holding a device
  quick/                Where the quick panel opens, and the default input's name for `wpctl`
    failed_shown.rs     `FAILED_SHOWN`, how long a list's entry shows `failed`
    focus.rs            `Focus`, where the quick panel opens
    night_row.rs        `NightRow`, what the night light's quick settings row says
    source.rs           `SOURCE`, the default input's name for `wpctl`
  shield/               What the bar and the quick panel read of the Shield mode, and what they ask of it
    quick_out.rs        `QuickOut`, what the open quick panel is told of the Shield
    shield_ask.rs       `ShieldAsk`, what the bar and the quick panel ask of the Shield mode, and its refusal while busy
    shield_view.rs      `ShieldView`, what the bar and the quick panel read of the Shield mode
    usb_device.rs       `UsbDevice`, one device USBGuard blocked
  timer/                The timer chip of the bar: its glyphs and how it is drawn
    chip_look.rs        `ChipLook`, how the timer chip is drawn
    timer_chip.rs       `TimerChip`, the timer's block in the bar, and its glyphs
```
