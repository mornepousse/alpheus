//! The click that comes back to the owner of a notice.

use super::types::NoticeOwner;

/// A click on a notice that has an owner. `own`: the id was still the shell's when clicked (a peer
/// that replaced the entry made it not).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NoticeClick {
    owner: NoticeOwner,
    id: u32,
    own: bool,
}

impl NoticeClick {
    pub(crate) fn new(owner: NoticeOwner, id: u32, own: bool) -> NoticeClick {
        NoticeClick { owner, id, own }
    }

    pub(crate) fn owner(&self) -> NoticeOwner {
        self.owner
    }

    pub(crate) fn id(&self) -> u32 {
        self.id
    }

    pub(crate) fn own(&self) -> bool {
        self.own
    }
}
