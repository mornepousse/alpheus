//! What the configuration errors answer to the root: a bubble through the service, or nothing.

use crate::features::notify::Incoming;

/// What the root does with an answer: say a bubble (through the service) or nothing.
#[must_use]
#[derive(Debug)]
pub(crate) enum Out {
    Nothing,
    Notice(Box<Incoming>),
}

impl Out {
    pub(super) fn say(n: Incoming) -> Out {
        Out::Notice(Box::new(n))
    }
}
