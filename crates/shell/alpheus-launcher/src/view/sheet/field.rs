//! `Field`, the search field's line.

use std::borrow::Cow;

/// The search field's text.
#[derive(Debug, Clone)]
pub struct Field<'a> {
    pub text: &'a str,
    /// Drawn dim after the cursor while `text` is empty.
    pub placeholder: Cow<'a, str>,
    /// Keys named in capsules at the field's right end, in reading order, when it is wide enough.
    pub keys: &'a [&'a str],
    /// Bold in the accent before the text (a level's breadcrumb, a menu's prompt), cut from the
    /// left when too long.
    pub crumb: Option<&'a str>,
    /// One bullet per character is drawn instead of the text, which is never copied.
    pub masked: bool,
}
