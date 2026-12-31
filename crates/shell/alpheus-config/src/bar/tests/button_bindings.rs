//! What a whole `bar.toml` gives for `button_bindings.rs`.

use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::commands::binding::Binding;
use crate::commands::button_bindings::BINDING_ARGV_MAX;
use crate::commands::verb::Verb;

#[test]
fn bindings_default_empty_and_tooltips_on() {
    let d = BarConfig::default();
    assert!(d.bindings.is_empty());
    assert!(d.tooltips);
    let c = BarConfig::from_text("").unwrap();
    assert!(c.bindings.is_empty() && c.tooltips, "an empty file is the defaults");
}

#[test]
fn a_binding_parses_as_argv_or_verb() {
    let c = BarConfig::from_text("[bindings.volume]\nright = [\"pavucontrol\"]\nwheel_up = \"none\"\nleft = \"open_tab\"").unwrap();
    let b = &c.bindings[&ModuleId::Volume];
    assert_eq!(b.right, Some(Binding::Command(alpheus_common::exec::argv::Argv::fixed(&["pavucontrol"]))));
    assert_eq!(b.wheel_up, Some(Binding::Verb(Verb::None)));
    assert_eq!(b.left, Some(Binding::Verb(Verb::OpenTab)));
    assert_eq!((&b.middle, &b.wheel_down), (&None, &None), "a button left out keeps today's behaviour");
    assert_eq!(c.bindings.len(), 1);
}

#[test]
fn the_binding_table() {
    type Row<'a> = (String, Option<Vec<&'a str>>, Vec<&'a str>);
    let argv = |items: &[&str]| format!("[{}]", items.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>().join(", "));
    let on = |module: &str, items: &[&str]| format!("[bindings.{module}]\nright = {}", argv(items));
    let with = |modules: &str, module: &str, verb: &str| format!("modules = [{modules}]\n[bindings.{module}]\nmiddle = \"{verb}\"");
    let all = "\"volume\", \"battery\", \"clock\", \"quick\", \"notifications\"";
    let no_quick = "\"volume\", \"battery\", \"clock\", \"notifications\"";
    let sixteen = vec!["x"; BINDING_ARGV_MAX];
    let seventeen = vec!["x"; BINDING_ARGV_MAX + 1];
    // text, then the words its error holds (None: the file is accepted), then the words it must not echo.
    let unbindable = ["tray", "workspaces", "custom", "osd", "quick", "displays"];
    let keys: Vec<String> = unbindable.iter().map(|m| format!("bindings.{m}")).collect();
    let mut rows: Vec<Row> = vec![
        ("[bindings.volume]\nright = []".into(), Some(vec!["use none to silence a button", "line 2"]), vec![]), // [] points to the verb "none"
        ("[bindings.volume]\nright = [\" \"]".into(), Some(vec!["a command's program is blank, line 2"]), vec![]),
        ("[bindings.clock]\nwheel_down = [\"\"]".into(), Some(vec!["a command's program is blank, line 2"]), vec![]),
        ("[bindings.nowhere]\nright = [\"x\"]".into(), Some(vec!["nowhere"]), vec![]),
        ("[bindings.volume]\nright = \"explode\"".into(), Some(vec!["verb", "open_tab"]), vec![]), // names the accepted list
        ("[bindings.volume]\nscroll = [\"x\"]".into(), Some(vec!["scroll"]), vec![]),
        ("[bindings.volume]\nright = 3".into(), Some(vec![]), vec![]), // neither a string nor a list
        (on("volume", &sixteen), None, vec![]),
        (on("volume", &seventeen), Some(vec!["bindings.volume.right"]), vec![]),
        ("[bindings.volume]\nright = [\"x\", \"a\\u0000b\"]".into(), Some(vec!["an argument of a command holds a NUL, line 2"]), vec![]),
        (on("clock", &["x", "{tab}"]), Some(vec!["bindings.clock.right"]), vec![]), // the clock has no tab
        (on("volume", &["x", "{tab}"]), None, vec![]),                              // the volume has the sound tab
        (on("volume", &["x", "{tab}", "{tab}"]), Some(vec![]), vec![]),             // twice
        (on("volume", &["x", "x{tab}"]), Some(vec![]), vec![]),                     // inside an argument
        (on("volume", &["{tab}"]), Some(vec![]), vec![]),                           // as the program
        (on("clock", &["x", "{output}"]), None, vec![]),                            // once
        (on("clock", &["x", "{output}", "{output}"]), Some(vec![]), vec![]),        // twice
        (on("clock", &["{output}"]), Some(vec![]), vec![]),                         // as the program
        (with(all, "failed", "popup"), Some(vec!["bindings.failed.middle"]), vec![]), // the failed count has no popup
        (with(no_quick, "battery", "popup"), Some(vec!["bindings.battery.middle"]), vec![]), // the battery's popup is the quick panel too
        (with(no_quick, "volume", "popup"), Some(vec!["bindings.volume.middle"]), vec![]), // the volume's popup is the quick panel
        (with(all, "volume", "popup"), None, vec![]),
        (with(no_quick, "clock", "popup"), None, vec![]), // the calendar needs no quick panel
        (with(no_quick, "clock", "quick"), Some(vec!["bindings.clock.middle"]), vec![]),
        (with(all, "clock", "quick"), None, vec![]),
        (with(all, "clock", "open_tab"), Some(vec!["bindings.clock.middle"]), vec![]), // the clock has no tab
        (with(all, "battery", "open_tab"), None, vec![]),
        (with("\"clock\"", "clock", "dnd"), Some(vec!["bindings.clock.middle"]), vec![]),
        (with(all, "clock", "dnd"), None, vec![]),
        ("modules = [\"clock\"]\n[bindings.volume]\nright = [\"pavucontrol\"]".into(), None, vec![]), // an absent module is accepted
        // The error never holds the command.
        ("[bindings.volume]\nright = [\"secret-tool\", \"\\u0000\"]".into(), Some(vec![]), vec!["secret-tool"]),
        // {tab} on a tab-less module reads plainly.
        ("[bindings.clock]\nright = [\"secret-tool\", \"{tab}\"]".into(), Some(vec!["not accepted"]), vec!["secret-tool"]),
        // A command written as a string is an unknown verb: serde would echo it whole.
        ("[bindings.volume]\nright = \"secret-tool --token\"".into(), Some(vec!["open_tab"]), vec!["secret-tool"]),
        ("[bindings.volume]\nright = [\"secret-tool\", 3]".into(), Some(vec!["string"]), vec!["secret-tool", "3"]),
    ];
    for verb in ["none", "launcher", "mute"] {
        rows.push((with("\"clock\"", "clock", verb), None, vec![])); // needs nothing
    }
    for (m, key) in unbindable.iter().zip(&keys) {
        rows.push((on(m, &["x"]), Some(vec![key]), vec![]));
    }
    for m in ModuleId::ALL {
        let unbindable =
            matches!(m, ModuleId::Workspaces | ModuleId::Tray | ModuleId::Custom | ModuleId::Osd | ModuleId::Quick | ModuleId::Displays);
        assert_eq!(m.bindable(), !unbindable, "{m:?}");
        if m.bindable() {
            rows.push((on(m.name(), &["x"]), None, vec![]));
        }
    }
    for (text, holds, never) in rows {
        let got = BarConfig::from_text(&text);
        match holds {
            None => assert!(got.is_ok(), "{text:?}: {got:?}"),
            Some(words) => {
                let e = got.expect_err(&text);
                assert!(words.iter().all(|w| e.contains(w)), "{text:?}: {e:?} holds {words:?}");
                assert!(never.iter().all(|w| !e.contains(w)), "{text:?}: {e:?} never holds {never:?}");
            }
        }
    }
    // An absent module's binding is accepted and kept, not dropped.
    let absent = BarConfig::from_text("modules = [\"clock\"]\n[bindings.volume]\nright = [\"pavucontrol\"]").unwrap();
    assert!(absent.bindings.contains_key(&ModuleId::Volume));
}
