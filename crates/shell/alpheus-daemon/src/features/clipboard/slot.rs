//! `Slot`, a place for at most one pending value, and the swap that tears the old one down.

/// One slot holding at most one value: a new one hands the old back, so it can be torn down and
/// two are never pending.
pub(crate) struct Slot<T>(Option<T>);

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Slot(None)
    }
}

impl<T> Slot<T> {
    pub(crate) fn replace(&mut self, new: T) -> Option<T> {
        self.0.replace(new)
    }

    pub(crate) fn take(&mut self) -> Option<T> {
        self.0.take()
    }

    pub(crate) fn get(&self) -> Option<&T> {
        self.0.as_ref()
    }

    pub(crate) fn get_mut(&mut self) -> Option<&mut T> {
        self.0.as_mut()
    }
}

/// Puts `new` in the slot; the read it replaces, if any, is handed to `remove` (its loop source
/// goes), so two sources never feed one buffer.
pub(crate) fn replace_and_remove<T>(slot: &mut Slot<T>, new: T, remove: impl FnOnce(T)) {
    if let Some(old) = slot.replace(new) {
        remove(old);
    }
}
