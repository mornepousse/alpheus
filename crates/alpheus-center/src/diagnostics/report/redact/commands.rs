//! The commands of sudo, pkexec and doas lines, replaced whole: their arguments can hold anything.

/// The command of a sudo, pkexec or doas line is replaced by `<command>`: everything after
/// `COMMAND=` up to the end of the line (or a closing `]` when pkexec brackets it), and what
/// doas puts between `ran command` and the last ` as ` of the line. sudo's `ENV=` field before
/// `COMMAND=` (variables the user set: a token, a key) becomes `ENV=<env>`. The arguments are
/// anything the user typed, a password included.
pub(super) fn cut_commands(text: &str) -> String {
    const MARK: &str = "COMMAND=";
    const DOAS: &str = "ran command ";
    if !text.contains(MARK) && !text.contains(DOAS) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        let prefix = &rest[..at];
        let line = prefix.rfind('\n').map_or(0, |n| n + 1);
        match prefix[line..].find(" ENV=").map(|e| line + e + 1) {
            Some(e) => {
                let end = prefix[e..].find(" ; ").map_or(prefix.len(), |n| e + n);
                out.push_str(&prefix[..e]);
                out.push_str("ENV=<env>");
                out.push_str(&prefix[end..]);
            }
            None => out.push_str(prefix),
        }
        out.push_str(MARK);
        out.push_str("<command>");
        let tail = &rest[at + MARK.len()..];
        let bracketed = prefix.ends_with('[');
        let line_end = tail.find('\n').unwrap_or(tail.len());
        let stop = if bracketed { tail[..line_end].rfind(']').unwrap_or(line_end) } else { line_end };
        rest = &tail[stop..];
    }
    out.push_str(rest);
    cut_doas(&out)
}

/// doas: `ran command <anything> as root from <cwd>`: the command goes, up to the line's last
/// ` as ` (the command may hold one itself), or to the line's end without one.
fn cut_doas(text: &str) -> String {
    const DOAS: &str = "ran command ";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(DOAS) {
        let start = at + DOAS.len();
        out.push_str(&rest[..start]);
        out.push_str("<command>");
        let tail = &rest[start..];
        let line_end = tail.find('\n').unwrap_or(tail.len());
        let stop = tail[..line_end].rfind(" as ").unwrap_or(line_end);
        rest = &tail[stop..];
    }
    out.push_str(rest);
    out
}
