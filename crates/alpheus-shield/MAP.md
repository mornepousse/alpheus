# alpheus-shield: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs               The Shield family's pure halves, one module per leaf: Shield mode and the automatic behaviours
  auto/                The automatic behaviours of the desktop (`docs/features/auto.md`), one pure machine each
    auto_shield.rs     Automatic Shield: an untrusted Wi-Fi turns Shield on, a trusted network or a cable turns it off
    order.rs           `Order`, what a machine asks the daemon to do
    power_acts.rs      `PowerActs`, what a battery reading makes the glue do
    power_saver.rs     Automatic power saving: on a low battery, the power-saver profile and a dimmer screen, once
    headset/           Smart audio: the players pause when a Bluetooth headset leaves, and play again if it returns
      address.rs       A Bluetooth headset's address, read from the default sink's node name
    night/             The night light's schedule: when the night starts and ends, and the temperature in between
      local_minute.rs  `LocalMinute`, a minute of a day in local time, with its offset from UTC
      ramp.rs          A colour temperature as gamma tables, from Tanner Helland's blackbody approximation
      sun.rs           Sunrise and sunset by NOAA's general solar position, offline and with no dependency
      window.rs        `Window`, the night of one day in local minutes, and the colour temperature at a minute of it
  shield/              Shield mode's pure half: its state, the verb answers, the worker, the USB listing and the notices
    notice_kind.rs     `NoticeKind`, the notices Shield gives, and each one's summary and body
    run/               Runs one Shield job on a short-lived thread that mails its outcome back
      job.rs           `Job`, what a worker thread runs: one command or one read
      run_outcome.rs   `RunOutcome`, how a job ended, as the worker saw it
      shield_mail.rs   `ShieldMail`, what a worker mails back to the loop
    state/             Shield mode's model: the state read from the flag file, and its edges
      edge.rs          `Edge`, a change between the two known states of Shield
      finish.rs        `Finish`, how an attempt or a read of the blocked devices ended
      flag.rs          The flag file's reading: on, off, or unknown
      reason.rs        `Reason`, why a command or a read failed: the closed list of the log's words
    usb/               USBGuard's `list-devices` text, read by alpheus itself
      line.rs          One line of USBGuard's listing, read token by token into a device
    verbs/             What a verb, the panel or the picker is answered, decided without side effects
      allow.rs         Allowing a blocked device: by its id, or through the picker
      devices_plan.rs  `DevicesPlan`, what the daemon does for `shield devices`, and the body of its reply
      refusals.rs      The words of a refusal, one per condition
      status.rs        What `shield status` prints: the state, and the blocked devices while it is on
      verb_ctx.rs      `VerbCtx`, what the model knows when a verb arrives
      verb_plan.rs     `VerbPlan`, what the daemon does for a verb of `shield`
```
