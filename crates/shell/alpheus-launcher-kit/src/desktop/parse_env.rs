//! `ParseEnv`, what the reading of a desktop file needs from the session.

use super::locale::Locale;

pub struct ParseEnv<'a> {
    pub locale: Option<&'a Locale>,
    /// XDG_CURRENT_DESKTOP split on ':'; empty → OnlyShowIn/NotShowIn ignored.
    pub desktops: &'a [String],
    /// TryExec and Exec program resolution (absolute path: executable file; bare name: on $PATH).
    pub has_program: &'a dyn Fn(&str) -> bool,
}
