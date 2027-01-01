//! The query prefixes of the All mode: `?` searches the web, `:` finds an
//! emoji, `$` runs a shell command. Pure: the query in, the prefix and its text out. The text is
//! never logged (it is what the user typed), and nothing here can panic.

use crate::tools::catalog::clip::Clip;
use alpheus_common::exec::argv::substitute;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prefix {
    Search,
    Symbol,
    Shell,
    /// `"`: the clipboard history, only while it is available.
    Clipboard,
    /// `;`: user snippets from `snippets.toml`, only when at least one is loaded.
    Snippet,
}

/// The prefix a query starts with, and the rest of it trimmed at both ends. Only the query's very
/// first character counts (` ?x` is plain text). `?` counts only when `search` is on, `"` only
/// when `clipboard` is (the history is on and a protocol bound), and `;` only when `snippets` is
/// (at least one snippet loaded): otherwise the query is plain text.
pub fn split(query: &str, search: bool, clipboard: bool, snippets: bool) -> Option<(Prefix, &str)> {
    let mut chars = query.chars();
    let prefix = match chars.next()? {
        '?' if search => Prefix::Search,
        ':' => Prefix::Symbol,
        '$' => Prefix::Shell,
        '"' if clipboard => Prefix::Clipboard,
        ';' if snippets => Prefix::Snippet,
        _ => return None,
    };
    Some((prefix, chars.as_str().trim()))
}

/// Every UTF-8 byte but RFC 3986's unreserved characters as `%XX` (uppercase).
pub fn percent_encode(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len());
    for &b in text.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 15)]));
        }
    }
    out
}

/// `template` with each `{query}` replaced, in one pass, by the percent-encoded `text`.
pub fn search_url(template: &str, text: &str) -> String {
    substitute(template, &[("{query}", &percent_encode(text))])
}

/// Resolves a `?` search into `(shortcut_name, url_template, query_text)`.
///
/// A configured `[search_shortcuts]` key matched case-insensitively before whitespace and a
/// non-empty query wins over `default`. Returns `None` when `text` is empty or when `default` is
/// empty and no shortcut matched.
pub fn resolve_search<'a>(
    default: &'a str,
    shortcuts: &'a BTreeMap<String, String>,
    text: &'a str,
) -> Option<(Option<&'a str>, &'a str, &'a str)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if !shortcuts.is_empty()
        && let Some(idx) = text.find(char::is_whitespace)
    {
        let head = &text[..idx];
        let rest = text[idx..].trim();
        if !rest.is_empty() {
            let key = head.to_ascii_lowercase();
            if let Some((name, template)) = shortcuts.get_key_value(&key) {
                return Some((Some(name.as_str()), template.as_str(), rest));
            }
        }
    }
    (!default.is_empty()).then_some((None, default, text))
}

/// What the empty list says under a bare `"` when the history is not available (`state`, as the
/// Mod+Space open found it): None when it is, or when no open said.
pub fn off_hint(state: Option<Clip>) -> Option<&'static str> {
    match state? {
        Clip::Off => Some("the clipboard history is off · Settings"),
        Clip::NoProtocol => Some("no clipboard protocol"),
        Clip::Ready => None,
    }
}

/// What the empty list says under a bare prefix.
pub fn hint(p: Prefix) -> &'static str {
    match p {
        Prefix::Search => "type to search the web",
        Prefix::Symbol => "type a symbol name",
        Prefix::Shell => "type a command to run in a shell",
        Prefix::Clipboard => "the clipboard history is empty",
        Prefix::Snippet => "type a snippet name or key",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_reads_the_first_character() {
        assert_eq!(split("? rust ratatui", true, false, false), Some((Prefix::Search, "rust ratatui")));
        assert_eq!(split("?rust", true, false, false), Some((Prefix::Search, "rust")));
        assert_eq!(split(":heart ", true, false, false), Some((Prefix::Symbol, "heart")));
        assert_eq!(split("$ ls -la", true, false, false), Some((Prefix::Shell, "ls -la")));
        assert_eq!(split("?", true, false, false), Some((Prefix::Search, "")));
        assert_eq!(split("? rust", false, false, false), None);
        assert_eq!(split("firefox", true, false, false), None);
        assert_eq!(split(" ?x", true, false, false), None);
        assert_eq!(split("", true, false, false), None);
        assert_eq!(split(":x", false, false, false), Some((Prefix::Symbol, "x")));
    }

    #[test]
    fn quote_prefix_is_claimed_only_with_the_history() {
        assert_eq!(split("\"milk", true, true, false), Some((Prefix::Clipboard, "milk")));
        assert_eq!(split("\" milk ", true, true, false), Some((Prefix::Clipboard, "milk")));
        assert_eq!(split("\"", false, true, false), Some((Prefix::Clipboard, "")));
        assert_eq!(split("\"milk", true, false, false), None, "no history: plain text");
        assert_eq!(split("x\"milk", true, true, false), None);
    }

    #[test]
    fn semicolon_prefix_is_claimed_only_with_snippets() {
        assert_eq!(split(";iso", true, false, true), Some((Prefix::Snippet, "iso")));
        assert_eq!(split("; iso ", true, false, true), Some((Prefix::Snippet, "iso")));
        assert_eq!(split(";", false, false, true), Some((Prefix::Snippet, "")));
        assert_eq!(split(";iso", true, false, false), None, "no snippets: plain text");
        assert_eq!(split("x;iso", true, false, true), None);
    }

    #[test]
    fn percent_encode_keeps_unreserved_only() {
        assert_eq!(percent_encode("a-Z_0.~"), "a-Z_0.~");
        assert_eq!(percent_encode("c++ & rust #tips"), "c%2B%2B%20%26%20rust%20%23tips");
        assert_eq!(percent_encode("café/50%"), "caf%C3%A9%2F50%25");
    }

    #[test]
    fn search_url_replaces_every_placeholder() {
        assert_eq!(search_url("https://duckduckgo.com/?q={query}", "rust ratatui"), "https://duckduckgo.com/?q=rust%20ratatui");
        assert_eq!(search_url("x/{query}/{query}", "a b"), "x/a%20b/a%20b");
        assert_eq!(search_url("x/{query}", "{query}"), "x/%7Bquery%7D");
    }

    #[test]
    fn hints_are_the_spec_strings() {
        assert_eq!(hint(Prefix::Search), "type to search the web");
        assert_eq!(hint(Prefix::Symbol), "type a symbol name");
        assert_eq!(hint(Prefix::Shell), "type a command to run in a shell");
        assert_eq!(hint(Prefix::Clipboard), "the clipboard history is empty");
        assert_eq!(hint(Prefix::Snippet), "type a snippet name or key");
    }

    #[test]
    fn resolve_search_matches_shortcuts_and_falls_back() {
        let default = "https://search.example.org/?q={query}";
        let mut shortcuts = BTreeMap::new();
        shortcuts.insert("docs".into(), "https://docs.example.org/?q={query}".into());
        shortcuts.insert("pkg".into(), "https://pkg.example.org/s/{query}".into());

        assert_eq!(resolve_search(default, &shortcuts, "docs serde"), Some((Some("docs"), "https://docs.example.org/?q={query}", "serde")));
        assert_eq!(
            resolve_search(default, &shortcuts, "DOCS  serde json "),
            Some((Some("docs"), "https://docs.example.org/?q={query}", "serde json"))
        );
        // A bare shortcut name with no query falls back to the default engine.
        assert_eq!(resolve_search(default, &shortcuts, "docs"), Some((None, default, "docs")));
        assert_eq!(resolve_search(default, &shortcuts, "other query"), Some((None, default, "other query")));
        assert_eq!(resolve_search(default, &shortcuts, "   "), None);

        // Shortcuts-only mode (`search = ""`): only matching shortcuts with a query resolve.
        assert_eq!(resolve_search("", &shortcuts, "pkg rust"), Some((Some("pkg"), "https://pkg.example.org/s/{query}", "rust")));
        assert_eq!(resolve_search("", &shortcuts, "pkg"), None);
        assert_eq!(resolve_search("", &shortcuts, "other query"), None);
    }
}
