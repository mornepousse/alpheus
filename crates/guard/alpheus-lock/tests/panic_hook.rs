//! The lock holds the typed password: a panic must never print its message. Both lockers install
//! the cards' panic hook (it prints the thread and the place only) before anything else runs, so a
//! panic anywhere, even in the PAM preflight, goes through it. The hook's body is pinned where it
//! lives (`alpheus-card`, and the daemon's guardrails).

use std::path::Path;

/// The statements of `fn main`'s body in `file`, split on `;` and trimmed.
fn main_statements(file: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let start = text.find("fn main() {").unwrap_or_else(|| panic!("{file}: no fn main"));
    let body = &text[start + "fn main() {".len()..];
    body.split(';').map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).take(2).collect()
}

#[test]
fn both_lockers_install_the_silent_panic_hook_first() {
    for file in ["src/main.rs", "src/bin/alpheus-lock-fake.rs"] {
        assert_eq!(
            main_statements(file),
            vec!["alpheus_card::log::set_program(\"alpheus-lock\")".to_string(), "alpheus_card::log::install_panic_hook()".to_string(),],
            "{file}: the panic hook must be the first thing main does"
        );
    }
}
