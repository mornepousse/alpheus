//! `UnblockWait`, what to do after a read of the adapter while an unblock is waited for.

/// How many times the adapter is read after an unblock, at most.
pub const UNBLOCK_READS: usize = 5;

/// The pause between two of those reads: bluetoothd learns of the unblock from an rfkill event.
pub const UNBLOCK_STEP: std::time::Duration = std::time::Duration::from_millis(100);

/// What to do after the `reads`-th read of an adapter just unblocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnblockWait {
    /// Still blocked, reads left: wait a step and read again.
    Reread,
    /// Unblocked, or the reads are spent: power it on now (its own error says what is left).
    PowerOn,
}

/// Waits for BlueZ to report the unblock, for at most `UNBLOCK_READS` reads.
pub fn unblock_wait(reads: usize, blocked: bool) -> UnblockWait {
    if blocked && reads < UNBLOCK_READS { UnblockWait::Reread } else { UnblockWait::PowerOn }
}
