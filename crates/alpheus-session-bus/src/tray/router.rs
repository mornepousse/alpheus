//! `Tray`, the tray as a client of the session connection: the watcher, the host and the menu.
//!
//! It also runs the protocol around the name: try to own `org.kde.StatusNotifierWatcher` without replacing
//! anyone; if another watcher has it, be a host only and follow its list; when it leaves, take
//! the name. It owns no connection: `SessionConn` (conn.rs) owns it and hands the tray its
//! answers, signals and incoming calls, with `&mut SessionBus` for what the tray sends.
//!
//! Never:
//! - route by anything but the serial a call was sent with, so a late answer reaches the asker and
//!   no one else;
//! - take the watcher's name from another host: alpheus queues and takes over only when it is
//!   released (docs/features/tray.md);
//! - own a connection or flush it, nor add a thread or a timer of its own
//!   (`the_tray_spawns_no_thread`, `nothing_resident_while_the_launcher_is_closed`).
//!
//! See: docs/features/tray.md, docs/ARCHITECTURE.md ("Sources: what feeds the loop").

use crate::codec::reply::Reply;
use crate::codec::signal::Signal;
use crate::conn::bus_output::BusOutput;
use crate::tray::items::Item;
use crate::tray::items::changes::Changes;
use crate::tray::items::gestures::GestureOutcome;
use crate::tray::items::host::Host;
use crate::tray::items::service::owner_rule;
use crate::tray::menu_session::MenuSession;
use crate::tray::menu_update::MenuUpdate;
use crate::tray::role::Role;
use crate::tray::watcher::Watcher;
use crate::wire::Message;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::call::property::Property;
use crate::wire::names::{MAX_ITEMS, WATCHER_INTERFACE, WATCHER_NAME, WATCHER_PATH};
use crate::wire::outbox::Outbox;
use crate::wire::session_bus::SessionBus;
use alpheus_base::log::write as log;
use alpheus_sources::session::tray::gesture::Gesture;
use alpheus_sources::session::tray::item_key::ItemKey;
use std::collections::HashMap;
use std::path::PathBuf;

/// The router's own calls, around the watcher's name. Not `Copy`: `Activate` carries
/// the gesture's `ItemKey`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Own {
    RequestName,
    /// Who owns the name: it was taken (`retry`: ask for it again if nobody does), or our
    /// RequestName failed (`!retry`: never loop on a bus that refuses it).
    WatcherOwner {
        retry: bool,
    },
    /// The other watcher's RegisteredStatusNotifierItems.
    WatcherItems,
    /// AddMatch, RemoveMatch, RegisterStatusNotifierHost: nothing to read.
    Ignore,
    /// An Activate sent by `gesture`: its answer may open the item's menu
    Activate(ItemKey),
}

pub struct Tray {
    watcher: Watcher,
    host: Host,
    /// The open menu (one at a time).
    menu: Option<MenuSession>,
    own: HashMap<CallId, Own>,
    role: Role,
    /// A RequestName is in flight (never two).
    requesting: bool,
}

/// The other watcher's signals, while we are a host only.
fn watcher_rule(watcher: &str) -> String {
    format!("type='signal',sender='{watcher}',interface='{WATCHER_INTERFACE}'")
}

impl Tray {
    /// Starts on `bus`: RequestName (DO_NOT_QUEUE), the narrowed NameOwnerChanged rule for WATCHER_NAME,
    /// the host's inventory. Never blocks, never flushes: `SessionConn::start_tray` does.
    pub(crate) fn start(bus: &mut SessionBus, proc_root: PathBuf) -> Tray {
        let unique = bus.unique_name().to_string();
        let mut t = Tray {
            watcher: Watcher::new(),
            host: Host::new(proc_root, unique),
            menu: None,
            own: HashMap::new(),
            role: Role::Starting,
            requesting: false,
        };
        t.call(bus, Call::AddMatch { rule: owner_rule(WATCHER_NAME) }, Own::Ignore);
        t.request_name(bus);
        t.host.start(bus);
        t
    }

    fn call(&mut self, bus: &mut SessionBus, call: Call, own: Own) {
        let id = bus.call(call);
        self.own.insert(id, own);
    }

    fn request_name(&mut self, bus: &mut SessionBus) {
        if !self.requesting {
            self.requesting = true;
            self.role = Role::Starting;
            self.call(bus, Call::RequestName, Own::RequestName);
        }
    }

    /// A frame callback: the host's dirty properties re-read.
    pub(crate) fn on_frame(&mut self, bus: &mut SessionBus) {
        self.host.on_frame(bus);
        if let Some(menu) = self.menu.as_mut() {
            menu.on_frame(bus);
        }
    }

    /// Something is dirty (an item's property, the open menu's layout): the wiring asks for one frame.
    pub fn wants_frame(&self) -> bool {
        self.host.wants_frame() || self.menu.as_ref().is_some_and(MenuSession::wants_frame)
    }

    pub fn items(&self) -> &[Item] {
        self.host.items()
    }

    pub fn item(&self, key: &ItemKey) -> Option<&Item> {
        self.host.item(key)
    }

    /// Runs the gesture; `BusOutput::open_menu` at once (OpenMenu) or when Activate's answer is an
    /// error reply. The calls leave when the connection settles.
    pub(crate) fn gesture(&mut self, bus: &mut SessionBus, key: &ItemKey, g: Gesture, at: (i32, i32)) -> BusOutput {
        let mut out = BusOutput::default();
        match self.host.gesture(key, g, at, bus) {
            GestureOutcome::Nothing => {}
            GestureOutcome::OpenMenu => out.open_menu = Some(key.clone()),
            GestureOutcome::Activated(id) => {
                self.own.insert(id, Own::Activate(key.clone()));
            }
        }
        out
    }

    /// After `Incoming::Closed` this is stale: serving has already stopped (the watcher is
    /// `set_serving(false)`, the host cleared) but `self.role` is left as it was, since nothing
    /// reads it afterward: the connection is dropped the moment it sees `bus_closed`. No new
    /// `Role` variant for a state nothing observes.
    pub fn role(&self) -> &Role {
        &self.role
    }

    /// The bus closed: serving stops and the host is cleared. True when the icons must be redrawn.
    pub(crate) fn closed(&mut self) -> bool {
        let changes = self.host.clear();
        self.watcher.set_serving(false);
        changes.redraw
    }

    /// What a batch left behind, once per batch: the open menu's item gone or its path stale (a
    /// duplicate registration re-read Menu and it changed or disappeared, host.rs: no
    /// StatusNotifierItem signal exists for Menu, so this is the only place that notices), then the
    /// host's changes and the watcher's publication.
    pub(crate) fn batch_end(&mut self, bus: &mut SessionBus) -> BusOutput {
        let mut out = BusOutput::default();
        if let Some(m) = self.menu.as_ref() {
            let gone = self.host.item(&m.key).is_none();
            let moved = !gone && self.host.item(&m.key).and_then(|i| i.menu.as_deref()) != Some(m.path.as_str());
            if gone || moved {
                self.drop_menu(bus);
                out.close_menu = true;
                out.menu_path_changed = moved;
            }
        }
        let changes = self.host.take_changes();
        out.redraw |= changes.redraw;
        self.publish_watcher(bus, &changes);
        out
    }

    /// Tells the watcher what the batch registered or unregistered. The host's live entries are
    /// listed only then: a batch that changed no registration builds no strings.
    fn publish_watcher(&mut self, bus: &mut SessionBus, changes: &Changes) {
        if changes.registered.is_empty() && changes.unregistered.is_empty() {
            return;
        }
        let live: Vec<String> = self.host.items().iter().map(|i| i.watcher_entry()).collect();
        for m in self.watcher.publish(changes, &live) {
            bus.send_message(m);
        }
    }

    /// An answer the clients did not take: the host's, the menu's, or one of the tray's own calls.
    pub(crate) fn answer(&mut self, bus: &mut SessionBus, id: CallId, result: Result<Reply, CallError>) -> BusOutput {
        if self.host.owns(id) {
            self.host.answer(id, result, bus);
            return BusOutput::default();
        }
        if let Some(menu) = self.menu.as_mut().filter(|m| m.owns(id)) {
            let update = menu.answer(id, result, bus);
            return self.menu_update(bus, update);
        }
        match (self.own.remove(&id), result) {
            (Some(Own::RequestName), r) => {
                self.requesting = false;
                match r {
                    // 1: primary owner; 4: already ours.
                    Ok(Reply::RequestName(1 | 4)) => self.become_watcher(bus),
                    // 3: exists (DO_NOT_QUEUE never queues us): host only.
                    Ok(Reply::RequestName(_)) => {
                        self.call(bus, Call::GetNameOwner { name: WATCHER_NAME.into() }, Own::WatcherOwner { retry: true });
                    }
                    // Refused or unanswered: still follow a watcher if there is one.
                    Err(e) => {
                        log(&format!("tray: the watcher's name could not be requested ({word})", word = e.word()));
                        self.call(bus, Call::GetNameOwner { name: WATCHER_NAME.into() }, Own::WatcherOwner { retry: false });
                    }
                    Ok(_) => {}
                }
            }
            // A RequestName that timed out may still have made the name ours.
            (Some(Own::WatcherOwner { .. }), Ok(Reply::Owner(watcher))) if watcher == bus.unique_name() => self.become_watcher(bus),
            (Some(Own::WatcherOwner { .. }), Ok(Reply::Owner(watcher))) => self.follow(bus, watcher),
            // The other watcher left between our two questions: try again.
            (Some(Own::WatcherOwner { retry: true }), _) => self.request_name(bus),
            (Some(Own::WatcherItems), Ok(Reply::Names(entries))) => {
                // The other watcher's list, bounded like our own.
                for entry in entries.into_iter().take(MAX_ITEMS) {
                    self.host.register(&entry, "", bus);
                }
            }
            // An error reply from an item with a menu (Steam has no Activate): its menu instead.
            (Some(Own::Activate(key)), r) if self.host.opens_menu_after_activate(&key, &r) => {
                return BusOutput { open_menu: Some(key), ..BusOutput::default() };
            }
            // A refused RequestName (`retry: false`) whose GetNameOwner also found nobody owning
            // the name (an error, or a timeout) falls here: no retry loop, by design — the same
            // "never loop on a bus that refuses us" rule as a RequestName failure alone. `role()`
            // stays `Starting` for good; the host's own one-shot ListNames inventory (already
            // issued in `start`) still ran, so items present at startup are still found — an
            // inventory-only host, just never live-updated through a watcher.
            _ => {}
        }
        BusOutput::default()
    }

    fn become_watcher(&mut self, bus: &mut SessionBus) {
        self.role = Role::Watcher;
        self.watcher.set_serving(true);
        let signal = self.watcher.host_registered();
        bus.send_message(signal);
    }

    /// Host only on `watcher`: its signals first (none missed between them and its list), then us as
    /// a host on it, then its list.
    fn follow(&mut self, bus: &mut SessionBus, watcher: String) {
        self.call(bus, Call::AddMatch { rule: watcher_rule(&watcher) }, Own::Ignore);
        let me = bus.unique_name().to_string();
        self.call(bus, Call::RegisterStatusNotifierHost { destination: watcher.clone(), host: me }, Own::Ignore);
        let items = Call::Get { destination: watcher.clone(), path: WATCHER_PATH.into(), property: Property::RegisteredItems };
        self.call(bus, items, Own::WatcherItems);
        self.role = Role::HostOnly { watcher };
    }

    /// A signal the clients did not take (the portal's colour scheme, the MPRIS names, the
    /// notification name and the user manager's are theirs, never the host's). Every other
    /// NameOwnerChanged (the watcher's name, items' owners) goes on to the watcher.
    // one row per role: the state machine keeps its idle states spelled out.
    #[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
    pub(crate) fn signal(&mut self, bus: &mut SessionBus, s: &Signal, sender: &str) -> BusOutput {
        match s {
            Signal::NameOwnerChanged { name, new, .. } if name == WATCHER_NAME => match self.role.clone() {
                Role::Watcher => {}
                // Takeover: the other watcher left; applications re-register with us.
                Role::HostOnly { watcher } if new.is_empty() => {
                    self.call(bus, Call::RemoveMatch { rule: watcher_rule(&watcher) }, Own::Ignore);
                    self.request_name(bus);
                }
                // Another watcher took it over directly (the old one allowed replacement): follow it.
                Role::HostOnly { watcher } if *new != watcher && new != bus.unique_name() => {
                    self.call(bus, Call::RemoveMatch { rule: watcher_rule(&watcher) }, Own::Ignore);
                    self.follow(bus, new.clone());
                }
                Role::HostOnly { .. } => {}
                Role::Starting if new.is_empty() => self.request_name(bus),
                Role::Starting => {}
            },
            Signal::NameOwnerChanged { .. } | Signal::ItemChanged { .. } | Signal::ItemStatus { .. } => self.host.signal(s, bus),
            Signal::ItemRegistered(service) if matches!(&self.role, Role::HostOnly { watcher } if *watcher == sender) => {
                self.host.register(service, "", bus);
            }
            Signal::ItemUnregistered(service) if matches!(&self.role, Role::HostOnly { watcher } if *watcher == sender) => {
                self.host.unregister(service, bus);
            }
            Signal::LayoutUpdated { .. } | Signal::ItemsPropertiesUpdated { .. } => {
                if let Some(menu) = self.menu.as_mut() {
                    let update = menu.signal(s);
                    return self.menu_update(bus, update);
                }
            }
            _ => {}
        }
        BusOutput::default()
    }

    fn menu_update(&mut self, bus: &mut SessionBus, update: MenuUpdate) -> BusOutput {
        match update {
            MenuUpdate::Nothing => BusOutput::default(),
            MenuUpdate::Changed => BusOutput { menu_changed: true, ..BusOutput::default() },
            MenuUpdate::Close => {
                self.drop_menu(bus);
                BusOutput { close_menu: true, ..BusOutput::default() }
            }
        }
    }

    /// Opens `key`'s menu session (closing any other: one menu at a time); false when the item is gone
    /// or has no Menu. The calls leave when the connection settles.
    pub(crate) fn open_menu(&mut self, bus: &mut SessionBus, key: &ItemKey) -> bool {
        let Some(path) = self.host.item(key).and_then(|i| i.menu.clone()) else { return false };
        self.drop_menu(bus);
        self.menu = Some(MenuSession::open(key.clone(), path, bus));
        true
    }

    pub fn menu(&self) -> Option<&MenuSession> {
        self.menu.as_ref()
    }

    /// True when a menu is open (and the call was made).
    pub(crate) fn menu_submenu(&mut self, bus: &mut SessionBus, id: i32) -> bool {
        let Some(menu) = self.menu.as_mut() else { return false };
        menu.fetch_submenu(id, bus);
        true
    }

    pub(crate) fn menu_click(&mut self, bus: &mut SessionBus, id: i32, timestamp: u32) -> bool {
        let Some(menu) = self.menu.as_mut() else { return false };
        menu.click(id, timestamp, bus);
        true
    }

    pub(crate) fn close_menu(&mut self, bus: &mut SessionBus) -> bool {
        if self.menu.is_none() {
            return false;
        }
        self.drop_menu(bus);
        true
    }

    /// The open menu closed (its rule removed), flushing nothing: the caller's flush follows.
    fn drop_menu(&mut self, bus: &mut SessionBus) {
        if let Some(menu) = self.menu.take() {
            menu.close(bus);
        }
    }

    /// An incoming call the Notifications path did not take: served while we own the watcher's
    /// name, refused (never left unanswered) otherwise.
    pub(crate) fn inbound_call(&mut self, bus: &mut SessionBus, m: Message) {
        for r in self.watcher.handle(m) {
            bus.send_message(r);
        }
        // `Host::add` refuses a registration naming our own unique name, checked on the resolved
        // owner, not earlier, so it also covers an entry of another watcher's list and that
        // watcher's ItemRegistered signal (`follow`/`signal` call `register` the very same way)
        // — not only a direct RegisterStatusNotifierItem naming us.
        for (service, sender) in self.watcher.take_registrations() {
            self.host.register(&service, &sender, bus);
        }
    }
}
