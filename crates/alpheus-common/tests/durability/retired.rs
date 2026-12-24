//! F5: a retired key has an end. The workspace version never reaches a table entry's
//! `refused_from` while the key is still accepted, and every retired path in the code names its
//! entry in `RETIRED_KEYS`.

use super::helpers::{files_with, root};

/// A version's numeric parts (`0.4.10` -> `[0, 4, 10]`); `None` when a part is not a number.
pub fn version(v: &str) -> Option<Vec<u64>> {
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// The constants the table lists, as written between the brackets of `RETIRED_KEYS`; `None` when the
/// declaration is not found (an empty table is `Some([])`: a table with no key left is a valid one).
pub fn table(retired_rs: &str) -> Option<Vec<String>> {
    let code = super::code::without_comments(retired_rs);
    let p = code.find("RETIRED_KEYS: &[RetiredKey] = &[")?;
    let after = &code[p..];
    let open = after.find("= &[").map_or(0, |o| o + 4);
    let list = &after[open..];
    Some(list[..list.find(']').unwrap_or(0)].split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
}

/// Each `pub const NAME: RetiredKey` of the file that the table does not list.
pub fn unlisted(retired_rs: &str) -> Vec<String> {
    let listed = table(retired_rs).unwrap_or_default();
    let code = super::code::without_comments(retired_rs);
    code.lines()
        .filter_map(|l| l.strip_prefix("pub const ")?.split(": RetiredKey").next().filter(|_| l.contains(": RetiredKey =")))
        .map(str::to_string)
        .filter(|n| !listed.contains(n))
        .collect()
}

/// The `(line, argument)` of each call `retired::warning(&…)` of a source whose argument is not a
/// listed constant. A retired path of the code is the call that warns about it.
pub fn calls_outside_the_table(source: &str, listed: &[String]) -> Vec<(usize, String)> {
    let code = super::code::without_comments(source);
    let mut out = Vec::new();
    for (i, line) in code.lines().enumerate() {
        let mut rest = line;
        while let Some(p) = rest.find("retired::warning(") {
            let after = &rest[p + "retired::warning(".len()..];
            let arg: String = after.chars().take_while(|c| *c != ')').collect();
            let name = arg.trim_start_matches('&').rsplit("::").next().unwrap_or("").trim().to_string();
            if !listed.contains(&name) {
                out.push((i + 1, arg));
            }
            rest = after;
        }
    }
    out
}

/// Every entry of `refused_from` that the version has reached: `(constant, version)`.
pub fn due(retired_rs: &str, current: &str) -> Vec<(String, String)> {
    let now = version(current).expect("the workspace version is numeric");
    let code = super::code::without_comments(retired_rs);
    let mut out = Vec::new();
    for l in code.lines().filter(|l| l.contains("refused_from: \"")) {
        let v = l.split("refused_from: \"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
        let key = l.split("key: \"").nth(1).and_then(|s| s.split("\",").next()).unwrap_or("");
        if version(v).is_some_and(|v| now >= v) {
            out.push((key.to_string(), v.to_string()));
        }
    }
    out
}

#[test]
fn retired_keys_have_an_end() {
    let root = root();
    let table_file = std::fs::read_to_string(root.join("crates/alpheus-common/src/config/retired.rs")).expect("retired.rs");
    let listed = table(&table_file).expect("the RETIRED_KEYS declaration was not found in retired.rs");
    let due = due(&table_file, env!("CARGO_PKG_VERSION"));
    assert!(due.is_empty(), "refuse {due:?} now (policy step 2): the version reached refused_from");
    assert_eq!(unlisted(&table_file), Vec::<String>::new(), "a RetiredKey is not in RETIRED_KEYS");
    let mut outside = Vec::new();
    for path in files_with(&root.join("crates"), "rs") {
        if path.ends_with("alpheus-common/src/config/retired.rs") || path.starts_with(root.join("crates/alpheus-common/tests")) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for (line, arg) in calls_outside_the_table(&text, &listed) {
            outside.push(format!("{}:{line}: warning({arg})", path.strip_prefix(&root).unwrap_or(&path).display()));
        }
    }
    assert!(outside.is_empty(), "a retired path warns about a key RETIRED_KEYS does not list: {outside:#?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "pub const A: RetiredKey =\n    RetiredKey { file: \"f\", key: \"[a] x\", replacement: \"y\", refused_from: \"0.4.5\" };\npub const B: RetiredKey = RetiredKey { file: \"f\", key: \"b\", replacement: \"y\", refused_from: \"0.10.0\" };\n/// the table\npub const RETIRED_KEYS: &[RetiredKey] = &[A, B];\n";

    #[test]
    fn versions_compare_numerically() {
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("0.4.5") > version("0.4.3"));
        assert_eq!(version("0.4.x"), None);
    }

    #[test]
    fn the_clock_rings_when_the_version_reaches_an_end() {
        assert_eq!(due(TABLE, "0.4.4"), []);
        assert_eq!(due(TABLE, "0.4.5"), [("[a] x".to_string(), "0.4.5".to_string())]);
        assert_eq!(due(TABLE, "0.10.0").len(), 2);
    }

    #[test]
    fn the_table_and_its_constants_agree() {
        assert_eq!(table(TABLE), Some(vec!["A".to_string(), "B".to_string()]));
        assert_eq!(table("pub const RETIRED_KEYS: &[RetiredKey] = &[];\n"), Some(Vec::new()), "an empty table is a table");
        assert_eq!(table("pub const OTHER: &[RetiredKey] = &[A];\n"), None, "no declaration, no table");
        assert_eq!(unlisted(TABLE), Vec::<String>::new());
        let more = TABLE.replace("&[A, B]", "&[A]");
        assert_eq!(unlisted(&more), ["B"]);
    }

    #[test]
    fn a_warning_outside_the_table_is_found() {
        let listed = table(TABLE).unwrap();
        let src = "w.push(crate::retired::warning(&crate::retired::A));\n// retired::warning(&Z)\nlet x = retired::warning(&retired::Z);\n";
        assert_eq!(calls_outside_the_table(src, &listed), [(3, "&retired::Z".to_string())]);
    }
}
