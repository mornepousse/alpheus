//! The root's mappers route; they do not decide. In `startup/route/`, a `map_<feature>` body holds no
//! `if`, `if let`, `while` or `match` whose head reads the state of a feature through `self.` or `app.`
//! (`if self.bar.shield == before`, `if let Some(d) = self.displays.as_mut()`): the leaf decides and
//! answers an `Out`, the mapper carries it out. Counted per mapper, only down, target 0. Heads are read
//! line by line, up to the end of the line: a condition that goes on the next line is not seen, a
//! condition on a local bound from state is the leaf's verdict and is not counted.

use super::code::function_body;
use super::production_code_without_comments;

#[path = "map_routing_lists.rs"]
mod lists;
use lists::DECISIONS_BY_MAPPER;

/// The `map_<feature>` functions of `code`, `(name, body)`.
fn mappers(code: &str) -> Vec<(String, String)> {
    code.lines()
        .filter(|l| l.starts_with("    ") && !l.starts_with("     "))
        .filter_map(|l| {
            let name = without_pub(l.trim()).strip_prefix("fn ")?.split(['(', '<']).next()?;
            name.starts_with("map_").then(|| name.to_string())
        })
        .map(|name| {
            let body = function_body(code, &format!("fn {name}(")).to_string();
            (name, body)
        })
        .collect()
}

fn without_pub(item: &str) -> &str {
    let item = item.strip_prefix("pub(crate) ").or_else(|| item.strip_prefix("pub ")).unwrap_or(item);
    item.strip_prefix("pub(super) ").unwrap_or(item)
}

/// The lines of `body` that open a decision (`if`, `else if`, `while`, `match`) on the state of
/// a feature: `self.` or `app.` in the head.
pub fn decisions(body: &str) -> usize {
    body.lines()
        .map(|l| l.trim_start().trim_start_matches("} else ").trim_start_matches("else "))
        .filter(|l| ["if ", "while ", "match "].iter().any(|k| l.starts_with(k)))
        .filter(|l| l.contains("self.") || l.contains("app."))
        .count()
}

fn found() -> Vec<(String, usize)> {
    let dir = super::daemon().join("src/startup/route");
    let mut out = Vec::new();
    for file in ["outs.rs", "shield.rs"] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        let code = production_code_without_comments(&text);
        for (name, body) in mappers(&code) {
            let n = decisions(&body);
            if n > 0 {
                out.push((name, n));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_mappers_route_and_do_not_decide() {
    let found = found();
    let mut said = Vec::new();
    for (name, n) in &found {
        let row = DECISIONS_BY_MAPPER.iter().find(|(m, _)| m == name).map(|(_, row)| *row);
        let line = match row {
            None => Some(format!("{name}: {n} decisions on a feature's state, not listed: the leaf decides and answers an `Out`")),
            Some(row) if *n > row => {
                Some(format!("{name}: {n} decisions on a feature's state, over {row}: move the decision into the leaf"))
            }
            Some(row) if *n < row => Some(format!("{name}: {n} decisions, under {row}: lower the row of {name} to {n}")),
            Some(_) => None,
        };
        said.extend(line);
    }
    for (name, row) in DECISIONS_BY_MAPPER {
        if !found.iter().any(|(m, _)| m == name) {
            said.push(format!("{name}: listed at {row} but decides nothing: remove the row"));
        }
    }
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    assert!(DECISIONS_BY_MAPPER.windows(2).all(|w| w[0].0 < w[1].0), "DECISIONS_BY_MAPPER is sorted by name");
}

#[test]
fn a_decision_on_a_feature_s_state_is_counted() {
    let body = "{\n    match out {\n        A => {}\n    }\n    if self.bar.shield == before {\n    }\n    } else if let Some(x) = self.displays.as_mut() {\n    if bell {\n    }\n    while app.n > 0 {\n}\n";
    assert_eq!(decisions(body), 3, "an if, an else-if and a while on `self.`/`app.`; a match on an Out and an if on a local are not");
}

#[test]
fn the_mappers_are_found_by_name() {
    let code = "impl App {\n    /// doc\n    pub(crate) fn map_a(&mut self) {\n        if self.x {\n        }\n    }\n\n    fn other(&self) {\n        if self.y {\n        }\n    }\n}\n";
    let names: Vec<String> = mappers(code).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["map_a"]);
    assert_eq!(decisions(&mappers(code)[0].1), 1);
}
