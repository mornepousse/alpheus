//! What the notification service hands around: a notice's owner and how a notice is posted.
//!
//! It also has the click that comes back to the owner.

use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;

/// Who asked for the click of a notice back. A closed list: the root's match is exhaustive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeOwner {
    /// The scheduled shutdown's warning (its click is the Cancel).
    Timer,
    /// The captive portal's "log in" bubble.
    Portal,
}

/// How a notice is given: who gets its click, and whether the rules (do-not-disturb, drops) apply.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Posting {
    owner: Option<NoticeOwner>,
    exempt: bool,
}

impl Posting {
    /// A notice the rules judge, with no one to tell of its click.
    pub(crate) const PLAIN: Posting = Posting { owner: None, exempt: false };

    /// A notice the rules judge, whose click comes back to `owner`.
    pub(crate) fn owned(owner: NoticeOwner) -> Posting {
        Posting { owner: Some(owner), exempt: false }
    }

    /// A notice no rule may hide (the shutdown's warning and failure).
    pub(crate) fn exempt(owner: Option<NoticeOwner>) -> Posting {
        Posting { owner, exempt: true }
    }

    pub(crate) fn owner(&self) -> Option<NoticeOwner> {
        self.owner
    }

    pub(crate) fn is_exempt(&self) -> bool {
        self.exempt
    }
}

/// A notice of the shell's own: normal urgency, kept by the server's usual rules.
pub(crate) fn plain_notice(summary: impl Into<String>, body: impl Into<String>) -> Incoming {
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary: summary.into(),
        body: body.into(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
        value: None,
    }
}
