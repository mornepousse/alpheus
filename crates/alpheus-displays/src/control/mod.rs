//! The output controller: one configuration in flight, the hotplug debounce, the automatic profiles,
//! the DisplayLink 120 Hz rule and the 15 s trial. Pure: no Wayland, no clock (every call takes `now`).

pub mod action;
pub mod controller;
pub mod event;
pub mod reply_to;
