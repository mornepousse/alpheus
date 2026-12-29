//! `Ask`, the answer to a program that asks for the card's turn.

use smithay_client_toolkit::reexports::calloop::channel::Channel;

use super::turn::Turn;

pub enum Ask {
    /// Nobody else had it.
    Now(Turn),
    /// Another card is up: the turn comes on this channel when it closes.
    Later(Channel<Turn>),
}
