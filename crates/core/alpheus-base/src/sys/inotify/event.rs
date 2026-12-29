//! `Event`, one inotify record.

/// One inotify record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event<'a> {
    pub wd: i32,
    pub mask: u32,
    /// The entry's name without its NUL padding; empty for an event on the watched directory itself.
    pub name: &'a [u8],
}
