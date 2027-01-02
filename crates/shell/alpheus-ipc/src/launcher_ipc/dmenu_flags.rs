//! `DmenuFlags`, the flags of a dmenu request.

/// `--dmenu`'s options that change what the daemon does: optional trailing words of the dmenu
/// header, so a request with none is a plain dmenu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DmenuFlags {
    /// `--index`: answer the chosen line's position on standard input (`Reply::Index`), not its text.
    pub index: bool,
    /// `--password`: the input drawn as one `•` per character, no list, the text never logged
    /// nor kept.
    pub password: bool,
    /// `--visible N`: with the query empty, only the first N lines are listed; typing searches
    /// them all. None: every line.
    pub visible: Option<usize>,
    /// `--columns`: each line reads `title<TAB>description`; the description is drawn under the
    /// title and in a card. The answer stays the whole line.
    pub columns: bool,
}
