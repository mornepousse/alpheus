//! The comparison every "listed offender" ratchet makes: a measured figure per key against a
//! ceiling, with a list of keys that sit over it today at a figure of their own that only goes
//! down. A permanent exception is a separate table, with a reason, never a debt: it has its own
//! figure, and a key is listed or excepted, not both.

/// What a ratchet measured, key and figure.
pub type Found = Vec<(String, usize)>;

/// A permanent exception: key, its own figure, and why it stays.
pub type Exceptions<'a> = &'a [(&'a str, usize, &'a str)];

/// The keys over their figure (the list's, else `ceiling`), as messages ending with `advice`; and
/// the stale entries (gone, back under the ceiling, or listed more than `slack` above the figure).
pub fn compare(
    found: &Found,
    listed: &[(&str, usize)],
    excepted: Exceptions,
    ceiling: usize,
    slack: usize,
    advice: &str,
) -> (Vec<String>, Vec<String>) {
    let (mut over, mut stale) = (Vec::new(), Vec::new());
    let listed: Vec<(&str, usize)> = listed.iter().copied().chain(excepted.iter().map(|(k, n, _)| (*k, *n))).collect();
    for (key, _, why) in excepted {
        if why.trim().is_empty() || listed.iter().filter(|(k, _)| k == key).count() > 1 {
            stale.push(format!("{key} is excepted without a reason, or both listed and excepted"));
        }
    }
    for (key, n) in found {
        let own = listed.iter().find(|(k, _)| k == key).map_or(ceiling, |(_, f)| *f);
        if *n > own {
            over.push(format!("{key} is {n}, over {own}: {advice}, never raise the figure"));
        }
    }
    for (key, figure) in &listed {
        match found.iter().find(|(k, _)| k == key) {
            None => stale.push(format!("{key} is listed at {figure} but is gone: remove the entry")),
            Some((_, n)) if *n <= ceiling => stale.push(format!("{key} is {n}, at most {ceiling}: remove the entry")),
            Some((_, n)) if *figure > n + slack => stale.push(format!("{key} is {n}, listed at {figure}: lower it to {n}")),
            Some(_) => {}
        }
    }
    (over, stale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        vec![("a".into(), 90), ("b".into(), 10), ("c".into(), 50)]
    }

    #[test]
    fn an_unlisted_key_over_the_ceiling_fails_and_a_listed_one_only_shrinks() {
        let (over, _) = compare(&found(), &[("a", 85)], &[], 40, 0, "cut it");
        assert_eq!(over.len(), 2, "{over:?}");
        assert!(over[0].starts_with("a is 90, over 85") && over[1].starts_with("c is 50, over 40"));
    }

    #[test]
    fn an_exception_has_its_own_figure_and_must_say_why() {
        let (over, stale) = compare(&found(), &[], &[("a", 90, "wire shape"), ("c", 50, "")], 40, 0, "cut it");
        assert!(over.is_empty() && stale.len() == 1 && stale[0].starts_with("c is excepted without a reason"), "{over:?} {stale:?}");
        let (over, _) = compare(&found(), &[], &[("a", 80, "wire shape"), ("c", 50, "x")], 40, 0, "cut it");
        assert_eq!(over.len(), 1);
        let (_, stale) = compare(&found(), &[("a", 90)], &[("a", 90, "twice")], 40, 0, "cut it");
        assert!(stale.iter().any(|m| m.contains("both listed and excepted")), "{stale:?}");
    }

    #[test]
    fn an_entry_that_is_gone_back_under_or_too_high_is_stale() {
        let (_, stale) = compare(&found(), &[("a", 120), ("b", 60), ("z", 99)], &[], 40, 10, "cut it");
        assert_eq!(stale.len(), 3, "{stale:?}");
        assert!(stale[0].contains("lower it to 90") && stale[1].contains("remove the entry") && stale[2].contains("gone"));
    }
}
