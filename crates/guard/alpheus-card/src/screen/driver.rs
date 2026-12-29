//! `Driver`, the program behind a card.

use super::next::Next;
use crate::card::view::View;
use crate::input::action::Action;
use crate::input::field::Field;
use crate::input::key::Key;

/// The program behind a card: what it shows and what its keys do.
pub trait Driver: 'static {
    /// What the card shows now, lent from the driver and the field; called on every redraw.
    fn view<'a>(&'a self, field: &'a Field) -> View<'a>;
    /// A key's meaning, already decoded by the field; returns what the shell does next. A
    /// compositor closing the card comes as `Action::Cancel`.
    fn action(&mut self, action: Action, field: &mut Field) -> Next;
    /// A key before the field reads it; `Some` keeps it from the field (the polkit prompt's Enter
    /// with no helper session left starts one).
    fn key(&mut self, key: &Key, field: &mut Field) -> Option<Next> {
        let _ = (key, field);
        None
    }
    /// Whether a press of the pointer means something to the driver; the shell binds the seat's
    /// pointer only when it does.
    fn clicks(&self) -> bool {
        false
    }
    /// A button pressed on the card or a scrim.
    fn click(&mut self) -> Next {
        Next::Stay
    }
}
