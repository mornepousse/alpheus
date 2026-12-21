//! I1b: a feature never touches another feature's state. Per feature, two figures that only go
//! down, target 0: the accesses `app.<field>` or `self.<field>` to the object another feature has
//! on `App`, and the `crate::features::<other>::<module>` paths beyond its front door (the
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

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The accesses of `text` to the object of a feature other than `own`: `app.<field>`, or
/// `self.<field>` in a file that names `App` (elsewhere `self` is not the `App`), with `<field>` a
/// whole identifier.
pub fn accesses(text: &str, own: &str, fields: &[(String, String)]) -> usize {
    let code = production_code_without_comments(text);
    let b = code.as_bytes();
    let on_app = code.match_indices("App").any(|(at, _)| {
        !code[..at].chars().next_back().is_some_and(|c| is_ident(c as u8) || !c.is_ascii()) && !b.get(at + 3).is_some_and(|c| is_ident(*c))
    });
    let receivers: &[&str] = if on_app { &["app.", "self."] } else { &["app."] };
    let mut count = 0;
    for (field, _) in fields.iter().filter(|(_, f)| f != own) {
        for receiver in receivers {
            let needle = format!("{receiver}{field}");
            for (at, _) in code.match_indices(&needle) {
                let before_ok = at == 0 || !is_ident(b[at - 1]);
                let end = at + needle.len();
                if before_ok && !b.get(end).is_some_and(|c| is_ident(*c)) {
                    count += 1;
                }
            }
        }
    }
    count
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
    let src = std::fs::read_to_string(super::daemon().join("src/wayland/mod.rs")).unwrap();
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
    let text = "fn f(app: &mut App) {\n    app.quick.open();\n    self.tray.x();\n    app.quickly.y();\n    myapp.quick.z();\n    let _ = app.tray;\n}\n// app.quick.w()\n";
    assert_eq!(accesses(text, "tray", &fields), 1);
    assert_eq!(accesses(text, "quick", &fields), 2);
    assert_eq!(accesses(text, "other", &fields), 3);
    assert_eq!(accesses(&text.replace("App", "Bar"), "other", &fields), 2, "`self` is the App only in a file that names it");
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
