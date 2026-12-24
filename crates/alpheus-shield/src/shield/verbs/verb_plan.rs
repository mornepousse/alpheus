//! `VerbPlan`, what the daemon does for a verb of `shield`.

use crate::shield::verbs::refusals::ERR_NO_ALLOW;
use crate::shield::verbs::refusals::ERR_OFF;
use crate::shield::verbs::refusals::ERR_UNKNOWN;
use crate::shield::verbs::status::status_text;
use crate::shield::verbs::verb_ctx::VerbCtx;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_vocab::shield::shield_ask::ERR_BUSY;

/// What the daemon does for a verb, decided without side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerbPlan {
    /// Answer at once.
    Answer(Reply),
    /// Start the switch to this state, then answer Done.
    Switch(bool),
    /// Read the blocked devices, then print the status.
    StatusRead,
    /// Read the blocked devices, then open the picker.
    AllowRead,
}

/// A refusal: the client hears `why` as an error.
fn refusal(why: &str) -> VerbPlan {
    VerbPlan::Answer(Reply::Error(why.into()))
}

/// The plan for `on` or `off`: nothing runs when the state asked for is already held (see
/// docs/decisions.md, "A Shield verb for the state already held runs nothing").
fn plan_switch(target: bool, context: &VerbCtx) -> VerbPlan {
    match context.state {
        None => refusal(ERR_UNKNOWN),
        Some(on) if on == target => VerbPlan::Answer(Reply::Done),
        Some(_) if context.action_busy => refusal(ERR_BUSY),
        Some(_) => VerbPlan::Switch(target),
    }
}

/// What the daemon does for `verb`, from what the model knows (`context`).
pub fn plan_verb(verb: ShieldVerb, context: &VerbCtx) -> VerbPlan {
    match verb {
        ShieldVerb::On => plan_switch(true, context),
        ShieldVerb::Off => plan_switch(false, context),
        ShieldVerb::Toggle => match context.state {
            None => refusal(ERR_UNKNOWN),
            Some(_) if context.action_busy => refusal(ERR_BUSY),
            Some(on) => VerbPlan::Switch(!on),
        },
        // The devices are read only while the mode is on and `blocked` is set; otherwise the state
        // alone is printed.
        ShieldVerb::Status => match (context.state, context.can_list) {
            (Some(true), true) => VerbPlan::StatusRead,
            (state, _) => VerbPlan::Answer(Reply::Shield(status_text(state, None))),
        },
        ShieldVerb::Allow => match context.state {
            None => refusal(ERR_UNKNOWN),
            Some(false) => refusal(ERR_OFF),
            Some(true) if !(context.can_allow && context.can_list) => refusal(ERR_NO_ALLOW),
            Some(true) => VerbPlan::AllowRead,
        },
    }
}
