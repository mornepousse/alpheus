//! The polkit agent's guardrails, read from the sources of its three crates (`alpheus-polkit`, the
//! resident, `alpheus-polkit-prompt`, the card, and `alpheus-card`, its modules): a log line is a
//! fixed word, the password stays in its one buffer, the request never goes on a command line, and
//! the resident signals nothing but its own prompt. Separate from `guardrails.rs`, which sits at its ceiling; the scanners are the
//! same (`support/code.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::production_code_without_comments;
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// A crate's production files (tests gone, comments gone) with their path under `src/`.
fn crate_code(krate: &str, floor: usize) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src");
    let files = files_under(&dir);
    assert!(files.len() >= floor, "{krate}: {} files", files.len());
    files
        .into_iter()
        .filter(|(p, _)| !files::is_test_file(p))
        .map(|(p, t)| (p.strip_prefix(&dir).unwrap().display().to_string(), production_code_without_comments(&t)))
        .collect()
}

/// The three crates, each file named with its crate; the floor is each crate's file count today
/// (tests included), so one crate losing its sight is not covered by another.
fn polkit_files() -> Vec<(String, String)> {
    [("alpheus-polkit", 11), ("alpheus-polkit-prompt", 13), ("alpheus-card", 16)]
        .into_iter()
        .flat_map(|(k, floor)| crate_code(k, floor).into_iter().map(move |(f, t)| (format!("{k}/{f}"), t)))
        .chain(common_files())
        .collect()
}

/// The files of `alpheus-common` these guards read: the password buffer and the hardening every card shares.
fn common_files() -> Vec<(String, String)> {
    ["secret/buffer/mod.rs", "secret/buffer/page.rs", "process/harden.rs"]
        .into_iter()
        .map(|n| {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-common/src").join(n);
            let text = std::fs::read_to_string(path).unwrap_or_else(|_| panic!("alpheus-common {n}"));
            (format!("alpheus-common/{n}"), production_code_without_comments(&text))
        })
        .collect()
}

fn file<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    &files.iter().find(|(f, _)| f == name).unwrap_or_else(|| panic!("{name} missing")).1
}

/// The text between the parentheses of each call of `name(` in `code`, balanced; a call is not the
/// tail of a longer identifier (`blog(`) nor a definition (`fn log(`).
fn calls<'a>(code: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("{name}(");
    let mut out = Vec::new();
    for (at, _) in code.match_indices(&open) {
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') || code[..at].trim_end().ends_with("fn") {
            continue;
        }
        let start = at + open.len();
        let mut depth = 1u32;
        for (i, c) in code[start..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        out.push(&code[start..start + i]);
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The brace-matched body of the first `fn name(` in `code` (comment-free).
fn body<'a>(code: &'a str, signature: &str) -> &'a str {
    let at = code.find(signature).unwrap_or_else(|| panic!("{signature} not found"));
    let open = at + code[at..].find('{').expect("a function has a body");
    let mut depth = 0u32;
    for (i, c) in code[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &code[open..open + i + 1];
                }
            }
            _ => {}
        }
    }
    panic!("{signature}: body never closes");
}

/// A log call's argument is one plain string literal: no `{` (a format hole), no concatenation, no
/// variable.
fn is_fixed_word(arg: &str) -> bool {
    let a = arg.trim();
    a.len() >= 2 && a.starts_with('"') && a.ends_with('"') && !a[1..a.len() - 1].contains(['"', '{', '}', '\\'])
}

#[test]
fn the_polkit_agent_logs_fixed_words_only() {
    let files = polkit_files();
    // Per crate, so one crate losing its sight is not covered by the other: 17 and 14 today.
    let (mut resident, mut card) = (0, 0);
    for (name, code) in files.iter().filter(|(f, _)| !f.ends_with("/log.rs") && !f.ends_with("/log/mod.rs")) {
        for arg in calls(code, "log") {
            assert!(is_fixed_word(arg), "{name}: a log line that is not a fixed word: log({arg})");
            if name.starts_with("alpheus-polkit/") {
                resident += 1;
            } else {
                card += 1;
            }
        }
        // Nothing else reaches stdout or stderr but `log` and log.rs's panic hook (left out of this
        // loop, pinned by `the_polkit_panic_hook_is_installed_first_and_prints_no_message`).
        for print in ["println!", "eprintln!", "print!", "eprint!", "dbg!", "write!(std::io::stderr", "writeln!(std::io::stderr"] {
            assert!(!code.contains(print), "{name}: {print}");
        }
    }
    assert!(resident >= 15, "{resident} resident log calls found: the scan lost its sight");
    assert!(card >= 12, "{card} card log calls found: the scan lost its sight");
    // `log` itself takes a `&'static str`, so a formatted line could not reach it either.
    for k in ["alpheus-polkit/log.rs", "alpheus-polkit-prompt/log.rs", "alpheus-card/log.rs"] {
        assert!(file(&files, k).contains("pub fn log(word: &'static str)"), "{k}");
    }
}

#[test]
fn the_fixed_word_check_bites_on_a_formatted_line() {
    assert!(is_fixed_word("\"prompt failed\""));
    for bad in ["&format!(\"{cookie}\")", "\"cookie {cookie}\"", "word", "\"a\" + b", "\"a\", b"] {
        assert!(!is_fixed_word(bad), "{bad}");
    }
    assert_eq!(calls("a(); log(\"x\"); blog(1); fn log(w: &str) {}", "log"), ["\"x\""]);
}

/// The attribute lines right above `item` in `code`.
fn attributes_above<'a>(code: &'a str, item: &str) -> Vec<&'a str> {
    let at = code.find(item).unwrap_or_else(|| panic!("{item} not found"));
    let mut attrs: Vec<&str> = code[..at].lines().rev().skip(1).take_while(|l| l.trim_start().starts_with("#[")).collect();
    // The item's own line may carry the attribute before it.
    attrs.extend(code[..at].lines().next_back().filter(|l| l.contains("#[")));
    attrs
}

#[test]
fn the_polkit_password_stays_in_its_buffer() {
    let files = polkit_files();
    let secret = file(&files, "alpheus-common/secret/buffer/mod.rs");
    for attr in attributes_above(secret, "pub struct Secret") {
        assert!(!attr.contains("Debug") && !attr.contains("Clone") && !attr.contains("Copy"), "Secret derives: {attr}");
    }
    // Secret and its private page are the secret's only structs: no derive of those traits anywhere
    // in the file.
    let page = file(&files, "alpheus-common/secret/buffer/page.rs");
    assert_eq!(secret.matches("struct ").count(), 1);
    assert_eq!(page.matches("struct ").count(), 1);
    assert!(page.contains("struct Page {"), "the buffer's page is the other struct");
    for line in secret.lines().chain(page.lines()).filter(|l| l.contains("derive(")) {
        assert!(!line.contains("Debug") && !line.contains("Clone") && !line.contains("Copy"), "{line}");
    }
    for (name, code) in &files {
        for line in code.lines().filter(|l| l.contains("for Secret")) {
            assert!(!line.contains("Clone") && !line.contains("Debug") && !line.contains("Display"), "{name}: {line}");
        }
    }
    // The only `unsafe` of the buffer: the volatile wipe and the lock, each a block of its own.
    assert!(!secret.contains("unsafe fn") && !secret.contains("unsafe impl"), "an unsafe item in secret.rs");
    let mut seen = [false; 3];
    for (at, _) in secret.match_indices("unsafe") {
        let block = body(&secret[at..], "unsafe").trim_start_matches('{').trim_start();
        let which = ["std::ptr::write_volatile(", "libc::mlock(", "libc::munlock("].iter().position(|c| block.starts_with(c));
        let which = which.unwrap_or_else(|| panic!("an unsafe block that is not the wipe or the lock: {block}"));
        seen[which] = true;
        assert_eq!(block.matches('(').count() - block.matches("cast(").count() - block.matches("as_ptr(").count(), 1, "{block}");
    }
    assert!(seen.iter().all(|s| *s), "write_volatile, mlock and munlock must all be there: {seen:?}");
    // The page's own unsafe: the page size, the allocation, its two slices and its release, each a
    // block of its own, and no unsafe item.
    assert!(!page.contains("unsafe fn") && !page.contains("unsafe impl"), "an unsafe item in the page");
    let calls = ["libc::sysconf(", "alloc_zeroed(", "std::slice::from_raw_parts(", "std::slice::from_raw_parts_mut(", "dealloc("];
    assert_eq!(page.matches("unsafe").count(), calls.len(), "the page's unsafe blocks");
    for call in calls {
        assert!(
            page.match_indices("unsafe").any(|(at, _)| body(&page[at..], "unsafe").trim_start_matches('{').trim_start().starts_with(call)),
            "{call}"
        );
    }
    // The secret is never turned into a string or formatted: not a line that names it and does so.
    for (name, code) in &files {
        let code = if name == "alpheus-card/input/field/mod.rs" {
            // `view` borrows the bytes for the echo-on field, the one place the text is read as UTF-8.
            let view = body(code, "fn view(");
            code.replacen(view, "", 1)
        } else {
            code.clone()
        };
        for line in code.lines().filter(|l| l.to_ascii_lowercase().contains("secret")) {
            for form in ["format!", "String::from", "to_string(", "to_owned(", "from_utf8(", "println!", "{:?}", "dbg!"] {
                assert!(!line.contains(form), "{name}: {form} on a line naming the secret: {line}");
            }
        }
    }
}

#[test]
fn the_polkit_request_never_goes_on_a_command_line() {
    let files = polkit_files();
    // The resident starts one process, the prompt, with no argument: the request is on its stdin.
    let prompt = file(&files, "alpheus-polkit/process/prompt/mod.rs");
    assert_eq!(prompt.matches("Command::new(").count(), 1);
    for (name, code) in files.iter().filter(|(f, _)| f.starts_with("alpheus-polkit/")) {
        assert!(!code.contains(".arg(") && !code.contains(".args(") && !code.contains(".env("), "{name} passes the prompt something");
        if name != "alpheus-polkit/process/prompt/mod.rs" {
            assert!(!code.contains("Command::new("), "{name} starts a process");
        }
    }
    // The card starts one process, the setuid helper, whose argv[1] is the user (polkit's own
    // protocol); the cookie goes on its stdin.
    let card: Vec<_> = files.iter().filter(|(f, _)| f.starts_with("alpheus-polkit-prompt/") || f.starts_with("alpheus-card/")).collect();
    let args: Vec<&str> = card.iter().filter(|(_, c)| c.contains(".arg(") || c.contains(".args(")).map(|(f, _)| f.as_str()).collect();
    assert_eq!(args, ["alpheus-polkit-prompt/helper/session.rs"]);
    let helper = file(&files, "alpheus-polkit-prompt/helper/session.rs");
    let spawn = body(helper, "pub fn spawn_setuid(");
    assert_eq!(helper.matches(".arg(").count(), 1, "one argument in the card");
    assert!(spawn.contains(".arg(user)") && !spawn.contains(".args("), "{spawn}");
    assert_eq!(helper.matches("Command::new(").count(), 1);
    assert!(
        card.iter().all(|(f, c)| f == "alpheus-polkit-prompt/helper/session.rs" || !c.contains("Command::new(")),
        "another process in the card"
    );
}

#[test]
fn the_polkit_agent_kills_only_its_prompt() {
    let files = polkit_files();
    // No other way to signal, in either crate.
    for (name, code) in &files {
        for other in ["pidfd_send_signal", "sigqueue", "raise(", "killpg"] {
            assert!(!code.contains(other), "{name}: {other}");
        }
    }
    // The card signals nothing (a setuid helper runs as root: closing its pipes ends it).
    for (name, code) in files.iter().filter(|(f, _)| f.starts_with("alpheus-polkit-prompt/") || f.starts_with("alpheus-card/")) {
        assert!(!code.contains("kill"), "{name} signals something");
    }
    // The resident has two signal sites, both in prompt/mod.rs and both on the pid a `Prompt` started:
    // `stop` (SIGTERM, on `self.pid`) and `end` (SIGKILL), which only `start`'s error path (the pid
    // it just spawned) and `Drop` (`self.pid`) call.
    for (name, code) in files.iter().filter(|(f, _)| f.starts_with("alpheus-polkit/") && f != "alpheus-polkit/process/prompt/mod.rs") {
        assert!(!code.contains("kill"), "{name} signals something");
    }
    let prompt = file(&files, "alpheus-polkit/process/prompt/mod.rs");
    assert_eq!(prompt.matches("kill").count(), 2, "{prompt}");
    assert_eq!(calls(prompt, "libc::kill"), ["self.pid, libc::SIGTERM", "pid, libc::SIGKILL"]);
    assert!(body(prompt, "pub fn stop(").contains("libc::kill(self.pid, libc::SIGTERM)"));
    assert!(body(prompt, "fn end(").contains("libc::kill(pid, libc::SIGKILL)"));
    let ends = calls(prompt, "end");
    assert_eq!(ends, ["pid", "self.pid"], "`end` is called on the pid of the child it started, nothing else");
    assert!(body(prompt, "impl Drop for Prompt").contains("end(self.pid)"));
    let start = body(prompt, "pub fn start(");
    assert!(start.contains("let pid = i32::try_from(child.id())") && start.contains("end(pid)"), "{start}");
}

/// The panic hook: a polkit binary's panic would print its payload (a request's text, a PAM line, a
/// user name) to the journal. The first statement of each `main` installs the hook of its crate's
/// log.rs, whose body prints the thread and the place and never the message. The prompt's log.rs
/// hands it to `alpheus_card::log`, the hook every card program shares, which is checked the same.
#[test]
fn the_polkit_panic_hook_is_installed_first_and_prints_no_message() {
    let files = polkit_files();
    for (krate, path) in [("alpheus_polkit", "alpheus-polkit"), ("alpheus_polkit_prompt", "alpheus-polkit-prompt")] {
        let main = body(file(&files, &format!("{path}/main.rs")), "fn main(");
        let first = main.lines().map(str::trim).find(|l| !l.is_empty() && l != &"{");
        assert_eq!(first, Some(format!("{krate}::log::install_panic_hook();").as_str()), "{main}");
        let mut hook = body(file(&files, &format!("{path}/log.rs")), "pub fn install_panic_hook(");
        if path == "alpheus-polkit-prompt" {
            assert!(hook.contains("alpheus_card::log::install_panic_hook();"), "{hook}");
            assert!(!hook.contains("set_hook("), "the prompt's hook is the card's: {hook}");
            hook = body(file(&files, "alpheus-card/log.rs"), "pub fn install_panic_hook(");
        }
        assert!(hook.contains("set_hook("), "{hook}");
        for leak in ["payload", "info.to_string", "{info}", "{info:", "message()", "downcast_ref"] {
            assert!(!hook.contains(leak), "{path}: the hook must never print the panic's message ({leak}): {hook}");
        }
    }
}

/// The prompt, like the pinentry and the keyring prompt: the silent panic hook, then the hardening
/// (no core dump, no ptrace or `/proc` reading by the user's other processes), before it reads the
/// request from stdin.
#[test]
fn the_polkit_prompt_hardens_itself_before_reading() {
    let files = polkit_files();
    let main = body(file(&files, "alpheus-polkit-prompt/main.rs"), "fn main(");
    let at = |needle: &str| main.find(needle).unwrap_or_else(|| panic!("{needle} missing: {main}"));
    let harden = at("alpheus_card::harden::harden();");
    assert!(at("alpheus_polkit_prompt::log::install_panic_hook();") < harden, "{main}");
    assert!(harden < at("read_request("), "{main}");
    // The card's `harden` is the common `apply(Full)`, which sets both limits.
    let limits = body(file(&files, "alpheus-card/harden.rs"), "pub fn harden(");
    assert!(limits.contains("apply(Hardening::Full)"), "{limits}");
    let apply = body(file(&files, "alpheus-common/process/harden.rs"), "pub fn apply(");
    assert!(apply.contains("libc::PR_SET_DUMPABLE, zero") && apply.contains("libc::RLIMIT_CORE"), "{apply}");
}

/// `set_var` is sound only while no other thread runs: the card library never calls it (a driver
/// may connect late, beside a turn's waiter), the prompt's `main` does, before anything starts.
#[test]
fn the_card_sets_its_environment_in_main_only() {
    let files = polkit_files();
    for (name, code) in files.iter().filter(|(f, _)| f.starts_with("alpheus-card/")) {
        assert!(!code.contains("set_var("), "{name} sets the environment");
    }
    let main = body(file(&files, "alpheus-polkit-prompt/main.rs"), "fn main(");
    let set = main.find("set_var(\"RAYON_NUM_THREADS\", \"1\")").expect("main sets cosmic-text's thread count");
    assert!(set < main.find("run(").expect("main runs the card"), "{main}");
}
