//! The replacement lexicon: `word = replacement` lines applied to each sentence before it is read,
//! so an engine says technical and English terms as the user wants. Pure, plus `load`.

use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Most entries a file may hold; a file with more is not used (`load`).
pub const MAX_ENTRIES: usize = 2000;
/// Largest file read.
pub const MAX_BYTES: usize = 64 * 1024;

/// Why a lexicon file was not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexiconError {
    Unreadable,
    TooBig,
    NotUtf8,
}

/// The entries, the longest key first, so `pull request` beats `pull`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lexicon {
    entries: Vec<(Vec<char>, String)>,
}

/// A char in the one case entries and sentences are compared in.
fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

impl Lexicon {
    /// One `word = replacement` per line, `#` comments; a line with no `=`, an empty key or an empty
    /// replacement is skipped. Reading stops at the first entry past `MAX_ENTRIES`, which `load`
    /// takes as a file that is too big.
    pub fn parse(text: &str) -> Lexicon {
        let mut entries: Vec<(Vec<char>, String)> = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((key, replacement)) = line.split_once('=') else { continue };
            let (key, replacement) = (key.trim(), replacement.trim());
            if key.is_empty() || replacement.is_empty() {
                continue;
            }
            entries.push((key.chars().map(fold).collect(), replacement.to_string()));
            if entries.len() > MAX_ENTRIES {
                break;
            }
        }
        entries.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));
        Lexicon { entries }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `sentence` with each whole word of the lexicon replaced; the longest entry first, a
    /// replacement is never matched again.
    pub fn apply(&self, sentence: &str) -> String {
        let chars: Vec<char> = sentence.chars().collect();
        let mut out = String::with_capacity(sentence.len());
        let mut i = 0;
        while i < chars.len() {
            let at_start = i == 0 || !chars[i - 1].is_alphanumeric();
            let hit = at_start.then(|| self.entries.iter().find(|(key, _)| matches_at(&chars, i, key))).flatten();
            match hit {
                Some((key, replacement)) => {
                    out.push_str(replacement);
                    i += key.len();
                }
                None => {
                    out.push(chars[i]);
                    i += 1;
                }
            }
        }
        out
    }
}

/// `key` (folded) at `chars[at..]`, followed by no letter or digit.
fn matches_at(chars: &[char], at: usize, key: &[char]) -> bool {
    let end = at + key.len();
    end <= chars.len() && chars[at..end].iter().zip(key).all(|(c, k)| fold(*c) == *k) && chars.get(end).is_none_or(|c| !c.is_alphanumeric())
}

/// The regular file at `path`, at most `MAX_BYTES` and `MAX_ENTRIES`, UTF-8. Opened without
/// waiting, so a FIFO or a device never blocks the loop; anything but a regular file is refused.
pub fn load(path: &Path) -> Result<Lexicon, LexiconError> {
    let file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).map_err(|_| LexiconError::Unreadable)?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(LexiconError::Unreadable);
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|_| LexiconError::Unreadable)?;
    if bytes.len() > MAX_BYTES {
        return Err(LexiconError::TooBig);
    }
    let lexicon = String::from_utf8(bytes).map(|t| Lexicon::parse(&t)).map_err(|_| LexiconError::NotUtf8)?;
    if lexicon.len() > MAX_ENTRIES { Err(LexiconError::TooBig) } else { Ok(lexicon) }
}

#[cfg(test)]
mod tests;
