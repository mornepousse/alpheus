//! The notifications' vocabulary: what a client asks the server to show, and what the bell shows.
//!
//! What a client asks is the decoded `Notify` call.
//!
//! See: docs/features/notifications.md

pub mod action;
pub mod incoming;
pub mod notify_view;
pub mod urgency;
