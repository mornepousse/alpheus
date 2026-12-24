//! The three coverage tripwires (harness §2): the socket's verbs, the bar's modules and the log
//! words, each read from the source and matched both ways against its classification.

use std::collections::{BTreeMap, BTreeSet};

use crate::source::{self, Masked, arch, find_word, members, read, root};

/// The variants of the `enum` named `head` (`"enum Request"`), from a masked `code` view: the
/// identifier that starts each top-level item of its body.
pub fn enum_variants(code: &str, head: &str) -> Option<Vec<String>> {
    let at = code.find(head)?;
    let open = at + code[at..].find('{')?;
    let close = source::closing_brace(code, open)?;
    let mut out = Vec::new();
    let (mut depth, mut expect) = (0i32, true);
    let body = &code[open + 1..close];
    for (k, c) in body.char_indices() {
        match c {
            '(' | '{' | '[' | '<' => depth += 1,
            ')' | '}' | ']' | '>' => depth -= 1,
            ',' if depth == 0 => expect = true,
            c if expect && depth == 0 && (c.is_alphabetic() || c == '_') && !body[..k].ends_with('#') => {
                out.push(body[k..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect());
                expect = false;
            }
            _ => {}
        }
    }
    Some(out)
}

/// Every production file of the workspace members, masked, keyed by its path from the root.
pub fn production_files() -> BTreeMap<String, Masked> {
    let root = root();
    let mut out = BTreeMap::new();
    for (_, dir) in members(&root) {
        for p in source::rust_files(&dir.join("src")) {
            let rel = p.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
            if !source::is_test_file(&rel) {
                out.insert(rel, source::production(&read(&p)));
            }
        }
    }
    out
}

/// The one production file whose code holds `head`; two or none is a failure.
fn the_file_with<'a>(files: &'a BTreeMap<String, Masked>, head: &str) -> (&'a String, &'a Masked) {
    let found: Vec<_> = files.iter().filter(|(_, m)| m.code.contains(head)).collect();
    assert_eq!(
        found.len(),
        1,
        "`{head}` must be defined in exactly one production file: {:?}",
        found.iter().map(|f| f.0).collect::<Vec<_>>()
    );
    found[0]
}

/// A classification row: what pins one verb or one module.
#[derive(Debug, PartialEq)]
pub enum Row {
    Golden(String),
    Rendered(String),
    Faked(String),
    Skip(String),
}

pub fn parse_row(value: &str) -> Result<Row, String> {
    let (kind, arg) = value.split_once(':').ok_or_else(|| format!("no kind in `{value}`"))?;
    let arg = arg.trim().to_string();
    if arg.is_empty() {
        return Err(format!("`{value}` names nothing"));
    }
    match kind.trim() {
        "golden" => Ok(Row::Golden(arg)),
        "rendered" => Ok(Row::Rendered(arg)),
        "faked" => Ok(Row::Faked(arg)),
        "skip" => Ok(Row::Skip(arg)),
        other => Err(format!("unknown kind `{other}`")),
    }
}

/// The rows of one table of `classify.toml`.
fn classification(table: &str) -> BTreeMap<String, String> {
    let file: toml::Table = read(&arch().join("classify.toml")).parse().expect("classify.toml");
    let rows = file[table].as_table().unwrap_or_else(|| panic!("[{table}]"));
    rows.iter().map(|(k, v)| (k.clone(), v.as_str().expect("a row is a string").to_string())).collect()
}

/// Both directions of `derived == classified`: one message per name on one side only.
pub fn mismatches(derived: &BTreeSet<String>, classified: &BTreeSet<String>, what: &str) -> Vec<String> {
    let unclassified = derived.difference(classified).map(|n| format!("{what} `{n}` has no row"));
    let stale = classified.difference(derived).map(|n| format!("row `{n}` names no {what}"));
    unclassified.chain(stale).collect()
}

/// A row that does not hold: a kind the table refuses, a golden or snapshot file that is not
/// there, a fake that names no test.
fn row_faults(name: &str, value: &str, allowed: &[&str], tests: &BTreeSet<String>) -> Option<String> {
    let row = match parse_row(value) {
        Ok(r) => r,
        Err(e) => return Some(format!("{name}: {e}")),
    };
    let kind = value.split(':').next().unwrap_or("").trim();
    if !allowed.contains(&kind) {
        return Some(format!("{name}: `{kind}` is not allowed here"));
    }
    match row {
        Row::Golden(f) if !arch().join("golden").join(&f).is_file() => Some(format!("{name}: golden/{f} is missing")),
        Row::Rendered(f) if !root().join(&f).is_file() => Some(format!("{name}: {f} is missing")),
        Row::Faked(t) if !tests.contains(&t) => Some(format!("{name}: no #[test] fn {t}")),
        _ => None,
    }
}

/// How many `skip` rows each table of `classify.toml` may hold: as many as B0 had. Raised only in
/// a judge commit.
pub fn skip_cap(table: &str) -> usize {
    match table {
        "modules" => 2,
        _ => 0,
    }
}

/// A table with more `skip` rows than the cap.
pub fn skip_fault(table: &str, skipped: usize, cap: usize) -> Option<String> {
    (skipped > cap).then(|| format!("{table}: {skipped} skip rows, the cap is {cap}"))
}

fn check(derived: &BTreeSet<String>, table: &str, allowed: &[&str], what: &str) {
    let rows = classification(table);
    let classified: BTreeSet<String> = rows.keys().cloned().collect();
    let mut faults = mismatches(derived, &classified, what);
    let tests = crate::rules::test_index().into_keys().collect();
    faults.extend(rows.iter().filter_map(|(n, v)| row_faults(n, v, allowed, &tests)));
    let skipped = rows.values().filter(|v| v.starts_with("skip")).count();
    println!("{table}: {} classified, {skipped} skipped", rows.len());
    faults.extend(skip_fault(table, skipped, skip_cap(table)));
    assert_eq!(faults, Vec::<String>::new());
}

/// The variants of `alpheus_common::launcher_ipc::request::Request` (other crates have their own `Request`).
pub fn requests() -> BTreeSet<String> {
    let mut files = production_files();
    files.retain(|path, _| path.starts_with("crates/alpheus-common/"));
    let (_, m) = the_file_with(&files, "pub enum Request {");
    enum_variants(&m.code, "pub enum Request {").unwrap().into_iter().collect()
}

#[test]
fn every_request_is_classified() {
    let derived = requests();
    assert!(derived.len() >= 36, "the scan lost the enum: {derived:?}");
    check(&derived, "requests", &["golden", "skip"], "Request variant");
}

/// The bar's modules: the names of the `MODULES` rows, which must be the `ModuleId` variants.
pub fn modules() -> BTreeSet<String> {
    let files = production_files();
    let (_, ids) = the_file_with(&files, "pub enum ModuleId {");
    let ids: BTreeSet<String> = enum_variants(&ids.code, "pub enum ModuleId {").unwrap().iter().map(|v| v.to_lowercase()).collect();
    let (_, table) = the_file_with(&files, "static MODULES:");
    let rows = module_rows(&table.text);
    assert_eq!(rows.keys().cloned().collect::<BTreeSet<_>>(), ids, "a MODULES row per ModuleId");
    rows.into_values().collect()
}

/// `row(ModuleId::X, "name", ...)` rows: variant (lowercased) to name.
pub fn module_rows(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for piece in text.split("row(ModuleId::").skip(1) {
        let id: String = piece.chars().take_while(|c| c.is_alphanumeric()).collect();
        let name = piece.split('"').nth(1).unwrap_or_default().to_string();
        out.insert(id.to_lowercase(), name);
    }
    out
}

#[test]
fn every_module_is_classified() {
    let derived = modules();
    assert!(derived.len() >= 21, "the scan lost the MODULES table: {derived:?}");
    check(&derived, "modules", &["rendered", "faked", "skip"], "module");
}

/// The static log words of production code: every `const LOG_*: &str` and every `log("...")`.
pub fn log_words(m: &Masked) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut from = 0;
    while let Some(p) = m.code[from..].find("const LOG_") {
        let at = from + p;
        from = at + 1;
        let line_end = at + m.code[at..].find(';').unwrap_or(0);
        let item = &m.code[at..line_end];
        if let (Some(_), Some(q)) = (item.find("&str").or_else(|| item.find("&'static str")), item.find('"')) {
            out.extend(source::literal_at(m, at + q));
        }
    }
    from = 0;
    while let Some(p) = find_word(&m.code[from..], "log") {
        let at = from + p;
        from = at + 3;
        let after = &m.code[at + 3..];
        let defined = m.code[..at].trim_end().ends_with("fn");
        if let (false, Some(rest)) = (defined, after.strip_prefix('(')) {
            let skip = rest.len() - rest.trim_start().len();
            if rest.trim_start().starts_with('"') {
                out.extend(source::literal_at(m, at + 4 + skip));
            }
        }
    }
    out
}

pub fn golden_words() -> BTreeSet<String> {
    read(&arch().join("golden/words.txt")).lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}

pub fn workspace_words() -> BTreeSet<String> {
    production_files().values().flat_map(log_words).collect()
}

#[test]
fn every_log_word_is_golden() {
    let words = workspace_words();
    assert!(words.len() > 100, "the scan lost the log words: {}", words.len());
    let faults = mismatches(&words, &golden_words(), "log word");
    assert_eq!(faults, Vec::<String>::new(), "golden/words.txt is a judge file: a word that moves stays the same");
}

/// Writes `golden/words.txt` from the tree; only for the orchestrator (`ALPHEUS_ORCHESTRATOR=1`).
#[test]
#[ignore = "writes a golden file; orchestrator only"]
fn record_words() {
    assert_eq!(std::env::var("ALPHEUS_ORCHESTRATOR").as_deref(), Ok("1"), "orchestrator only");
    let text: String = workspace_words().into_iter().map(|w| w + "\n").collect();
    std::fs::write(arch().join("golden/words.txt"), text).unwrap();
}

#[test]
fn the_tripwires_bite() {
    // A variant added to the enum, and a module row added to the table: each has no row.
    let code = source::mask("pub enum Request {\n    Toggle,\n    /// doc\n    Dmenu { a: Vec<u8> },\n    New(u32),\n}").code;
    let variants: BTreeSet<String> = enum_variants(&code, "pub enum Request {").unwrap().into_iter().collect();
    let rows: BTreeSet<String> = ["Toggle", "Dmenu", "Gone"].map(String::from).into();
    assert_eq!(
        mismatches(&variants, &rows, "Request variant"),
        ["Request variant `New` has no row", "row `Gone` names no Request variant"]
    );
    let table = module_rows("..row(ModuleId::Clock, \"clock\", G),\n row(ModuleId::Fresh, \"fresh\", G),");
    assert_eq!(table.len(), 2);
    let derived: BTreeSet<String> = table.into_values().collect();
    assert_eq!(mismatches(&derived, &["clock".to_string()].into(), "module"), ["module `fresh` has no row"]);
    // A new log word, and one written in a test, which is not a word.
    let m = source::production(
        "const LOG_NEW: &str = \"new: word\";\nfn f() { log(\"kept\"); }\n#[cfg(test)]\nmod tests { fn t() { log(\"test only\"); } }",
    );
    let words = log_words(&m);
    assert_eq!(words, ["kept".to_string(), "new: word".to_string()].into());
    assert_eq!(mismatches(&words, &["kept".to_string()].into(), "log word"), ["log word `new: word` has no row"]);
    // A row that names a missing file or a kind its table refuses.
    assert!(row_faults("x", "golden: socket/none.txt", &["golden"], &BTreeSet::new()).is_some());
    assert!(row_faults("x", "rendered: a.snap", &["golden", "skip"], &BTreeSet::new()).is_some());
    assert!(row_faults("x", "faked: no_such_test", &["faked"], &BTreeSet::new()).is_some());
    assert_eq!(row_faults("x", "skip: a reason", &["skip"], &BTreeSet::new()), None);
    assert!(skip_fault("t", 1, 0).is_some() && skip_fault("t", 0, 0).is_none(), "a skip row over the cap");
}
