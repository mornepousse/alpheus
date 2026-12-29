//! `Events`, the records of a read buffer, in order.

use super::event::Event;

/// `struct inotify_event`'s fixed part: wd, mask, cookie, len, 4 bytes each.
pub const HEADER: usize = 16;

/// The records of a read(2) buffer, in order; a truncated tail is dropped (never a panic).
pub struct Events<'a>(pub &'a [u8]);

impl<'a> Iterator for Events<'a> {
    type Item = Event<'a>;

    fn next(&mut self) -> Option<Event<'a>> {
        let buf = self.0;
        let word = |i: usize| buf.get(i..i + 4).and_then(|b| <[u8; 4]>::try_from(b).ok()).map(u32::from_ne_bytes);
        let (wd, mask, len) = (word(0)? as i32, word(4)?, word(12)? as usize);
        let raw = buf.get(HEADER..HEADER + len)?;
        self.0 = buf.get(HEADER + len..).unwrap_or_default();
        let name = raw.split(|b| *b == 0).next().unwrap_or_default();
        Some(Event { wd, mask, name })
    }
}
