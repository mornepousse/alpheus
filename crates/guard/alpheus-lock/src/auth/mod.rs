//! The password's check, away from the screen: the authentication children, PAM, the wire between them.

pub mod authenticator;
pub mod child;
pub mod expiry;
pub mod pam;
pub mod reap;
pub mod verdict;
pub mod wire;
