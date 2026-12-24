//! Rule rows a text scan holds: the boot and shutdown orders (R-06, R-14), the watch that never
//! names `bar.toml` (R-16), the one place that opens the session bus (R-18), the router without a
//! catch-all (R-22), a fixture per compositor dialect (R-40), the feeders that read a message
//! before the bar keeps it (R-19), the wheels that never share a carry (R-24) and the surface lookup
//! that runs before any guard (R-02). Each reads production code with
//! comments and literals masked, and `the_text_rules_bite` feeds each a synthetic fault.

use std::collections::BTreeMap;

use super::pinned::literals;
use crate::source::{self, Masked, root};
use crate::tripwires::{enum_variants, production_files};

/// The body of the function whose signature starts with `head`, braces included, from a masked view.
pub fn body_of<'a>(code: &'a str, head: &str) -> Option<&'a str> {
    let at = code.find(head)?;
    let open = at + code[at..].find('{')?;
    Some(&code[open..=source::closing_brace(code, open)?])
}

/// The first of `steps` that is absent from `body` or does not come after the one before it.
pub fn out_of_order(body: &str, steps: &[&str]) -> Option<String> {
    let mut from = 0;
    for step in steps {
        match body[from..].find(step) {
            Some(p) => from += p + step.len(),
            None if body.contains(step) => return Some(format!("`{step}` comes too early")),
            None => return Some(format!("`{step}` is gone")),
        }
    }
    None
}

fn file<'a>(files: &'a BTreeMap<String, Masked>, path: &str) -> &'a Masked {
    files.get(path).unwrap_or_else(|| panic!("{path} is no production file"))
}

const STARTUP: &str = "crates/alpheus-daemon/src/startup/run/mod.rs";

/// The boot order (core §1): the panic hook first, the stop signals blocked before the lock, the
/// socket and anything that starts a thread (`build_app`, the sources), the hooks' baseline after
/// the sources, the signal guard last before the loop.
const BOOT_ORDER: &[&str] = &[
    "install_panic_hook()",
    "block_signals()",
    "lock::acquire(",
    "Server::bind(",
    "load_settings()",
    "build_app(",
    "insert_core_sources(",
    "start_modules(",
    "start_sources(",
    "wallpaper_at_start(",
    "hooks_started()",
    "start_guard(",
    "main_loop(",
    "finish(",
];

#[test]
fn boot_order_is_the_documented_order() {
    let files = production_files();
    let run = body_of(&file(&files, STARTUP).code, "pub fn run() -> Ending").expect("startup's run");
    assert_eq!(out_of_order(run, BOOT_ORDER), None);
}

/// The shutdown order (core §4-5): the overlays close (the notepad saves), a recording ends, the
/// displays' trial is undone, the executor's children are stopped, the clipboard is wiped, and only
/// then the app, the socket, the last flush and the `shutdown` line.
const SHUTDOWN_ORDER: &[&str] = &[
    "launcher_close(",
    "notes_close(",
    "select.close(",
    "pick.close(",
    "capture_shutdown()",
    "d.shutdown(",
    "stop_running()",
    "clipboard_shutdown()",
    "drop(core.state)",
    "drop(launcher_server)",
    "conn.flush()",
    "FINISHED.store(",
    "log(",
];

#[test]
fn shutdown_order_is_the_documented_order() {
    let files = production_files();
    let stop = body_of(&file(&files, "crates/alpheus-daemon/src/startup/run/stop.rs").code, "fn shut_down(").expect("shut_down");
    assert_eq!(out_of_order(stop, SHUTDOWN_ORDER), None);
}

/// Whether a file sets a file watch.
fn watches(m: &Masked) -> bool {
    source::find_word(&m.code, "Inotify").is_some() || m.code.contains("inotify_add_watch")
}

/// What ties a watching file to `bar.toml`: the name in a literal, or the loader.
pub fn watch_fault(m: &Masked) -> Option<&'static str> {
    if !watches(m) {
        return None;
    }
    if literals(m).iter().any(|l| l.contains("bar.toml")) {
        return Some("names bar.toml");
    }
    m.code.contains("BarConfig::load").then_some("loads bar.toml")
}

/// `bar.toml` is read once, at startup: no file that watches anything names it or loads it, and
/// the daemon has one call of its loader.
#[test]
fn no_watch_names_bar_toml() {
    let files = production_files();
    let faults: Vec<String> = files.iter().filter_map(|(p, m)| watch_fault(m).map(|f| format!("{p}: {f}"))).collect();
    assert_eq!(faults, Vec::<String>::new());
    assert!(files.values().any(watches), "no watching file was found: the scan reads nothing");
    let loads: Vec<&String> = files
        .iter()
        .filter(|(p, m)| p.starts_with("crates/alpheus-daemon/") && m.code.contains("BarConfig::load("))
        .map(|(p, _)| p)
        .collect();
    assert_eq!(loads, [STARTUP], "bar.toml is loaded in one place");
    assert_eq!(file(&files, STARTUP).code.matches("BarConfig::load(").count(), 1, "and once");
}

const BUS_OPENER: &str = "crates/alpheus-daemon/src/startup/bus/mod.rs";
const BUS_OWNER: &str = "crates/alpheus-session-bus/src/wire/session_bus.rs";

/// The production files that connect a `SessionBus`, with how many times each does.
pub fn bus_openings(files: &BTreeMap<String, Masked>) -> Vec<(String, usize)> {
    let count = |m: &Masked| m.code.matches("SessionBus::session(").count() + m.code.matches("SessionBus::at(").count();
    files.iter().filter(|(p, _)| p.as_str() != BUS_OWNER).map(|(p, m)| (p.clone(), count(m))).filter(|(_, n)| *n > 0).collect()
}

/// One call opens the session bus, in `open_bus`, which first marks the bus as tried: a second
/// opening, and so a reconnection, has nowhere to come from.
#[test]
fn the_session_bus_is_opened_in_one_place() {
    let files = production_files();
    assert_eq!(bus_openings(&files), [(BUS_OPENER.to_string(), 1)]);
    let open = body_of(&file(&files, BUS_OPENER).code, "fn open_bus(").expect("open_bus");
    assert_eq!(out_of_order(open, &["self.bus.tried = true;", "SessionBus::session("]), None);
    assert!(file(&files, BUS_OWNER).code.contains("pub fn session() -> io::Result<SessionBus>"), "the owner's constructor");
}

/// A wildcard arm in a `match` body: `_ =>`, or `_` among the alternatives of an arm.
pub fn catch_all(body: &str) -> bool {
    let flat = source::normalise(body);
    ["_=>", "|_|", "|_=>", "{_|", ",_|", "}_|"].iter().any(|w| flat.contains(w))
}

/// The socket's router names every verb, and the function that answers names every route: a new
/// verb cannot fall to the launcher's guard by default.
#[test]
fn route_has_no_catch_all() {
    let files = production_files();
    let glue = &file(&files, "crates/alpheus-daemon/src/shell/socket/glue/mod.rs").code;
    for head in ["fn route(request: &Request) -> Route", "fn answer("] {
        let body = body_of(glue, head).unwrap_or_else(|| panic!("{head} in the socket's glue"));
        assert!(body.contains("match "), "{head} matches");
        assert!(!catch_all(body), "{head} has a catch-all arm");
    }
}

/// The prefix of a dialect's fixtures in `alpheus-compositor/tests/fixtures`.
fn fixture_prefix(variant: &str) -> String {
    let lower = variant.to_lowercase();
    format!("{}-", lower.strip_suffix("land").unwrap_or(&lower))
}

/// The dialects without a fixture, then the fixtures of no dialect.
pub fn fixture_faults(variants: &[String], fixtures: &[String]) -> Vec<String> {
    let prefixes: Vec<String> = variants.iter().map(|v| fixture_prefix(v)).collect();
    let bare = prefixes.iter().filter(|p| !fixtures.iter().any(|f| f.starts_with(p.as_str()))).map(|p| format!("no fixture {p}*"));
    let stray = fixtures.iter().filter(|f| !prefixes.iter().any(|p| f.starts_with(p.as_str()))).map(|f| format!("{f}: no dialect"));
    bare.chain(stray).collect()
}

/// Every compositor the daemon detects has recorded output in the compositor crate's fixtures.
#[test]
fn every_dialect_row_has_a_fixture() {
    let files = production_files();
    let variants =
        enum_variants(&file(&files, "crates/alpheus-common/src/process/compositor.rs").code, "enum Compositor").expect("enum Compositor");
    assert!(variants.len() >= 4, "{variants:?}");
    let dir = root().join("crates/alpheus-compositor/tests/fixtures");
    let fixtures: Vec<String> =
        std::fs::read_dir(&dir).expect("the fixtures").map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(fixture_faults(&variants, &fixtures), Vec::<String>::new());
}

const ROUTE: &str = "crates/alpheus-daemon/src/startup/route/mod.rs";

/// The feeders of `const FEED_ORDER`, in order.
pub fn feed_order(code: &str) -> Vec<String> {
    let Some(at) = code.find("const FEED_ORDER") else { return Vec::new() };
    let list = &code[at + code[at..].find('=').unwrap_or(0)..];
    let list = &list[..list.find(';').unwrap_or(list.len())];
    list.split("Feeder::").skip(1).map(|f| f.chars().take_while(|c| c.is_alphanumeric()).collect()).collect()
}

/// What breaks "a feeder sees the message before the bar keeps it": a feeder whose arm reads the
/// message (`(Feeder::X, Some(`) placed after `Bar`, or the message taken anywhere but in `Bar`'s arm.
pub fn feed_faults(order: &[String], pass: &str) -> Vec<String> {
    let place = |f: &str| order.iter().position(|o| o == f);
    let Some(bar) = place("Bar") else { return vec!["Bar is not in FEED_ORDER".into()] };
    let readers = pass.split("(Feeder::").skip(1).filter_map(|arm| {
        let name: String = arm.chars().take_while(|c| c.is_alphanumeric()).collect();
        source::normalise(&arm[name.len()..]).starts_with(",Some(").then_some(name)
    });
    let mut out: Vec<String> =
        readers.filter(|r| place(r).is_none_or(|p| p > bar)).map(|r| format!("{r} reads the message after the bar kept it")).collect();
    let bar_arm = pass.split("(Feeder::").find(|arm| arm.starts_with("Bar,")).unwrap_or("");
    if pass.matches("msg.take()").count() != 1 || !bar_arm.contains("msg.take()") {
        out.push("the message is taken outside the bar's arm".into());
    }
    out
}

/// The battery's alert, the hooks and the OSD compare a message with what they heard before, and
/// the bar's copy is still the previous one when they run: each reads the message in the pass,
/// before `Bar`, the one arm that takes it.
#[test]
fn a_feeder_sees_the_previous_value() {
    let files = production_files();
    let code = &file(&files, ROUTE).code;
    let order = feed_order(code);
    let pass = body_of(code, "fn on_bar_message(").expect("on_bar_message");
    assert_eq!(feed_faults(&order, pass), Vec::<String>::new());
    let bar = order.iter().position(|f| f == "Bar").unwrap();
    for feeder in ["Osd", "Hooks", "Battery"] {
        assert!(order.iter().position(|f| f == feeder).is_some_and(|p| p < bar), "{feeder} runs before the bar keeps the message");
        assert!(source::normalise(pass).contains(&format!("(Feeder::{feeder},Some(")), "{feeder} reads the message");
    }
}

const POINTER: &str = "crates/alpheus-daemon/src/wayland/input/pointer.rs";

/// What lets a wheel's carry cross between the bar and a popup, in the pointer glue's code.
pub fn wheel_faults(pointer: &str) -> Vec<&'static str> {
    let body = |head| body_of(pointer, head).unwrap_or("");
    let (popup, axis, bar) = (body("fn popup_surface_pointer("), body("fn bar_axis("), body("fn bar_event("));
    let mut out = Vec::new();
    if !popup.contains("app.popup.wheel_mut()") || !popup.contains("popup_pointer_kind(") {
        out.push("the popup's events do not go through its own wheel");
    }
    if popup.contains("app.wheel") || popup.contains("app.hwheel") {
        out.push("the popup's events reach the bar's wheel");
    }
    if axis.is_empty() || axis.contains("popup.wheel") {
        out.push("the bar's axis reaches the popup's wheel");
    }
    if !bar.contains("app.wheel.stop()") || !bar.contains("app.hwheel.stop()") {
        out.push("leaving the bar keeps a carry");
    }
    out
}

/// The bar and a popup each count their own notches: a popup's events never touch the bar's
/// accumulator, the bar's never the popup's, leaving the bar drops its carry and a popup opens
/// with an empty one.
#[test]
fn a_half_notch_never_carries_into_a_popup() {
    let files = production_files();
    assert_eq!(wheel_faults(&file(&files, POINTER).code), Vec::<&str>::new());
    let open = &file(&files, "crates/alpheus-daemon/src/shell/popup/open.rs").code;
    assert!(source::normalise(open).contains("wheel:Wheel::default()"), "a popup opens with an empty wheel");
}

/// The calls of `surface_id(` in `code` that come after a panic guard in their own function.
pub fn guarded_lookups(code: &str) -> usize {
    let guarded = |before: &str| before.contains("guarded(") || before.contains("catch_unwind");
    code.match_indices(".surface_id(").filter(|(at, _)| guarded(&code[code[..*at].rfind("fn ").unwrap_or(0)..*at])).count()
}

/// Whose surface an event is on is decided before any guard: the lookup holds no guard itself, and
/// every handler asks it before its first guarded call, so an owner's panic consumes that owner's
/// event and never answers for a bar.
#[test]
fn a_panicking_overlay_never_makes_a_bar_look_handled() {
    let files = production_files();
    let lookup = &file(&files, "crates/alpheus-daemon/src/wayland/surface_id.rs").code;
    assert!(!lookup.contains("guard") && !lookup.contains("catch_unwind"), "the lookup runs outside any guard");
    let callers: Vec<(&String, &Masked)> = files.iter().filter(|(_, m)| m.code.contains(".surface_id(")).collect();
    let calls: usize = callers.iter().map(|(_, m)| m.code.matches(".surface_id(").count()).sum();
    assert!(calls >= 5, "the handlers that route by the lookup were not found ({calls})");
    let late: Vec<&String> = callers.iter().filter(|(_, m)| guarded_lookups(&m.code) > 0).map(|(p, _)| *p).collect();
    assert_eq!(late, Vec::<&String>::new(), "a lookup inside or after a guard");
}

#[test]
fn the_text_rules_bite() {
    let body = "{ a(); b(); c(); }";
    assert_eq!(out_of_order(body, &["a(", "b(", "c("]), None);
    assert_eq!(out_of_order(body, &["b(", "a("]), Some("`a(` comes too early".into()));
    assert_eq!(out_of_order(body, &["a(", "d("]), Some("`d(` is gone".into()));
    assert_eq!(body_of("fn x() { 1 }\nfn y() { if a { 2 } }\nfn z() {}", "fn y("), Some("{ if a { 2 } }"));
    let watcher = |rest: &str| source::production(&format!("fn w() {{ let i = Inotify::new(); {rest} }}"));
    assert_eq!(watch_fault(&watcher("i.add(dir)")), None);
    assert_eq!(watch_fault(&watcher("i.add(dir.join(\"bar.toml\"))")), Some("names bar.toml"));
    assert_eq!(watch_fault(&watcher("BarConfig::load(p)")), Some("loads bar.toml"));
    assert_eq!(watch_fault(&source::production("fn f() { read(\"bar.toml\") }")), None, "a file that watches nothing may name it");
    let mut files = BTreeMap::new();
    files.insert(BUS_OWNER.to_string(), source::production("fn s() { SessionBus::at(a) }"));
    files.insert("crates/x/src/a.rs".to_string(), source::production("fn f() { SessionBus::session(); SessionBus::at(b); }"));
    files.insert("crates/x/src/b.rs".to_string(), source::production("// SessionBus::session()\nfn f() {}"));
    assert_eq!(bus_openings(&files), [("crates/x/src/a.rs".to_string(), 2)]);
    assert!(!catch_all("{ match r { A | B => 1, C => 2 } }"));
    for arm in ["{ match r { A => 1, _ => 2 } }", "{ match r { A | _ => 1 } }", "{ match r { _ | A => 1 } }"] {
        assert!(catch_all(arm), "{arm}");
    }
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(fixture_faults(&names(&["Sway", "Hyprland"]), &names(&["sway-tree.json", "hypr-clients.json"])).is_empty());
    assert_eq!(fixture_faults(&names(&["Sway", "Niri"]), &names(&["sway-tree.json", "river-x.json"])).len(), 2);
    let order = names(&["Osd", "Bar", "Failed"]);
    let pass = "{ match f { (Feeder::Osd, Some(m)) => a(m), (Feeder::Bar, _) => pass.msg.take(), (Feeder::Failed, _) => b(), _ => {} } }";
    assert!(feed_faults(&order, pass).is_empty());
    assert_eq!(feed_faults(&names(&["Bar", "Osd", "Failed"]), pass).len(), 1, "a reader after the bar");
    assert_eq!(feed_faults(&order, &pass.replace("a(m)", "pass.msg.take()")).len(), 1, "taken by another arm");
    assert_eq!(feed_order("const FEED_ORDER: [Feeder; 2] = [Feeder::Osd, Feeder::Bar];\nfn f() { Feeder::Quick }"), ["Osd", "Bar"]);
    let glue = |popup: &str, leave: &str| {
        format!(
            "fn bar_event(app: &mut App) {{ {leave} }}\nfn popup_surface_pointer(app: &mut App) {{ {popup} }}\nfn bar_axis(app: &mut App) {{ app.wheel.add(); }}"
        )
    };
    let (own, stop) = ("app.popup.wheel_mut().and_then(|w| popup_pointer_kind(w, k));", "app.wheel.stop(); app.hwheel.stop();");
    assert!(wheel_faults(&glue(own, stop)).is_empty());
    assert_eq!(wheel_faults(&glue("popup_pointer_kind(&mut app.wheel, k);", stop)).len(), 2);
    assert_eq!(wheel_faults(&glue(own, "app.wheel.stop();")), ["leaving the bar keeps a carry"]);
    assert_eq!(guarded_lookups("fn a(&self) { let id = self.surface_id(s); self.x_guarded(|| ()); }"), 0);
    assert_eq!(guarded_lookups("fn a(&self) { self.x_guarded(|| ()); }\nfn b(&self) { guarded(1, || self.surface_id(s)); }"), 1);
}
