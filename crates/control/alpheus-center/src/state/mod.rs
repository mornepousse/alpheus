//! The plain data every part of the control center reads: the tabs, the items, what is open, what was read.

pub mod data;
pub mod intent;
pub mod item;
pub(crate) mod labels;
pub mod loadable;
pub mod overlay;
pub mod search;
pub mod status;
pub mod tab;
pub mod tab_spec;
pub mod toast;

#[cfg(test)]
mod tests;
