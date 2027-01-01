//! `snippets.toml`: user text snippets for the launcher's `;` prefix, read at each open of the app
//! launcher. Absent: no snippets, `;` stays plain text. Invalid: empty list and one line in the
//! daemon's log (never an abort, never logging snippet content).
//!
//! See: docs/features/launcher.md ("Prefixes").

use alpheus_common::config::toml_errors::with_line;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The file name under `$XDG_CONFIG_HOME/alpheus`.
pub const SNIPPETS_FILE: &str = "snippets.toml";
/// Hard cap on the file size (64 KiB): far above any hand-written snippet table.
pub const SNIPPETS_FILE_CAP: usize = 64 * 1024;
/// Most snippets read from one file.
pub const SNIPPETS_MAX: usize = 256;
/// Longest snippet display name, in Unicode scalar values.
pub const SNIPPET_NAME_MAX: usize = 64;
/// Longest optional key, in Unicode scalar values.
pub const SNIPPET_KEY_MAX: usize = 32;
/// Longest snippet body, in UTF-8 bytes.
pub const SNIPPET_TEXT_MAX: usize = 4096;

/// One `[[snippet]]` entry of `snippets.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    pub name: String,
    pub key: String,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[serde(default)]
    snippet: Vec<RawSnippet>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSnippet {
    name: String,
    #[serde(default)]
    key: String,
    text: String,
}

pub fn snippets_path(config_dir: &Path) -> PathBuf {
    config_dir.join(SNIPPETS_FILE)
}

/// Parses and validates `snippets.toml`. Errors name only a 1-based entry index, a key or a line
/// number — never a snippet's name, key or text.
pub fn parse_snippets(source: &str) -> Result<Vec<Snippet>, String> {
    let raw: RawFile = toml::from_str(source).map_err(|e| with_line(source, &e))?;
    if raw.snippet.len() > SNIPPETS_MAX {
        return Err(format!("snippets: {} configured, at most {SNIPPETS_MAX}", raw.snippet.len()));
    }
    let mut out = Vec::with_capacity(raw.snippet.len());
    for (idx, item) in raw.snippet.into_iter().enumerate() {
        let n = idx + 1;
        let name = item.name.trim();
        if name.is_empty() {
            return Err(format!("snippet #{n}: name is empty"));
        }
        if name.chars().any(char::is_control) {
            return Err(format!("snippet #{n}: name contains a control character"));
        }
        if name.chars().count() > SNIPPET_NAME_MAX {
            return Err(format!("snippet #{n}: name exceeds {SNIPPET_NAME_MAX} characters"));
        }
        let key = item.key.trim();
        if key.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(format!("snippet #{n}: key must not contain spaces or control characters"));
        }
        if key.chars().count() > SNIPPET_KEY_MAX {
            return Err(format!("snippet #{n}: key exceeds {SNIPPET_KEY_MAX} characters"));
        }
        let text = normalize_newlines(&item.text);
        if text.is_empty() {
            return Err(format!("snippet #{n}: text is empty"));
        }
        if text.len() > SNIPPET_TEXT_MAX {
            return Err(format!("snippet #{n}: text exceeds {SNIPPET_TEXT_MAX} bytes"));
        }
        if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
            return Err(format!("snippet #{n}: text contains a control character"));
        }
        out.push(Snippet { name: name.to_string(), key: key.to_string(), text });
    }
    Ok(out)
}

fn normalize_newlines(text: &str) -> String {
    if !text.contains('\r') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}

/// Absent → (empty, None); unreadable/over cap/invalid → (empty, Some("snippets.toml …")).
pub fn load_snippets(path: &Path) -> (Vec<Snippet>, Option<String>) {
    match alpheus_common::files::read::read_bounded(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Vec::new(), None),
        Err(e) => (Vec::new(), Some(format!("snippets.toml unreadable: {}", alpheus_base::log::kind_word(e.kind())))),
        Ok(s) if s.len() > SNIPPETS_FILE_CAP => (Vec::new(), Some("snippets.toml unreadable: too large".into())),
        Ok(s) => match parse_snippets(&s) {
            Ok(list) => (list, None),
            Err(m) => (Vec::new(), Some(format!("snippets.toml invalid: {m}"))),
        },
    }
}

/// `snippets.toml` from `config_dir`: absent → empty silently; unreadable/invalid → empty + one
/// `log` call.
pub fn read_snippets(config_dir: &Path, log: &mut dyn FnMut(&str)) -> Vec<Snippet> {
    let (snippets, warning) = load_snippets(&snippets_path(config_dir));
    if let Some(w) = warning {
        log(&w);
    }
    snippets
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::{TempPath, mkfifo, promptly};

    #[test]
    fn parses_valid_snippets_and_normalizes_newlines() {
        let toml = r#"
[[snippet]]
name = "  ISO date  "
key = " iso "
text = "{date}"

[[snippet]]
name = "Greeting"
text = "Hello,\r\n\tWorld!\r"
"#;
        let list = parse_snippets(toml).expect("valid");
        assert_eq!(
            list,
            vec![
                Snippet { name: "ISO date".into(), key: "iso".into(), text: "{date}".into() },
                Snippet { name: "Greeting".into(), key: String::new(), text: "Hello,\n\tWorld!\n".into() },
            ]
        );
    }

    #[test]
    fn empty_file_produces_no_snippets() {
        assert_eq!(parse_snippets("").expect("empty"), Vec::new());
        assert_eq!(parse_snippets("# comment only\n").expect("comment"), Vec::new());
    }

    #[test]
    fn rejects_unknown_fields_and_invalid_entries_without_leaking_values() {
        let secret = "super-secret-body";
        assert!(parse_snippets("bogus = 1\n").is_err());
        assert!(parse_snippets("[[snippet]]\nname = \"a\"\ntext = \"b\"\nextra = 1\n").is_err());

        let err = parse_snippets("[[snippet]]\nname = \"  \"\ntext = \"x\"\n").unwrap_err();
        assert!(err.contains("snippet #1: name is empty"), "{err}");

        let err = parse_snippets(&format!("[[snippet]]\nname = \"ok\"\nkey = \"two words\"\ntext = \"{secret}\"\n")).unwrap_err();
        assert!(err.contains("key"), "{err}");
        assert!(!err.contains("two words") && !err.contains(secret), "{err}");

        let err = parse_snippets("[[snippet]]\nname = \"ok\"\ntext = \"\"\n").unwrap_err();
        assert!(err.contains("text is empty"), "{err}");

        let err = parse_snippets("[[snippet]]\nname = \"ok\"\ntext = \"a\\u0007b\"\n").unwrap_err();
        assert!(err.contains("control character"), "{err}");

        let err = parse_snippets(&format!("[[snippet]]\nname = \"ok\"\ntext = \"{}\"\n", "x".repeat(SNIPPET_TEXT_MAX + 1))).unwrap_err();
        assert!(err.contains("exceeds"), "{err}");

        let many = "[[snippet]]\nname = \"a\"\ntext = \"b\"\n".repeat(SNIPPETS_MAX + 1);
        let err = parse_snippets(&many).unwrap_err();
        assert!(err.contains("at most"), "{err}");

        // Type error hides the quoted value (`with_line`).
        let err = parse_snippets(&format!("[[snippet]]\nname = 123\ntext = \"{secret}\"\n")).unwrap_err();
        assert!(!err.contains(secret), "{err}");
    }

    #[test]
    fn load_handles_missing_oversized_and_fifo_files() {
        let dir = TempPath::dir("snippets-load");
        let missing = dir.join("snippets.toml");
        assert_eq!(load_snippets(&missing), (Vec::new(), None));

        let big = dir.join("big.toml");
        std::fs::write(&big, "#".repeat(SNIPPETS_FILE_CAP + 1)).unwrap();
        let (list, warn) = load_snippets(&big);
        assert!(list.is_empty());
        assert_eq!(warn.as_deref(), Some("snippets.toml unreadable: too large"));

        let fifo = dir.join("fifo.toml");
        mkfifo(&fifo);
        let (list, warn) = promptly(move || load_snippets(&fifo));
        assert!(list.is_empty());
        assert_eq!(warn.as_deref(), Some("snippets.toml unreadable: invalid"));
    }
}
