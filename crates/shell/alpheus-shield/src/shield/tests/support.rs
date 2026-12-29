//! What the tests of Shield mode's model share.

use crate::shield::verbs::verb_ctx::VerbCtx;

// ---- the verbs' decisions ----

/// What the model knows for a verb: `state`, no command running, both commands configured.
pub(super) fn verb_context(state: Option<bool>) -> VerbCtx {
    VerbCtx { state, action_busy: false, can_list: true, can_allow: true }
}
