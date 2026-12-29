//! `Cut`, what the bounds left out of a walk.

/// What the bounds left out, each counted past its bound: `files` include lines naming a file
/// past MAX_FILES, `bytes` reads the MAX_BYTES budget cut short or skipped, `binds` binds past
/// MAX_BINDS, `groups` headers past MAX_GROUPS (their binds stay in the group before), `lines`
/// lines cut at MAX_LINE, `vars` variable definitions past MAX_VARS or longer than MAX_VAR.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cut {
    pub files: usize,
    pub bytes: usize,
    pub binds: usize,
    pub groups: usize,
    pub lines: usize,
    pub vars: usize,
}
