# alpheus-compositor: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                 The normalised compositor model and the four sessions that read it: Hyprland, niri, Mango, Sway
  models/                Each compositor's answers and events folded into the normalised state: text in, state out, no socket
    hypr/                Hyprland, pure parsing: the event stream's lines and the JSON replies of the four read requests
      address.rs         The address of a Hyprland window, written one way
      effect.rs          `Effect`, what an event of the stream asks of the session
      event.rs           `Event`, one line of Hyprland's event stream, read
      model.rs           `Model`, Hyprland's state as the event stream moves it between two snapshots
      responses.rs       `Responses`, the raw answers to the four read requests
    mango/               Mango (0.18), pure parsing of the snapshots of its two `watch` connections
      watch.rs           `Watch`, which of Mango's two connections a line came from
    niri/                niri, pure parsing of its event stream, one JSON line per event
      fields.rs          The readers of an event body's fields, each with the error that names what is missing
    sway/                Sway (1.12), pure parsing of the replies to GET_WORKSPACES and GET_TREE
      tree.rs            The windows of Sway's tree, walked without recursion, and the readers of a node's fields
  sessions/              The sockets: each compositor's session, which publishes the state its model gives, and the peer's pid
    hypr.rs              Hyprland, READ ONLY
    mango.rs             Mango's session, READ ONLY: two connections that only receive its full snapshots
    niri.rs              niri's session, READ ONLY: one connection to `$NIRI_SOCKET` and its event stream
    peer.rs              Whose program listens on the compositor's socket, as the kernel reports it
    sway.rs              Sway's session, READ ONLY, over the i3 IPC on `$SWAYSOCK`: one connection subscribed, one asking
  state/                 What the bar knows about the compositor, whichever it is, as one normalized state
    compositor_state.rs  `CompositorState`, what the bar knows about the compositor, whichever it is
    example.rs           The reference state the tests of the crates above read
    nesting.rs           The bound on JSON nesting a Sway reply or a Mango line is held to before it is parsed
    toplevel.rs          `Toplevel`, one mapped window as the launcher lists it
    window.rs            `Window`, the class and the title of the window that has focus
    workspace.rs         `Workspace`, one workspace as the bar shows it
```
