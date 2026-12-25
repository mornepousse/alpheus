# alpheus-session-bus: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs              The session bus: the one connection, its codec, the tray, MPRIS, notifications and followed services
  codec/              What the tray reads from the session bus, decoded in place and bounded
    inbound.rs        `Inbound`, a call a client makes to the notification server, decoded and bounded
    label.rs          A dbusmenu label, read without its mnemonics
    reply.rs          `Reply`, the answer to a call, read by the call it answers
    signal.rs         Signals the tray reads, reduced to `Signal`, each checked for its sender and its shape
    values.rs         The values of a body, read in place and bounded: a variant, a list of strings, a dict of properties
    menu/             The tray menu's wire shapes and their bounded decoding
      layout.rs       `Layout`, a menu as an application sent it: its revision and its tree, bounded while decoding
      menu_node.rs    `MenuNode`, one node of a menu and what is below it
      menu_props.rs   `MenuProps`, the properties of one menu node, each present or absent
      toggle.rs       `Toggle`, the mark a menu entry carries
  conn/               The one owner of the session connection: who opens it, every client on it, what a read hands back
    bus_output.rs     `BusOutput`, what the wiring must do after a callback of the session connection
    bus_user.rs       `BusUser`, the client that opens the connection
    hosting.rs        Where a session-bus client lives, decided purely: who opens the connection and who joins it
    session_conn/     The session connection and everything that rides on it (`SessionConn`)
      pump.rs         What drives the connection: its fd, its deadline, the flush and the settle rounds that follow
      routing.rs      Routing what the bus delivers: answers to whoever asked, signals to their client, calls served or refused
      tray_side.rs    The tray's side of the connection, as the wiring uses it: its items, its menu, its gestures
  follow/             The services the bar follows on the session bus: players, the user's units, the appearance
    appearance.rs     The portal's color-scheme as a session-bus client: the one match rule and the one `ReadOne`, then the changes
    user_units.rs     The user manager's count of failed units, read on the session bus
    mpris/            The MPRIS consumer
      ask.rs          `Ask`, what one of the MPRIS consumer's calls was for
      inventory.rs    Mpris's inventory of players: which names are followed, their arrival, their release and the listing
      replies.rs      Mpris's intake: the answers to its calls and the signals it follows
      view_fn.rs      `ViewFn`, how the players become the bar's view: the media feature's function, given at wiring
  notify/             The notification server on the session bus: its name, its calls, its signals
    no_centre.rs      `NoCentre`, the notification centre of a connection that serves none
    notifications.rs  The `org.freedesktop.Notifications` server's D-Bus side
  tray/               The system tray: StatusNotifierItem watcher and host, and dbusmenu menus
    icons.rs          What the bar draws for a tray item: a Nerd Font glyph, never an image
    introspection.rs  What the watcher answers `Introspect` with: its object's interfaces, and the root that lists it
    menu_session.rs   One open `com.canonical.dbusmenu` menu, the D-Bus side only, pure over `Outbox`
    menu_update.rs    `MenuUpdate`, what an open menu became when an answer or a signal reached it
    prop.rs           `Prop`, an item property the host reads
    prop_set.rs       `PropSet`, a set of item properties
    prop_value.rs     `PropValue`, an item property as it was decoded
    role.rs           `Role`, whether the bar is the session's watcher or another one's host
    router.rs         `Tray`, the tray as a client of the session connection: the watcher, the host and the menu
    watcher.rs        The `org.kde.StatusNotifierWatcher` object, dispatched by hand on the incoming message
    items/            `Item`, one StatusNotifierItem as the host knows it
      changes.rs      `Changes`, what the host's items did since they were last asked
      gestures.rs     `GestureOutcome`, what a click or a wheel turn on an item becomes
      host.rs         The StatusNotifierItem host, a pure state machine over `Outbox`
      service.rs      What an item registers under: its bus name and its object path, checked, and the match rules made of them
  wire/               The connection to the session bus and what crosses it: the names, the typed calls, their messages
    address.rs        Where the session bus is: the address of the environment, or the runtime folder's socket
    incoming.rs       `Incoming`, what the connection hands back when it is read
    messages.rs       The messages the connection sends: a `Call` as its one message, the server's replies and signals
    names.rs          The names the session bus is spoken with, and the bounds held against a misbehaving application
    outbox.rs         `Outbox`, where a client of the connection puts its calls
    session_bus.rs    The tray's connection to the session bus, never blocking after the connect
    call/             `Call`, one typed call of the allowlist: nothing else is ever sent to the session bus
      call_error.rs   `CallError`, how a call fails
      call_id.rs      `CallId`, the handle of a call that waits for its answer
      method.rs       `Method`, the name of a call the allowlist holds
      property.rs     `Property`, what a `Get` may read
```
