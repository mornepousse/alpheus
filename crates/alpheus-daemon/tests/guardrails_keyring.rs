//! The guardrails of the keyring prompt and the pinentry, read from the sources of
//! `alpheus-pinentry`, `alpheus-card` and `alpheus-keyring-prompt`: a log line is a fixed word, the PIN goes
//! to gpg-agent from a locked buffer and never through a string, no cached-password status is ever
//! sent, and the program hardens itself before it reads a line. The scanners are the ones of
//! `guardrails_polkit.rs` (`support/code.rs`).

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
/// (tests included), so one crate losing its sight is not covered by the others.
fn keyring_files() -> Vec<(String, String)> {
    [("alpheus-pinentry", 9), ("alpheus-card", 18), ("alpheus-keyring-prompt", 13)]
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

/// The keyring prompt's files, and one more entry, `card/`: every file of its `card/` folder as one text. The card and
/// its program were one file, and `no_secret_in_a_string` counts the reads of the field over all of it.
fn with_the_card_whole(mut files: Vec<(String, String)>) -> Vec<(String, String)> {
    let card: Vec<&str> = files.iter().filter(|(f, _)| f.starts_with("card/")).map(|(_, t)| t.as_str()).collect();
    assert!(card.len() >= 8, "{} files under card/: the scan lost its sight", card.len());
    let card = card.concat();
    files.push(("card/".to_string(), card));
    files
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

/// The brace-matched body of the first `signature` in `code` (comment-free).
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
fn logs_are_fixed_words() {
    let files = keyring_files();
    let (mut pinentry, mut card, mut keyring) = (0, 0, 0);
    for (name, code) in files.iter().filter(|(f, _)| !f.ends_with("/log.rs") && !f.ends_with("/log/mod.rs")) {
        for arg in calls(code, "log") {
            assert!(is_fixed_word(arg), "{name}: a log line that is not a fixed word: log({arg})");
            if name.starts_with("alpheus-pinentry/") {
                pinentry += 1;
            } else if name.starts_with("alpheus-keyring-prompt/") {
                keyring += 1;
            } else {
                card += 1;
            }
        }
        // stdout is gpg-agent's channel and stderr the journal: nothing else reaches either.
        for print in ["println!", "eprintln!", "print!", "eprint!", "dbg!", "std::io::stderr"] {
            assert!(!code.contains(print), "{name}: {print}");
        }
    }
    // Per crate, so one losing its sight is not covered by the others: 7, 13 and 11 today.
    assert!(pinentry >= 7, "{pinentry} pinentry log calls found: the scan lost its sight");
    assert!(card >= 13, "{card} card log calls found: the scan lost its sight");
    assert!(keyring >= 11, "{keyring} keyring prompt log calls found: the scan lost its sight");
    for k in ["alpheus-pinentry/log.rs", "alpheus-card/log.rs", "alpheus-keyring-prompt/log.rs"] {
        assert!(file(&files, k).contains("pub fn log(word: &'static str)"), "{k}");
    }
}

#[test]
fn the_fixed_word_check_bites_on_a_formatted_line() {
    assert!(is_fixed_word("\"no deadline\""));
    for bad in ["&format!(\"{desc}\")", "\"desc {desc}\"", "word", "\"a\", b"] {
        assert!(!is_fixed_word(bad), "{bad}");
    }
}

/// What a function that touches the PIN must never hold: a growable or formatted copy.
const STRING_FORMS: [&str; 8] = ["String", "format!", "to_string(", "to_owned(", "from_utf8", "Vec", "write!", "writeln!"];

#[test]
fn pin_never_in_a_string() {
    let files = keyring_files();
    let app = file(&files, "alpheus-pinentry/card/pinentry/mod.rs");
    let assuan = file(&files, "alpheus-pinentry/protocol/assuan.rs");
    // The D line is built in a Secret by the escape, and written from it as bytes.
    let data_line = body(app, "pub fn data_line(");
    assert!(data_line.contains("Secret::new()") && data_line.contains("escape_into(answer, &mut line)"), "{data_line}");
    let send_pin = body(app, "fn send_pin(");
    assert!(send_pin.contains("data_line(field.secret())") && send_pin.contains("write_all(line.bytes())"), "{send_pin}");
    let escape = body(assuan, "pub fn escape_into(");
    for (name, code) in [("data_line", data_line), ("send_pin", send_pin), ("escape_into", escape)] {
        for form in STRING_FORMS {
            assert!(!code.contains(form), "{name} holds the PIN in a {form}: {code}");
        }
    }
    // The answer is read from the field in those two places only.
    assert_eq!(app.matches("field.secret()").count(), 2, "{app}");
}

#[test]
fn the_string_check_bites() {
    let leaky = "fn send_pin(&mut self, field: &Field) { let pin = String::from_utf8(field.secret().to_vec()); }";
    assert!(STRING_FORMS.iter().any(|f| body(leaky, "fn send_pin(").contains(f)));
}

#[test]
fn no_cache_status() {
    for (name, code) in keyring_files() {
        assert!(!code.contains("PASSWORD_FROM_CACHE"), "{name} sends a cached-password status");
    }
}

/// The program installs the silent panic hook, then hardens itself, then sets cosmic-text's thread
/// count, all before it reads a line or starts anything.
#[test]
fn the_pinentry_hardens_itself_before_reading() {
    let files = keyring_files();
    let main = body(file(&files, "alpheus-pinentry/main.rs"), "fn main(");
    let statements: Vec<&str> = main.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "{" && *l != "}").collect();
    assert_eq!(statements.first().copied(), Some("alpheus_pinentry::log::install_panic_hook();"), "{main}");
    let at = |needle: &str| main.find(needle).unwrap_or_else(|| panic!("{needle} missing: {main}"));
    let run = at("app::run()");
    assert!(at("alpheus_card::harden::harden();") < run);
    assert!(at("set_var(\"RAYON_NUM_THREADS\", \"1\")") < run);
    let hook = body(file(&files, "alpheus-pinentry/log.rs"), "pub fn install_panic_hook(");
    assert!(hook.contains("alpheus_card::log::install_panic_hook();") && !hook.contains("set_hook("), "{hook}");
    // harden sets both limits.
    // The card's `harden` is the common `apply(Full)`, which sets both limits.
    let harden = body(file(&files, "alpheus-card/harden.rs"), "pub fn harden(");
    assert!(harden.contains("apply(Hardening::Full)"), "{harden}");
    let apply = body(file(&files, "alpheus-common/process/harden.rs"), "pub fn apply(");
    assert!(apply.contains("libc::PR_SET_DUMPABLE, zero") && apply.contains("libc::RLIMIT_CORE"), "{apply}");
}

/// The keyring prompt, like the pinentry: the silent panic hook, then the hardening, then
/// cosmic-text's thread count, all before it connects to the bus or starts anything.
#[test]
fn the_keyring_prompt_hardens_itself_before_serving() {
    let files = crate_code("alpheus-keyring-prompt", 13);
    let main = body(file(&files, "main.rs"), "fn main(");
    let statements: Vec<&str> = main.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "{" && *l != "}").collect();
    assert_eq!(statements.first().copied(), Some("alpheus_keyring_prompt::log::install_panic_hook();"), "{main}");
    let at = |needle: &str| main.find(needle).unwrap_or_else(|| panic!("{needle} missing: {main}"));
    let run = at("app::run()");
    assert!(at("alpheus_card::harden::harden();") < run);
    assert!(at("set_var(\"RAYON_NUM_THREADS\", \"1\")") < run);
    let hook = body(file(&files, "log.rs"), "pub fn install_panic_hook(");
    assert!(hook.contains("alpheus_card::log::install_panic_hook();") && !hook.contains("set_hook("), "{hook}");
}

/// The lines of `code` that name the typed password or a key (`secret`, `padded`, `plain`).
fn secret_lines(code: &str) -> Vec<&str> {
    code.lines().filter(|l| ["secret", "padded", "plain"].iter().any(|w| l.contains(w))).collect()
}

/// The typed bytes and the keys never pass through a `String`: the field lends its bytes once, three
/// functions hand the slice on, and `Exchange::send` encrypts it in a wiped buffer, so that the one
/// `format!` there carries the base64 of the ciphertext only.
#[test]
fn no_secret_in_a_string() {
    let files = with_the_card_whole(crate_code("alpheus-keyring-prompt", 13));
    let app = file(&files, "card/");
    let exchange = file(&files, "wire/exchange/mod.rs");
    let prompter = file(&files, "prompt/prompter.rs");
    // The field lends its bytes in one place.
    assert_eq!(app.matches("field.secret()").count(), 1, "{app}");
    assert!(app.contains("self.answer(In::Answered(answer), Some(field.secret()))"), "{app}");
    for (name, code, signature) in [
        ("Keyring::answer", app, "pub fn answer("),
        ("Prompter::step", prompter, "pub fn step("),
        ("Prompter::answered", prompter, "fn answered("),
        ("Exchange::send", exchange, "pub fn send("),
        ("Exchange::shared_secret", exchange, "fn shared_secret("),
        ("Exchange::modpow", exchange, "fn modpow("),
    ] {
        // `send`'s reply is checked on its own below.
        for line in secret_lines(body(code, signature)).into_iter().filter(|l| !(name == "Exchange::send" && l.contains("format!("))) {
            for form in STRING_FORMS.into_iter().chain(["to_vec(", "clone(", "{:?}", "dbg!"]) {
                assert!(!line.contains(form), "{name} passes a secret through {form}: {line}");
            }
        }
    }
    // The one format! of `send` is the reply: its arguments are the public key, the ciphertext and
    // the IV, never the plain bytes.
    let send = body(exchange, "pub fn send(");
    assert_eq!(send.matches("format!(").count(), 1, "{send}");
    let args = calls(send, "format!").pop().expect("format call");
    let args = &args[args.rfind('"').unwrap() + 1..];
    assert!(args.contains("b64(&padded.0[..n])") && !args.contains("secret"), "{args}");
    // Plain text is read as UTF-8 only where the client side decrypts into a `Secret`.
    for (name, code) in &files {
        assert_eq!(code.contains("from_utf8"), name == "wire/exchange/mod.rs", "{name}");
    }
    assert!(body(exchange, "pub fn open(").contains("out.push(c)"));
}

#[test]
fn the_secret_check_bites() {
    let leaky = "pub fn send(&self, secret: &[u8]) { let s = String::from_utf8(secret.to_vec()); }";
    assert!(secret_lines(body(leaky, "pub fn send(")).iter().any(|l| STRING_FORMS.iter().any(|f| l.contains(f))));
}

/// The `[dependencies]` table of a crate's manifest, comments and blank lines gone.
fn dependencies(krate: &str) -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("Cargo.toml");
    let text = std::fs::read_to_string(manifest).unwrap();
    let table = text.split("\n[").find_map(|t| t.strip_prefix("dependencies]")).unwrap_or_else(|| panic!("{krate}: no [dependencies]"));
    let table = table.split("\n[").next().unwrap();
    table
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(']'))
        .filter_map(|l| l.split(['=', '.']).next())
        .map(|n| n.trim().to_owned())
        .collect()
}

/// The crypto lives in the keyring prompt alone: the card, the polkit prompt and the pinentry, which
/// handle a typed secret too, link none of it.
#[test]
fn crypto_stays_in_the_keyring_prompt() {
    let keyring = dependencies("alpheus-keyring-prompt");
    let crypto: Vec<&str> = ["crypto-bigint", "sha2", "aes", "zeroize"].into_iter().filter(|c| keyring.iter().any(|d| d == c)).collect();
    assert!(crypto.len() >= 3, "the keyring prompt's manifest names {crypto:?}: the scan lost its sight");
    for krate in ["alpheus-card", "alpheus-polkit-prompt", "alpheus-pinentry"] {
        let deps = dependencies(krate);
        assert!(deps.len() >= 3, "{krate}: {deps:?}");
        for c in ["crypto-bigint", "sha2", "aes", "zeroize", "rand", "getrandom", "hkdf"] {
            assert!(!deps.iter().any(|d| d == c), "{krate} depends on {c}");
        }
    }
}
