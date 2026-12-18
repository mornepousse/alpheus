use super::*;
use crate::settings::keys::{self, KEYS};

fn row(path: &str, origin: Origin, value: &str, file_value: Option<&str>, note: Option<&str>) -> Row {
    Row { key: keys::key(path).unwrap(), origin, value: value.into(), file_value: file_value.map(Into::into), note: note.map(Into::into) }
}

fn body(rows: Vec<Row>) -> SettingsBody {
    SettingsBody { rows, shield: true, stt: false }
}

#[test]
fn a_body_round_trips_with_every_origin() {
    let b = body(vec![
        row("height", Origin::Saved, "26", Some("24"), None),
        row("font.family", Origin::File, "\"Example Sans\"", None, None),
        row("font.size", Origin::Default, "14.0", None, None),
        row("clock.format", Origin::Stale, "\"%H:%M\"", Some("\"%R\""), Some("not applied: a bad format")),
        row("modules", Origin::Saved, "[\"clock\", \"power\"]", None, Some("restarts the bar")),
    ]);
    let text = encode(&b).unwrap();
    assert!(text.starts_with("shield yes\nstt no\nheight\tsaved\t26\t24\n"), "{text}");
    assert_eq!(decode(&text), Ok(b));
    for flags in [(false, false), (true, true), (false, true)] {
        let b = SettingsBody { rows: vec![], shield: flags.0, stt: flags.1 };
        assert_eq!(decode(&encode(&b).unwrap()), Ok(b));
    }
    let full = body(KEYS.iter().map(|k| row(k.path, Origin::Default, "1", None, None)).collect());
    assert_eq!(decode(&encode(&full).unwrap()), Ok(full));
}

#[test]
fn a_value_with_a_tab_cannot_add_a_field() {
    let rules = list(&["a\tb".to_string(), "c\nd".to_string()]);
    assert!(!rules.contains('\t') && !rules.contains('\n'), "{rules:?}");
    let value = format!("[{{ app = {}, action = \"mute\" }}]", quote("a\tb"));
    let b = body(vec![row("notifications.rules", Origin::Saved, &value, None, None)]);
    let text = encode(&b).unwrap();
    assert_eq!(text.matches('\t').count(), 2, "{text:?}");
    let back = decode(&text).unwrap();
    assert_eq!(back.rows[0].value, value);
    assert_eq!(back.rows[0].file_value, None);
    // A raw tab or newline in any field is refused by the encoder, never written.
    for bad in ["a\tb", "a\nb", "a\u{0}b"] {
        assert!(encode(&body(vec![row("height", Origin::Saved, bad, None, None)])).is_err(), "{bad:?}");
        assert!(encode(&body(vec![row("height", Origin::Saved, "1", Some(bad), None)])).is_err(), "{bad:?}");
        assert!(encode(&body(vec![row("height", Origin::Saved, "1", None, Some(bad))])).is_err(), "{bad:?}");
    }
    assert!(encode(&body(vec![row("height", Origin::Saved, "", None, None)])).is_err(), "an empty value");
    assert!(decode("shield no\nstt no\nheight\tsaved\t1\t2\tnote\textra\n").is_err(), "a sixth field");
}

#[test]
fn an_unknown_key_line_is_refused() {
    let ok = "shield no\nstt no\nheight\tsaved\t26\n";
    assert!(decode(ok).is_ok());
    for bad in [
        "shield no\nstt no\nnope\tsaved\t26\n",
        "shield no\nstt no\nheight\tsomewhere\t26\n",
        "shield no\nstt no\nheight\tsaved\n",
        "shield no\nstt no\nheight\tsaved\t\n",
        "shield no\nstt no\n\nheight\tsaved\t26\n",
        "stt no\nshield no\nheight\tsaved\t26\n",
        "shield no\nheight\tsaved\t26\n",
        "shield maybe\nstt no\n",
        "height\tsaved\t26\n",
        "",
    ] {
        assert!(decode(bad).is_err(), "{bad:?}");
    }
    assert!(decode(&format!("shield no\nstt no\nheight\tsaved\t{}\n", "9".repeat(MAX_LINE))).is_err(), "a line over its cap");
}

#[test]
fn at_most_one_line_per_key() {
    assert!(decode("shield no\nstt no\nheight\tsaved\t26\nheight\tfile\t24\n").is_err());
    let twice = body(vec![row("height", Origin::Saved, "1", None, None), row("height", Origin::Saved, "2", None, None)]);
    assert!(encode(&twice).is_err());
}

#[test]
fn apps_round_trip_and_over_32_is_refused() {
    let apps: Vec<String> = ["Fictional Chat", "Example Mail", "café ☕"].map(Into::into).into();
    assert_eq!(encode_apps(&apps).unwrap(), "Fictional Chat\nExample Mail\ncafé ☕\n");
    assert_eq!(decode_apps(&encode_apps(&apps).unwrap()), Ok(apps));
    assert_eq!(decode_apps(&encode_apps(&[]).unwrap()), Ok(vec![]));
    let many: Vec<String> = (0..MAX_APPS).map(|i| format!("App {i}")).collect();
    assert_eq!(decode_apps(&encode_apps(&many).unwrap()), Ok(many.clone()));
    let mut over = many;
    over.push("One more".into());
    assert!(encode_apps(&over).is_err());
    assert!(decode_apps(&over.join("\n")).is_err());
    assert!(encode_apps(&["a\nb".into()]).is_err(), "a name never carries a line break");
    assert!(encode_apps(&["a".into(), "a".into()]).is_err(), "each once");
    assert!(decode_apps("a\n\nb").is_err(), "no empty line");
    assert!(decode_apps("a\na").is_err());
}

#[test]
fn quote_and_list_parse_back_with_toml() {
    for s in ["plain", "", "a\"b", "back\\slash", "tab\there", "line\nbreak", "cr\rx", "\u{8}\u{c}\u{1b}\u{7f}", "café ☕ 日本", "[x]=#"]
    {
        let q = quote(s);
        assert!(!q.contains(['\t', '\n', '\r']) && q.starts_with('"') && q.ends_with('"'), "{q:?}");
        let t: toml::Table = toml::from_str(&format!("v = {q}")).unwrap_or_else(|e| panic!("{s:?} -> {q:?}: {e}"));
        assert_eq!(t["v"].as_str(), Some(s), "{q:?}");
    }
    let items: Vec<String> = ["a", "b\"c", "d\te"].map(Into::into).into();
    let l = list(&items);
    assert!(l.starts_with("[\"a\", ") && !l.contains('\t'), "{l}");
    let t: toml::Table = toml::from_str(&format!("v = {l}")).unwrap();
    let back: Vec<&str> = t["v"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(back, ["a", "b\"c", "d\te"]);
    assert_eq!(list(&[]), "[]");
}
