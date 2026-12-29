//! What the bar draws for a tray item: a Nerd Font glyph, never an image.
//!
//! The glyph comes
//! from a small built-in table, or `[tray.icons]` overrides, matched against
//! what the item says about itself; an application nobody knows gets the
//! first letter of its name. Never an image: the item's pixmaps are never
//! even requested.
//!
//! Never:
//! - ask for an image: an item's pixmaps are never requested, so no application sends the bar a
//!   picture (`tray_d_bus_is_confined_and_allowlisted`);
//! - grow per item: the table is read-only data, the overrides come from `bar.toml`, and an unknown
//!   application costs a letter.
//!
//! See: docs/features/tray.md ("Icons"), docs/configuration.md (`[tray.icons]`).

use crate::tray::items::Item;
use alpheus_base::width::text_width;
use alpheus_sources::session::tray::glyphs::{BLUETOOTH, DISCORD, KDE_CONNECT, NETWORK, SPOTIFY, STEAM, TELEGRAM};
use alpheus_sources::session::tray::icon::Icon;
use alpheus_sources::session::tray::tray_icon::TrayIcon;
use std::collections::BTreeMap;

/// (lower-case needle, glyph), first match wins.
pub const TABLE: &[(&str, char)] = &[
    ("steam", STEAM),
    ("discord", DISCORD),
    ("telegram", TELEGRAM),
    ("spotify", SPOTIFY),
    ("nm-applet", NETWORK),
    ("network", NETWORK),
    ("blueman", BLUETOOTH),
    ("bluetooth", BLUETOOTH),
    ("kdeconnect", KDE_CONNECT),
];

/// An item nothing is known about: no Title, Id nor process.
pub const UNKNOWN_LETTER: char = '?';

/// The four fields an item is recognised by, in priority order, lower-cased
/// with `str::to_lowercase` — no Unicode normalisation (NFC/NFKC), the same
/// folding `[tray.icons]` keys get at load; absent or empty fields
/// left out.
fn fields(item: &Item) -> Vec<String> {
    [&item.id, &item.icon_name, &item.tooltip, &item.process]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
        .collect()
}

/// The longest needle of `table` found in a field, fields in priority order:
/// among several needles matching the same field, the longest (most
/// specific) one wins — not whichever a `BTreeMap`'s key order happens to
/// put first (`[tray.icons]`'s overrides).
fn find<'a, G>(fields: &[String], table: impl Iterator<Item = (&'a str, G)> + Clone) -> Option<G> {
    fields
        .iter()
        .find_map(|f| table.clone().filter(|(needle, _)| f.contains(needle)).max_by_key(|(needle, _)| needle.len()).map(|(_, g)| g))
}

/// Id, IconName, ToolTip title, process name — each lower-cased and matched as
/// a substring, against `overrides` over all four, then against TABLE over all
/// four. No match: the item's letter.
pub fn icon(item: &Item, overrides: &BTreeMap<String, String>) -> Icon {
    let fields = fields(item);
    if let Some(g) = find(&fields, overrides.iter().map(|(k, v)| (k.as_str(), v))) {
        return Icon::Glyph(g.clone());
    }
    match find(&fields, TABLE.iter().copied()) {
        Some(c) => Icon::Glyph(c.to_string()),
        None => Icon::Letter(letter(item)),
    }
}

/// First letter (upper-cased) of Title, else process name, else Id, else
/// UNKNOWN_LETTER: the first alphanumeric character that takes exactly one cell
/// (never a lone combining mark, never a wide one) of the first of them that has
/// one. The process name
/// comes before the Id: an Electron item's Id (`chrome_status_icon_N`) says
/// nothing about the application.
pub fn letter(item: &Item) -> char {
    [&item.title, &item.process, &item.id]
        .into_iter()
        .flatten()
        .find_map(|s| s.chars().find(|c| c.is_alphanumeric() && text_width(c.encode_utf8(&mut [0; 4])) == 1))
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or(UNKNOWN_LETTER)
}

/// The ready items, in registration order.
pub fn icons(items: &[Item], overrides: &BTreeMap<String, String>) -> Vec<TrayIcon> {
    items.iter().filter(|i| i.is_ready()).map(|i| TrayIcon { key: i.key.clone(), icon: icon(i, overrides), status: i.status }).collect()
}
