//! Tests of the failed units' parser.

use crate::diagnostics::units::*;

#[test]
fn a_long_valid_unit_name_is_kept_whole() {
    let name = format!("{}.service", "a".repeat(240));
    let json = format!(r#"[{{"unit":"{name}","load":"loaded","active":"failed","sub":"failed","description":"d"}}]"#);
    let units = parse_failed(json.as_bytes()).unwrap();
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].unit, name);
}

#[test]
fn failed_units_from_recorded_json() {
    let units = parse_failed(include_bytes!("../../../tests/fixtures/diag-failed-system.json")).unwrap();
    assert_eq!(units.len(), 3);
    assert_eq!(
        units[0],
        FailedUnit {
            unit: "example-sync.service".into(),
            load: "loaded".into(),
            active: "failed".into(),
            sub: "failed".into(),
            description: "Example sync job".into(),
        }
    );
    assert_eq!(units[1].unit, "mnt-data.mount");
    assert_eq!(units[2].description, "Example app with hostile text", "controls and bidi removed");
    assert_eq!(parse_failed(include_bytes!("../../../tests/fixtures/diag-failed-empty.json")), Ok(vec![]));
    assert!(parse_failed(b"not json").is_err());
    assert!(parse_failed(b"{}").is_err(), "an object is not a list");
}

#[test]
fn units_with_invalid_names_are_dropped_and_the_list_is_bounded() {
    let json = br#"[{"unit":"--now","active":"failed"},{"unit":"a b.service"},{"unit":"-.mount","load":"loaded","active":"failed","sub":"failed"},{"description":"no unit"}]"#;
    let units = parse_failed(json).unwrap();
    assert_eq!(units.iter().map(|u| u.unit.as_str()).collect::<Vec<_>>(), ["-.mount"]);
    let many: Vec<String> = (0..300).map(|i| format!(r#"{{"unit":"u{i}.service"}}"#)).collect();
    let big = format!("[{}]", many.join(","));
    assert_eq!(parse_failed(big.as_bytes()).unwrap().len(), MAX_UNITS);
    let long = format!(r#"[{{"unit":"a.service","description":"{}"}}]"#, "d".repeat(300));
    assert_eq!(parse_failed(long.as_bytes()).unwrap()[0].description.chars().count(), 200);
}
