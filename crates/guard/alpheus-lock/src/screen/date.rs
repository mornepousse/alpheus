//! The date line under the clock: "{weekday} {day} {month}", in the locale's words.
//!
//! The words are the locale's when
//! LC_TIME names a simple UTF-8 locale, else English. Read once at start.

use alpheus_common::local_time::clock::LocalTime;
use std::ffi::CStr;

/// `_NL_LOCALE_NAME(LC_TIME)` (glibc; the same value as the private constant of the calendar's `locale.rs`).
const NL_LOCALE_NAME_TIME: libc::nl_item = 0x2ffff;
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub struct Names {
    /// Sunday first, like `LocalTime::weekday`.
    pub days: Vec<String>,
    pub months: Vec<String>,
}

impl Names {
    pub fn english() -> Names {
        Names { days: DAYS.map(String::from).to_vec(), months: MONTHS.map(String::from).to_vec() }
    }
}

/// A name the lock shows as is: 1 to 32 bytes, no control character.
pub fn simple(name: &str) -> bool {
    !name.is_empty() && name.len() <= 32 && !name.chars().any(char::is_control)
}

/// The rule: the locale's 7 + 12 names when it is not C/POSIX, its codeset is UTF-8 and every name
/// is simple; else English.
pub fn choose(locale: &str, codeset: &str, days: Vec<Option<String>>, months: Vec<Option<String>>) -> Names {
    let portable = locale.is_empty() || locale == "C" || locale == "POSIX" || locale.starts_with("C.");
    if portable || codeset != "UTF-8" {
        return Names::english();
    }
    let all: Option<Vec<String>> = days.into_iter().chain(months).map(|n| n.filter(|s| simple(s))).collect();
    match all {
        Some(v) if v.len() == 19 => {
            let (d, m) = v.split_at(7);
            Names { days: d.to_vec(), months: m.to_vec() }
        }
        _ => Names::english(),
    }
}

/// The environment's locale (LC_ALL, LC_TIME, LC_CTYPE, LANG, as setlocale(LC_ALL, "") reads
/// them), through newlocale/nl_langinfo_l: no global locale changed.
pub fn locale_names() -> Names {
    // SAFETY: newlocale(3) with valid masks, a NUL-terminated empty name and no base; null on
    // failure, checked.
    let locale = unsafe { libc::newlocale(libc::LC_TIME_MASK | libc::LC_CTYPE_MASK, c"".as_ptr(), std::ptr::null_mut()) };
    if locale.is_null() {
        return Names::english();
    }
    let item = |i: libc::nl_item| -> Option<String> {
        // SAFETY: `locale` is valid until freelocale below; the item is a NUL-terminated string it
        // owns, copied here.
        let p = unsafe { libc::nl_langinfo_l(i, locale) };
        if p.is_null() {
            return None;
        }
        // SAFETY: as above.
        unsafe { CStr::from_ptr(p) }.to_str().ok().map(str::to_owned)
    };
    let name = item(NL_LOCALE_NAME_TIME).unwrap_or_default();
    let codeset = item(libc::CODESET).unwrap_or_default();
    let days: Vec<Option<String>> = (0..7).map(|k: libc::nl_item| item(libc::DAY_1 + k)).collect();
    let months: Vec<Option<String>> = (0..12).map(|k: libc::nl_item| item(libc::MON_1 + k)).collect();
    // SAFETY: the locale newlocale gave, freed once, never used after.
    unsafe { libc::freelocale(locale) };
    choose(&name, &codeset, days, months)
}

/// "Friday 9 October".
pub fn line(t: &LocalTime, n: &Names) -> String {
    let day = n.days.get(usize::from(t.weekday)).map_or("", String::as_str);
    let month = n.months.get(usize::from(t.month.saturating_sub(1))).map_or("", String::as_str);
    format!("{day} {} {month}", t.day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday 9 October 2026.
    const DAY: LocalTime = LocalTime { year: 2026, month: 10, day: 9, weekday: 5, hour: 12, minute: 0, second: 0 };

    fn french() -> (Vec<Option<String>>, Vec<Option<String>>) {
        let d = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
        let m = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
        (d.iter().map(|s| Some(s.to_string())).collect(), m.iter().map(|s| Some(s.to_string())).collect())
    }

    #[test]
    fn english_by_default() {
        assert_eq!(line(&DAY, &Names::english()), "Friday 9 October");
    }

    #[test]
    fn a_simple_utf8_locale_names_its_days_and_months() {
        let (d, m) = french();
        assert_eq!(line(&DAY, &choose("fr_FR.UTF-8", "UTF-8", d, m)), "vendredi 9 octobre");
    }

    #[test]
    fn anything_unusual_falls_back_to_english() {
        let (d, m) = french();
        assert_eq!(line(&DAY, &choose("C", "UTF-8", d.clone(), m.clone())), "Friday 9 October");
        assert_eq!(line(&DAY, &choose("C.UTF-8", "UTF-8", d.clone(), m.clone())), "Friday 9 October");
        assert_eq!(line(&DAY, &choose("fr_FR", "ISO-8859-1", d.clone(), m.clone())), "Friday 9 October");
        let mut missing = d.clone();
        missing[3] = None;
        assert_eq!(line(&DAY, &choose("fr_FR.UTF-8", "UTF-8", missing, m.clone())), "Friday 9 October");
        let mut odd = m;
        odd[9] = Some("oct\u{7}obre".into());
        assert_eq!(line(&DAY, &choose("fr_FR.UTF-8", "UTF-8", d, odd)), "Friday 9 October");
    }

    #[test]
    fn simple_names_are_short_and_printable() {
        assert!(simple("vendredi"));
        assert!(!simple(""));
        assert!(!simple(&"x".repeat(33)));
        assert!(!simple("a\tb"));
    }

    /// The machine's own locale (whatever it is): 7 and 12 names, never a panic.
    #[test]
    fn the_locale_is_read_without_trouble() {
        let n = locale_names();
        assert_eq!((n.days.len(), n.months.len()), (7, 12));
    }
}
