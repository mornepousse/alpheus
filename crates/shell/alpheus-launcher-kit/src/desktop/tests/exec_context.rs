//! The tests of `desktop/exec_context.rs`.

use super::testing::*;
use crate::desktop::bad_exec::BadExec;
use crate::desktop::exec_context::{ExecContext, exec_argv};
use std::path::Path;

fn ctx<'a>(name: &'a str, icon: Option<&'a str>) -> ExecContext<'a> {
    ExecContext { name, icon, path: Path::new("/apps/example.desktop") }
}

#[test]
fn exec_quoting_follows_the_spec() {
    let e = shown("quoted-exec.desktop", &plain_env());
    assert_eq!(
        e.exec, r#""/opt/Example App/bin/example" --title "Hello \"World\"" --price "\$5" --path "C:\\tmp" %u"#,
        "string escapes decoded first, quoting left to exec_argv"
    );
    let argv = strings(&["/opt/Example App/bin/example", "--title", "Hello \"World\"", "--price", "$5", "--path", r"C:\tmp"]);
    assert_eq!(exec_argv(&e.exec, &ctx("Quoted", None)), Ok(argv));
}

#[test]
fn field_codes_expand_or_disappear() {
    let e = shown("field-codes.desktop", &plain_env());
    let path = e.path.to_str().unwrap();
    let with_icon = ExecContext { name: &e.name, icon: e.icon.as_deref(), path: &e.path };
    assert_eq!(
        exec_argv(&e.exec, &with_icon),
        Ok(strings(&["example-viewer", "--icon", "example-icon", "--name", "Field Codes", "--from", path, "--percent", "100%", "--file="]))
    );
    let without = ExecContext { icon: None, ..with_icon };
    assert_eq!(
        exec_argv(&e.exec, &without),
        Ok(strings(&["example-viewer", "--name", "Field Codes", "--from", path, "--percent", "100%", "--file="]))
    );
}

#[test]
fn bad_exec_values_are_refused() {
    let c = ctx("X", Some("x"));
    for (exec, needle) in [
        ("example %z", "%z"),
        ("example \"unterminated", "unterminated"),
        ("example 100%", "lone %"),
        ("", "no program"),
        ("   ", "no program"),
        ("%f", "no program"),
        ("example --icon=%i", "%i"),
    ] {
        let BadExec(m) = exec_argv(exec, &c).unwrap_err();
        assert!(m.contains(needle), "{exec:?}: {m}");
    }
    let m = verdict("broken-bad-exec.desktop", &plain_env()).unwrap_err();
    assert!(m.contains("%z"), "{m}");
}

#[test]
fn exec_keeps_quoted_empty_arguments_and_splits_on_tabs() {
    let c = ctx("X", None);
    assert_eq!(exec_argv("prog \"\"\t--flag  last", &c), Ok(strings(&["prog", "", "--flag", "last"])));
    assert_eq!(exec_argv("prog --opt=\"a b\"", &c), Ok(strings(&["prog", "--opt=a b"])));
    assert_eq!(exec_argv("prog ''", &c), Ok(strings(&["prog", ""])), "an explicit empty argument stays");
}

/// The Desktop Entry spec's quoting is stricter than what GLib and KDE accept; real files
/// follow the latter (g_shell_parse_argv), so does the launcher.
#[test]
fn exec_follows_glib_quoting_and_field_codes_in_double_quotes() {
    let c = ctx("Field Codes", None);
    assert_eq!(exec_argv("sh -c 'foo bar'", &c), Ok(strings(&["sh", "-c", "foo bar"])));
    assert_eq!(
        exec_argv("sh -c 'date +%H; echo \"$HOME\" \\'", &c),
        Ok(strings(&["sh", "-c", "date +%H; echo \"$HOME\" \\"])),
        "single quotes: literal, field codes and backslashes included"
    );
    assert_eq!(exec_argv("prog \"%u\" \"--name=%c\" \"%%\"", &c), Ok(strings(&["prog", "--name=Field Codes", "%"])));
    assert_eq!(exec_argv("prog it\\'s a\\ b", &c), Ok(strings(&["prog", "it's", "a b"])), "backslash outside quotes");
    assert_eq!(exec_argv("prog 'a'\"b\"c", &c), Ok(strings(&["prog", "abc"])));
    for (exec, needle) in [("prog 'open", "unterminated"), ("prog \"%i\"", "%i"), ("prog \\", "lone \\"), ("prog \"%z\"", "%z")] {
        let BadExec(m) = exec_argv(exec, &c).unwrap_err();
        assert!(m.contains(needle), "{exec:?}: {m}");
    }
}
