//! `DisplayAction`, what the controller asks its caller to do.

use super::reply_to::ReplyTo;
use crate::model::target::Target;

#[derive(Debug, Clone, PartialEq)]
pub enum DisplayAction {
    /// Build and apply one configuration: every head, enabled or not. Its
    /// answer comes back with the same generation.
    Send(u64, Vec<Target>),
    Log(&'static str),
    /// `displays: profile "<name>" does not resolve`.
    LogProfile(String),
    Reply(ReplyTo, Result<(), &'static str>),
    /// The compositor accepted the configuration of this profile (applied on hotplug); never for a
    /// profile already shown, a try, a revert or the cap.
    ProfileApplied(String),
}
