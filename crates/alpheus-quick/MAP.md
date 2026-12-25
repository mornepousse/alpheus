# alpheus-quick: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs             The quick settings panel's pure half: its rows, keys, drawing and details
  details/           The lists behind a row: Wi-Fi, Bluetooth, VPN, Shield, do-not-disturb and the battery
    battery.rs       The quick panel's Battery row and its detail: UPower's charge limit as one line, and the button behind it
    dnd.rs           The quick panel's do-not-disturb detail: the six choices behind the row
    bt/              The quick panel's Bluetooth: the row, the devices behind it and the pairing codes
      action.rs      `Action`, the one Bluetooth action running: its device, its step, its call and its deadline
      calls.rs       The Bluetooth actions on a device, followed call by call
      code.rs        `Code`, a pairing's code: shown to be typed on the device, or asked to be compared
      detail.rs      The Bluetooth detail opened and closed, the D-Bus thread's view followed, and the adapter's power toggled
      input.rs       The quick panel's Bluetooth detail: what a key and a press do to the list of devices and the pairing codes
      order.rs       `BtOrder`, what the panel asks of BlueZ's acting connection
      pairing.rs     The Bluetooth pairing's codes: BlueZ's agent requests and a passkey's text
      rows.rs        The Bluetooth detail's lines and their drawing
      step.rs        `Step`, where a Bluetooth action is: the call it is waiting on
      timing.rs      The Bluetooth detail's part of the panel's timer: an action's deadline and the `failed` mark's end
    shield/          The quick panel's Shield detail: the USB devices read as blocked, and how to allow one
      listing.rs     `Listing`, what the Shield detail knows of the blocked devices
    vpn/             The quick panel's VPN: the row, the list of profiles behind it and the connection attempt (the pure half)
      attempt.rs     `Attempt`, a VPN connection under way, followed by the panel until it ends
      detail.rs      Vpn's detail: the picks, the lines, the keys, the presses and the drawing of the profile list
      listed.rs      `Listed`, a VPN profile as the detail lists it
      outcome.rs     `Outcome`, where a VPN attempt stands after a state or the clock
      pick.rs        `Pick`, the VPN detail's selection, kept by the profile's uuid
    wifi/            The quick panel's Wi-Fi: the row, the list of networks behind it, the keys and clicks of the detail
      attempt.rs     `Attempt`, a Wi-Fi connection under way: the states NetworkManager and the clock walk it through
      field.rs       `Field`, the password field under its network: no byte of it shown, compared or derived
      kind.rs        `Kind`, what Enter does on a network of the Wi-Fi detail
      listing.rs     The Wi-Fi detail's list: the networks and their sort, what Enter does on each, the picks and the lines
      network.rs     `Network`, one row of the Wi-Fi detail: an SSID at its strongest access point
      outcome.rs     `Outcome`, where a Wi-Fi attempt stands after a state or the clock
      pick.rs        `Pick`, the Wi-Fi detail's selection, kept by the SSID and not by position
      rows.rs        The Wi-Fi detail's row drawing and the helpers that read an SSID (signal steps, label, refusal)
      secret.rs      `Secret`, the Wi-Fi password's buffer, and the bytes it may take
      state.rs       The Wi-Fi detail's state: the radio, the detail's opening and the panel's timer
      connect/       What leads to a connection in the Wi-Fi detail: its keys and clicks, and the password field's
        keys.rs      The Wi-Fi detail's keys and clicks, from moving over the list to sharing a QR code
        typing.rs    The Wi-Fi password field's keys, and the password handed to the wiring once sent
  layout/            From the panel's state to what it shows: which rows, which lines, and each line's cells
    draw.rs          The quick settings panel as cells: one `Grid` per line shown, ready for the painter
    line.rs          `Line`, one line of the panel as drawn, and the lines drawn now (`lines`)
    row.rs           `Row`, one row of the quick panel, and which rows show (`shown`); their table is `table.rs`
    table.rs         The rows' table: one `RowSpec` per row of the panel, top to bottom, and whether a row shows
  panel/             The open panel's state: what it reads, what a key, a click or the wheel does to it, and what it asks for
    backlight.rs     `Backlight`, the screen's backlight as the panel shows it
    dnd_read.rs      What the panel reads of do-not-disturb, as plain values the wiring fills
    due.rs           `Due`, what a tick of the panel finds due: re-reads, a repaint, commands that waited
    focus.rs         `Focus`, the section the panel opens on, and the one a click on a bar module asks for
    live.rs          `Live`, what the panel reads from the rest of the daemon, borrowed at each use
    more.rs          The panel's `More…` and `Mixer…` rows: the user's command, or the matching tool
    question.rs      `Question`, what the panel waits on for a second activation
    quick_action.rs  `QuickAction`, what a key, a press or the wheel asks of the wiring
    taken.rs         What the open quick panel takes from the bar's messages, and its own view of them
    quick/           The quick settings panel's model: its rows, what input does to them, and the commands it asks for
      commands.rs    The commands the quick panel's rows ask for, and the reads that go with them
      due.rs         What the quick panel's one timer finds due, and the levels flushed when the panel closes
      follow.rs      The quick panel following what the rest of the daemon learns
      keys.rs        The quick panel's keys and the session countdown
      pace.rs        `Pace`, a slider's pace: one command per window, the latest level only
      pointer.rs     The quick panel's pointer: a hover, a press on a line or a row, and the wheel
      setters.rs     The quick panel's sound outputs and headset, and the readings the wiring sets while it is open
      view.rs        What the quick panel shows: the row a section opens on and the window over the lines
```
