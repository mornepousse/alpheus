# How Rust Wayland projects organise their state: a study for the context-and-effects spec

Date: 2026-12-21. Read-only study for `docs/superpowers/specs/2026-12-21-context-and-effects.md`.
Sources were shallow clones of each project's default branch, taken on this date. Every URL is pinned
to the commit that was read. Code excerpts are short and quoted as they are, apart from elisions marked `...`.

| Project | Commit read |
|---|---|
| niri (YaLTeR/niri) | `e94de1414e75f4940aa8b2faf99573c44081efd7` |
| cosmic-comp (pop-os) | `db026f66ecedc33bc78d8bc04b7fbd7616778039` |
| cosmic-panel (pop-os) | `52b13c3c7d4c255ff662450a7f8edaadb50dcfc3` |
| cosmic-applets (pop-os) | `645a6341f90ae436ddf106ae16a532bc07a20442` |
| smithay, anvil (Smithay/smithay) | `0316804243e4a37f200b98dfc0c63cc0418fa28f` |
| smithay-client-toolkit (Smithay/client-toolkit) | `9049881d9c204d9b88a0881d4127e210d38aef7f` (0.21.1 + unreleased) |
| ironbar (JakeStanger/ironbar) | `e2ba4134d6f9377978ccbd94dd560d0ba8b88031` |
| ashell (MalpenZibo/ashell) | `ddefdc8c75252093f4bde937309dd4cf76d1b1c3` |
| Waybar (Alexays/Waybar) | `include/AModule.hpp` on `master`, for contrast only |

## Summary

1. **Every Rust Wayland project studied has a central struct. None of them is small.** niri's `Niri`
   has 138 public fields, and `State` plus `Niri` carry about 270 methods across 13 files.
   cosmic-comp's `Common` has about 80 fields. anvil's `AnvilState` has about 45. smithay requires
   this: every handler trait is implemented on the one state type. What keeps these projects
   manageable is not a small root. They keep **the domain logic out of the root**, in sub-structs
   that do not know the root exists: niri's `Layout<W: LayoutElement>`, its `ui::*` dialogs, and
   cosmic-comp's `Shell`. The root is the wiring layer.
2. **Derive state once per loop iteration; don't command it.** niri does not send "acquire the
   keyboard" or "redraw" to anything. Handlers change state and set flags. Then one
   `refresh_and_flush_clients` pass, run after each `dispatch`, works out keyboard focus from a
   priority list of modal UIs, redraws the outputs marked as queued, and drains the pending queues.
   alpheus already has this phase (`after_dispatch`, `keyboard_wanted()`). The spec leaves it out
   and turns things into effects that could be derived instead.
3. **Asks to the host are typed by whoever produces them, and their number is small.** ironbar
   modules send a 5-variant `ModuleUpdateEvent<T>`. ashell modules return their own `Action` enum
   by value, and the parent maps it in one `match`. cosmic-comp's `Shell` pushes a typed
   `PendingFocusOverride` on its own field, and the root drains it. alpheus's own `LinkOutput` works
   the same way.
4. **The best tests are on Wayland-free state machines driven by an `Op` enum** (niri's layout
   proptest). The ironbar and ashell modules are barely tested.
5. **Process or thread isolation is the opposite of alpheus's constraints.** cosmic-applets runs one
   process per applet. ironbar runs one tokio task per module, and Waybar a thread per module. Their
   module isolation comes from the process or thread boundary, and alpheus cannot pay that price.

## niri

### State shape

`State` has three fields. Everything else lives in `Niri`:

```rust
// src/niri.rs:783
pub struct State {
    pub backend: Backend,
    pub niri: Niri,
    pub spawner: spawning::Spawner,
}
```

https://github.com/YaLTeR/niri/blob/e94de1414e75f4940aa8b2faf99573c44081efd7/src/niri.rs

`Niri` (line 222) has 138 `pub` fields, mixed together: protocol states, `layout: Layout<Mapped>`,
`HashMap`s keyed by surface (`mapped_layer_surfaces: HashMap<LayerSurface, MappedLayer>`,
`output_state: HashMap<Output, OutputState>`), UI objects (`exit_confirm_dialog`, `screenshot_ui`,
`window_mru_ui`), and flags (`cleanup_renderer_cache`, `monitors_active`). Splitting `backend` from
`niri` is the one structural trick that matters. It lets `self.niri.redraw_queued_outputs(&mut
self.backend)` borrow two disjoint fields. This is the spec's `shared` / `f` regrouping (Task K2),
done for a different reason.

So niri is a god object. It stays workable for three reasons, given in order below.

### 1. The hard logic is generic and knows nothing of Wayland

`src/layout/` (5,178 lines in `mod.rs` alone) is generic over the windows it arranges, so its tests
use a fake window:

```rust
// src/layout/mod.rs:131
pub trait LayoutElement {
    /// Type that can be used as a unique ID of this element.
    type Id: PartialEq + std::fmt::Debug + Clone;
    fn id(&self) -> &Self::Id;
    ...
```

https://github.com/YaLTeR/niri/blob/e94de1414e75f4940aa8b2faf99573c44081efd7/src/layout/mod.rs

`src/layout/tests.rs` (4,931 lines) implements `LayoutElement for TestWindow` and drives the layout
with a proptest `Op` enum:

```rust
// src/layout/tests.rs:409
#[derive(Debug, Clone, Arbitrary)]
enum Op {
    AddOutput(#[proptest(strategy = "1..=5usize")] usize),
    ...
    RemoveOutput(#[proptest(strategy = "1..=5usize")] usize),
    FocusOutput(#[proptest(strategy = "1..=5usize")] usize),
```

https://github.com/YaLTeR/niri/blob/e94de1414e75f4940aa8b2faf99573c44081efd7/src/layout/tests.rs

The developer guide makes this the rule: "When adding new operations to the layout, add them to the
`Op` enum ... (this will automatically include it in the randomized tests)"
(https://github.com/YaLTeR/niri/blob/e94de1414e75f4940aa8b2faf99573c44081efd7/docs/wiki/Development:-Developing-niri.md).

### 2. UI pieces are leaf objects that report what changed

A dialog does not redraw and does not touch the seat. It changes its own state and returns a `bool`.
The caller, a `State` method, decides what follows:

```rust
// src/input/mod.rs:971
Action::Quit(skip_confirmation) => {
    if !skip_confirmation && self.niri.exit_confirm_dialog.show() {
        self.niri.queue_redraw_all();
        return;
    }
```

https://github.com/YaLTeR/niri/blob/e94de1414e75f4940aa8b2faf99573c44081efd7/src/input/mod.rs
and `src/ui/exit_confirm_dialog.rs` (`pub fn show(&mut self) -> bool`, `hide`, `is_open`, `render`).

Here, the redraw is the "effect", and it is the caller's line. The leaf only reports.

### 3. One refresh pass per loop iteration derives the rest

```rust
// src/main.rs:299
.run(None, &mut state, |state| state.refresh_and_flush_clients())
```

```rust
// src/niri.rs:893 (State::refresh, abridged)
self.notify_blocker_cleared();
self.niri.popups.cleanup();
self.refresh_popup_grab();
self.update_keyboard_focus();
self.niri.refresh_window_states(&self.backend);
self.niri.refresh_layout();
...
```

`update_keyboard_focus` does not take requests. It works out focus from state, in priority order:

```rust
// src/niri.rs:1385
let focus = if self.niri.exit_confirm_dialog.is_open() {
    KeyboardFocus::ExitConfirmDialog
} else if self.niri.is_locked() {
    KeyboardFocus::LockScreen { surface: self.niri.lock_surface_focus() }
} else if self.niri.screenshot_ui.is_open() {
    KeyboardFocus::ScreenshotUi
} else if self.niri.window_mru_ui.is_open() {
    KeyboardFocus::Mru
} else if let Some(output) = self.niri.layout.active_output() {
```

A redraw works the same way: `queue_redraw(&output)` moves a per-output `RedrawState` to `Queued`,
and `redraw_queued_outputs` (line 4322) renders whatever is queued, once, in the refresh pass.

### What is less good

`State::do_action` (`src/input/mod.rs:962`) is a single `match` of about 2,000 lines, and its arms
call across sub-objects directly (`self.niri.layout.focus_left(); ...; self.niri.queue_redraw_all()`,
with a `// FIXME: granular` comment). Calls between siblings at the root are normal in niri. The
discipline is only that the sub-objects (`Layout`, the `ui::*` structs) never reach a sibling. Tests
outside the layout run a real in-process server and client (`src/tests/fixture.rs`: `Fixture { event_loop, state }`).
These are integration tests, like alpheus's headless suite.

### smithay handler glue in niri

The protocol handlers are thin. The trait asks only for the sub-state it owns:

```rust
// src/handlers/layer_shell.rs
impl WlrLayerShellHandler for State {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.niri.layer_shell_state
    }
    fn new_layer_surface(&mut self, surface: WlrLayerSurface, wl_output: Option<WlOutput>, ..) {
```

https://github.com/YaLTeR/niri/blob/e94de1414e75f4940aa8b2faf99573c44081efd7/src/handlers/layer_shell.rs

The bodies still do real work (`new_layer_surface` is about 25 lines), but the per-surface data
lives in side tables keyed by the surface (`mapped_layer_surfaces`), not in the handler.

## smithay: anvil and `Dispatch2`

anvil's `AnvilState<BackendData>` (https://github.com/Smithay/smithay/blob/0316804243e4a37f200b98dfc0c63cc0418fa28f/anvil/src/state.rs, line 134)
is the reference layout: one struct, about 45 fields, grouped by comment
(`// desktop`, `// smithay state` with one `*State` per protocol, `// input-related fields`). It is
an example, not a model of modularity, and does not try to be one.

The more important change is upstream. smithay, and since 0.21.0 smithay-client-toolkit, dispatch
through the object's **user data** (`Dispatch2`), and one `delegate_dispatch2!(State)` replaces the
per-protocol `delegate_*!` macros:

```rust
// smithay src/wayland/dispatch2.rs:6
pub trait Dispatch2<I: Resource, State> {
    fn request(&self, state: &mut State, client: &Client, resource: &I,
               request: I::Request, dhandle: &DisplayHandle, data_init: &mut DataInit<'_, State>);
    fn destroyed(&self, _state: &mut State, _client: ClientId, _resource: &I) {}
}
```

https://github.com/Smithay/smithay/blob/0316804243e4a37f200b98dfc0c63cc0418fa28f/src/wayland/dispatch2.rs

SCTK's CHANGELOG for 0.21.0 says "All `delegate_*!` macros except `delegate_registry!` replaced
with single `delegate_dispatch2!`"
(https://github.com/Smithay/client-toolkit/blob/9049881d9c204d9b88a0881d4127e210d38aef7f/CHANGELOG.md).
alpheus is on 0.21.1 (`Cargo.lock`), so it already has this. The handler still receives `&mut D`
(the whole state) after the user data has decoded the event (`src/shell/wlr_layer/dispatch.rs:54`:
`data.configure(conn, qh, &layer_surface, configure, serial)`). So **SCTK does not remove the
`&mut App` requirement.** It only moves protocol decoding out of the application.

The SCTK examples (`examples/simple_layer.rs`, `generic_simple_window.rs`, `session_lock.rs`...)
each have **one** surface and one flat state struct (`SimpleLayer { width, height, first_configure, .. }`).
They show nothing about modularity across several surfaces. Routing a callback to the owner of its
surface is left to the application, so the spec's `on_surface(id, event)` router is the usual
answer, not something unusual.

## cosmic-comp

```rust
// src/state.rs:230
pub struct State {
    pub backend: BackendData,
    pub common: Common,
    pub ready: Once,
    pub last_refresh: LastRefresh,
    pub kiosk_command: Option<Command>,
}
```

https://github.com/pop-os/cosmic-comp/blob/db026f66ecedc33bc78d8bc04b7fbd7616778039/src/state.rs

This is the same split as niri (backend / everything else). `Common` (line 240) has about 80 fields,
mostly `*_state` protocol objects, plus `pub shell: Arc<parking_lot::RwLock<Shell>>`. The lock is
there because other threads read the shell. alpheus would not adopt it: no threads on the UI state.

`Shell` (`src/shell/mod.rs:289`, a 5,469-line file with about 106 `pub fn`) owns workspaces, seats,
the pending windows and layers, resize, zoom and the overview. Two habits are worth noting.

**Narrow capabilities are passed as arguments, not in a context:**

```rust
// src/shell/mod.rs:1790
pub fn activate(
    &mut self,
    output: &Output,
    idx: usize,
    workspace_delta: WorkspaceDelta,
    workspace_state: &mut WorkspaceUpdateGuard<'_, State>,
) -> Result<Point<i32, Global>, InvalidWorkspaceIndex> {
```

**A sub-object that cannot reach a sibling queues a typed request on its own field**, and the root
drains that queue in its refresh:

```rust
// src/shell/mod.rs:3281 (inside Shell)
self.pending_focus_overrides.push(PendingFocusOverride { seat, surface: parent });

// src/shell/focus/mod.rs:603 (on Common, takes &mut State)
pub fn refresh_focus(state: &mut State) {
    let focus_overrides =
        std::mem::take(&mut state.common.shell.write().pending_focus_overrides);
    for focus_override in focus_overrides { ... Shell::set_focus(state, ..) }
```

https://github.com/pop-os/cosmic-comp/blob/db026f66ecedc33bc78d8bc04b7fbd7616778039/src/shell/focus/mod.rs

This is the spec's effect sink, but **typed by its producer and stored where the producer lives**,
not one global enum.

## cosmic-panel and cosmic-applets

The panel is a Wayland client (layer shell, toward the real compositor) and also an embedded
**Wayland server** for its applets:

```rust
// cosmic-panel-bin/src/xdg_shell_wrapper/shared_state.rs:32
pub struct GlobalState {
    pub space: SpaceContainer,
    pub client_state: ClientState,
    pub server_state: ServerState,
    pub start_time: std::time::Instant,
    pub iter_count: u128,
}
smithay::delegate_dispatch2!(GlobalState);
```

https://github.com/pop-os/cosmic-panel/blob/52b13c3c7d4c255ff662450a7f8edaadb50dcfc3/cosmic-panel-bin/src/xdg_shell_wrapper/shared_state.rs

Again a root with three sub-states, split by role (client side, server side, layout).

Each applet is its own process: one multicall binary dispatched on `argv[0]`
(https://github.com/pop-os/cosmic-applets/blob/645a6341f90ae436ddf106ae16a532bc07a20442/cosmic-applets/src/main.rs),
each running a whole libcosmic/iced application. Inside an applet the shape is Elm. The popup is
opened by **returning a task**, and its id comes back as a later message:

```rust
// cosmic-applet-power/src/lib.rs:112
fn update(&mut self, message: Self::Message) -> app::Task<Self::Message> {
    match message {
        Message::TogglePopup => {
            if let Some(p) = self.popup.take() {
                return cosmic::surface::surface_task(cosmic::surface::action::destroy_popup(p));
            } else {
                return cosmic::surface::surface_task(cosmic::surface::action::app_popup(
```

https://github.com/pop-os/cosmic-applets/blob/645a6341f90ae436ddf106ae16a532bc07a20442/cosmic-applet-power/src/lib.rs

The isolation is excellent: one applet cannot reach another's state, because they are separate
processes. The price is a whole iced runtime, its fonts and its buffers in every applet. For alpheus
this is the wrong trade, and the spec already rejects it.

## ironbar

GTK4 and tokio. A module gets a context and talks to the bar only through channels:

```rust
// src/modules/mod.rs:108
pub struct WidgetContext<TSend, TReceive> where TSend: Clone {
    pub id: usize,
    pub ironbar: Rc<Ironbar>,
    pub bar: Rc<Bar>,
    pub popup: Rc<Popup>,
    pub tx: mpsc::Sender<ModuleUpdateEvent<TSend>>,
    pub update_tx: broadcast::Sender<TSend>,
    pub controller_tx: mpsc::Sender<TReceive>,
    // TODO: Don't like this - need some serious refactoring to deal with it
    pub button_id: usize,
```

The asks a module may send to the host are **five**:

```rust
// src/modules/mod.rs:89
pub enum ModuleUpdateEvent<T: Clone> {
    Update(T),           // to the module's own UI
    TogglePopup(usize),  // button id
    OpenPopup(usize),
    ClosePopup,
    LockVisible(bool),   // (abridged)
```

The host applies them in one `match` (`setup_receiver`, line 459). The popup host owns *which*
popup is open (`popup.show(id, button_id)`, `popup.hide()`). The module owns *what is inside*
(`into_popup` builds it). Modules never talk to each other. Shared data comes from `Clients`
(`src/clients/mod.rs:118`), a registry of service singletons
(`HashMap<RegistryKey, Box<dyn Any + Send + Sync>>`) that modules subscribe to.

https://github.com/JakeStanger/ironbar/blob/e2ba4134d6f9377978ccbd94dd560d0ba8b88031/src/modules/mod.rs

The less good parts: every module's controller is an async task with a timer of its own
(`clock.rs:111`, a `sleep` loop). `WidgetContext` carries `Rc<Bar>` and `Rc<Popup>`, so a module
*can* reach the host, and the "TODO: Don't like this" admits it. Tests are thin: 62 `#[test]` in the
whole crate, mostly parsers.

## ashell (the closest in shape to alpheus)

iced with layer shell, one process, one `App` struct, **one field per module**:

```rust
// src/app.rs:77 (abridged)
pub struct App {
    config_path: PathBuf,
    pub general_config: GeneralConfig,
    pub outputs: Outputs,
    pub workspaces: Workspaces,
    pub tray: TrayModule,
    pub settings: Settings,
    pub media_player: MediaPlayer,
    pub notifications: Notifications,
    pub osd: Osd,
    ...
```

https://github.com/MalpenZibo/ashell/blob/ddefdc8c75252093f4bde937309dd4cf76d1b1c3/src/app.rs

`src/app.rs` is 1,214 lines. Most modules' `update` gets **no context**. It returns the module's
own `Action` enum (12 modules do this; the rest return an iced `Task` or `()`):

```rust
// src/modules/settings/mod.rs:121
pub enum Action {
    None,
    Command(Task<Message>),
    CloseMenu(SurfaceId),
    RequestKeyboardWithCommand(SurfaceId, Task<Message>),
    SyncPasswordRequest,
    PasswordDialogClosed(Task<Message>),
    OpenTooltipMenu(SurfaceId, MenuType, ButtonUIRef),
    CloseTooltipMenu(SurfaceId, MenuType),
    ToggleDnd,
}
```

`App::update` maps it, one arm per action, onto the host object (`outputs`):

```rust
// src/app.rs:625
Message::Settings(message) => match self.settings.update(message) {
    modules::settings::Action::None => Task::none(),
    modules::settings::Action::Command(task) => task.map(Message::Settings),
    modules::settings::Action::CloseMenu(id) => {
        self.outputs.close_menu(id, None, self.general_config.enable_esc_key)
    }
    modules::settings::Action::RequestKeyboardWithCommand(id, task) => {
        Task::batch(vec![task.map(Message::Settings), self.outputs.request_keyboard(id)])
    }
```

The same mapping nests. `Settings` maps `audio::Action::ToggleSinksMenu` into its own state and
returns `Action::None` (`src/modules/settings/mod.rs:481`). Some asks stay within their parent and
never reach `App`.

The less good parts: keyboard focus for menus is an explicit request/release (`request_keyboard`,
`release_keyboard`). That is the same class of bug alpheus had and later fixed by derivation
(`keyboard_wanted()`). There are 149 `#[test]` in the crate.

## Waybar (contrast)

`AModule` (https://raw.githubusercontent.com/Alexays/Waybar/master/include/AModule.hpp): each module
is a GTK widget with `update()`, woken through a `util::CoalescingDispatcher dp`. Many modules own
`util::SleeperThread`s (the battery module has three:
`thread_`, `thread_battery_update_`, `thread_timer_`). Isolation comes from threads. This is the cost
alpheus exists to avoid.

## Comparison with alpheus and the spec

### What fits alpheus's constraints

| Pattern | Where | Fits? | Why |
|---|---|---|---|
| Root split into a few disjoint sub-structs so that two can be borrowed at once | niri `State{backend,niri}`, cosmic-comp `State{backend,common}`, cosmic-panel `GlobalState{space,client_state,server_state}` | **Yes** | This is the spec's K2 (`sctk`, `shared`, `f`, `bar`, `popup`). Every mature project does it. |
| Domain logic generic and free of Wayland, tested by an `Op` sequence | niri `Layout<W>` and its proptest | **Yes** | No runtime cost. It needs `proptest` as a *dev*-dependency only, or a hand-rolled `Op` list, which is enough. |
| Leaf objects return "what changed" (`bool`, a small enum); the caller decides | niri `ui::*`, ashell `Action` | **Yes** | No sink, no allocation, testable by equality. |
| One pass per loop iteration derives focus, redraw and cleanup | niri `refresh_and_flush_clients`, cosmic-comp `refresh_focus` | **Yes. alpheus already has it** | `startup/mod.rs` `main_loop` calls `after_dispatch(state)` after each `event_loop.dispatch`. `keyboard_wanted()` is already a derivation. |
| Typed queue per producer, drained by the root | cosmic-comp `pending_focus_overrides`, alpheus `LinkOutput::merge` | **Yes** | The same cost as one global `Vec<Effect>`. |
| Popup host owns *which*, module owns *what* | ironbar `TogglePopup(id)` / `popup.show` + `into_popup` | **Yes** | This is the spec's cure for cause 1. |
| One process per applet | cosmic | **No** | Resident memory times N. |
| Task or thread per module; `Rc` handles to the host in the context | ironbar, Waybar | **No** | Threads and timers. `Rc<Bar>` gives back the host. |
| `Arc<RwLock<Shell>>` | cosmic-comp | **No** | No threads read alpheus's UI state. |

### Where the spec contradicts what these projects do

1. **The "Prior art" section says: "What all of them agree on: ... a handler never reaches into a sibling".**
   That is true of the process-isolated and channel-isolated ones (cosmic-applets, ironbar). It is
   *not* true of the two compositors. niri's `do_action` arms and cosmic-comp's `State` methods call
   several sub-objects directly. Their rule is narrower: **sub-objects are leaves, and orchestration
   lives on the root.** The spec should state its own rule as a choice, not as a consensus. Its rule
   is stricter: orchestration lives in the appliers, and features emit.
2. **The "Prior art" section says ashell modules "have `update` returning `Task`".** That is
   inaccurate: 12 of them return their own `Action` enum, and `App` maps it (above). This matters,
   because ashell's way is a third option between the spec's global `Effect` and relm4's forwarding
   closures, and the spec does not weigh it. The relm4 objection ("25 forward closures on `App`")
   does not apply to it. The mapping is a `match` arm in the router the spec already has.
3. **Effects for what is derived state.** `Effect::Keyboard(Acquire/Release)` and
   `Effect::Bar(Redraw)` are commands to the host. niri, and alpheus's own `keyboard_wanted()`,
   compute them instead. The spec already folds `Redraw` into the `dirty` flag. The same treatment
   suits the keyboard. In the refresh pass, keyboard interactivity is derived from "which overlay or
   grabbing popup is open". `KeyFx` can then disappear, and with it one class of bugs: an acquire
   with no matching release.

### What the spec misses

1. **The refresh pass as a named part of the design.** The spec drains effects "after each routed
   event". niri and cosmic-comp also have a *derive* step after the queue: focus, keyboard
   interactivity, redraw, buffers "waiting", and the deferred draws of the launcher, notes, select
   and pick that `main_loop` already calls. The spec should name `after_dispatch` as the place for
   derivations and decide, effect by effect, whether it is a command (stays an `Effect`) or a fact
   (becomes state read by the refresh). Candidates for facts: `Keyboard`, `Bar(Redraw)`,
   `Popup(Repaint)`, and perhaps the overlay "close the others" rule, written as an invariant ("at
   most one overlay open") that the refresh enforces.
2. **Typed per-producer outcomes as an allowed form.** For a feature whose asks are few and fixed, a
   handler that returns its own small `Out` (an enum, or a struct of `Option`s like `LinkOutput`)
   needs no sink and no `Ctx` at all. It cannot lose effects on an early return, because the return
   *is* the outcome. The spec's rejection of `-> Vec<Effect>` (one allocation per event) does not
   cover `-> Out`. The global `Effect` stays for what is truly cross-cutting: a notice, opening or
   closing a popup, a hook. Recommendation: write the rule as "a leaf returns its outcome; the
   global sink is for asks whose receiver is another feature or a host", and count both in R7.
3. **Explicit arguments before `Ctx`.** cosmic-comp passes `&mut WorkspaceUpdateGuard` and niri
   passes `&mut self.backend`, exactly where they are needed. A handler that needs only `now`, or
   only the executor, should take that, not a `Ctx`. R5 caps `Ctx`'s size. It could also prefer "no
   `Ctx` parameter" where one argument is enough, which makes testing even simpler.
4. **Property tests of the host's invariants.** The spec's `FakeCtx` tests check one handler's
   output. niri's most valuable tests check **invariants over random sequences**. The popup host,
   overlay exclusivity and keyboard derivation are where alpheus's past bugs were (focus, a
   keyboard kept past a close, replace ordering). An `Op` enum (`OpenPopup(k)`, `OpenLauncher`,
   `Close(k)`, `Key`, `SurfaceClosed(id)`, ...) driven over a `Wayland`-free host would test them.
   Invariants such as "keyboard wanted iff an overlay or grabbing popup is open" and "at most one
   overlay" fit this kind of test. A hand-written list of sequences is enough if a new dev-dependency
   is not wanted.
5. **Side tables keyed by surface.** niri keeps per-surface data in `HashMap<Surface, Data>` on the
   root and routes by lookup. alpheus's `on_surface(SurfaceId, ..)` router does the same with a
   closed `match`. Nothing to change, but the spec can cite it as prior art. SCTK 0.21's `Dispatch2`
   does not provide this routing, and every SCTK example has a single surface.

### Honest bottom line

No studied project has a root as small as the spec's target (60 methods on `App`). niri has about
270 methods and stays readable because the code that matters is in leaves that never see `State`.
The spec's goal is reachable, and stricter than its peers. But the lesson from the peers is that
**what keeps a codebase healthy is leaf purity, plus derivation in one refresh pass**. The root's
method count matters less. If the ratchets must prioritise, R2 (migrated features have no `App`) and
R3 (no foreign state) carry the lesson. `APP_METHODS -> 60` is a consequence and should not drive
the work.
