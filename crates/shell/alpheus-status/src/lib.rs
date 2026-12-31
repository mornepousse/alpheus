//! The pure halves of four status leaves: battery, media, privacy and the on-screen display.
//! They are the battery's alert, the media players and their popup, the privacy indicators and the on-screen display's pill.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod battery;
pub mod media;
pub mod osd;
pub mod privacy;
