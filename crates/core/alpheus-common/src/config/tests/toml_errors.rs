//! Tests of `toml_errors`: a quoted value is hidden whole.

use crate::config::toml_errors::unquoted;

#[test]
fn an_escaped_quote_does_not_end_the_hidden_value_and_the_text_after_it_stays() {
    assert_eq!(unquoted(r#"string "a\"b c", expected a list"#), r#"string "…", expected a list"#);
}
