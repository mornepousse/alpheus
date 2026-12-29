//! What a whole `bar.toml` gives for `shield_config.rs`.

use crate::bar::bar_config::BarConfig;
use crate::commands::shield_config::ShieldConfig;

fn shield_text() -> &'static str {
    r#"
[shield]
flag = "/var/lib/test-shield/on"
on = ["pkexec", "/x/helper", "on"]
off = ["pkexec", "/x/helper", "off"]
allow = ["pkexec", "/x/helper", "allow", "{id}"]
"#
}

#[test]
fn shield_is_empty_by_default() {
    let d = BarConfig::default();
    assert_eq!(d.shield, ShieldConfig::default());
    assert!(!d.shield.configured());
    assert!(!BarConfig::from_text("").unwrap().shield.configured());
}

#[test]
fn the_shield_table_is_read_as_configured_only_when_it_is_whole() {
    let c = BarConfig::from_text(shield_text()).unwrap();
    assert!(c.shield.configured());
    assert_eq!(c.shield.flag, "/var/lib/test-shield/on");
    assert_eq!(alpheus_common::exec::argv::words(c.shield.blocked.as_ref()), ["usbguard", "list-devices", "--blocked"]);
    assert_eq!(c.shield.on_body(), "Protections for public networks are on.");
    assert_eq!(c.shield.off_body(), "Back to the usual settings.");
    let c = BarConfig::from_text(&format!("{}blocked = []\non_text = \"Up\"\n", shield_text())).unwrap();
    assert!(c.shield.blocked.is_none());
    assert_eq!(c.shield.on_body(), "Up");
    // Only some of the three: not configured (startup warns).
    let c = BarConfig::from_text("[shield]\nflag = \"/a/b\"\n").unwrap();
    assert!(!c.shield.configured());
    assert!(BarConfig::from_text("[shield]\nbogus = 1\n").is_err(), "unknown keys refused");
}

#[test]
fn shield_hard_checks_refuse_the_file() {
    let with = |extra: &str| format!("{}{extra}", shield_text().replace("allow = [\"pkexec\", \"/x/helper\", \"allow\", \"{id}\"]\n", ""));
    let err = |t: String| BarConfig::from_text(&t).unwrap_err();
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "relative/flag")).contains("shield.flag"));
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "/")).contains("shield.flag"), "no file name");
    // A trailing slash names a directory (`Path::file_name` ignores it).
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "/var/lib/test-shield/on/")).contains("shield.flag"));
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "/var/lib/test-shield//")).contains("shield.flag"));
    assert!(err(with("allow = [\"x\", \"--id={id}\"]\n")).contains("shield.allow"), "allow_with_a_partial_placeholder_is_refused");
    assert!(err(with("allow = [\"x\", \"{id}\", \"{id}\"]\n")).contains("shield.allow"));
    assert!(err(with("allow = [\"x\"]\n")).contains("shield.allow"), "absent {{id}}");
    assert!(BarConfig::from_text(&with("allow = []\n")).is_ok(), "no allow: list only");
    assert!(err(with(&format!("on_text = \"{}\"\n", "a".repeat(300)))).contains("shield.on_text"));
    assert!(err(with("off_text = \"a\\nb\"\n")).contains("shield.off_text"));
    // Every control character, not only the line breaks (the text is shown in a bubble).
    // and the format characters that reorder or hide text (bidi controls, zero width, soft hyphen, BOM).
    for c in ["\\t", "\\u001b", "\\u007f", "\\u0085", "\\u202e", "\\u2066", "\\u200b", "\\u00ad", "\\ufeff", "\\u2060"] {
        assert!(err(with(&format!("on_text = \"a{c}b\"\n"))).contains("shield.on_text"), "{c}");
        assert!(err(with(&format!("off_text = \"a{c}b\"\n"))).contains("shield.off_text"), "{c}");
    }
    assert_eq!(
        err(shield_text().replace("\"/x/helper\", \"on\"", "\"\", \"on\"").replace("\"pkexec\", \"\"", "\" \", \"\"")),
        "a command's program is blank, line 4"
    );
    assert_eq!(err(shield_text().replace("\"off\"]", "\"o\\u0000ff\"]")), "an argument of a command holds a NUL, line 5");
}
