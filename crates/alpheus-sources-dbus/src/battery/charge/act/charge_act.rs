//! `ChargeAct`, the one call the charge limit sends, as the keeper sees it.

use std::io;

/// What the session asks of the acting connection (the fake in `fake.rs` records it).
pub trait ChargeAct {
    /// Opens the connection if closed and posts one `EnableChargeThreshold(enable)` per path, to `owner`.
    /// Err: the connection or a message could not be made (the keeper is told `answered(false)`).
    fn send(&mut self, owner: &str, paths: &[String], enable: bool) -> io::Result<()>;
    /// Reads without waiting: Some(outcome) once every call is answered (Err: the first error, as a fixed word),
    /// and the connection is then closed. None: still waiting, or nothing in flight.
    fn answer(&mut self) -> Option<io::Result<()>>;
    /// Drops any call in flight and closes the connection (a new UPower owner, the session ending).
    fn close(&mut self);
}
