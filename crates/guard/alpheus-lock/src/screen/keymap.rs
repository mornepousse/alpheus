//! XKB keyboard layout names extracted from the compositor's keymap. Pure.
//!
//! Parses `name[groupN]="...";` entries from `XKB_KEYMAP_FORMAT_TEXT_V1` text (as delivered by
//! `smithay_client_toolkit::seat::keyboard::Keymap::as_string`) and shortens them with the same
//! rule as the bar (`English (US)` → `us`, `French (AZERTY)` → `fr`).

/// Maximum number of XKB groups parsed (XKB itself caps at 4; generous ceiling against malformed input).
const MAX_GROUPS: usize = 16;

/// Short layout label matching the bar's `short_layout`: two or three ASCII letters inside the
/// last parentheses (`English (US)` → `us`), else the first two characters lowercased
/// (`French (AZERTY)` → `fr`).
pub fn short_layout(name: &str) -> String {
    let trimmed = name.trim();
    let inner = trimmed.rsplit_once('(').and_then(|(_, rest)| rest.split_once(')')).map(|(inner, _)| inner.trim());
    match inner {
        Some(code) if (2..=3).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphabetic()) => code.to_ascii_lowercase(),
        _ => trimmed.chars().take(2).flat_map(char::to_lowercase).collect(),
    }
}

/// Extracts short layout names ordered by 0-based XKB group index from `XKB_KEYMAP_FORMAT_TEXT_V1`.
///
/// Missing or malformed entries are skipped without panicking.
pub fn parse_xkb_layouts(keymap: &str) -> Vec<String> {
    let mut slots: Vec<Option<String>> = Vec::new();
    for (at, _) in keymap.match_indices("name") {
        // Require a non-identifier character before `name` so `rename[...]` cannot match.
        if at > 0 && keymap.as_bytes().get(at - 1).is_some_and(u8::is_ascii_alphanumeric) {
            continue;
        }
        let Some((group_1based, name)) = parse_group_entry(&keymap[at..]) else { continue };
        if group_1based == 0 || group_1based > MAX_GROUPS {
            continue;
        }
        let idx = group_1based - 1;
        if slots.len() <= idx {
            slots.resize(idx + 1, None);
        }
        let short = short_layout(&name);
        if !short.is_empty()
            && let Some(slot) = slots.get_mut(idx)
        {
            *slot = Some(short);
        }
    }
    slots.into_iter().map(Option::unwrap_or_default).collect()
}

/// The active short layout label to show on the lock screen, or `None` when the keymap has only
/// one layout (no ambiguity to warn about) or the index is out of range / empty.
pub fn active_layout(layouts: &[String], index: u32) -> Option<&str> {
    let non_empty = layouts.iter().filter(|l| !l.is_empty()).count();
    if non_empty <= 1 {
        return None;
    }
    layouts.get(index as usize).map(String::as_str).filter(|s| !s.is_empty())
}

/// Parses one `name[groupN]="...";` entry at the start of `s` (case-insensitive `group`).
fn parse_group_entry(s: &str) -> Option<(usize, String)> {
    let rest = s.strip_prefix("name")?;
    let rest = rest.trim_start().strip_prefix('[')?;
    let (inside, after_bracket) = rest.split_once(']')?;
    let inside = inside.trim();
    if !inside.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("group")) {
        return None;
    }
    let group_num: usize = inside.get(5..)?.trim().parse().ok()?;
    let after_eq = after_bracket.trim_start().strip_prefix('=')?.trim_start();
    let after_quote = after_eq.strip_prefix('"')?;
    let mut name = String::new();
    let mut chars = after_quote.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(esc) = chars.next() {
                name.push(esc);
            }
        } else if c == '"' {
            return Some((group_num, name));
        } else if c == '\n' {
            return None;
        } else {
            name.push(c);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const MULTI_KEYMAP: &str = r#"
xkb_keymap {
xkb_keycodes "evdev+aliases(qwerty)" { minimum = 8; maximum = 255; };
xkb_symbols "pc+us+fr:2+de:3+inet(evdev)" {
    name[group1]="English (US)";
    name[Group2] = "French (AZERTY)";
    name[group3]="German";
    key <ESC> { [ Escape ] };
};
};
"#;

    #[test]
    fn parses_multiple_xkb_groups_and_picks_active() {
        let layouts = parse_xkb_layouts(MULTI_KEYMAP);
        assert_eq!(layouts, ["us", "fr", "ge"]);
        assert_eq!(active_layout(&layouts, 0), Some("us"));
        assert_eq!(active_layout(&layouts, 1), Some("fr"));
        assert_eq!(active_layout(&layouts, 2), Some("ge"));
        assert_eq!(active_layout(&layouts, 9), None);
    }

    #[test]
    fn single_layout_hides_the_indicator() {
        let single = r#"xkb_symbols "pc+us" { name[group1]="English (US)"; };"#;
        let layouts = parse_xkb_layouts(single);
        assert_eq!(layouts, ["us"]);
        assert_eq!(active_layout(&layouts, 0), None);
    }

    #[test]
    fn short_layout_matches_bar_rules() {
        assert_eq!(short_layout("English (US)"), "us");
        assert_eq!(short_layout("English (UK)"), "uk");
        assert_eq!(short_layout("English (Dvorak)"), "en");
        assert_eq!(short_layout("French (AZERTY)"), "fr");
        assert_eq!(short_layout("French"), "fr");
        assert_eq!(short_layout("German (nodeadkeys)"), "ge");
        assert_eq!(short_layout("Russian (phonetic)"), "ru");
        assert_eq!(short_layout(""), "");
    }

    #[test]
    fn malformed_or_huge_groups_never_panic() {
        let junk = "name[group0]=\"bad\";\nname[group999999]=\"huge\";\nname[group1]=\"unterminated\nname[group2]=\"Fr \\\"alt\\\"\";\n";
        let layouts = parse_xkb_layouts(junk);
        assert_eq!(layouts, ["", "fr"]);
        assert_eq!(active_layout(&layouts, 1), None, "only one non-empty layout stays hidden");
    }
}
