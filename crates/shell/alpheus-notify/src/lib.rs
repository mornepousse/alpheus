//! The notifications family's pure halves, one module per leaf.
//! The leaves are the centre and its bubbles, do-not-disturb, the failed-units notice, the captive portal and the configuration errors.
pub mod config_errors;
pub mod dnd;
pub mod failed;
pub mod notify;
pub mod portal;
