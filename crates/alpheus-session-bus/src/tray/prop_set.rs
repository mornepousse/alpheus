//! `PropSet`, a set of item properties.

use crate::tray::prop::Prop;

/// A set of `Prop`s (one bit each).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PropSet(u8);

impl PropSet {
    pub const ALL: PropSet = PropSet(u8::MAX);

    pub fn insert(&mut self, p: Prop) {
        self.0 |= p.bit();
    }

    pub fn remove(&mut self, p: Prop) {
        self.0 &= !p.bit();
    }

    pub fn contains(self, p: Prop) -> bool {
        self.0 & p.bit() != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// In `Prop::ALL` order.
    pub fn iter(self) -> impl Iterator<Item = Prop> {
        Prop::ALL.into_iter().filter(move |p| self.contains(*p))
    }
}
