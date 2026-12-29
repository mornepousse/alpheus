//! What the configuration errors answer to the root: a bubble through the service, or nothing.

use alpheus_vocab::notify::incoming::Incoming;

/// What the root does with an answer: say a bubble (through the service) or nothing.
#[must_use]
#[derive(Debug)]
pub enum Out {
    Nothing,
    Notice(Box<Incoming>),
}

impl Out {
    pub fn say(n: Incoming) -> Out {
        Out::Notice(Box::new(n))
    }
}
