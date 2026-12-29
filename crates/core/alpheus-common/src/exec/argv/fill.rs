//! Filling the placeholders of a command.
//!
//! Never: run a shell, or split a value: whatever it holds, a value stays inside one argument.

/// `template` with each element that is exactly one of `values`' placeholders replaced by its value,
/// whole: a placeholder inside a longer element stays as written.
pub(super) fn whole(template: &[String], values: &[(&str, &str)]) -> Vec<String> {
    let filled = |element: &String| {
        let value = values.iter().find(|(placeholder, _)| element == placeholder);
        value.map_or_else(|| element.clone(), |(_, value)| (*value).to_string())
    };
    template.iter().map(filled).collect()
}

/// Replaces each placeholder of `values` (e.g. `{workspace}`, `{tab}`) in a
/// single pass over `template` (the file's text, never the
/// already-substituted result): a value that would literally contain a
/// placeholder (unlikely, but possible) is never run back through the mill.
pub fn substitute(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    'next: while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let from_the_brace = &rest[i..];
        for (placeholder, value) in values {
            if let Some(after) = from_the_brace.strip_prefix(placeholder) {
                out.push_str(value);
                rest = after;
                continue 'next;
            }
        }
        // A brace that opens no placeholder: copied as-is.
        out.push('{');
        rest = &from_the_brace[1..];
    }
    out.push_str(rest);
    out
}
