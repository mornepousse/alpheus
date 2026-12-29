//! One thing the root carries out after a Shield transition (`Out::steps`).
//!
//! Never: carry a decision of the mode: a step says what to do, the leaf already decided.

use crate::shell::socket::pending::Pending;
use alpheus_common::exec::argv::Argv;
use alpheus_shield::shield::notice_kind::NoticeKind;
use alpheus_shield::shield::run::job::Job;
use alpheus_shield::shield::state::edge::Edge;
use alpheus_vocab::shield::quick_out::QuickOut;

/// One thing the root carries out.
pub(crate) enum Step {
    /// One worker for one job; its report comes back as `Mail::Shield`.
    Spawn(Job, u64, Argv),
    Quick(QuickOut),
    /// A switch failed: automatic Shield is told.
    AutoRefused,
    Notice(NoticeKind),
    /// The flag's edge: the hooks hear it (true: on).
    Hooks(bool),
    /// `Bar.shield` follows the model.
    Publish,
    /// The timer follows the model.
    Timer,
    /// Automatic Shield hears what the flag did and runs what it orders.
    Auto(Option<Edge>),
    /// The picker of blocked devices opens for `pending`.
    Picker {
        lines: Vec<String>,
        ids: Vec<(u32, String)>,
        pending: Pending,
    },
}
