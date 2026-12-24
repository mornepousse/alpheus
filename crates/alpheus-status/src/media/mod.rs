//! The media players as the bar and the popup show them: the title, the position and the popup.

pub mod popup;
pub mod position;
pub mod title;

// What the daemon names from outside the media's own glue (the notification panel's media card, the session bus's start).
pub use popup::MediaPopup;
pub use popup::media_action::MediaAction;
pub use title::view;

#[cfg(test)]
mod tests;
