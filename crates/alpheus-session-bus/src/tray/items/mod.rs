//! `Item`, one StatusNotifierItem as the host knows it.

pub mod changes;
pub mod gestures;
pub mod host;
pub mod service;

#[cfg(test)]
mod tests;

use crate::tray::prop::Prop;
use crate::tray::prop_set::PropSet;
use crate::tray::prop_value::PropValue;
use alpheus_sources::session::tray::item_key::ItemKey;
use alpheus_sources::session::tray::status::Status;

/// What the bar knows of one item. Texts already `clean`ed and bounded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub key: ItemKey,
    /// The bus name it registered with (well-known or unique), for the watcher's list.
    pub service: String,
    pub id: Option<String>,
    pub title: Option<String>,
    pub status: Status,
    pub icon_name: Option<String>,
    pub attention_icon_name: Option<String>,
    /// ToolTip's title.
    pub tooltip: Option<String>,
    /// dbusmenu object path.
    pub menu: Option<String>,
    pub item_is_menu: bool,
    /// `/proc/<pid>/comm` of its owner (GetConnectionUnixProcessID), cleaned.
    pub process: Option<String>,
    /// First Gets not answered yet.
    first: PropSet,
    /// Failed or timed out: not asked again until a signal names them.
    failed: PropSet,
    /// Named by a signal, to re-read at the next frame.
    dirty: PropSet,
    /// Gets in flight.
    asking: PropSet,
    /// GetConnectionUnixProcessID not answered yet (part of being ready: the fallback letter needs it).
    awaiting_pid: bool,
    /// First Gets answered by a D-Bus error.
    errors: usize,
    /// Whether any Get was ever answered with a value: an item that never was holds its slot only until room is needed.
    answered: bool,
    /// The owner's process id once known (GetConnectionUnixProcessID): the per-application cap counts by it.
    pid: Option<u32>,
}

impl Item {
    fn new(key: ItemKey, service: String) -> Item {
        Item {
            key,
            service,
            id: None,
            title: None,
            status: Status::Active,
            icon_name: None,
            attention_icon_name: None,
            tooltip: None,
            menu: None,
            item_is_menu: false,
            process: None,
            first: PropSet::ALL,
            failed: PropSet::default(),
            dirty: PropSet::default(),
            asking: PropSet::ALL,
            awaiting_pid: true,
            errors: 0,
            answered: false,
            pid: None,
        }
    }

    /// Every first Get and the process id have answered, failed or timed out (the process name is waited for too, so a fallback
    /// letter never changes once drawn).
    pub fn is_ready(&self) -> bool {
        self.first.is_empty() && !self.awaiting_pid
    }

    /// Ready, and no Get ever answered with a value (all timed out): it gives way when the tray is full.
    fn is_silent(&self) -> bool {
        self.is_ready() && !self.answered
    }

    /// Ready and not dropped as a bogus registration: drawn.
    fn is_shown(&self) -> bool {
        self.is_ready() && self.errors < Prop::ALL.len()
    }

    /// ToolTip title, else Title, else Id.
    pub fn tooltip_text(&self) -> Option<&str> {
        self.tooltip.as_deref().or(self.title.as_deref()).or(self.id.as_deref())
    }

    /// `"<service><path>"` (Plasma's format) for RegisteredStatusNotifierItems and the watcher's signals.
    pub fn watcher_entry(&self) -> String {
        format!("{}{}", self.service, self.key.path)
    }

    /// Dirty properties no Get is reading yet.
    fn to_read(&self) -> impl Iterator<Item = Prop> + '_ {
        self.dirty.iter().filter(|p| !self.asking.contains(*p))
    }

    /// Stores `v` as `p`; whether anything changed. An empty, or whitespace-only, text is absent
    /// (`codec::clean` turns a tooltip of just "\n" into a single
    /// space, which `tooltip_row` would otherwise draw as a blank floating box). Compares only the
    /// one field a property maps to — never the whole item (no clone).
    fn apply(&mut self, p: Prop, v: PropValue) -> bool {
        fn set<T: PartialEq>(field: &mut T, value: T) -> bool {
            let changed = *field != value;
            *field = value;
            changed
        }
        let text = |v: PropValue| match v {
            PropValue::Text(t) if !t.trim().is_empty() => Some(t),
            _ => None,
        };
        match (p, v) {
            (Prop::Id, v) => set(&mut self.id, text(v)),
            (Prop::Title, v) => set(&mut self.title, text(v)),
            (Prop::IconName, v) => set(&mut self.icon_name, text(v)),
            (Prop::AttentionIconName, v) => set(&mut self.attention_icon_name, text(v)),
            (Prop::ToolTip, v) => set(&mut self.tooltip, text(v)),
            (Prop::Status, PropValue::Status(s)) => set(&mut self.status, s),
            // "/" and Qt's "/NO_DBUSMENU" (QSystemTrayIcon without a context menu): no dbusmenu object
            // behind them, so a right click sends ContextMenu instead of opening a menu.
            (Prop::Menu, PropValue::Path(m)) => set(&mut self.menu, Some(m).filter(|m| m != "/" && m != "/NO_DBUSMENU")),
            (Prop::ItemIsMenu, PropValue::Bool(b)) => set(&mut self.item_is_menu, b),
            _ => false,
        }
    }
}
