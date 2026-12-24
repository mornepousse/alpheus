//! Shield mode's pure half: the state the flag gives and its attempts, what a verb is answered, the worker, the USB listing and the notices.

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
