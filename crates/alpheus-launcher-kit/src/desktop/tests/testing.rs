//! What the desktop entries' tests share.

use crate::desktop::desktop_entry::DesktopEntry;
use crate::desktop::locale::Locale;
use crate::desktop::parse::parse;
use crate::desktop::parse_env::ParseEnv;
use crate::desktop::verdict::Verdict;
use std::path::Path;

pub(super) const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/desktop");

pub(super) fn any_program(_: &str) -> bool {
    true
}

pub(super) fn penv<'a>(locale: Option<&'a Locale>, desktops: &'a [String], has_program: &'a dyn Fn(&str) -> bool) -> ParseEnv<'a> {
    ParseEnv { locale, desktops, has_program }
}

pub(super) fn plain_env() -> ParseEnv<'static> {
    penv(None, &[], &any_program)
}

pub(super) fn verdict(name: &str, env: &ParseEnv) -> Result<Verdict, String> {
    let path = Path::new(FIXTURES).join(name);
    let text = std::fs::read_to_string(&path).unwrap();
    parse(name, &path, &text, env)
}

pub(super) fn shown(name: &str, env: &ParseEnv) -> DesktopEntry {
    match verdict(name, env) {
        Ok(Verdict::Show(e)) => e,
        other => panic!("{name}: {other:?}"),
    }
}

pub(super) fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}
