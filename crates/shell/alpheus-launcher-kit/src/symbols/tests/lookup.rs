//! The tests of `symbols/lookup.rs`.

use crate::symbols::lookup::nerd_on;
use alpheus_config::bar::bar_config::FontConfig;

fn font(family: &str, fallback: &[&str]) -> FontConfig {
    FontConfig { family: family.into(), size: 14.0, fallback: fallback.iter().map(|f| (*f).into()).collect() }
}

#[test]
fn nerd_detection() {
    assert!(nerd_on(&font("JetBrainsMono Nerd Font Mono", &[])));
    assert!(nerd_on(&font("Noto Sans Mono", &["DejaVu Sans Mono", "Symbols Nerd Font Mono"])));
    assert!(nerd_on(&font("jetbrainsmono nerd font", &[])));
    assert!(!nerd_on(&font("DejaVu Sans Mono", &[])));
    assert!(!nerd_on(&font("Noto Sans", &["Noto Emoji", "Symbols Nerd Mono"])));
    assert!(!nerd_on(&FontConfig { fallback: Vec::new(), family: "Noto Sans".into(), ..FontConfig::default() }));
    assert!(nerd_on(&FontConfig::default()), "the default family is a Nerd Font");
}

/// The short names the patcher gives (`NF`, `NFM`, `NFP`) count as whole words, in either case.
#[test]
fn short_nerd_names_are_whole_words() {
    assert!(nerd_on(&font("JetBrainsMono NF", &[])));
    assert!(nerd_on(&font("JetBrainsMono NFM", &[])));
    assert!(nerd_on(&font("Noto Sans Mono", &["JetBrainsMono nfp"])));
    assert!(nerd_on(&font("FiraCode-NF", &[])));
    assert!(!nerd_on(&font("NFL Sans", &[])));
    assert!(!nerd_on(&font("Infinity Mono", &[])));
    assert!(!nerd_on(&font("Mono NFX", &[])));
}
