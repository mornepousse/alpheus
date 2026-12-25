# alpheus-timer: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                The focus timer's pure half: the timer model, its popup, the shutdown countdown and the wiring's steps
  focus/                The focus timer itself: a countdown, a Pomodoro or a stopwatch
    change.rs           `Change`, what the user, a verb or the popup asks of the timer
    chip.rs             The timer's chip on the bar, alone and behind a scheduled shutdown's
    end.rs              `End`, what came to its end, and the notification it becomes
    lengths.rs          `Lengths`, the Pomodoro's lengths and its rounds, as the `[timer]` section gives them
    phase.rs            `Phase`, a part of a Pomodoro: a work session, a short break or the long break
    run.rs              `Run`, whether a timer runs or is paused, and the moment or the length kept with it
    saved.rs            The state file's lines: the timer written, and read back as hostile input, alone and with the shutdown
    text.rs             The timer's figures as text: a clock for the popup, a length for a notification
    timer.rs            The focus timer's model: a countdown, a Pomodoro or a stopwatch, and everything it shows
  popup/                The timer's popup: its actions, the Timer row's length, and the rows it draws
    item.rs             `Item`, one action the popup can offer, the actions each state offers and their faces
    minutes.rs          The Timer row's length in minutes, and its steps
    timer_action.rs     `TimerAction`, what a key, the pointer or the wheel asks of the wiring
    timer_popup.rs      The timer popup's content: the rows it shows and what a key or the pointer asks of the timer
  poweroff/             The scheduled power off: the shutdown, its steps and its choices, and whether the session is locked
    lockscreen.rs       Whether the session is locked: a screen locker of the user's own is running
    shutdown.rs         The scheduled shutdown's model: a wall-clock end, its warning, and everything it shows
    shutdown_choice.rs  `ShutdownChoice`, what the Tools menu, a verb or the popup asks of the shutdown, and the label that names one
    shutdown_step.rs    `ShutdownStep`, what is due of a scheduled shutdown, and the next moment the wiring looks at it
  steps/                The focus timer's steps that need no app, and the commands they spawn
    deadline.rs         The deadlines the wiring arms: how long to wait, and when the shutdown's one deadline fires
    dropped.rs          `Dropped`, why a shutdown on file is not kept
    due.rs              The steps of the timer itself: an end that is due, applied once before any change
    effects.rs          `Effects`, what an end does besides its log line, and the sound it starts
    hold.rs             `Hold`, the lock bookkeeping of a shutdown step after a clock check
    lines.rs            The log lines of a change and of an end, in fixed words
    load_ctx.rs         `LoadCtx`, what the load needs to know about the machine, and the boot time it reads
    loaded.rs           `Loaded`, what a state file read at start makes of the timer and the shutdown
    power_off.rs        The shutdown's steps: its refusal, the warning's wait for the server, and the power off command
```
