//! `Locale`, the language of the session and the localized keys it reads, in order.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locale {
    pub lang: String,
    pub country: Option<String>,
    pub modifier: Option<String>,
}

impl Locale {
    /// "fr_FR.UTF-8@euro" → fr, FR, euro (encoding dropped); "C"/"POSIX"/"" → None.
    pub fn parse(s: &str) -> Option<Locale> {
        let (rest, modifier) = match s.split_once('@') {
            Some((r, m)) => (r, Some(m)),
            None => (s, None),
        };
        let rest = rest.split_once('.').map_or(rest, |(r, _)| r);
        let (lang, country) = match rest.split_once('_') {
            Some((l, c)) => (l, Some(c)),
            None => (rest, None),
        };
        if lang.is_empty() || lang == "C" || lang == "POSIX" {
            return None;
        }
        let part = |x: Option<&str>| x.filter(|v| !v.is_empty()).map(str::to_string);
        Some(Locale { lang: lang.to_string(), country: part(country), modifier: part(modifier) })
    }

    /// LC_ALL, then LC_MESSAGES, then LANG (first non-empty).
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Option<Locale> {
        ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().filter_map(&var).find(|v| !v.is_empty()).and_then(|v| Locale::parse(&v))
    }

    /// Keys to try for `key`, in the Desktop Entry spec's order: `key[lang_COUNTRY@MOD]`, `key[lang_COUNTRY]`,
    /// `key[lang@MOD]`, `key[lang]`, then `key`.
    pub fn keys(&self, key: &str) -> Vec<String> {
        let l = &self.lang;
        let mut keys = Vec::with_capacity(5);
        if let (Some(c), Some(m)) = (&self.country, &self.modifier) {
            keys.push(format!("{key}[{l}_{c}@{m}]"));
        }
        if let Some(c) = &self.country {
            keys.push(format!("{key}[{l}_{c}]"));
        }
        if let Some(m) = &self.modifier {
            keys.push(format!("{key}[{l}@{m}]"));
        }
        keys.push(format!("{key}[{l}]"));
        keys.push(key.to_string());
        keys
    }
}
