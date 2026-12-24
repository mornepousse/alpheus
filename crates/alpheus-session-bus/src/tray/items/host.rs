//! The StatusNotifierItem host, a pure state machine over `Outbox` (no
//! socket, no D-Bus library): which items exist, what the bar knows of each,
//! and the calls that keep it current — one `Get` per property (never
//! `GetAll`, never a pixmap), well-known names resolved once, items keyed by
//! (unique name, path), departures by `NameOwnerChanged` only, signals
//! coalesced to one re-read per frame, every bound applied.
//!
//! Never:
//! - ask for a whole interface or a pixmap: one `Get` per property, and no image is ever requested
//!   (`tray_d_bus_is_confined_and_allowlisted`);
//! - key an item by anything but its unique name and object path, so two applications cannot be
//!   confused for one;
//! - touch the bus: this is a pure state machine over `Outbox`, which is what lets the tests drive
//!   it without a bus at all.
//!
//! See: docs/features/tray.md ("How it is built"), docs/decisions.md ("A tray menu is shown only
//! once its layout has arrived").

use crate::codec::reply::Reply;
use crate::codec::signal::Signal;
use crate::tray::prop::Prop;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::call::property::Property;
use crate::wire::names::ITEM_NAME_PREFIXES;
use crate::wire::names::MAX_ITEMS;
use crate::wire::names::MAX_ITEMS_PER_OWNER;
use crate::wire::outbox::Outbox;
use alpheus_base::log::write as log;
use alpheus_base::text::clean;
use alpheus_sources::session::tray::item_key::ItemKey;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::tray::items::Item;

use crate::tray::items::changes::Changes;

use crate::tray::items::service::{item_rule, owner_rule, split_service};

/// What one of the host's calls was for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pending {
    Names,
    Owner { name: String, path: String },
    Prop(ItemKey, Prop),
    Pid(ItemKey),
    Rule,
}

pub struct Host {
    /// In registration order.
    items: Vec<Item>,
    calls: HashMap<CallId, Pending>,
    proc_root: PathBuf,
    changes: Changes,
    refusal_logged: bool,
    /// Whether a self-registration refusal has already been logged once: a looping signal from a misbehaving watcher — the same
    /// self-naming entry in its
    /// list on every `NameOwnerChanged`, say — must never flood the log.
    self_registration_logged: bool,
    /// Our own unique name: never one of the items we host (checked in `add`, on the resolved
    /// owner, so a registration naming our own well-known name, an entry of
    /// another watcher's list, or that watcher's ItemRegistered signal are all caught too, not
    /// only a direct RegisterStatusNotifierItem naming us literally).
    own: String,
}

impl Host {
    /// `proc_root`: "/proc" (tests: a temporary directory with `<pid>/comm` files). `own`: our
    /// connection's unique name, known once at startup (`SessionBus::unique_name`).
    pub fn new(proc_root: PathBuf, own: String) -> Host {
        Host {
            items: Vec::new(),
            calls: HashMap::new(),
            proc_root,
            changes: Changes::default(),
            refusal_logged: false,
            self_registration_logged: false,
            own,
        }
    }

    fn call(&mut self, call: Call, pending: Pending, out: &mut dyn Outbox) {
        let id = out.call(call);
        self.calls.insert(id, pending);
    }

    /// Startup inventory: ListNames, then every name with an ITEM_NAME_PREFIXES prefix is
    /// registered as if it had called RegisterStatusNotifierItem(name) — at DEFAULT_ITEM_PATH.
    pub fn start(&mut self, out: &mut dyn Outbox) {
        self.call(Call::ListNames, Pending::Names, out);
    }

    /// A registration from our watcher (`sender` = the caller's unique name) or from the other
    /// watcher's list or signal (`sender` = ""). Resolves a well-known name once (GetNameOwner), then
    /// keys by (unique, path); a known key is a no-op. On a new item: owner_rule + item_rule added,
    /// eight Gets and one GetConnectionUnixProcessID sent at once. The 65th item is refused (logged once),
    /// counting the well-known names being resolved: never more GetNameOwner in flight than room.
    pub fn register(&mut self, service: &str, sender: &str, out: &mut dyn Outbox) {
        let Some((name, path)) = split_service(service, sender) else { return };
        if name.starts_with(':') {
            // From our own watcher (`sender` known), a unique name is accepted only when it is the
            // caller's own: Electron and libappindicator register their own connection, and
            // nothing else may point us at somebody else's. An entry of another watcher's list or
            // signal (`sender` empty) has no caller to compare with.
            if !sender.is_empty() && name != sender {
                return;
            }
            self.add(ItemKey { owner: name.clone(), path }, name, out);
            return;
        }
        // `sender` is the call's real unique name (set by the bus daemon, never spoofable): an item
        // already known under it, even by a different well-known alias, needs no resolving.
        let known = self.items.iter().any(|i| (i.service == name || i.key.owner == sender) && i.key.path == path);
        let asked = self.calls.values().any(|p| matches!(p, Pending::Owner { name: n, path: q } if *n == name && *q == path));
        let resolving = self.calls.values().filter(|p| matches!(p, Pending::Owner { .. })).count();
        if !known && !asked && !self.refused(resolving, out) {
            self.call(Call::GetNameOwner { name: name.clone() }, Pending::Owner { name, path }, out);
        }
    }

    /// No room for one more item beside the `resolving` names (bounds: MAX_ITEMS); the first refusal is logged.
    /// A full tray first drops its oldest silent item (never answered), so a client that never answers cannot keep slots.
    fn refused(&mut self, resolving: usize, out: &mut dyn Outbox) -> bool {
        if self.items.len() + resolving < MAX_ITEMS {
            return false;
        }
        if let Some(silent) = self.items.iter().position(Item::is_silent) {
            self.remove(silent, out);
            if self.items.len() + resolving < MAX_ITEMS {
                return false;
            }
        }
        if !self.refusal_logged {
            log(&format!("tray: more than {MAX_ITEMS} items, the next ones are not shown"));
            self.refusal_logged = true;
        }
        true
    }

    fn add(&mut self, key: ItemKey, service: String, out: &mut dyn Outbox) {
        // Our own connection is never one of the items we host (`key.owner` is always the resolved unique name by this point,
        // whether `register` had it directly or asked GetNameOwner to get it).
        if key.owner == self.own {
            if !self.self_registration_logged {
                log(&format!("tray: refusing a registration naming our own unique name ({service:?})"));
                self.self_registration_logged = true;
            }
            return;
        }
        // A duplicate registration of a known item: real clients re-register on their own (a
        // reconnect, a retry once a watcher appears) and no StatusNotifierItem signal exists for
        // Menu — so this is the only chance to notice an item that registered with none (or
        // "/NO_DBUSMENU") and has since gained a real one.
        if self.items.iter().any(|i| i.key == key) {
            self.reread_menu(&key, out);
            return;
        }
        if self.refused(0, out) {
            return;
        }
        // One application cannot take the whole tray.
        if self.items.iter().filter(|i| i.key.owner == key.owner).count() >= MAX_ITEMS_PER_OWNER {
            return;
        }
        if !self.items.iter().any(|i| i.key.owner == key.owner) {
            self.call(Call::AddMatch { rule: owner_rule(&key.owner) }, Pending::Rule, out);
            self.call(Call::AddMatch { rule: item_rule(&key.owner) }, Pending::Rule, out);
        }
        for p in Prop::ALL {
            let get = Call::Get { destination: key.owner.clone(), path: key.path.clone(), property: Property::Item(p) };
            self.call(get, Pending::Prop(key.clone(), p), out);
        }
        self.call(Call::GetConnectionUnixProcessID { name: key.owner.clone() }, Pending::Pid(key.clone()), out);
        let item = Item::new(key, service);
        self.changes.registered.push(item.watcher_entry());
        self.items.push(item);
    }

    /// One Get(Menu), with the same deadline as any other property Get; skipped while one is
    /// already in flight, so a burst of duplicate registrations asks only once.
    fn reread_menu(&mut self, key: &ItemKey, out: &mut dyn Outbox) {
        let Some(item) = self.items.iter_mut().find(|i| i.key == *key) else { return };
        if item.asking.contains(Prop::Menu) {
            return;
        }
        item.asking.insert(Prop::Menu);
        let get = Call::Get { destination: key.owner.clone(), path: key.path.clone(), property: Property::Item(Prop::Menu) };
        self.call(get, Pending::Prop(key.clone(), Prop::Menu), out);
    }

    fn remove(&mut self, index: usize, out: &mut dyn Outbox) {
        let item = self.items.remove(index);
        if !self.items.iter().any(|i| i.key.owner == item.key.owner) {
            // No answer to read: sent without a pending entry (`Outbox::send`).
            out.send(Call::RemoveMatch { rule: owner_rule(&item.key.owner) });
            out.send(Call::RemoveMatch { rule: item_rule(&item.key.owner) });
        }
        self.changes.unregistered.push(item.watcher_entry());
        self.changes.redraw |= item.is_shown();
    }

    /// Whether `id` is one of the host's calls (the router asks before routing).
    pub fn owns(&self, id: CallId) -> bool {
        self.calls.contains_key(&id)
    }

    pub fn answer(&mut self, id: CallId, result: Result<Reply, CallError>, out: &mut dyn Outbox) {
        let Some(pending) = self.calls.remove(&id) else { return };
        match (pending, result) {
            (Pending::Names, Ok(Reply::Names(names))) => {
                for name in names.iter().filter(|n| ITEM_NAME_PREFIXES.iter().any(|p| n.starts_with(p))) {
                    self.register(name, "", out);
                }
            }
            // The bus driver answers GetNameOwner("org.freedesktop.DBus") with that very name, not a
            // unique one: never an owner to key an item on, never a destination to Get from.
            (Pending::Owner { name, path }, Ok(Reply::Owner(unique))) if unique.starts_with(':') => {
                self.add(ItemKey { owner: unique, path }, name, out);
            }
            (Pending::Pid(key), result) => {
                let Some(index) = self.items.iter().position(|i| i.key == key) else { return };
                if let Ok(Reply::Pid(pid)) = result {
                    self.items[index].pid = Some(pid);
                    // One application cannot take the tray with several connections: past the cap for its process, the
                    // newest is dropped (connections of one process share one cap).
                    let same = self.items.iter().filter(|i| i.pid == Some(pid)).count();
                    if same > MAX_ITEMS_PER_OWNER {
                        self.remove(index, out);
                        return;
                    }
                    // Bytes, not a string: a comm with a non-UTF-8 byte (read_to_string would refuse
                    // the whole file) still yields the letter a clean prefix can give.
                    let bytes = std::fs::read(self.proc_root.join(pid.to_string()).join("comm")).unwrap_or_default();
                    let comm = String::from_utf8_lossy(&bytes);
                    self.items[index].process = Some(clean(comm.trim_end_matches('\n'))).filter(|p| !p.is_empty());
                }
                // Answered, failed or timed out: no longer awaited (asked once per item).
                self.items[index].awaiting_pid = false;
                self.first_answered(index, out);
            }
            (Pending::Prop(key, p), result) => self.property(&key, p, result, out),
            _ => {}
        }
    }

    fn property(&mut self, key: &ItemKey, p: Prop, result: Result<Reply, CallError>, out: &mut dyn Outbox) {
        let Some(index) = self.items.iter().position(|i| i.key == *key) else { return };
        let item = &mut self.items[index];
        item.asking.remove(p);
        let first = item.first.contains(p);
        item.first.remove(p);
        let mut changed = false;
        match result {
            Ok(Reply::Prop(v)) => {
                item.answered = true;
                item.failed.remove(p);
                changed = item.apply(p, v);
            }
            Err(CallError::Remote(_)) if first => {
                item.errors += 1;
                item.failed.insert(p);
            }
            _ => item.failed.insert(p),
        }
        if first {
            self.first_answered(index, out);
        } else if changed && item.is_ready() {
            self.changes.redraw = true;
        }
    }

    /// After one of the first answers (a first Get or the process id): once the item is ready it is
    /// drawn — or dropped, when every first Get failed with a D-Bus error (a bogus registration: no
    /// such object, no such interface; never shown, never retried).
    fn first_answered(&mut self, index: usize, out: &mut dyn Outbox) {
        let item = &self.items[index];
        if !item.is_ready() {
            return;
        }
        if item.errors == Prop::ALL.len() {
            self.remove(index, out);
        } else {
            self.changes.redraw = true;
        }
    }

    /// NameOwnerChanged (departures: an empty new owner removes every item of that unique name, and
    /// its rules), ItemChanged (marks dirty, asks for a frame), ItemStatus (applied at once).
    pub fn signal(&mut self, s: &Signal, out: &mut dyn Outbox) {
        match s {
            Signal::NameOwnerChanged { name, new, .. } if new.is_empty() => {
                while let Some(index) = self.items.iter().position(|i| i.key.owner == *name) {
                    self.remove(index, out);
                }
            }
            Signal::ItemChanged { sender, path, props } => {
                if let Some(item) = self.items.iter_mut().find(|i| i.key.owner == *sender && i.key.path == *path) {
                    for p in props.iter() {
                        item.dirty.insert(p);
                        // Named again: this is its fresh chance, not the one that failed.
                        item.failed.remove(p);
                    }
                }
            }
            Signal::ItemStatus { sender, path, status } => {
                if let Some(item) = self.items.iter_mut().find(|i| i.key.owner == *sender && i.key.path == *path) {
                    let changed = item.status != *status;
                    item.status = *status;
                    item.failed.remove(Prop::Status);
                    item.dirty.remove(Prop::Status);
                    self.changes.redraw |= changed && item.is_ready();
                }
            }
            _ => {}
        }
    }

    /// The other watcher's ItemUnregistered (host-only mode).
    pub fn unregister(&mut self, service: &str, out: &mut dyn Outbox) {
        let Some((name, path)) = split_service(service, "") else { return };
        while let Some(index) = self.items.iter().position(|i| (i.service == name || i.key.owner == name) && i.key.path == path) {
            self.remove(index, out);
        }
    }

    /// A frame callback came: one Get per dirty property (previously failed ones included: being
    /// dirty here means a signal cleared `failed` and named them again).
    pub fn on_frame(&mut self, out: &mut dyn Outbox) {
        let mut gets = Vec::new();
        for item in &mut self.items {
            let props: Vec<Prop> = item.to_read().collect();
            for p in props {
                debug_assert!(!item.failed.contains(p), "a signal clears failed before on_frame re-reads it");
                item.dirty.remove(p);
                item.asking.insert(p);
                gets.push((item.key.clone(), p));
            }
        }
        for (key, p) in gets {
            let get = Call::Get { destination: key.owner.clone(), path: key.path.clone(), property: Property::Item(p) };
            self.call(get, Pending::Prop(key, p), out);
        }
    }

    /// Some property is dirty and no Get is reading it yet: the wiring asks for one frame (and keeps
    /// its own "frame pending" flag meanwhile).
    pub fn wants_frame(&self) -> bool {
        self.items.iter().any(|i| i.to_read().next().is_some())
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn item(&self, key: &ItemKey) -> Option<&Item> {
        self.items.iter().find(|i| i.key == *key)
    }

    pub fn take_changes(&mut self) -> Changes {
        std::mem::take(&mut self.changes)
    }

    /// The bus closed: everything forgotten (no call possible).
    pub fn clear(&mut self) -> Changes {
        let mut changes = std::mem::take(&mut self.changes);
        changes.redraw |= self.items.iter().any(Item::is_shown);
        changes.unregistered.extend(self.items.iter().map(Item::watcher_entry));
        self.items.clear();
        self.calls.clear();
        changes
    }
}
