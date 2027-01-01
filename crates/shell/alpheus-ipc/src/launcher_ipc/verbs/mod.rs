//! The launcher protocol's verbs, one enum per feature, each with its words and its parsing.
//!
//! The features are the bar, do-not-disturb, OSD, capture, shield, quick, popup, wallpaper and timer.

pub mod bar;
pub mod capture;
pub mod center;
pub mod custom;
pub mod dnd;
pub mod dnd_end;
pub mod night_set;
pub mod osd;
pub mod osd_show;
pub mod popup;
pub mod quick;
pub mod settings;
pub mod shield;
pub mod timer;
pub mod wallpaper;
