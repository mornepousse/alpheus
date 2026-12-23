//! Filling the placeholders of an argv template.
//!
//! Never: put a value inside a longer element or run a shell: a placeholder is one whole element, so
//! a value with spaces or a leading dash stays one argument.

/// `template` with each element that is exactly one of `values`' placeholders replaced by its value,
/// whole: a placeholder inside a longer element stays as written (a caller that reads templates from a file refuses one at the read).
pub fn fill(template: &[String], values: &[(&str, &str)]) -> Vec<String> {
    let mut argv = Vec::with_capacity(template.len());
    for element in template {
        let mut filled = element.clone();
        for (placeholder, value) in values {
            if element == placeholder {
                filled = (*value).to_string();
            }
        }
        argv.push(filled);
    }
    argv
}

#[cfg(test)]
mod tests {
    use super::fill;

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_whole_element_is_replaced_and_stays_one_argument() {
        let out = fill(&argv(&["tool", "{a}", "x{a}"]), &[("{a}", "/run/a b/-c")]);
        assert_eq!(out, argv(&["tool", "/run/a b/-c", "x{a}"]));
    }
}
