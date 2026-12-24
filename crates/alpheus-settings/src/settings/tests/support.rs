//! What the settings file's tests share: a key of the table, saved values and a state directory.

use crate::settings::saved::Saved;
use alpheus_common::{
    settings::keys::{Key, key},
    temp_path::TempPath,
};

pub(super) fn k(path: &str) -> &'static Key {
    key(path).unwrap_or_else(|| panic!("{path} is in the table"))
}

pub(super) fn saved(pairs: &[(&str, &str)]) -> Saved {
    let mut s = Saved::default();
    for (path, text) in pairs {
        s.set(k(path), format!("v = {text}").parse::<toml::Table>().unwrap().remove("v").unwrap());
    }
    s
}

/// A state directory holding a settings file with `text`.
pub(super) fn state_with(name: &str, text: &str) -> TempPath {
    let dir = TempPath::new(name);
    alpheus_base::files::state_file::write_private(&dir, "settings.toml", text.as_bytes()).unwrap();
    dir
}
