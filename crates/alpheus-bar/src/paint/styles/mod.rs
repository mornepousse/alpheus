//! The passes of the bar styles, one file per look.
//!
//! The blocks, the floating bar, the halo, the powerline joins, its round caps and the split shapes.

pub(crate) mod blocks;
pub(crate) mod floating;
pub(in crate::paint) mod halo;
pub(in crate::paint) mod powerline;
pub(in crate::paint) mod roundcaps;
pub(crate) mod split;
