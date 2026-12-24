//! `GestureOutcome`, what a click or a wheel turn on an item becomes.

use crate::codec::reply::Reply;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::outbox::Outbox;
use alpheus_sources::session::tray::gesture::Gesture;
use alpheus_sources::session::tray::item_key::ItemKey;

use crate::tray::items::host::Host;

/// What a gesture on a tray icon asks of the wiring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureOutcome {
    Nothing,
    /// Right click with a Menu, or a left click on an ItemIsMenu item.
    OpenMenu,
    /// Activate sent: its answer decides (an error reply with a Menu → open the menu).
    Activated(CallId),
}

impl Host {
    /// Left → Activate(x, y) (OpenMenu when ItemIsMenu); Right → OpenMenu with a Menu, else
    /// ContextMenu(x, y); Middle → SecondaryActivate(x, y); Scroll → Scroll(delta, orientation).
    /// Nothing for an unknown key. Only Activate expects an answer; the others are sent with
    /// NO_REPLY_EXPECTED (nothing depends on them: no pending call, no timer).
    pub fn gesture(&mut self, key: &ItemKey, g: Gesture, at: (i32, i32), out: &mut dyn Outbox) -> GestureOutcome {
        let Some(item) = self.item(key) else { return GestureOutcome::Nothing };
        let (destination, path, (x, y)) = (key.owner.clone(), key.path.clone(), at);
        match g {
            Gesture::Left if !item.item_is_menu => GestureOutcome::Activated(out.call(Call::Activate { destination, path, x, y })),
            // ItemIsMenu: the item only has a context menu, like a right click.
            Gesture::Left | Gesture::Right if item.menu.is_some() => GestureOutcome::OpenMenu,
            Gesture::Left | Gesture::Right => {
                out.send(Call::ContextMenu { destination, path, x, y });
                GestureOutcome::Nothing
            }
            Gesture::Middle => {
                out.send(Call::SecondaryActivate { destination, path, x, y });
                GestureOutcome::Nothing
            }
            Gesture::Scroll { delta, orientation } => {
                out.send(Call::Scroll { destination, path, delta, orientation });
                GestureOutcome::Nothing
            }
        }
    }

    /// Activate's answer: a D-Bus error reply (Steam's
    /// libappindicator has no Activate: UnknownMethod) opens the item's menu when it
    /// has one; a timeout is not a failure (a slow application may have acted), a
    /// success needs nothing more.
    pub(crate) fn opens_menu_after_activate(&self, key: &ItemKey, result: &Result<Reply, CallError>) -> bool {
        matches!(result, Err(CallError::Remote(_))) && self.item(key).is_some_and(|i| i.menu.is_some())
    }
}
