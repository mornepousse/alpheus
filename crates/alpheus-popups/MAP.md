# alpheus-popups: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                 The pure halves of three popups: the calendar's month, the resources rows and the power menu
  calendar/              The calendar's pure half: one month as a grid of cells, and the dates behind it, with no date crate
    dates.rs             Day counts and ISO weeks of the Gregorian calendar, with no date crate
    locale.rs            The week's first day, read from the locale (glibc's LC_TIME)
    month.rs             `Month`, a month of a year: its length, its first weekday and its neighbours
    popup.rs             `Calendar`, what the calendar popup shows: one month as rows of cells
  power/                 The power menu's pure half: its rows, the selection, the keys, and the grid it draws
    countdown.rs         `Countdown`, a row counting down before it runs, and its log lines
    keys.rs              The digit a top-row key stands for by its position
    menu.rs              `Power`, the open power menu: the selection, the keys, the pointer, the deadline and the grid it draws
    power_action.rs      `PowerAction`, what the power menu asks of its wiring
    power_entry.rs       `PowerEntry`, what a row of the power menu runs
    power_row.rs         `PowerRow`, one row of the power menu, and the rows a configuration gives
    refusals.rs          What `--power` answers when the menu cannot open
  resources/             The resources popup's pure half: the rows it draws, the graphs' series, and its keys
    figure.rs            Each item's look and its current figure, as styled pieces
    layout.rs            The popup's sizes and where each block sits: the blocks in order, a mount's label, the `Monitor…` row
    popup.rs             `ResourcesPopup`, the open popup: its rows, its keys and the pointer
    resources_action.rs  `ResourcesAction`, what the resources popup asks of its wiring
    series.rs            The graphs' series: each item's points in permille, and the network's scale
```
