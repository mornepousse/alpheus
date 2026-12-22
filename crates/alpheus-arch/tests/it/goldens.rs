//! The goldens' shape (harness §3.1, §3.3): the files under `golden/socket/` and
//! `golden/layer-requests.txt` that the daemon's ignored `socket_goldens` and `layer_golden` tests
//! replay on pc-simu. Here, locally and on every batch: each socket file is a verb's golden row,
//! each golden row names its own verb's file, and every file is made of the lines a recording
//! writes. A golden edited by hand into another shape, or a verb whose file is gone, fails here
//! before the headless run.

use std::collections::{BTreeMap, BTreeSet};

use crate::source::{arch, read};
use crate::tripwires::{Row, parse_row, requests};

/// Not a verb: the exit codes of `alpheus-demon`, the three lines of harness §3.1.
const EXIT_CODES: &str = "exit-codes";

/// The faults of one socket golden's text: a line that is not `# `, `> ` or `< `, a request with
/// no reply, or no request at all.
pub fn socket_text_faults(name: &str, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open_request = false;
    for (k, line) in text.lines().enumerate() {
        match line.get(..2) {
            Some("# ") => {}
            Some("> ") if !open_request => open_request = true,
            Some("< ") => open_request = false,
            _ => out.push(format!("{name}:{}: `{line}` is not a golden line", k + 1)),
        }
    }
    if open_request {
        out.push(format!("{name}: a request without its reply"));
    }
    if !text.lines().any(|l| l.starts_with("< ")) {
        out.push(format!("{name}: no reply"));
    }
    out
}

/// The faults between the socket files (`<name>` without `.txt`) and the golden rows.
pub fn row_file_faults(files: &BTreeSet<String>, rows: &BTreeMap<String, Row>) -> Vec<String> {
    let mut out = Vec::new();
    for (verb, row) in rows {
        match row {
            Row::Golden(f) if *f != format!("socket/{verb}.txt") => out.push(format!("{verb}: its golden is socket/{verb}.txt, not {f}")),
            Row::Golden(_) if !files.contains(verb) => out.push(format!("{verb}: golden/socket/{verb}.txt is missing")),
            _ => {}
        }
    }
    for file in files.iter().filter(|f| *f != EXIT_CODES) {
        if !matches!(rows.get(file), Some(Row::Golden(_))) {
            out.push(format!("golden/socket/{file}.txt is no verb's golden row"));
        }
    }
    out
}

fn socket_files() -> BTreeMap<String, String> {
    let dir = arch().join("golden/socket");
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let stem = name.strip_suffix(".txt").unwrap_or_else(|| panic!("golden/socket/{name}: not a .txt"));
        out.insert(stem.to_string(), read(&path));
    }
    out
}

fn request_rows() -> BTreeMap<String, Row> {
    let file: toml::Table = read(&arch().join("classify.toml")).parse().expect("classify.toml");
    let rows = file["requests"].as_table().expect("[requests]");
    let verbs = requests();
    rows.iter()
        .filter(|(k, _)| verbs.contains(*k))
        .map(|(k, v)| (k.clone(), parse_row(v.as_str().expect("a string")).expect("a row")))
        .collect()
}

#[test]
fn every_socket_golden_is_a_verbs_row() {
    let files = socket_files();
    assert!(files.contains_key(EXIT_CODES), "golden/socket/{EXIT_CODES}.txt: the daemon's exit codes");
    let mut faults = row_file_faults(&files.keys().cloned().collect(), &request_rows());
    faults.extend(files.iter().flat_map(|(n, t)| socket_text_faults(n, t)));
    let golden = request_rows().values().filter(|r| matches!(r, Row::Golden(_))).count();
    println!("socket goldens: {golden} verbs golden");
    assert_eq!(faults, Vec::<String>::new());
}

#[test]
fn the_layer_golden_names_the_bar_and_the_overlays() {
    let text = read(&arch().join("golden/layer-requests.txt"));
    let scenarios: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("# ")).collect();
    assert_eq!(scenarios.first(), Some(&"start"), "the bar at start comes first");
    for scenario in ["launcher", "popup", "osd", "capture selector"] {
        assert!(scenarios.contains(&scenario), "no `# {scenario}` in golden/layer-requests.txt");
    }
    let made = text.lines().filter(|l| l.contains(" get_layer_surface ")).count();
    assert!(made >= 4, "{made} layer surfaces: the bar and at least three overlays");
}

#[test]
fn the_golden_shape_checks_bite() {
    assert!(socket_text_faults("x", "# bare\n> a toggle\\n\n< done\\n\n").is_empty());
    assert_eq!(socket_text_faults("x", "# bare\n> a toggle\\n\n").len(), 2, "no reply");
    assert_eq!(socket_text_faults("x", "# bare\n> a\ndone\n< done\n").len(), 1, "a bare line");
    let files: BTreeSet<String> = ["Toggle", "Stray", EXIT_CODES].map(String::from).into();
    let rows: BTreeMap<String, Row> = [
        ("Toggle".to_string(), Row::Golden("socket/Toggle.txt".into())),
        ("Close".to_string(), Row::Golden("socket/Close.txt".into())),
        ("Calc".to_string(), Row::Golden("socket/Toggle.txt".into())),
    ]
    .into();
    assert_eq!(
        row_file_faults(&files, &rows),
        [
            "Calc: its golden is socket/Calc.txt, not socket/Toggle.txt",
            "Close: golden/socket/Close.txt is missing",
            "golden/socket/Stray.txt is no verb's golden row"
        ]
    );
}
