# Asks between features, L2's handles, and the `Popups` question

Written from the code at `refactor/pilot-host` (L1e). Nothing here is decided except where the
owner's question is marked open.

## (a) Asks between features

L1e's ratchet counts a call to another feature's lender as an access: I1b is **108** (not 96).
The calls are the asks below. Each is "feature A makes leaf B do something, inside a closure the
root lends". The target shape is the leaf template's: A's handler returns an `Out` variant naming
the request, the root's mapper gives it to B and, when A needs the answer, gives the answer back.

```rust
// today (quick/app/mod.rs:388)
QuickAction::Shield(ask) => { self.with_shield(|s| s.ask(ask, before, now)); .. }
// target: the leaf names, the root delivers
QuickOut::ShieldAsk(ask, before) => { let out = self.shield.ask(ask, before, now); self.map_shield(out) }
```

| Ask | Site | Caller chain (up to the loop) |
|---|---|---|
| quick -> Shield `before_panel` | quick/app/mod.rs:292 | `quick_toggle` <- popup/kinds.rs:23 (host) |
| quick -> Shield `ask` | :388 | `quick_action` <- `quick_with` <- `quick_key`, `quick_pointer`, `quick_verb` (3) |
| quick -> Shield `panel_wants_read` | :457, and popup/applier.rs:60 | `quick_refresh` <- 8 callers (wifi/follow, auto/night x4, auto/gamma, route/mod, `quick_action`) |
| quick -> Shield `failed_due` | :521 | `quick_tick` <- its calloop timer (1) |
| quick -> Shield `forget_listing` | :580 | `quick_closed` <- popup/kinds.rs:39, applier.rs:90, `quick_toggle` (3) |
| quick -> dnd toggle | :378 | `quick_action` (as above) |
| quick -> notify verb | :402 | `quick_action` -> `notifications_verb` (a `Reply`) |
| notify -> dnd `verb` | notify/app.rs:128, 132 | `notifications_verb` <- socket glue, quick:402, tools/app/mod.rs:611 (3) |
| notify panel -> dnd | notify/panel_app.rs:106 | `panel_action` <- 4 key and pointer paths |
| privacy -> dnd `sharing_follow` | privacy/app.rs:72 | `privacy_changed` <- route/mod.rs:105 (feed), captures/app.rs:667, privacy/camera_app.rs:128, privacy/app.rs:87 (4) |
| auto -> Shield `switch` | auto/app/mod.rs:214 | `carry_out` closure <- `auto_run` <- route/mod.rs:119 (feed), route/shield.rs:68 (2) |
| launcher -> Shield `picked` | launcher/surface/open.rs:168 | `activate` <- `launcher_outcome_inner` <- `launcher_outcome` <- key, click, 597 (3 levels, 3 entries) |

Two more touches the I1b ratchet does not see: other features call `app.quick_refresh()` (wifi,
auto) and `captures` calls `privacy_changed`; those are `App` methods, counted by
`APP_METHODS`, and fall only when the callee becomes a leaf with an `Out`.
`shell/popup/applier.rs:60` is already the root; it only changes spelling.

**Chains longer than one caller.** L1d counted three (launcher, auto). From the table, six
`Out`s cross more than one hop: launcher's picked answer (three levels), auto's switch (two
entries, and a result that must come back: `shield_started`), notify's DND verb (three
entries, returns a `Reply`), privacy's `sharing_follow` (four entries), quick's Shield asks of
`quick_closed` and `quick_refresh` (three and eight entries).

**How to shorten them.** The entries (socket verb, popup key, feed, timer) are all root code
already. Move the dispatch there, so each `Out` is mapped once, at the entry, not carried up:
- *privacy*: `privacy_changed` splits in two: the leaf returns `Out::{Follow, Sharing(bool)}`;
  the root's `map_privacy` does the popup and `self.dnd`; the 4 entries call `map_privacy`.
- *auto*: `auto_run` moves to `route/` as `map_auto`; the Shield order is applied there
  (`self.shield.switch` then `self.auto.shield_started(result)`); `carry_out` takes no closure.
  Both entries are already in the root.
- *launcher*: `activate` stops calling `perform`'s `Done::Reply`; `launcher_outcome` returns
  `LauncherOut::ShieldPicked(ids, reply, Pending)` up to the Dispatch/key entry, which the root
  maps (`shield.picked`, then `pending.reply`). One hop is unavoidable: the key handler.
- *notify*: `notifications_verb` becomes `NotifyOut::Dnd(verb, until)`; the socket glue,
  quick and tools call the root's `map_notify_verb` (the `Reply` is built there).
- *quick*: the entries `quick_key/pointer/verb/toggle/closed/tick` return `QuickOut` lists
  (one `Out` per effect, in the template's fixed `steps()` shape), mapped in the popup
  host's answer loop, which exists (`route_answers`). `quick_refresh`'s 8 callers become
  one `Out::Refresh` the feed mapper already knows (`pass.quick`).

**Cost per feature** (agent tokens, thousands; the Out, the mapper arm, the tests moved, a
mutation round): privacy 25, auto 40, notify 50, launcher 60, quick 90 (six sites, eight
`quick_refresh` callers, Bluetooth). About 265 in all, no new field, thread or dependency.
Then the lenders are deleted and I1b falls by 12 (the counted calls) to 96, the rest being
the other rows.

## (b) What L2 needs

Common to all: the loop handle (timers, pipe sources), `QueueHandle<App>`, the compositor,
`layers` (layer-shell), `shm`, `outputs`, `fonts`. Rule held: a leaf takes only the facts it
reads and answers an `Out`; creating a surface is Dispatch glue, in a file on the glue list.

| Part | Needs | Leaf | Stays glue | Leaf arguments |
|---|---|---|---|---|
| **osd** (surface.rs, 1055 lines) | compositor, layers, shm, outputs, qh, fonts, loop handle (expiry timer) | pill model, `heard`, `rows`, `bubble_moves`, `pill_size` (Wayland-free already) | `osd_create` (layer, pool, margin), `osd_sync` | `show(pill, now, cfg, focused: Option<&str>) -> Out::{Create(boxed), Update(boxed), Drop, Timer(deadline)}`: 4 |
| **wallpaper** (1482) | outputs, viewporter, compositor, layers, shm, qh, exec, mail (decode thread) | `start_choice`, `next_choice`, `dir_change`, generation and `finish` | `Backdrop::new` (compositor, layers, viewporter, output, scale, qh: 6), the decode thread's `shm` clone | `finish(generation, outcome, exec) -> Out::{Paint(i), Next(intent), Done}`; `shm` leaves the leaf |
| **notes** (3612) | loop handle (paste pipe, timer), data device, fonts, outputs, viewporter, popup | model, keys, marks, paste parsing | surface (layer, wheel, viewporter), the data-device read | `key(key, now, cfg) -> Out`, `paste(bytes) -> Out`: 3 |
| **select_app** (324) / **pick_app** (529) | layers, shm, qh, outputs, pointer, popup, hover | input to `SelectOut::{Draw, Finished(answer), Close(reason)}` (`closes_on`), pick's magnifier state | one layer surface per output, the pool | `input(ev, size) -> Out`: 2 |
| **capture flow** (app.rs 742, screencopy 541) | qh, screencopy manager, shm, exec, loop handle (child fds, timer), bus (notice), privacy | `CaptureApp`/`Step` (already pure), `Out::Notice`, `Out::Privacy(bool)` | screencopy and data-device `Dispatch`, `capture_watch` (a calloop source on a child's fd) | `step(step, now) -> Out`: 2 |

**Stop cases** (the plan's rule: more than a few explicit arguments).
1. `Backdrop::new` and `osd_create` need six handles each. A `SurfaceKit { compositor, layers,
   shm, qh, .. }` argument would be a root in disguise: refuse it. The leaf answers
   `Out::Create(spec)` and the glue file builds the surface from `App`'s own fields.
2. The capture flow starts children and watches their fds: `capture_grab` (output, rect, qh,
   manager, shm, mail) and `capture_record`. As in voice's design (L1b's left list), a `Host`
   handle `start(argv) -> ChildId`, `watch(fd)` is needed first; without it, capture is
   not a leaf. Clipboard-dependent: `notes/paste.rs` shares the data-device read with
   clipboard, which is not a leaf; `Out::ReadSelection` is the cut, after clipboard.
3. osd is the only part that fits in the stated rule as it stands; notes and select/pick fit
   if the glue stays; wallpaper fits with the shm moved out; captures stops.

Estimates: osd 40, wallpaper 70, notes 80 (paste last), select and pick 70, captures 90 if
`Host` exists, else 40 for the pure part and a stop.

## (c) The owner's question: calendar and resources inside `Popups`

`wayland/mod.rs` is held at 70 by `visibility_lists.rs:278`, which counts every non-private
field of that file, `App`'s feature-object fields among them (31 of its 67 fields, by a quick count, not the ratchet's). Two more fields would be 72 over 70. So `CalendarApp` and `ResourcesApp` sit in `Popups` (shell/popup/popups/mod.rs),
reached through its routing methods. Options, none chosen:

1. **Keep as is.** No ratchet change. Cost: two leaves live in an unrelated host; each reaches
   its owner only through `Popups`' methods (`calendar_out`, `resources_action`); I1b-style
   "one object per feature on `App`" (L4's end state) is false for two features.
2. **Raise the ceiling by 2** (70 to 72). One line, honest, two fields on `App`. It loosens a
   guardrail by hand, which the project's rule forbids unless the owner says so.
3. **Count feature-object fields apart.** The ratchet stops counting fields typed
   `crate::features::..` and gets its own list (`FEATURE_FIELDS`, only down at the end).
   The 70 then covers wire and handle fields only. It changes what is measured: the existing
   object fields (about 31 by a quick count) move to the new list at once, and the figure 70 drops by that much.
4. **Free two fields.** Fold or privatise two other `pub` fields of `App` (handles read only
   inside `wayland/`), then add the two leaves. Net zero, no ceiling change; needs a
   reading of which fields qualify (not done here).
5. **One `modules` field** holding the five module-popup leaves (calendar, resources, power,
   timer, media), a new type in `shell/popup`: +1 field instead of +5 over time, one object
   to route through, but it is `Popups` under another name unless it holds more than the
   leaves.

Effect on L4's end state ("one object per feature"): 2 and 3 give it, 4 gives it at a cost of
reading the fields, 1 and 5 do not.

## (d) The capture flow's `Host` child/fd handle (design only, batch L2b)

Nothing here is built. L2b made `select_app` and `pick_app` leaves; the flow in `captures/app.rs`
(742 lines, 30 `App` methods) is not, for the one reason (b) gave: it starts children and
watches their fds. Where the flow touches the outside today:

- `capture_run_tool` and `capture_record` spawn a process (`Tool`, the recorder) and keep it;
- `capture_watch(fd, Child)` registers a calloop `Generic` source on the child's exit fd, with a
  callback `|_, _, app: &mut App| app.capture_child_ready(child)`; `capture_unwatch` removes it;
- `capture_grab` asks the compositor for a frame (`qh`, the screencopy manager, `shm`, the mail
  sender for the worker thread) and `capture_timer_sync` keeps one deadline timer.

A leaf cannot own those: the source's callback needs `&mut App`, which is the root. The cut is a
small handle the root owns and lends by argument, never a field of the leaf and never a kit:

```rust
/// Children and the fds that report them: the only thing in the daemon that starts a process and
/// registers its fd, so a leaf asks and never touches the loop.
pub(crate) struct Children {
    loop_handle: Option<LoopHandle<'static, App>>,
    live: Vec<(ChildId, RegistrationToken)>,       // at most 2: a tool and a recorder
}
pub(crate) struct ChildId(u32);                    // the leaf's name for it: a generation, not a pid

impl Children {
    /// Watches `fd`; when it is readable the loop gives `ChildId` back through `Mail::Child`.
    pub(crate) fn watch(&mut self, id: ChildId, fd: OwnedFd) -> bool;
    pub(crate) fn unwatch(&mut self, id: ChildId);
}
```

How a leaf asks and is answered, in the template's shape (an `Out` names the request, the root
delivers, the answer comes back as an input):

```rust
// the leaf (CaptureApp), no handle, no App:
pub(crate) enum Out { Nothing, Spawn(Argv, ChildId), Watch(OwnedFd, ChildId), Kill(ChildId),
                      Notice(Notice), Privacy(bool), Frame(GrabAsk), Timer(Option<Instant>) }
fn step(&mut self, step: Step, now: Instant) -> Out;           // pure: Step is already a value
fn child_ended(&mut self, id: ChildId, exit: Option<i32>, now: Instant) -> Out;

// the root (startup/route/outs.rs), one arm per request:
Out::Watch(fd, id) => if !self.children.watch(id, fd) { out = self.capture.child_lost(id) },
Out::Spawn(argv, id) => { let c = self.exec.spawn(argv); ... self.capture.child_started(id, c) }
```

`watch`'s source callback stays `move |_, _, app| app.capture_child_ready(id)`: a Dispatch-like glue
(on the glue list), which calls `app.capture.child_ended(id, exit, now)` and maps the `Out`. The
child itself (`Child`, the `Tool`/recorder handle with its process group) stays held by the leaf as
a plain value: it is not Wayland and not the loop, only the `exit_fd` leaves it. So the handle
owns two things, the loop handle and the tokens, and nothing about what a capture is.

Two other asks remain root-only and are not part of this handle: the screencopy `Frame` request
(needs `qh`, the manager and `shm`: `Out::Frame(GrabAsk)` is answered by a glue method, which
returns the result as `Step::Frame`), and the deadline timer (`Timer::sync_opt`, the pattern of
the other leaves).

**Cost.** Memory: one struct of a `LoopHandle` clone (a few words) and at most two tokens,
about 64 bytes; no allocation per capture beyond what the flow does today. Wake-ups: none new:
the sources and the one deadline exist today, registered the same way, removed the same way; at
rest, no source is registered. Threads: none (the worker thread's mail is unchanged). Order and
log words are unchanged. Tokens (agent): about 90 for the flow (the 30 methods, the two child
paths, `capture_privacy` as `Out::Privacy`, the tests moved), plus 15 for `Children` and its
test with a fake fd (`pipe2`, no process); about 105 in all, one batch. Rule held: no kit, no
free function over `&mut App`; the stop case (b.2) lifts only if the handle is the one place
that registers a child's fd.
