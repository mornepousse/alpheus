# A cleaner architecture, reached as the code is touched

Status: draft, checked by an independent reader, awaiting the owner's approval.

## Intent

The owner gets lost between the files of alpheus. The code is well cut up, but by technical
trade: Bluetooth is in `quick/bt.rs`, `quick/bt_app.rs`, `sources/dbus/bt.rs`, `bluez.rs`,
`bt_act.rs`, `pipewire/bt.rs` and parts of `system.rs`, `segments.rs` and `config.rs`. Three files
are called `bt.rs`; 39 files lie loose at the root of the daemon. `App` has 75 fields, and about
530 methods in 42 files, each able to change anything.

Burin, the owner's other Rust program, has a layout and writing rules they find clean. This takes
its guidelines, improves them, and applies them to alpheus.

What the owner decided:

- architecture comes first: being lost between files is the problem to solve;
- one folder per feature (approach 1 below);
- no big rewrite: the code is tidied as real work touches it;
- the comments that explain Rust get in the way and go.

Success: to read or change a feature of the new layout, the owner opens one folder and knows from
the file names where to look.

## Goals

1. Write the target layout and the writing rules into the project's guides.
2. Add ratchet tests, so that what is not tidied yet cannot get worse.
3. Move one feature, the battery, as the pilot and the model for the next ones.

Non-goals: moving any other feature; any change of behaviour, key, log line or drawing; tidying
the other crates' layout.

Anti-goals: a big-bang move; a guardrail loosened to let a move pass; a rise in memory, threads or
wake-ups; a layout that needs a map to be read.

## Approaches

| Approach | For | Against |
|---|---|---|
| **1. A folder per feature (chosen)** | One place to look; each feature moves alone | Old and new layouts live side by side for months |
| 2. Crates in layers, as Burin | The compiler keeps the layers apart | Features call each other and all go through `App`, so nearly everything must move at once; a feature stays spread over the layers |
| 3. Keep the folders, only lighten `App` | Least work and risk | The owner stays lost between files |

Approach 1 leaves approach 2 open: an isolated feature can become a crate later.

## The target layout

It applies to `crates/alpheus-daemon/src`. The other crates keep their layout and take the writing
rules.

```
src/
  features/   one folder per feature: battery, bluetooth, wifi, timer, launcher...
  shell/      App, the Wayland windows, the start, the loop
  draw/       drawing the bar and the boxes
  sources/    the machinery the threads and D-Bus share
```

`lib.rs` and `main.rs` stay at the root. Existing files stay where they are until real work moves
them.

### Inside a feature

The same names in every feature; a file exists only when it has something to hold.

| File | Holds |
|---|---|
| `mod.rs` | the state and the rules, pure; the only way into the feature |
| `bus.rs` | what it reads from, and asks of, D-Bus |
| `audio.rs` | its PipeWire side |
| `panel.rs` | its part of the quick panel, or its own panel |
| `chip.rs` | what the bar shows of it, tooltip included |
| `config.rs` | its section of `bar.toml` |
| `app.rs` | the wiring: its object in `App` |
| `tests.rs` or `tests/` | its tests |

A file too big becomes a folder of the same name. A subject none of these names covers gets a file
named for it (`alert.rs`).

### Who may call whom

- A feature's submodules are private; `mod.rs` re-exports what others need. The compiler then keeps
  one feature out of another's insides. Where an integration test needs an item, it is re-exported
  `pub`; the submodule stays private.
- A host (the bar, the quick panel, the tooltips, the hooks) calls a feature. A feature does not
  reach into its host: it returns a value the host acts on. It may use the host's public types (a
  panel reads `Live` and returns a `QuickAction`), but it changes nothing of the host's.
- `sources/` keeps the threads, the bus connections and their supervision. What is read and what it
  means belong to the feature.

### `App` only hands out

- Each feature is one object, in one field of `App`. `App` gets no other new field. What the bar
  shows stays in `state::Bar`: a feature's object holds the rest.
- A method is on the object it is about, and is handed at most two other objects. Its signature
  shows what it reads (`&`) and what it changes (`&mut`). One that needs more stays on `App`.
- When only the end of a piece of work concerns another object, the method returns what happened
  and `App` acts on it.

## When code is tidied

| The work | What is tidied |
|---|---|
| A new feature | Born in `features/` |
| Real work on a feature (it has a spec and a plan) | Its first batch moves the feature to `features/`, then the work starts |
| A small fix | Only the functions it changes; nothing moves |

Moving and changing are never in the same commit. A move changes no behaviour. `ARCHITECTURE.md`
holds a table of the features and where each stands (moved or not), updated by each move.

## The writing rules (`docs/STYLE.md`)

`STYLE.md` is rewritten, shorter. Kept: plain forms over clever ones, long plain names, test names
as sentences, closed sets as enums, no `unwrap` outside a documented invariant, a reason on every
`unsafe`, the shape of a decision. Each rule keeps a real before and after from alpheus.

Changed or added:

1. **One order in every file:** the `//!` header, `use` and `mod`, constants, types each followed by
   its `impl`, functions, tests. A private helper used by one function may follow it.
2. **Short functions:** most under 40 lines, 60 at most. A longer one becomes a list of named steps.
   A plain table is the exception.
3. **A type that matters has its own file,** named after it. No `utils.rs`, no `helpers.rs`.
4. **The least visibility that compiles:** private, then `pub(super)`, `pub(crate)`, `pub`.
5. **File size:** past 500 lines, or 250 with types of its own, a file becomes a folder. The tested
   ceilings (800, and 1 500 for tests) stay.
6. **A short header:** one to three lines saying what the file is, then `Never:` and `See:` when
   there is something to say. Replaces the four-part header.
7. **A comment says why,** when the code cannot show it. Section 4 of today's `STYLE.md`
   (explaining Rust's forms) goes, and so does "every non-obvious line says why".

For example, the 30 lines heading `quick/app.rs` would become:

```rust
//! The quick settings panel's wiring: opens it, feeds it, carries out what it asks.
//!
//! Never: a Wi-Fi password in a command's arguments, a VPN name in a log, a panic.
//! See: docs/features/quick-settings.md
```

Existing comments follow these rules when their function is touched, not in a sweep. A fact found
only in a trimmed comment moves to the feature page or `docs/decisions.md`, it is not lost.

## The ratchets

Tests in the manner of `tests/size_ceiling.rs`: today's figure is the ceiling, and it only goes
down. Each is seen failing under a mutation.

| Measured | Today (the test's own count decides) |
|---|---|
| Fields of the daemon's `App`, those holding a feature's object (a `crate::features` type) not counted | 75 |
| Methods in the daemon's `impl App` blocks | about 530 |
| `.rs` files at the root of the daemon's `src/` | 39 |
| Production functions over 60 lines, whole workspace, each listed with its length | about 105 |

A new feature can therefore add its object, but a new method on `App` must first free one.

A function over 60 lines that is not listed fails. A plain table is listed with its reason.
The other writing rules are checked in review.

## The pilot: the battery

Chosen because it is spread over the panel, D-Bus, the alerts and the bar, yet small enough to
finish. It moves to `features/battery/`:

| From | To |
|---|---|
| `Battery`, `PowerState` and their kin in `system.rs` | `mod.rs` |
| `sources/dbus/upower.rs` | `bus.rs` |
| `sources/dbus/charge.rs`, `charge_act.rs` (the charge limit) | `charge.rs` and its folder |
| `quick/battery.rs` | `panel.rs` |
| the battery parts of `segments.rs` and `tooltips.rs` | `chip.rs` |
| `notify/battery_alert.rs` | `alert.rs` |
| the `[battery]` section of the configuration | `config.rs` |
| the battery methods of `notify/app.rs` and `quick/app.rs` | `app.rs` |
| the field `App::battery_alerts` and `QuickApp::charge_tap` | the battery's object in `app.rs` |

`Bar.battery`, the last reading, stays in `state::Bar`, and the alerts are still fed before the bar
keeps it (a guardrail pins that order). `Quick::open_battery` is the panel's and stays in `quick/`.

The power profiles (`power/`, `sources/dbus/power.rs`) are another feature and stay. The shared
D-Bus thread and the quick panel stay where they are and call the feature.

The pilot shows the rules work, or corrects them: what it teaches goes back into the guides before
they are called settled.

## Constraints

- **Guardrails.** Many tests name files and functions (`guardrails.rs`, `guardrails_charge.rs`,
  `size_ceiling.rs`). A move updates the path and keeps the same strictness. The D-Bus confinement
  list names the moved files one by one, never a whole folder.
- **Paths in comments and docs** must exist (`crates/alpheus-common/tests/durability.rs`).
- **Cited tests** keep their function names; `docs/decisions.md` sources must stay true.
- **Cost.** Memory is measured once, before and after the pilot, by the project's method. No rise
  beyond its noise is accepted.

## What changes in the guides

- `docs/ARCHITECTURE.md`: the target layout, the rules above, the table of features.
- `docs/STYLE.md`: rewritten as above.
- `CONTRIBUTING.md` and `AGENTS.md`: "when code is tidied", and pointers.
- `docs/adding-a-module.md`: a new module is born in `features/`.
- `docs/decisions.md`: one entry for the layout, one for tidying at real work.
- `.claude/agents/` is not in the repository: the two agents there are brought up to date in the
  owner's checkout after the merge. Until then each brief to them points at the new rules.

## Left to the builder

The order of the commits, the exact split of the battery's files within the names above, how the
ratchets count, and the wording of the guides. The owner merges.
