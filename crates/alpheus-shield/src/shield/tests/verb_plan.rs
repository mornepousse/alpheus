//! Tests of the verbs' plans.

use super::support::verb_context;
use crate::shield::verbs::refusals::ERR_ALL;
use crate::shield::verbs::refusals::ERR_NO_ALLOW;
use crate::shield::verbs::refusals::ERR_OFF;
use crate::shield::verbs::refusals::ERR_UNKNOWN;
use crate::shield::verbs::verb_ctx::VerbCtx;
use crate::shield::verbs::verb_plan::VerbPlan;
use crate::shield::verbs::verb_plan::plan_verb;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_vocab::shield::shield_ask::ERR_BUSY;

/// The plan that refuses with `t`.
fn error_plan(t: &str) -> VerbPlan {
    VerbPlan::Answer(Reply::Error(t.into()))
}

#[test]
fn on_and_off_in_the_asked_state_run_nothing() {
    assert_eq!(plan_verb(ShieldVerb::On, &verb_context(Some(true))), VerbPlan::Answer(Reply::Done));
    assert_eq!(plan_verb(ShieldVerb::Off, &verb_context(Some(false))), VerbPlan::Answer(Reply::Done));
    assert_eq!(plan_verb(ShieldVerb::On, &verb_context(Some(false))), VerbPlan::Switch(true));
    assert_eq!(plan_verb(ShieldVerb::Off, &verb_context(Some(true))), VerbPlan::Switch(false));
    assert_eq!(plan_verb(ShieldVerb::Toggle, &verb_context(Some(true))), VerbPlan::Switch(false));
    assert_eq!(plan_verb(ShieldVerb::Toggle, &verb_context(Some(false))), VerbPlan::Switch(true));
    // Even while a command runs: nothing to start, nothing wrong.
    let busy = VerbCtx { action_busy: true, ..verb_context(Some(true)) };
    assert_eq!(plan_verb(ShieldVerb::On, &busy), VerbPlan::Answer(Reply::Done));
}

#[test]
fn a_verb_while_busy_is_an_error() {
    let busy = VerbCtx { action_busy: true, ..verb_context(Some(false)) };
    for v in [ShieldVerb::On, ShieldVerb::Toggle] {
        assert_eq!(plan_verb(v, &busy), error_plan(ERR_BUSY), "{v:?}");
    }
    let busy_on = VerbCtx { action_busy: true, ..verb_context(Some(true)) };
    assert_eq!(plan_verb(ShieldVerb::Off, &busy_on), error_plan(ERR_BUSY));
}

#[test]
fn an_unknown_state_is_an_error_but_for_status() {
    for v in [ShieldVerb::On, ShieldVerb::Off, ShieldVerb::Toggle, ShieldVerb::Allow] {
        assert_eq!(plan_verb(v, &verb_context(None)), error_plan(ERR_UNKNOWN), "{v:?}");
    }
    assert_eq!(plan_verb(ShieldVerb::Status, &verb_context(None)), VerbPlan::Answer(Reply::Shield("Shield: unknown".into())));
}

#[test]
fn status_reads_the_list_only_while_on_and_listable() {
    assert_eq!(plan_verb(ShieldVerb::Status, &verb_context(Some(true))), VerbPlan::StatusRead);
    assert_eq!(plan_verb(ShieldVerb::Status, &verb_context(Some(false))), VerbPlan::Answer(Reply::Shield("Shield: off".into())));
    let nolist = VerbCtx { can_list: false, ..verb_context(Some(true)) };
    assert_eq!(plan_verb(ShieldVerb::Status, &nolist), VerbPlan::Answer(Reply::Shield("Shield: on".into())));
}

#[test]
fn allow_needs_the_mode_on_and_both_commands() {
    assert_eq!(plan_verb(ShieldVerb::Allow, &verb_context(Some(true))), VerbPlan::AllowRead);
    assert_eq!(plan_verb(ShieldVerb::Allow, &verb_context(Some(false))), error_plan(ERR_OFF));
    let noallow = VerbCtx { can_allow: false, ..verb_context(Some(true)) };
    assert_eq!(plan_verb(ShieldVerb::Allow, &noallow), error_plan(ERR_NO_ALLOW));
    let nolist = VerbCtx { can_list: false, ..verb_context(Some(true)) };
    assert_eq!(plan_verb(ShieldVerb::Allow, &nolist), error_plan(ERR_NO_ALLOW));
}

/// Every refusal a verb can get carries a word of the log's closed list (one wording per condition).
#[test]
fn every_refusal_is_a_word_of_the_closed_list() {
    let states = [None, Some(false), Some(true)];
    for verb in [ShieldVerb::On, ShieldVerb::Off, ShieldVerb::Toggle, ShieldVerb::Status, ShieldVerb::Allow] {
        for state in states {
            for (action_busy, can_list, can_allow) in [(false, true, true), (true, true, true), (false, false, true), (false, true, false)]
            {
                let c = VerbCtx { state, action_busy, can_list, can_allow };
                if let VerbPlan::Answer(Reply::Error(e)) = plan_verb(verb, &c) {
                    assert!(ERR_ALL.contains(&e.as_str()), "{verb:?} {state:?}: {e}");
                }
            }
        }
    }
    let mut sorted = ERR_ALL.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ERR_ALL.len(), "one wording per condition");
}
