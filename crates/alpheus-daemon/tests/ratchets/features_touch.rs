//! I1b: a feature never touches another feature's state. Per feature, two figures that only go
//! down, target 0: the accesses to the object another feature has on `App` (`app.<field>`,
//! `self.<field>`, `<name>.<field>` for a name typed `App`, a field named in `let App { .. }`), and the `crate::features::<other>::<module>` paths beyond its front door (the
//! submodules of its `mod.rs`). See docs/ARCHITECTURE.md, "Invariants".

use super::feature_paths::deep_paths;
use super::{feature_of, production_code_without_comments};

#[path = "features_touch_lists.rs"]
mod lists;
pub use lists::TOUCHES_BY_FEATURE;

/// The fields of `pub struct App {` that hold a feature's object, `(field, feature)`: a line at four
/// spaces whose type holds a `crate::features::<feature>::` path.
pub fn object_fields(wayland_mod: &str) -> Vec<(String, String)> {
    let code = production_code_without_comments(wayland_mod);
    let mut lines = code.lines().skip_while(|l| *l != "pub struct App {");
    lines.next();
    lines
        .take_while(|l| *l != "}")
        .filter(|l| l.starts_with("    ") && !l.starts_with("     "))
        .filter_map(|l| {
            let (name, ty) = l.trim().split_once(':')?;
            let name = name.rsplit(' ').next()?;
            let feature = ty.split_once("crate::features::")?.1.split("::").next()?;
            Some((name.to_string(), feature.to_string()))
        })
        .collect()
}

/// The type names of the feature objects `App` holds: the last segment of each
/// `crate::features::<feature>::...::<Type>` path in the types of its object fields.
pub fn object_types(wayland_mod: &str) -> Vec<String> {
    let code = production_code_without_comments(wayland_mod);
    let mut lines = code.lines().skip_while(|l| *l != "pub struct App {");
    lines.next();
    let mut out = Vec::new();
    for line in lines.take_while(|l| *l != "}").filter(|l| l.starts_with("    ") && !l.starts_with("     ")) {
        let Some((_, ty)) = line.split_once(':') else { continue };
        for (at, _) in ty.match_indices("crate::features::") {
            let path: String = ty[at..].chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':').collect();
            if let Some(last) = path.rsplit("::").next().filter(|l| l.starts_with(char::is_uppercase)) {
                out.push(last.to_string());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The name of the parameter or binding a type annotation ending just before `before` gives to
/// an `App`: `app: &mut App`, `a: &'a App`, `s: &mut crate::wayland::App`. `None` when the `App`
/// is not the whole type (`Option<&mut App>`, `Rc<App>`).
fn receiver_typed_app(before: &str) -> Option<&str> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut s = before.trim_end_matches(|c: char| ident(c) || c == ':');
    loop {
        let t = s.trim_end();
        if let Some(rest) = t.strip_suffix('&') {
            s = rest;
        } else if t.strip_suffix("mut").is_some_and(|r| !r.ends_with(ident)) {
            s = &t[..t.len() - 3];
        } else if t.trim_end_matches(ident).strip_suffix('\'').is_some() {
            s = &t[..t.trim_end_matches(ident).len() - 1];
        } else {
            s = t;
            break;
        }
    }
    let name = s.strip_suffix(':')?.trim_end();
    let start = name.trim_end_matches(ident).len();
    (start < name.len()).then(|| &name[start..])
}

/// The text of the `impl App {`, `impl <path>::App {` and `impl <Trait> for App {` blocks of `code`: from the line to the closing brace at column 0.
fn impl_app_blocks(code: &str) -> String {
    let (mut out, mut inside) = (String::new(), false);
    for line in code.lines() {
        if !line.starts_with(' ') && !line.is_empty() {
            inside = line.strip_prefix("impl ").and_then(|r| r.strip_suffix(" {")).is_some_and(|h| {
                let ty = h.rsplit_once(" for ").map_or(h, |(_, ty)| ty);
                ty == "App" || ty.ends_with("::App")
            });
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The field names a destructuring pattern `<head> { a, b: x, .. }` of `text` binds, for each
/// occurrence of `head` (`let App`, `let Self`).
fn destructured<'a>(text: &'a str, head: &str) -> Vec<&'a str> {
    let mut names = Vec::new();
    for (at, _) in text.match_indices(head) {
        let rest = &text[at + head.len()..];
        if !rest.trim_start().starts_with('{') || text[..at].chars().next_back().is_some_and(|c| is_ident(c as u8)) {
            continue;
        }
        let body = rest.trim_start()[1..].split('}').next().unwrap_or("");
        for item in body.split(',') {
            let item = item.trim();
            let item = item.strip_prefix("ref ").unwrap_or(item);
            let item = item.strip_prefix("mut ").unwrap_or(item);
            names.push(item.split(':').next().unwrap_or("").trim());
        }
    }
    names
}

/// The accesses of `text` to the object of a feature other than `own`: `<receiver>.<field>` with
/// `<field>` a whole identifier, and a field bound by `let App { <field>, .. } = ...`. The
/// receivers are `app`; any name the file types as an `App` (`state: &mut App`); `self` and `Self`
/// patterns count only inside the `impl App` blocks (elsewhere `self` is a feature's own object).
pub fn accesses(text: &str, own: &str, fields: &[(String, String)]) -> usize {
    let code = production_code_without_comments(text);
    let b = code.as_bytes();
    let app_words: Vec<usize> = code
        .match_indices("App")
        .map(|(at, _)| at)
        .filter(|at| {
            !code[..*at].chars().next_back().is_some_and(|c| is_ident(c as u8) || !c.is_ascii())
                && !b.get(at + 3).is_some_and(|c| is_ident(*c))
        })
        .collect();
    let mut receivers: Vec<&str> = vec!["app"];
    receivers.extend(app_words.iter().filter_map(|at| receiver_typed_app(&code[..*at])));
    receivers.sort_unstable();
    receivers.dedup();
    let foreign = |name: &str| fields.iter().any(|(f, feature)| f == name && feature != own);
    let in_app = impl_app_blocks(&code);
    let mut count = 0;
    for (field, _) in fields.iter().filter(|(_, f)| f != own) {
        for receiver in &receivers {
            count += receiver_uses(&code, &format!("{receiver}.{field}"));
        }
        count += receiver_uses(&in_app, &format!("self.{field}"));
    }
    count += lender_calls(&code, own, fields);
    count += destructured(&code, "let App").into_iter().filter(|n| foreign(n)).count();
    count += destructured(&in_app, "let Self").into_iter().filter(|n| foreign(n)).count();
    count
}

/// The occurrences of `needle` (`<receiver>.<field>`) in `code` as a whole path: not the tail of
/// a longer identifier, not the head of a longer field name.
fn receiver_uses(code: &str, needle: &str) -> usize {
    let b = code.as_bytes();
    code.match_indices(needle)
        .filter(|(at, _)| {
            let end = at + needle.len();
            (*at == 0 || !is_ident(b[at - 1])) && !b.get(end).is_some_and(|c| is_ident(*c))
        })
        .count()
}

/// The calls of `text` to a lender of another feature, `.with_<feature>(`: `App::with_dnd(|d| ..)`
/// hands the leaf out for the length of a closure, so each call is one access to that feature,
/// the same as `app.<field>`. A transition: the lenders go when the asks travel as `Out`s.
fn lender_calls(code: &str, own: &str, fields: &[(String, String)]) -> usize {
    let mut features: Vec<&str> = fields.iter().map(|(_, f)| f.as_str()).filter(|f| *f != own).collect();
    features.sort_unstable();
    features.dedup();
    features.iter().map(|f| code.matches(&format!(".with_{f}(")).count()).sum()
}

/// The methods of the `impl App`, `impl <path>::App` and `impl <Trait> for App` blocks of `text`
/// whose return type holds a `&` and one of the `objects`: an accessor that hands a feature's
/// object out of `App` (`fn dnd_mut(&mut self) -> &mut DndApp`). The signature may span lines.
pub fn accessors(text: &str, objects: &[String]) -> Vec<String> {
    let code = production_code_without_comments(text);
    let blocks = impl_blocks_of_app(&code);
    let mut out = Vec::new();
    let mut lines = blocks.lines();
    while let Some(line) = lines.next() {
        let item = line.trim_start();
        let item = item
            .strip_prefix("pub(crate) ")
            .or_else(|| item.strip_prefix("pub(super) "))
            .or_else(|| item.strip_prefix("pub "))
            .unwrap_or(item);
        let Some(rest) = item.strip_prefix("fn ") else { continue };
        let mut signature = rest.to_string();
        while !signature.contains('{') && !signature.contains(';') {
            let Some(next) = lines.next() else { break };
            signature.push(' ');
            signature.push_str(next.trim());
        }
        let signature = signature.split(['{', ';']).next().unwrap_or("");
        let Some((_, ret)) = signature.split_once("->") else { continue };
        let holds = |w: &str| {
            ret.match_indices(w).any(|(at, _)| {
                !ret[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
                    && !ret[at + w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
            })
        };
        if ret.contains('&') && objects.iter().any(|o| holds(o)) {
            out.push(rest.split('(').next().unwrap_or(rest).trim().to_string());
        }
    }
    out
}

/// The text of the blocks of `code` whose head names `App` as the implementing type.
fn impl_blocks_of_app(code: &str) -> String {
    let (mut out, mut inside) = (String::new(), false);
    for line in code.lines() {
        if !line.starts_with(' ') && !line.is_empty() {
            let head = line.strip_prefix("impl ").and_then(|r| r.strip_suffix(" {")).map(|h| h.rsplit(" for ").next().unwrap_or(h));
            inside = head.is_some_and(|h| {
                let ty = h.rsplit_once(" for ").map_or(h, |(_, ty)| ty);
                ty == "App" || ty.ends_with("::App")
            });
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Per feature `(name, accesses, deep paths)`, sorted, those with neither left out.
pub fn found(
    files: &[(String, String)],
    fields: &[(String, String)],
    submodules: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, usize, usize)> {
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    for (rel, text) in files {
        let Some(own) = feature_of(rel) else { continue };
        let (a, d) = (accesses(text, own, fields), deep_paths(rel, text, Some(own), submodules).len());
        match out.iter_mut().find(|(f, _, _)| f == own) {
            Some(row) => {
                row.1 += a;
                row.2 += d;
            }
            None => out.push((own.to_string(), a, d)),
        }
    }
    out.retain(|(_, a, d)| a + d > 0);
    out.sort();
    out
}

/// What differs between the rows and the code; empty when they agree.
pub fn differences(found: &[(String, usize, usize)], rows: &[(&str, usize, usize)]) -> Vec<String> {
    let mut out = Vec::new();
    let none = (0, 0);
    let mut names: Vec<&str> = found.iter().map(|(f, _, _)| f.as_str()).chain(rows.iter().map(|(f, _, _)| *f)).collect();
    names.sort();
    names.dedup();
    for name in names {
        let (a, d) = found.iter().find(|(f, _, _)| f == name).map_or(none, |(_, a, d)| (*a, *d));
        let (ra, rd) = rows.iter().find(|(f, _, _)| *f == name).map_or(none, |(_, a, d)| (*a, *d));
        if a > ra {
            out.push(format!(
                "{name}: {a} accesses to another feature's object, over {ra}: ask through a message or the host, or take what is needed as an argument (I1b)"
            ));
        } else if a < ra {
            out.push(format!("{name}: {a} accesses to another feature's object, under {ra}: lower the row of {name} to {a}"));
        }
        if d > rd {
            out.push(format!("{name}: {d} deep paths into another feature, over {rd}: use what its mod.rs re-exports (I1b)"));
        } else if d < rd {
            out.push(format!("{name}: {d} deep paths into another feature, under {rd}: lower the row of {name} to {d}"));
        }
    }
    out
}

#[test]
fn features_touch_no_foreign_state() {
    let src = std::fs::read_to_string(super::daemon().join("src/wayland/app/mod.rs")).unwrap();
    let fields = object_fields(&src);
    assert!(fields.len() > 20, "App's feature fields were not found");
    let known = super::submodules();
    let is_submodule = |f: &str, m: &str| known.iter().any(|(name, mods)| name == f && mods.iter().any(|x| x == m));
    let files = super::production_files(Some("alpheus-daemon"));
    let said = differences(&found(&files, &fields, &is_submodule), TOUCHES_BY_FEATURE);
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    assert!(TOUCHES_BY_FEATURE.windows(2).all(|w| w[0].0 < w[1].0), "TOUCHES_BY_FEATURE is sorted by feature");
}

#[test]
fn the_object_fields_of_app_are_read_with_their_feature() {
    let text = "pub struct App {\n    pub(crate) n: u8,\n    pub(crate) quick: crate::features::quick::app::QuickApp,\n    failed_notice: Option<crate::features::failed::Notice>,\n}\nstruct B {\n    x: crate::features::z::Z,\n}\n";
    assert_eq!(object_fields(text), [("quick".to_string(), "quick".to_string()), ("failed_notice".to_string(), "failed".to_string())]);
}

#[test]
fn only_another_feature_s_field_is_an_access() {
    let fields = [("quick".to_string(), "quick".to_string()), ("tray".to_string(), "tray".to_string())];
    let text = "fn f(app: &mut App) {\n    app.quick.open();\n    app.quickly.y();\n    myapp.quick.z();\n    let _ = app.tray;\n}\nimpl App {\n    fn g(&self) {\n        self.tray.x();\n    }\n}\nimpl Trait for App {\n    fn h(&self) {\n        self.quick.v();\n    }\n}\nimpl Mine {\n    fn k(&self) {\n        self.tray.own();\n    }\n}\n// app.quick.w()\n";
    assert_eq!(accesses(text, "tray", &fields), 2);
    assert_eq!(accesses(text, "quick", &fields), 2);
    assert_eq!(accesses(text, "other", &fields), 4);
    assert_eq!(accesses(&text.replace("App", "Bar"), "other", &fields), 2, "`self` is the App only inside an `impl App` block");
}

#[test]
fn a_feature_s_own_self_is_not_the_app() {
    let fields = [("power".to_string(), "power".to_string())];
    let own = "use crate::wayland::App;\nimpl AutoApp {\n    fn f(&self) {\n        self.power.x();\n    }\n}\n";
    assert_eq!(accesses(own, "auto", &fields), 0, "a file that names `App` keeps its own `self`");
    let app = "impl App {\n    fn f(&self) {\n        self.power.x();\n    }\n}\n";
    assert_eq!(accesses(app, "auto", &fields), 1);
}

#[test]
fn a_receiver_typed_app_is_an_app() {
    let fields = [("quick".to_string(), "quick".to_string()), ("tray".to_string(), "tray".to_string())];
    let f = |text: &str| accesses(text, "other", &fields);
    assert_eq!(f("fn a(state: &mut App) { state.quick.x(); }\n"), 1);
    assert_eq!(f("fn a(s: &'a mut crate::wayland::App) { s.quick.x(); s.tray.y(); }\n"), 2);
    assert_eq!(
        f("fn a(s: &App) { s.quick.x(); }\nfn b(o: &Other) { o.quick.x(); }\n"),
        1,
        "a receiver is an App by the name the file types as one"
    );
    assert_eq!(f("fn a(x: Option<&mut App>, st: &Bar) { st.quick.x(); x.quick.y(); }\n"), 0, "only a whole App type");
    assert_eq!(f("fn a(st: &Bar) { st.quick.x(); }\n"), 0);
}

#[test]
fn a_lender_call_is_an_access_to_its_feature() {
    let fields = [("quick".to_string(), "quick".to_string()), ("dnd".to_string(), "dnd".to_string())];
    let f = |text: &str, own: &str| accesses(text, own, &fields);
    let text = "fn a(app: &mut App) {\n    app.with_dnd(|d| d.x());\n    self.with_dnd(|d| d.y());\n    self.with_quick(|q| q.z());\n    // app.with_dnd(|d| d.w());\n}\n";
    assert_eq!(f(text, "other"), 3);
    assert_eq!(f(text, "dnd"), 1, "a feature lending itself is no access");
    assert_eq!(f("fn with_dnd() {}\nfn b() { x.with_dndx(1); }\n", "other"), 0);
}

#[test]
fn a_destructured_field_is_an_access() {
    let fields = [("quick".to_string(), "quick".to_string()), ("tray".to_string(), "tray".to_string())];
    let f = |text: &str, own: &str| accesses(text, own, &fields);
    assert_eq!(f("fn a(&mut self) {\n    let App { popup, quick, tray: t, .. } = self;\n}\n", "other"), 2);
    assert_eq!(f("fn a(&mut self) {\n    let App { popup, quick, ref mut tray, .. } = self;\n}\n", "tray"), 1);
    assert_eq!(f("fn a(a: &mut App) {\n    let App {\n        quick,\n        ..\n    } = a;\n}\n", "other"), 1);
    assert_eq!(f("impl App {\n    fn a(&mut self) {\n        let Self { quick, .. } = self;\n    }\n}\n", "other"), 1);
    assert_eq!(
        f("impl Other {\n    fn a(&mut self) {\n        let Self { quick, .. } = self;\n    }\n}\nstruct App;\n", "other"),
        0,
        "Self is App only in impl App"
    );
    assert_eq!(f("let MyApp { quick } = x; struct App;\n", "other"), 0);
}

#[test]
fn a_rise_a_fall_and_a_stale_row_all_fail() {
    let f = |n: &str, a, d| (n.to_string(), a, d);
    let said = differences(&[f("a", 3, 0), f("b", 0, 1), f("c", 1, 0)], &[("a", 2, 0), ("b", 0, 2), ("d", 1, 1)]);
    assert_eq!(said.len(), 5, "{said:?}");
    assert!(said[0].contains("a: 3") && said[0].contains("over 2"));
    assert!(said[1].contains("b: 1 deep") && said[1].contains("under 2"));
    assert!(said[2].contains("c: 1 accesses") && said[2].contains("over 0"));
    assert!(said[3].contains("d: 0 accesses") && said[3].contains("under 1"));
    assert!(said[4].contains("d: 0 deep"));
}

#[test]
fn the_object_types_of_app_are_read_by_their_last_segment() {
    let text = "pub struct App {\n    pub(crate) n: u8,\n    pub(crate) quick: crate::features::quick::app::QuickApp,\n    f: Option<crate::features::failed::Notice>,\n}\n";
    assert_eq!(object_types(text), ["Notice", "QuickApp"]);
}

#[test]
fn an_accessor_of_a_feature_object_on_app_is_found() {
    let objects = ["DndApp".to_string(), "Notice".to_string()];
    let found = |t: &str| accessors(t, &objects);
    assert_eq!(found("impl App {\n    pub(crate) fn dnd_mut(&mut self) -> &mut DndApp {\n        &mut self.dnd\n    }\n}\n"), ["dnd_mut"]);
    assert_eq!(found("impl crate::wayland::App {\n    fn n(&self) -> Option<&Notice> {\n        None\n    }\n}\n"), ["n"]);
    assert_eq!(found("impl Trait for App {\n    fn d(\n        &mut self,\n    ) -> &mut DndApp {\n        x\n    }\n}\n"), ["d"]);
    assert!(
        found("impl App {\n    fn by_value(&self) -> DndApp {\n        x\n    }\n    fn other(&self) -> &Bar {\n        x\n    }\n}\n")
            .is_empty()
    );
    assert!(found("impl Other {\n    fn d(&mut self) -> &mut DndApp {\n        x\n    }\n}\n").is_empty(), "only methods of App");
}

#[test]
fn app_hands_out_no_feature_object() {
    let src = std::fs::read_to_string(super::daemon().join("src/wayland/app/mod.rs")).unwrap();
    let objects = object_types(&src);
    assert!(objects.len() > 20, "App's object types were not found");
    let mut said = Vec::new();
    let mut total = 0;
    for (rel, text) in super::production_files(Some("alpheus-daemon")) {
        let names = accessors(&text, &objects);
        total += names.len();
        let path = rel.strip_prefix("crates/alpheus-daemon/").unwrap_or(&rel);
        let row = lists::ACCESSORS_BY_FILE.iter().find(|(p, _)| *p == path).map_or(0, |(_, n)| *n);
        if names.len() > row {
            said.push(format!(
                "{path}: {} accessors of a feature's object on App ({}), over {row}: keep the object behind its own methods, not a `&mut` handed out of App (I1b)",
                names.len(),
                names.join(", ")
            ));
        } else if names.len() < row {
            said.push(format!("{path}: {} accessors on App, under {row}: lower the row of {path} to {}", names.len(), names.len()));
        }
    }
    for (path, n) in lists::ACCESSORS_BY_FILE {
        if !super::production_files(Some("alpheus-daemon")).iter().any(|(r, _)| r.ends_with(path)) {
            said.push(format!("{path}: listed at {n} but the file is gone: remove the row"));
        }
    }
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    assert_eq!(total, lists::ACCESSORS_BY_FILE.iter().map(|(_, n)| n).sum::<usize>());
}
