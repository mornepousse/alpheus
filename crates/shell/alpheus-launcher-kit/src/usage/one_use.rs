//! `Use`, one entry of the usage history: an id, a count, the last time.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub id: String,
    pub count: u32,
    /// Unix seconds.
    pub last: u64,
}
