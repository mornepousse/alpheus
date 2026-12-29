# alpheus-displays: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs          The outputs' model and the decisions of the displays control: heads, modes, targets, profiles and the trial
  control/        The output controller: what decides a change of the outputs
    action.rs     `DisplayAction`, what the controller asks its caller to do
    event.rs      `Event`, what the compositor tells the controller
    reply_to.rs   `ReplyTo`, the request an answer of the controller is for
    controller/   `Controller`, the state machine of the outputs
      auto.rs     What the controller does by itself once the screens settled
      events.rs   The compositor's events and the clock's ticks, turned into what the controller does next
      flight.rs   The configuration in flight: sent, re-sent, answered, and what settles once it is over
      kept.rs     The heads as targets and the targets as `Kept` screens: remembered, found again, compared
      place.rs    Remembered targets put back on the heads there are now: which screen is which head, and its mode found again
      request.rs  What the control center and the daemon ask of the controller: a try, its keep or revert, the shutdown
      trial.rs    The trial of a try: opened, judged against each `done`, adopted, and restored at its end
  model/          Head model of the output protocol, pure: what a head is, how its modes resolve, and its diff
    head.rs       `Head`, one output as the protocol reports it, and its conversion to the shared `Output`
    head_mode.rs  `HeadMode`, one mode of a head: its size and its rate in millihertz
    resolve.rs    The mode of a head a wish names, in whole Hz, and the mode a DisplayLink head over the cap is lowered to
    target.rs     `Target`, the state wanted for one head, every head's target and the no-op diff
```
