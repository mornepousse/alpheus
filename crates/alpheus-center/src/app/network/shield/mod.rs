//! The Network tab's Shield section: a switch and, while Shield is on, the USB devices it blocks.
//!
//! The daemon owns Shield (the flag, the commands, the notices, the hook); this section asks it
//! through `backends::Shield` and shows what it answers, as the quick panel's Shield row does. It
//! is hidden when the daemon says `[shield]` is not configured, and shows the daemon's own words
//! when it cannot be asked (not running, older than the control center).
//!
//! Never:
//! - run `usbguard` or any tool: the daemon's configured commands do the work;
//! - draw: `views/network/shield.rs` draws these items.
//!
//! See: docs/features/control-center.md (Network), docs/features/shield.md.

use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use alpheus_common::wire::shield::{NOT_CONFIGURED, ShieldBody};

/// The Shield section's focusable items: nothing while it is hidden, being read or unreachable; the
/// switch once the daemon answered, and one item per blocked device while Shield is on and lists them.
pub(in crate::app) fn items(body: &Loadable<ShieldBody>) -> Vec<Item> {
    let Loadable::Ready(body) = body else { return Vec::new() };
    let mut v = vec![Item::Toggle(ToggleId::Shield)];
    if let ShieldBody::Listed(devices) = body {
        v.extend(devices.iter().map(|d| Item::ShieldDevice(d.id)));
    }
    v
}

/// Whether the section is drawn at all: not when the daemon has no `[shield]`.
pub(crate) fn visible(body: &Loadable<ShieldBody>) -> bool {
    !matches!(body, Loadable::Failed(e) if e == NOT_CONFIGURED)
}

/// The switch's state: off, on, or a state that cannot be told (never read as off).
pub(in crate::app) fn shield_loadable(body: &Loadable<ShieldBody>) -> Loadable<bool> {
    match body {
        Loadable::Loading => Loadable::Loading,
        Loadable::Failed(e) => Loadable::Failed(e.clone()),
        Loadable::Ready(ShieldBody::Unknown) => Loadable::Failed("unknown state".into()),
        Loadable::Ready(ShieldBody::Off) => Loadable::Ready(false),
        Loadable::Ready(ShieldBody::Listed(_) | ShieldBody::Unlisted) => Loadable::Ready(true),
    }
}

#[cfg(test)]
mod tests;
