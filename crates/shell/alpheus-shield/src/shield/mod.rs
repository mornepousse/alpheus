//! Shield mode's pure half: its state, the verb answers, the worker, the USB listing and the notices.
//!
//! The state is what the flag gives and its attempts; a verb is answered here.

pub mod notice_kind;
pub mod run;
pub mod state;
pub mod usb;
pub mod verbs;

// The front door: what the daemon names from outside Shield's own glue (the root's routes, the notifications, the launcher's host).
pub use notice_kind::{NoticeKind, incoming};
pub use run::job::Job;
pub use run::shield_mail::ShieldMail;
pub use run::spawn_job;
pub use state::edge::Edge;
pub use verbs::allow::PICKER_PROMPT;
pub use verbs::refusals::ERR_NOT_CONFIGURED;

#[cfg(test)]
mod tests;
