//! Inline Math Notes evaluation (`Ctrl+=`) powered by `alpheus-launcher-kit::calc`.
//!
//! Collects local variable assignments (`name = expr`) from lines above the caret, substitutes
//! whole-identifier references in the current line's expression, evaluates it and returns the
//! range + formatted answer (` = <value>`). Pure, bounded, no I/O, never logs.
//! See: docs/features/notes.md

use crate::text::marks::line_around;
use alpheus_launcher_kit::calc::evaluate::evaluate;
use std::ops::Range;

/// Most variable definitions read from lines above the caret.
pub const MAX_VARS: usize = 32;

/// Evaluates the mathematical expression on the logical line holding `caret`.
///
/// Supported shapes on the active line:
/// - `expr` → appends ` = <answer>`
/// - `expr =` or `expr = <old>` → replaces from `=` to end of line with `= <answer>`
/// - `var = expr` or `var = expr = <old>` → appends/updates `= <answer>` after `expr`
///
/// Returns `(byte_range_to_replace, replacement_text)` in pad coordinates, or `None` if the line
/// does not evaluate cleanly.
pub fn evaluate_line(text: &str, caret: usize) -> Option<(Range<usize>, String)> {
    let line_range = line_around(text, caret);
    let line = text.get(line_range.clone())?;
    let vars = collect_vars(text.get(..line_range.start).unwrap_or(""));

    let (expr_part, replace_from, spaced_eq) = split_active_line(line)?;
    let substituted = substitute_vars(expr_part.trim(), &vars);
    let answer = evaluate(&substituted)?.ok()?;

    let replacement = if spaced_eq { format!(" = {}", answer.text) } else { format!("= {}", answer.text) };
    Some(((line_range.start + replace_from)..line_range.end, replacement))
}

/// Splits the active line into `(expression_to_eval, replace_from_byte, needs_leading_space)`.
fn split_active_line(line: &str) -> Option<(&str, usize, bool)> {
    let trimmed_end = line.trim_end_matches(' ');
    if trimmed_end.is_empty() {
        return None;
    }
    // Check if the line starts with `<ident> = <rest>`.
    if let Some((_name, rhs_start)) = split_assignment(trimmed_end) {
        let rhs = trimmed_end.get(rhs_start..)?;
        if let Some(eq_rel) = rhs.find('=') {
            let expr = rhs.get(..eq_rel)?.trim();
            if expr.is_empty() {
                return None;
            }
            return Some((expr, rhs_start + eq_rel, false));
        }
        let expr = rhs.trim();
        if expr.is_empty() {
            return None;
        }
        return Some((expr, trimmed_end.len(), true));
    }
    // Plain expression, optionally followed by `=` or `= old_result`.
    if let Some(eq_pos) = trimmed_end.find('=') {
        let expr = trimmed_end.get(..eq_pos)?.trim();
        if expr.is_empty() {
            return None;
        }
        return Some((expr, eq_pos, false));
    }
    Some((trimmed_end, trimmed_end.len(), true))
}

/// Collects up to `MAX_VARS` `(lowercase_name, evaluated_value)` bindings from lines above.
fn collect_vars(above: &str) -> Vec<(String, String)> {
    let mut vars: Vec<(String, String)> = Vec::new();
    for line in above.split('\n') {
        let Some((name, rhs_start)) = split_assignment(line.trim_end_matches(' ')) else {
            continue;
        };
        let Some(rhs_full) = line.get(rhs_start..) else { continue };
        // If the assignment line already has a second `= answer`, evaluate the expression before it.
        let rhs = match rhs_full.find('=') {
            Some(pos) => rhs_full.get(..pos).unwrap_or("").trim(),
            None => rhs_full.trim(),
        };
        if rhs.is_empty() {
            continue;
        }
        let substituted = substitute_vars(rhs, &vars);
        let Some(Ok(answer)) = evaluate(&substituted) else {
            continue;
        };
        let key = name.to_ascii_lowercase();
        if let Some((_, val)) = vars.iter_mut().find(|(k, _)| *k == key) {
            *val = answer.text;
        } else if vars.len() < MAX_VARS {
            vars.push((key, answer.text));
        }
    }
    vars
}

/// Parses `<spaces><ident><spaces>=<rhs>`, returning `(ident, rhs_start_byte)`.
fn split_assignment(line: &str) -> Option<(&str, usize)> {
    let eq = line.find('=')?;
    let lhs = line.get(..eq)?.trim();
    if !is_ident(lhs) {
        return None;
    }
    Some((lhs, eq + 1))
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return false };
    (first.is_ascii_alphabetic() || first == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Replaces whole-identifier variable occurrences (case-insensitive) in `expr` with `(value)`.
fn substitute_vars(expr: &str, vars: &[(String, String)]) -> String {
    if vars.is_empty() {
        return expr.to_string();
    }
    let mut out = String::with_capacity(expr.len());
    let mut i = 0usize;
    while let Some(rest) = expr.get(i..) {
        let Some(ch) = rest.chars().next() else { break };
        if ch.is_ascii_alphabetic() || ch == '_' {
            let len = rest.bytes().take_while(|&b| b.is_ascii_alphanumeric() || b == b'_').count();
            let word = rest.get(..len).unwrap_or("");
            let lower = word.to_ascii_lowercase();
            // Do not replace function calls like `sqrt(...)` even if a variable shares the name.
            let is_call = rest.get(len..).is_some_and(|after| after.trim_start().starts_with('('));
            if !is_call && let Some((_, val)) = vars.iter().find(|(k, _)| *k == lower) {
                out.push('(');
                out.push_str(val);
                out.push(')');
            } else {
                out.push_str(word);
            }
            i += len;
        } else {
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, caret: usize) -> Option<String> {
        let (range, with) = evaluate_line(text, caret)?;
        let mut out = String::new();
        out.push_str(text.get(..range.start)?);
        out.push_str(&with);
        out.push_str(text.get(range.end..)?);
        Some(out)
    }

    #[test]
    fn evaluates_plain_trailing_eq_and_re_evaluates_existing_result() {
        assert_eq!(apply("450 + 20%", 0).as_deref(), Some("450 + 20% = 540"));
        assert_eq!(apply("12 * 4 =", 0).as_deref(), Some("12 * 4 = 48"));
        assert_eq!(apply("12 * 5 = 48", 0).as_deref(), Some("12 * 5 = 60"));
        assert_eq!(apply("not math at all", 0), None);
    }

    #[test]
    fn evaluates_with_local_variables_from_lines_above() {
        let note = "\
# Weekend budget
train = 84 * 2 = 168
hotel = 115 * 2
repas = 120
(train + hotel + repas) / 2 =";
        let end = note.len();
        let updated = apply(note, end).expect("evaluated");
        assert!(updated.ends_with("(train + hotel + repas) / 2 = 259"), "{updated}");
    }

    #[test]
    fn whole_identifier_substitution_does_not_corrupt_substrings_or_calls() {
        let vars = vec![("tax".into(), "20".into()), ("sqrt".into(), "99".into())];
        assert_eq!(substitute_vars("tax + syntax + sqrt(16)", &vars), "(20) + syntax + sqrt(16)");
    }
}
