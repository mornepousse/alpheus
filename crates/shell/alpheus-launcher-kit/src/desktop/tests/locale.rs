//! The tests of `desktop/locale.rs`.

use crate::desktop::locale::Locale;

#[test]
fn locale_parsing_and_lookup_order() {
    let fr = Locale { lang: "fr".into(), country: Some("FR".into()), modifier: Some("euro".into()) };
    assert_eq!(Locale::parse("fr_FR.UTF-8@euro"), Some(fr.clone()));
    assert_eq!(Locale::parse("sr@latin"), Some(Locale { lang: "sr".into(), country: None, modifier: Some("latin".into()) }));
    for none in ["C", "POSIX", "", "C.UTF-8"] {
        assert_eq!(Locale::parse(none), None, "{none:?}");
    }
    assert_eq!(fr.keys("Name"), ["Name[fr_FR@euro]", "Name[fr_FR]", "Name[fr@euro]", "Name[fr]", "Name"]);
    assert_eq!(Locale::parse("fr").unwrap().keys("Name"), ["Name[fr]", "Name"]);
    assert_eq!(
        Locale::parse("sr@latin").unwrap().keys("Name"),
        ["Name[sr@latin]", "Name[sr]", "Name"],
        "a modifier with no country still gets its own key, before the plain lang key"
    );
    let vars =
        |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
    assert_eq!(Locale::from_env(vars(&[("LC_ALL", ""), ("LC_MESSAGES", "de_DE.UTF-8"), ("LANG", "fr_FR.UTF-8")])), Locale::parse("de_DE"));
    assert_eq!(Locale::from_env(vars(&[("LANG", "fr_FR.UTF-8")])), Locale::parse("fr_FR"));
    assert_eq!(Locale::from_env(vars(&[("LC_ALL", "C"), ("LANG", "fr_FR.UTF-8")])), None, "LC_ALL=C wins");
    assert_eq!(Locale::from_env(vars(&[])), None);
}
