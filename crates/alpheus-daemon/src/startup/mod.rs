//! Assembling the daemon and taking it down: `run` is the assembly, the loop and the stop; the other files are what
//! it starts and feeds (the session bus, the feed order, the mail, the sources the modules ask for).

pub(crate) mod bus;
mod feed;
pub mod mail;
pub(crate) mod route;
pub mod run;
mod shield;
mod wanted;
pub mod windows_feed;
pub use feed::*;

pub use wanted::*;

#[cfg(test)]
mod feed_tests;
