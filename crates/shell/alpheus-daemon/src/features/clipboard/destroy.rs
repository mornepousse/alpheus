//! `DestroyOnDrop`: what is taken is destroyed on drop, even in a panic, unless it was handed on.

use crate::features::clipboard::control::Offer;

/// Destroys what it holds when dropped, unless it was handed on: a panic between the moment an
/// offer is taken and the moment it is read or skipped still destroys the offer.
pub(crate) trait Destroy {
    fn destroy(&self);
}

pub(crate) struct DestroyOnDrop<T: Destroy>(pub(super) Option<T>);

impl Destroy for Offer {
    fn destroy(&self) {
        Offer::destroy(self);
    }
}

impl<T: Destroy> DestroyOnDrop<T> {
    pub(crate) fn new(value: T) -> Self {
        DestroyOnDrop(Some(value))
    }

    /// Hands the value on: it is no longer destroyed here.
    pub(crate) fn consume(&mut self) -> Option<T> {
        self.0.take()
    }
}

impl<T: Destroy> Drop for DestroyOnDrop<T> {
    fn drop(&mut self) {
        if let Some(value) = self.0.take() {
            value.destroy();
        }
    }
}
