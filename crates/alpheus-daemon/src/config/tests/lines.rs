//! A configuration error names its line.

use super::super::*;

#[test]
fn bar_unknown_key_names_its_line() {
    let said = BarConfig::from_text("[clock]\n\nmodles = []\n").unwrap_err();
    assert!(said.starts_with("unknown field `modles`") && said.ends_with(", line 3"), "{said}");
}

#[test]
fn bar_value_error_names_its_line_without_the_value() {
    let said = BarConfig::from_text("\n[notifications]\nwidth = \"secret\"\n").unwrap_err();
    assert!(said.ends_with(", line 3") && !said.contains("secret"), "{said}");
}

#[test]
fn bar_parse_error_names_its_line() {
    let said = BarConfig::from_text("height = 30\nwidth = \n").unwrap_err();
    assert!(said.ends_with(", line 2"), "{said}");
}
