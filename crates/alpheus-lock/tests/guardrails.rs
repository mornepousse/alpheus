//! The lock's guardrails (docs/features/lock.md, "The rules its tests enforce"): read from the sources, so a change that breaks a
//! security rule fails here even when every behaviour test still passes.

use std::path::{Path, PathBuf};

/// Every `.rs` file under `src/` (bin/ included), as (path relative to src/, text).
fn sources() -> Vec<(String, String)> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let rel = p.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
            (rel, std::fs::read_to_string(&p).unwrap())
        })
        .collect()
}

/// The production part of a file: everything before its first `#[cfg(test)]` (tests go last).
/// None when any `#[cfg(test)]` is followed by something other than `mod tests`: the marker must
/// not hide production code from the scanners.
fn production(text: &str) -> Option<&str> {
    const MARK: &str = "#[cfg(test)]";
    let mut parts = text.split(MARK);
    let head = parts.next()?;
    parts.all(|rest| rest.trim_start().starts_with("mod tests")).then_some(head)
}

/// `production`, or a failure naming the file whose `#[cfg(test)]` hides something else.
fn code<'a>(name: &str, text: &'a str) -> &'a str {
    production(text).unwrap_or_else(|| panic!("{name}: #[cfg(test)] not followed by `mod tests`"))
}

/// Every Debug format spec in `text`: a `{…}` run with no space or brace in it, holding a `:` and
/// ending in `?` (`{:?}`, `{x:5?}`, `{:>8?}`, `{0:#5?}`, `{:x?}`…).
fn debug_specs(text: &str) -> Vec<&str> {
    let mut hits = Vec::new();
    for (start, _) in text.match_indices('{') {
        let rest = &text[start + 1..];
        let Some(end) = rest.find(|c: char| c == '}' || c == '{' || c.is_whitespace()) else { continue };
        let inner = &rest[..end];
        if rest[end..].starts_with('}') && inner.contains(':') && inner.ends_with('?') {
            hits.push(&text[start..start + end + 2]);
        }
    }
    hits
}

const PANICS: [&str; 10] =
    [".unwrap()", ".expect(", "panic!(", "unreachable!(", "todo!(", "unimplemented!(", "assert!(", "assert_eq!(", "assert_ne!(", "dbg!("];
const DEBUG_FORMATS: [&str; 5] = [":?}", ":#?}", "{:?", "{:#?", "dbg!("];
const FORBIDDEN: [&str; 9] =
    ["sigaction", "signal(", "SIGUSR", "Command::new", "dpms", "hyprctl", "swaymsg", "niri msg", "unlock_and_destroy"];

fn found<'a>(text: &str, tokens: &[&'a str]) -> Vec<&'a str> {
    tokens.iter().copied().filter(|t| text.contains(t)).collect()
}

#[test]
fn the_scanners_bite() {
    assert_eq!(found("let x = y.unwrap();", &PANICS), [".unwrap()"]);
    assert_eq!(found("log(&format!(\"{event:?}\"))", &DEBUG_FORMATS), [":?}"]);
    assert_eq!(found("libc::sigaction(", &FORBIDDEN), ["sigaction"]);
    assert_eq!(production("a\n#[cfg(test)]\nmod tests { x.unwrap() }"), Some("a\n"));
    assert_eq!(production("a\n#[cfg(test)]\nfn hidden() { x.unwrap() }"), None, "the marker hides only the test module");
    assert_eq!(production("a\n#[cfg(test)]\nmod tests {}\n#[cfg(test)]\nfn b() {}"), None);
    assert_eq!(found("assert_ne!(a, b);", &PANICS), ["assert_ne!("]);
    for spec in ["{x:5?}", "{:>8?}", "{0:#5?}", "{:x?}", "{:?}", "{ev:#?}"] {
        assert_eq!(debug_specs(&format!("log(&format!(\"{spec}\"))")), [spec], "{spec}");
    }
    assert!(debug_specs("let v = { f()? }; format!(\"{x:5}\"); Ok(x?)").is_empty());
}

/// no panic paths in the binary.
#[test]
fn no_panicking_path() {
    for (name, text) in sources() {
        let hits = found(code(&name, &text), &PANICS);
        assert!(hits.is_empty(), "{name}: {hits:?} in production code");
    }
}

/// key events are never formatted with Debug (sctk's KeyEvent Debug prints the text);
/// nothing in the locker is.
#[test]
fn nothing_is_debug_formatted() {
    for (name, text) in sources() {
        let code = code(&name, &text);
        let hits = found(code, &DEBUG_FORMATS);
        assert!(hits.is_empty(), "{name}: {hits:?} in production code");
        let specs = debug_specs(code);
        assert!(specs.is_empty(), "{name}: {specs:?} in production code");
    }
}

/// No signal handler (a signal must never unlock: the default action ends the process, and the
/// session stays locked), no command, no compositor word, no direct unlock request.
#[test]
fn no_signal_handler_no_command_no_compositor_word() {
    for (name, text) in sources() {
        let hits = found(code(&name, &text), &FORBIDDEN);
        assert!(hits.is_empty(), "{name}: {hits:?}");
    }
}

/// What precedes item `head` in `text` back to the previous top-level item's end (a line that is
/// `}` or ends in `;` at column 0): its doc comments and attributes, multi-line ones included.
fn prelude<'a>(text: &'a str, head: &str) -> Option<&'a str> {
    let at = text.find(head)?;
    let before = &text[..at];
    let mut from = 0;
    let mut offset = 0;
    for line in before.split_inclusive('\n') {
        offset += line.len();
        let l = line.trim_end();
        if l == "}" || (l.ends_with(';') && !l.starts_with(char::is_whitespace) && !l.starts_with("//")) {
            from = offset;
        }
    }
    Some(&before[from..])
}

/// Every `impl … Debug for <name>` in `text`, whitespace-insensitive (`fmt::Debug`, `std::fmt::Debug`,
/// split over lines).
fn debug_impls(text: &str, name: &str) -> bool {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.contains(&format!("Debug for {name} ")) || flat.contains(&format!("Debug for {name}{{"))
}

#[test]
fn the_secret_scanners_bite() {
    let derive = "pub enum A {\n    X,\n}\n\n/// Doc.\n#[derive(\n    Debug,\n)]\n#[allow(dead_code)]\npub struct Field {";
    assert!(prelude(derive, "pub struct Field").unwrap().contains("derive"));
    let doc = "pub enum A {\n    X,\n}\n\n/// Its Debug output would print the text.\npub struct Field {";
    assert!(prelude(doc, "pub struct Field").unwrap().contains("Debug"), "doc comments are scanned too");
    let bare = "use x;\n\n/// The field.\npub struct Field {";
    assert_eq!(prelude(bare, "pub struct Field"), Some("\n/// The field.\n"));
    assert!(debug_impls("impl std::fmt::Debug\n    for Field {", "Field"));
    assert!(debug_impls("impl fmt::Debug for Field{", "Field"));
    assert!(!debug_impls("impl Default for Field {", "Field"));
    assert!(!debug_impls("impl Debug for Fields {", "Field"));
}

/// the password's types print nothing. `Secret` has no Debug at all, nor Clone; `Field`
/// carries no derive and no attribute naming Debug, and no file implements Debug for either.
#[test]
fn the_secret_types_cannot_be_printed() {
    let files = sources();
    let file = |n: &str| files.iter().find(|(p, _)| p == n).map(|(_, t)| t.clone()).unwrap_or_else(|| panic!("{n}"));
    // The buffer itself is the common one: its file is scanned as well as the lock's.
    let common =
        |n: &str| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-common/src/secret").join(n)).unwrap();
    let (mod_rs, page_rs) = (common("buffer/mod.rs"), common("buffer/page.rs"));
    let secret = file("password/secret.rs");
    for (name, text) in [
        ("password/secret.rs", &secret),
        ("alpheus-common secret/buffer/mod.rs", &mod_rs),
        ("alpheus-common secret/buffer/page.rs", &page_rs),
    ] {
        assert!(!code(name, text).contains("Debug"), "{name} mentions Debug");
        assert!(!code(name, text).contains("Clone"), "a Secret is never copied: {name}");
    }
    let field = file("password/field.rs");
    let prelude = prelude(code("password/field.rs", &field), "pub struct Field ").expect("pub struct Field");
    assert!(!prelude.contains("derive") && !prelude.contains("Debug"), "Field's attributes: {prelude}");
    for (name, text) in &files {
        for ty in ["Field", "Secret"] {
            assert!(!debug_impls(code(name, text), ty), "{name} implements Debug for {ty}");
        }
    }
}

/// the real libpam is never called in tests. Only pam.rs's production code names the
/// PAM entry points, and no test anywhere builds a `Pam`.
#[test]
fn no_test_calls_pam() {
    for (name, text) in sources() {
        let prod = code(&name, &text);
        let tests = &text[prod.len()..];
        for call in ["pam_start(", "pam_authenticate(", "pam_acct_mgmt(", "pam_end("] {
            assert!(name == "auth/pam.rs" || !prod.contains(call), "{name} calls {call}");
            assert!(!tests.contains(call), "{name}'s tests call {call}");
        }
        assert!(!tests.contains("Pam::for_current_user") && !tests.contains("Pam {"), "{name}'s tests build a Pam");
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for e in std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().is_file()) {
        let text = std::fs::read_to_string(e.path()).unwrap();
        if e.file_name() != "guardrails.rs" {
            assert!(!text.contains("pam::Pam") && !text.contains("Pam::"), "{:?} uses the real PAM", e.file_name());
        }
    }
}

/// The production binary checks the PAM service before `run` locks anything, and the check's
/// result decides the exit: without the file, PAM's `other` service denies every password.
#[test]
fn the_binary_checks_the_pam_service_before_locking() {
    let main = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs")).unwrap();
    let main: String = main.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let check = main
        .find("if let Some(code) = alpheus_lock::auth::pam::preflight(")
        .expect("main.rs lets the check's result decide (`if let Some(code) = …preflight(`)");
    let exit = main[check..].find("exit(code)").map(|i| check + i).expect("the refusal exits with its code");
    let run = main.find("alpheus_lock::run(").expect("main.rs runs the lock");
    assert!(check < exit && exit < run, "the PAM check refuses before the lock runs");
}

/// The lock file must never land on a stdio slot (a child keeps 0–2): `run` opens /dev/null on
/// any closed slot before it claims the lock file.
#[test]
fn stdio_is_filled_before_the_lock_file() {
    let files = sources();
    let lib = files.iter().find(|(p, _)| p == "lib.rs").map(|(_, t)| t.clone()).unwrap();
    let code = code("lib.rs", &lib);
    let fill = code.find("auth::child::stdio_open()").expect("run calls auth::child::stdio_open()");
    let claim = code.find("instance::claim(").expect("run claims the lock file");
    assert!(fill < claim, "stdio_open after the claim");
}

/// The production binary has no fake: it hardens fully, uses the system PAM, reads no environment
/// variable; the fake exists only in tests and behind `fake-auth`.
#[test]
fn the_fake_stays_out_of_alpheus_lock() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let main = std::fs::read_to_string(root.join("src/main.rs")).unwrap();
    assert!(main.contains("Hardening::Full") && main.contains("Pam::for_current_user"), "{main}");
    for word in ["Fake", "fake", "env", "KeepDumpable"] {
        assert!(!main.contains(word), "main.rs mentions {word}");
    }
    let lib = std::fs::read_to_string(root.join("src/lib.rs")).unwrap();
    assert!(lib.contains("#[cfg(any(test, feature = \"fake-auth\"))]\npub mod fake;"), "the fake module is gated");
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("default = []") && manifest.contains("required-features = [\"fake-auth\"]"), "{manifest}");
    for (name, text) in sources() {
        let allowed = ["lib.rs", "process/harden.rs", "bin/alpheus-lock-fake.rs"].contains(&name.as_str());
        assert!(allowed || !code(&name, &text).contains("KeepDumpable"), "{name} weakens the hardening");
    }
}

/// Unit tests never open a Wayland connection: only session/app/mod.rs's production code connects.
#[test]
fn no_unit_test_touches_wayland() {
    for (name, text) in sources() {
        let prod = code(&name, &text);
        assert!(!text[prod.len()..].contains("connect_to_env"), "{name}'s tests connect to Wayland");
        assert!(name == "session/app/mod.rs" || !prod.contains("connect_to_env"), "{name} connects to Wayland");
    }
}

/// `unlock_and_destroy` is sent in exactly one place, after the child's OK. sctk's
/// `SessionLock::unlock()` is that request; the locker calls it once, in `auth_answer`, in the
/// `Verdict::Ok` arm and nowhere else.
#[test]
fn the_only_unlock_follows_the_ok_verdict() {
    let mut calls = Vec::new();
    for (name, text) in sources() {
        let prod = code(&name, &text);
        for (at, _) in prod.match_indices(".unlock()") {
            calls.push((name.clone(), at));
        }
    }
    assert_eq!(calls.len(), 1, "exactly one unlock call: {calls:?}");
    let (name, at) = &calls[0];
    assert_eq!(name, "session/app/mod.rs");
    let text = sources().into_iter().find(|(n, _)| n == "session/app/mod.rs").unwrap().1;
    let prod = code("session/app/mod.rs", &text);
    let body_start = prod.find("fn auth_answer(").expect("fn auth_answer");
    let ok = prod[body_start..].find("Verdict::Ok =>").map(|o| body_start + o).expect("a Verdict::Ok arm in auth_answer");
    assert!(*at > ok, "the unlock comes after Verdict::Ok =>");
    let between = &prod[ok + "Verdict::Ok =>".len()..*at];
    assert!(!between.contains("=>") && between.len() < 300, "nothing but the arm's opening lines before it: {between}");
    // Nothing but a verdict nobody asked for is turned away before the match: the in-flight guard
    // sits between the signature and `match verdict`, and leaves.
    let m = prod[body_start..].find("match verdict").map(|o| body_start + o).expect("match verdict in auth_answer");
    let guard = &prod[body_start..m];
    let g = guard.find("if !self.field.checking()").expect("the in-flight guard before the match");
    assert!(guard[g..].contains("return;"), "the guard leaves: {guard}");
    // The Ok arm ends the lock and returns: no repaint, no timer after it.
    let after = &prod[*at..];
    let arm = &after[..after.find("Verdict::Fail =>").expect("the Fail arm follows")];
    let exit = arm.find("self.exit = Some(EXIT_UNLOCKED);").expect("the Ok arm sets the unlocked exit");
    assert!(arm[exit..].contains("return;"), "the Ok arm returns right after: {arm}");
    // No wildcard arm in auth_answer: every verdict is named, so a new one cannot fall into Ok.
    let end = prod[body_start..].find("\n    }\n").map_or(prod.len(), |e| body_start + e);
    assert!(!prod[body_start..end].contains("_ =>"), "auth_answer matches every verdict by name");
}

/// the typed text leaves sctk's KeyEvent only through `translate`, and `key` wipes it
/// (`forget`) before acting on the key; a KeyEvent is never kept.
#[test]
fn the_key_text_is_read_once_then_wiped() {
    let text = sources().into_iter().find(|(n, _)| n == "session/app/mod.rs").unwrap().1;
    let prod = code("session/app/mod.rs", &text);
    let uses = prod.matches("utf8").count();
    let allowed = prod.matches("event.utf8.as_deref()").count() + prod.matches("= event.utf8 {").count();
    assert_eq!(uses, allowed, "utf8 used another way");
    let forget = &prod[prod.find("fn forget(event: KeyEvent)").expect("fn forget")..];
    assert!(forget[..forget.find("\n}").unwrap_or(forget.len())].contains("wipe_bytes("), "forget wipes the text");
    let key = &prod[prod.find("fn key(&mut self, event: KeyEvent)").expect("fn key")..];
    let (wiped, acted) = (key.find("forget(event);"), key.find("let Some(key) = key"));
    assert!(wiped.is_some() && wiped < acted, "key wipes the event's text before acting on the key");
    assert!(!prod.contains("Option<KeyEvent>") && !prod.contains("Vec<KeyEvent>"), "a KeyEvent is never kept");
}

/// A released keyboard is held by `Retired` and dropped after `dispatch`, never inside it (a
/// crash there locks Mae out): `keyboard_gone` holds it, the loop drains after dispatch. The
/// headless test cannot tell on this sway, which releases late enough either way.
#[test]
fn a_released_keyboard_is_held_not_dropped() {
    let text = sources().into_iter().find(|(n, _)| n == "session/app/mod.rs").unwrap().1;
    let prod = code("session/app/mod.rs", &text);
    let gone = &prod[prod.find("fn keyboard_gone(").expect("fn keyboard_gone")..];
    let gone = &gone[..gone.find("\n    }\n").unwrap_or(gone.len())];
    assert!(gone.contains("self.retired.hold(k)") && !gone.contains("drop("), "keyboard_gone holds the keyboard: {gone}");
    let dispatch = prod.find("event_loop.dispatch(").expect("the dispatch");
    let drain = prod.find("app.retired.drain()").expect("a drain");
    assert!(drain > dispatch, "the drain follows the dispatch");
}

/// The shortened check deadline exists only in test builds and behind `fake-auth`: both of its
/// sites (the method, its one caller) carry the gate, and nothing else reads the fake's variable.
#[test]
fn the_short_deadline_is_a_test_build_only() {
    let gate = "#[cfg(any(test, feature = \"fake-auth\"))]";
    let files = sources();
    let file = |n: &str| files.iter().find(|(p, _)| p == n).map(|(_, t)| t.clone()).unwrap_or_else(|| panic!("{n}"));
    let auth = file("auth/child/children.rs");
    let at = code("auth/child/children.rs", &auth).find("pub fn with_deadline(").expect("with_deadline");
    assert!(code("auth/child/children.rs", &auth)[..at].trim_end().ends_with(gate), "with_deadline is gated");
    let lib = file("lib.rs");
    let lib = code("lib.rs", &lib);
    let call = lib.find(".with_deadline(").expect("run applies it");
    assert!(lib[..call].rfind(gate).is_some_and(|g| call - g < 120), "its caller is gated");
    for (name, text) in &files {
        let calls = code(name, text).matches("with_deadline(").count();
        assert!(calls == 0 || name == "auth/child/children.rs" || name == "lib.rs", "{name} sets a deadline");
        assert!(name == "fake.rs" || !code(name, text).contains("DEADLINE_ENV"), "{name} reads the fake's variable");
    }
    assert!(auth.contains("pub const CHECK_DEADLINE: Duration = Duration::from_secs(30);"), "production stays at 30 s");
}

/// A child that speaks garbage is dropped like a dead one: the watch's callback asks `child_said`,
/// forgets its own token, runs `child_lost` (the spare, or "unavailable") and ends its source. The
/// reply to `feed` is what decides; the order is the EOF path's.
#[test]
fn a_child_speaking_garbage_is_dropped() {
    let text = sources().into_iter().find(|(n, _)| n == "session/app/mod.rs").unwrap().1;
    let prod = code("session/app/mod.rs", &text);
    let said = &prod[prod.find("fn child_said(").expect("fn child_said")..];
    let said = &said[..said.find("\n    }\n").unwrap_or(said.len())];
    assert!(
        said.contains("feed(&mut self.decoder, byte)") && said.trim_end().ends_with("garbage"),
        "child_said returns the garbage flag: {said}"
    );
    let at = prod.find("if app.child_said(").expect("the watch asks child_said");
    let branch = &prod[at..prod[at..].find("Ok(PostAction::Continue)").map_or(prod.len(), |e| at + e)];
    let (token, lost, remove) =
        (branch.find("app.link_token = None;"), branch.find("app.child_lost();"), branch.find("PostAction::Remove"));
    assert!(token.is_some() && token < lost && lost < remove, "token forgotten, child lost, source removed: {branch}");
}

/// True when the content subsurface is given an empty input region before it is built: the
/// request's text is in `cover`, ahead of `Some(Content {`.
fn content_takes_no_pointer(prod: &str) -> bool {
    let Some(built) = prod.find("Some(Content {") else { return false };
    let before = &prod[..built];
    before.contains("Region::new(") && before.rfind("set_input_region(Some(region.wl_region()))").is_some()
}

/// A click on the clock must not move the keyboard focus off the lock surface (sway focuses the
/// surface under the pointer, a subsurface included), and a headless click cannot tell on this sway
/// whether the region was there: so the request itself is pinned.
#[test]
fn the_content_takes_no_pointer() {
    let text = sources().into_iter().find(|(n, _)| n == "session/app/mod.rs").unwrap().1;
    assert!(content_takes_no_pointer(code("session/app/mod.rs", &text)), "the content surface sets an empty input region");
    let bitten = "let (sub, surface) = create_subsurface(); sub.set_desync(); Some(Content { surface })";
    assert!(!content_takes_no_pointer(bitten), "a content surface without the region is caught");
}

/// The `create_buffer(` calls of `prod` whose size may come from the output: each call's size
/// arguments, unless they are the 1x1 pixel's, the content box's, or (alone) the whole-output
/// fallback's `fn paint_whole_output`.
fn buffers_sized_from_the_output(prod: &str) -> Vec<String> {
    let mut bad = Vec::new();
    for (at, _) in prod.match_indices("create_buffer(") {
        let args = prod[at + "create_buffer(".len()..].split(", wl_shm").next().unwrap_or("");
        let head = &prod[..at];
        let fn_name = head.rfind("fn ").map(|f| head[f + 3..].split('(').next().unwrap_or("")).unwrap_or("");
        let ok = args.starts_with("1, 1, ")
            || args.starts_with("want.0 as i32, want.1 as i32")
            || (fn_name == "paint_whole_output" && args.starts_with("pw as i32, ph as i32"));
        if !ok {
            bad.push(format!("{fn_name}: {args}"));
        }
    }
    bad
}

/// The background is one pixel a viewport stretches and the text a box of its own size: a buffer
/// sized from the output (the 2026-10-09 lock's, 3.5 MB at 1280x720) only exists in the no-viewporter
/// fallback.
#[test]
fn no_buffer_is_sized_from_the_output() {
    let text = sources().into_iter().find(|(n, _)| n == "session/app/mod.rs").unwrap().1;
    let prod = code("session/app/mod.rs", &text);
    assert!(prod.contains("create_buffer("), "the scanner finds the buffers");
    let bad = buffers_sized_from_the_output(prod);
    assert!(bad.is_empty(), "a buffer sized from the output: {bad:?}");
    let old = "fn paint_content(&mut self) { pool.create_buffer(pw as i32, ph as i32, pw as i32 * 4, wl_shm::Format::Argb8888) }";
    assert_eq!(buffers_sized_from_the_output(old).len(), 1, "the old whole-output call is caught outside the fallback");
    let moved = "fn paint_whole_output(&mut self) { pool.create_buffer(pw as i32, ph as i32, pw as i32 * 4, wl_shm::Format::Argb8888) }\nfn another(&mut self) { pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888) }";
    assert_eq!(buffers_sized_from_the_output(moved).len(), 1, "only the fallback is allowed its own size");
}

/// What a log line must never interpolate: a path (`.display()`), a secret or what holds one, the
/// user's name or environment. A connector name (`DP-1`) is the one name a line may carry.
const LOG_FORBIDDEN: [&str; 10] =
    [".display()", "password", "secret", "attempt", "utf8", "username", "hostname", "env::var", "to_string_lossy", "as_os_str"];

/// The forbidden tokens that are about a path: refused even outside a formatted string.
const PATH_TOKENS: [&str; 3] = [".display()", "to_string_lossy", "as_os_str"];

/// The argument text of every call of `callee` in `text` (up to its matching parenthesis).
fn call_args<'a>(text: &'a str, callee: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices(callee) {
        let start = at + callee.len();
        let mut depth = 1usize;
        for (i, c) in text[start..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        out.push(&text[start..start + i]);
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The forbidden interpolations of the log-bound text of `text`: the arguments of `log(`,
/// `log::write(` and of `Instance::Failed(` (its message reaches the log from `lib.rs`).
fn log_leaks(text: &str) -> Vec<String> {
    let mut leaks = Vec::new();
    for callee in ["log(", "log::write(", "Instance::Failed(", "Failed("] {
        for arg in call_args(text, callee) {
            // A fixed sentence may name a secret ("the password buffer is not locked"); only a
            // formatted argument can carry one, so a literal without `{` is let through.
            let formatted = arg.contains('{');
            let lower = arg.to_lowercase();
            for t in LOG_FORBIDDEN {
                if lower.contains(t) && (formatted || PATH_TOKENS.contains(&t)) {
                    leaks.push(format!("{callee}{arg}) carries {t}"));
                }
            }
        }
    }
    leaks
}

#[test]
fn the_log_scanner_bites() {
    assert!(!log_leaks("log::write(&format!(\"lock file: {}\", path.display()));").is_empty());
    assert!(!log_leaks("Instance::Failed(format!(\"{}: {e}\", dir.display()))").is_empty());
    assert!(!log_leaks("log(&format!(\"wrong password {password}\"));").is_empty());
    assert!(log_leaks("log(&format!(\"{}: no shm pool: {err}\", s.name));").is_empty());
}

/// No log line carries a path, a secret or the user's name (AGENTS.md: a log line is a fixed word).
#[test]
fn no_log_line_carries_a_path_or_a_secret() {
    for (name, text) in sources() {
        let leaks = log_leaks(code(&name, &text));
        assert!(leaks.is_empty(), "{name}: {leaks:?}");
    }
}

/// The lock compiles no part of the bar: neither its manifest nor its sources name the daemon
/// crate (the grid, the keys and the timers it shares come from `alpheus-surface`).
#[test]
fn the_lock_depends_on_no_daemon() {
    let manifest = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    assert!(!manifest.contains("alpheus-daemon"), "Cargo.toml names alpheus-daemon");
    assert!(manifest.contains("alpheus-surface"), "Cargo.toml no longer names alpheus-surface: the guard reads the wrong file");
    for (name, text) in sources() {
        assert!(!text.contains("alpheus_daemon") && !text.contains("alpheus-daemon"), "{name} names the daemon crate");
    }
}
