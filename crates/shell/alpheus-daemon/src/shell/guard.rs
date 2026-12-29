//! `guarded`: a panic inside an entry point is logged by its place and swallowed, never the bar's end.
//!
//! Never: the panic's message in the log (it can quote a query, a menu line or a password).

use alpheus_base::log::write as log;

#[expect(clippy::single_match_else, reason = "`Err(_)` shows the panic payload is never bound; a guardrail reads it")]
fn guarded_with<R>(what: &str, f: impl FnOnce() -> R, log: &mut dyn FnMut(&str)) -> Option<R> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => Some(r),
        Err(_) => {
            log(&format!("launcher error in {what}"));
            None
        }
    }
}

/// Runs `f`, catching a panic: logs `"launcher error in <what>"` — never the panic's message, which
/// can quote the query, a menu line or a password (the daemon's panic hook logs the place) — and
/// returns None.
pub fn guarded<R>(what: &str, f: impl FnOnce() -> R) -> Option<R> {
    guarded_with(what, f, &mut |m| log(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_inside_guarded_returns_none_and_is_logged() {
        let mut lines = Vec::new();
        // A panic message can quote the query or a menu line (a slice's boundary panic does): the
        // log names the place only.
        let r: Option<u8> =
            guarded_with("key", || panic!("byte index 2 is not a char boundary of `query qz`"), &mut |m| lines.push(m.to_string()));
        assert_eq!(r, None);
        assert_eq!(lines, ["launcher error in key"]);
        assert_eq!(guarded("value", || 5), Some(5), "no panic: the value goes through");
    }

    /// `guarded` relies on unwinding: `panic = "abort"` in the release
    /// profile would turn every launcher bug into a dead bar.
    #[test]
    fn the_release_profile_unwinds_so_guarded_can_catch() {
        let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../Cargo.toml")).unwrap();
        let table: toml::Table = manifest.parse().unwrap();
        let panic = table.get("profile").and_then(|p| p.get("release")).and_then(|r| r.get("panic")).and_then(|v| v.as_str());
        assert_ne!(panic, Some("abort"));
    }
}
