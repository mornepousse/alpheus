//! Guardrails for `alpheus-saver`: no external commands, no D-Bus, no font stack, no screen power
//! handling in production code. Panics and stderr prints are clippy's: `lib.rs` and `main.rs` deny
//! `unwrap_used`, `expect_used`, `panic` and `print_stderr`.

use std::fs;
use std::path::{Path, PathBuf};

fn src_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("read src dir").flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }
    out
}

/// Strips the trailing `#[cfg(test)]` module from a source file.
fn prod_only(text: &str) -> &str {
    match text.find("#[cfg(test)]") {
        Some(idx) => &text[..idx],
        None => text,
    }
}

#[test]
fn saver_production_code_keeps_its_guardrails() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = src_files(&src);
    assert!(files.len() >= 10, "expected saver source files, found {}", files.len());

    for path in files {
        let raw = fs::read_to_string(&path).expect("read source");
        let prod = prod_only(&raw);
        let lower = prod.to_ascii_lowercase().replace('_', "");
        assert!(!lower.contains("dpms"), "forbidden screen power word in {}", path.display());
        assert!(!lower.contains("outputpower"), "forbidden screen power word in {}", path.display());

        for forbidden in ["Command::new", "dbus", "cosmic_text"] {
            assert!(!prod.contains(forbidden), "\"{forbidden}\" found in production code of {}", path.display());
        }
    }
}
