//! A generator's source file: read through its environment variable, refused unless its sha256
//! is the pinned one.

use sha2::{Digest, Sha256};

/// The file named by `ALPHEUS_<var>` and its sha256 (lowercase hex); panics unless the sha256
/// equals `ALPHEUS_<var>_SHA256`.
pub(super) fn pinned(var: &str) -> (String, String) {
    let path = std::env::var(format!("ALPHEUS_{var}")).unwrap_or_else(|_| panic!("ALPHEUS_{var}"));
    let given = std::env::var(format!("ALPHEUS_{var}_SHA256")).unwrap_or_else(|_| panic!("ALPHEUS_{var}_SHA256"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{var}: unreadable file"));
    let got = hex(&Sha256::digest(text.as_bytes()));
    assert!(got == given.to_ascii_lowercase(), "{var}: sha256 {got}, expected {given}");
    (text, got)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pinned` reads its file and its pin from the environment: run it on one thread of its own
    /// with the variables set around the call (the names are this test's alone).
    fn with_file(var: &str, text: &str, sha: &str) -> std::thread::Result<(String, String)> {
        let dir = std::env::temp_dir().join(format!("alpheus-pinned-{var}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("source.txt");
        std::fs::write(&file, text).unwrap();
        // SAFETY: the variable names are unique to the test that sets them.
        unsafe {
            std::env::set_var(format!("ALPHEUS_{var}"), &file);
            std::env::set_var(format!("ALPHEUS_{var}_SHA256"), sha);
        }
        let var = var.to_owned();
        let out = std::panic::catch_unwind(move || pinned(&var));
        std::fs::remove_dir_all(dir).unwrap();
        out
    }

    #[test]
    fn a_file_whose_sha256_differs_is_refused() {
        let wrong = "0".repeat(64);
        let err = with_file("PINNED_WRONG", "some data\n", &wrong).unwrap_err();
        let message = err.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(message.starts_with("PINNED_WRONG: sha256 "), "{message}");
        assert!(message.ends_with(&format!("expected {wrong}")), "{message}");
    }

    #[test]
    fn a_matching_file_is_read() {
        let text = "some data\n";
        let sha = hex(&Sha256::digest(text.as_bytes()));
        // The pin may be written in capitals.
        let (read, got) = with_file("PINNED_RIGHT", text, &sha.to_ascii_uppercase()).unwrap();
        assert_eq!((read.as_str(), got), (text, sha));
    }
}
