//! `MenuProps`, the properties of one menu node, each present or absent.

use alpheus_sources_dbus::wire::dbusrs_bus::replies::sig;
use dbus::arg::{ArgType, Iter};

use crate::codec::label::label;

use crate::codec::menu::toggle::Toggle;

/// The dbusmenu property names the tray reads (and resets).
pub(in crate::codec) const MENU_PROPERTY_NAMES: [&str; 7] =
    ["label", "enabled", "visible", "type", "toggle-type", "toggle-state", "children-display"];

/// A dbusmenu item's properties; None = absent (the dbusmenu default applies).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuProps {
    pub label: Option<String>,
    pub enabled: Option<bool>,
    pub visible: Option<bool>,
    /// type == "separator".
    pub separator: Option<bool>,
    pub toggle: Option<Toggle>,
    /// 1 on, 0 off, anything else indeterminate.
    pub toggle_state: Option<i32>,
    /// children-display == "submenu".
    pub submenu: Option<bool>,
}

impl MenuProps {
    /// Sets every field `update` carries.
    pub fn merge(&mut self, update: &MenuProps) {
        if update.label.is_some() {
            self.label.clone_from(&update.label);
        }
        self.enabled = update.enabled.or(self.enabled);
        self.visible = update.visible.or(self.visible);
        self.separator = update.separator.or(self.separator);
        self.toggle = update.toggle.or(self.toggle);
        self.toggle_state = update.toggle_state.or(self.toggle_state);
        self.submenu = update.submenu.or(self.submenu);
    }

    /// Back to absent for each dbusmenu property name in `names`.
    pub fn reset(&mut self, names: &[String]) {
        for n in names {
            match n.as_str() {
                "label" => self.label = None,
                "enabled" => self.enabled = None,
                "visible" => self.visible = None,
                "type" => self.separator = None,
                "toggle-type" => self.toggle = None,
                "toggle-state" => self.toggle_state = None,
                "children-display" => self.submenu = None,
                _ => {}
            }
        }
    }
}

/// `a{sv}` at `it`: the properties the tray reads; any other key (icon-data,
/// icon-name, shortcut…) and any value of an unexpected type is skipped.
pub(in crate::codec) fn menu_props(it: &mut Iter<'_>) -> Option<MenuProps> {
    if sig(it).as_deref() != Some("a{sv}") {
        return None;
    }
    let mut p = MenuProps::default();
    let mut entries = it.recurse(ArgType::Array)?;
    while let Some(mut entry) = entries.recurse(ArgType::DictEntry) {
        let key = entry.read::<&str>().ok()?;
        let mut v = entry.recurse(ArgType::Variant)?;
        match key {
            "label" => p.label = v.get::<&str>().map(label),
            "enabled" => p.enabled = v.get::<bool>(),
            "visible" => p.visible = v.get::<bool>(),
            "type" => p.separator = v.get::<&str>().map(|t| t == "separator"),
            "toggle-type" => {
                p.toggle = v.get::<&str>().and_then(|t| match t {
                    "checkmark" => Some(Toggle::Checkmark),
                    "radio" => Some(Toggle::Radio),
                    _ => None,
                });
            }
            "toggle-state" => p.toggle_state = v.get::<i32>(),
            "children-display" => p.submenu = v.get::<&str>().map(|d| d == "submenu"),
            _ => {}
        }
        entries.next();
    }
    Some(p)
}
