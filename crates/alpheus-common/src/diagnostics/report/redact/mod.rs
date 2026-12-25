//! The redaction half of the bug report: exact strings replaced first, then shapes.
//!
//! The strings are names, homes, host and machine id; the shapes are commands, addresses, ids and
//! e-mails. The scanners take and return text.

mod addresses;
mod commands;
mod emails;
mod exact;
mod shapes;

use self::commands::cut_commands;
use self::emails::redact_emails;
use self::exact::{replace_ci, replace_word_ci};
use self::shapes::replace_shapes;

/// Shortest user or host name replaced everywhere: a two-letter name would shred ordinary words.
pub(super) const MIN_NAME: usize = 3;
/// Top-level directories of a Linux root and the words next to them: a login or a real-name word
/// spelled like one (`dev`, `run`) is not replaced as a word, or `/dev/sda` and `dev-sda.device`
/// would read `/<user>/sda`. The home path is replaced first, so such a login still leaves no
/// path behind.
const COMMON_DIRS: [&str; 18] =
    ["dev", "run", "etc", "usr", "var", "bin", "sbin", "sys", "proc", "tmp", "opt", "srv", "mnt", "lib", "boot", "home", "nix", "root"];

/// What is replaced, and by what: exact strings first (the longest first), then the shapes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Redactions {
    exact: Vec<(String, &'static str, bool)>,
}

impl Redactions {
    /// The user's names and homes, the host name (and its short name when it is fully
    /// qualified) and the machine id. Names match in any ASCII case.
    pub fn new(users: &[String], homes: &[String], host: Option<&str>, machine_id: Option<&str>) -> Redactions {
        Redactions::build(users, homes, host, true, machine_id)
    }

    /// `short_host`: the first label of a qualified host is replaced on its own too (left out
    /// when it is a word of the distribution's name).
    pub(super) fn build(users: &[String], homes: &[String], host: Option<&str>, short_host: bool, machine_id: Option<&str>) -> Redactions {
        let mut exact: Vec<(String, &'static str, bool)> = Vec::new();
        // `word`: matched as a whole word only (a login or one word of a real name would shred
        // `event` or `systemd` as a substring).
        let mut add = |s: &str, to: &'static str, min: usize, word: bool| {
            let s = s.trim();
            if s.chars().count() >= min && !exact.iter().any(|(e, ..)| e.to_lowercase() == s.to_lowercase()) {
                exact.push((s.to_string(), to, word));
            }
        };
        if let Some(id) = machine_id {
            add(id, "<machine-id>", 16, false);
        }
        for h in homes {
            // "/" alone, or an empty home, would eat every path.
            add(h.trim_end_matches('/'), "~", 3, false);
        }
        // Whole words, like the login: a host called `work` must not shred `network`.
        if let Some(h) = host {
            add(h, "<host>", MIN_NAME, true);
            if let Some((short, _)) = h.split_once('.').filter(|_| short_host) {
                add(short, "<host>", MIN_NAME, true);
            }
        }
        for u in users {
            let word = !u.trim().contains(char::is_whitespace);
            if word && COMMON_DIRS.iter().any(|d| d.eq_ignore_ascii_case(u.trim())) {
                continue;
            }
            add(u, "<user>", MIN_NAME, word);
        }
        exact.sort_by_key(|(s, ..)| std::cmp::Reverse(s.len()));
        Redactions { exact }
    }

    /// `text` with every listed string and every address-shaped token replaced.
    pub fn apply(&self, text: &str) -> String {
        // The command of a sudo or pkexec line goes first: its arguments can hold anything. E-mail
        // addresses go before the names, so the user's own keeps no domain behind a placeholder.
        let mut out = redact_emails(&cut_commands(text));
        for (needle, to, word) in &self.exact {
            out = if *word { replace_word_ci(&out, needle, to) } else { replace_ci(&out, needle, to) };
        }
        redact_emails(&replace_shapes(&out))
    }
}
