//! The `[prefixes]` table of launcher.toml: the keys that switch the launcher's mode.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Prefixes {
    pub commands: String,
    pub windows: String,
    /// The Tools menu's jump; empty turns it off and exempts it from the rules.
    pub tools: String,
    /// The Files mode's jump (recent files); empty turns it off and exempts it from the rules.
    pub files: String,
}

impl Default for Prefixes {
    fn default() -> Self {
        Prefixes { commands: ">".into(), windows: "w ".into(), tools: "/".into(), files: "~".into() }
    }
}

/// The `[prefixes]` checks of `from_text`: none empty (`tools` may be), none starting with a space,
/// none a prefix of another. A `tools` or `files` the file never sets that clashes is turned off with a note.
pub(crate) fn check_prefixes(p: &mut Prefixes, text: &str, notes: &mut Vec<String>) -> Result<(), String> {
    for (key, prefix) in [("prefixes.commands", &p.commands), ("prefixes.windows", &p.windows)] {
        if prefix.is_empty() {
            return Err(format!("{key} empty"));
        }
    }
    if [&p.commands, &p.windows, &p.tools, &p.files].into_iter().any(|p| p.starts_with(char::is_whitespace)) {
        let key = [("commands", &p.commands), ("windows", &p.windows), ("tools", &p.tools), ("files", &p.files)]
            .into_iter()
            .find(|(_, p)| p.starts_with(char::is_whitespace))
            .map_or("commands", |(k, _)| k);
        return Err(format!("prefixes.{key} starts with a space"));
    }
    // The default `/` the file never set gives way to a prefix of the user's own, with a note:
    // a file that sets only `commands` or `windows` stays valid whatever they are. One written
    // in the file is the user's word, refused below.
    let set = |key: &str| toml::from_str::<toml::Table>(text).ok().is_some_and(|t| t.get("prefixes").and_then(|p| p.get(key)).is_some());
    let tools_set = set("tools");
    let tools_clash = |t: &str, p: &str| t.starts_with(p) || p.starts_with(t);
    if !tools_set && !p.tools.is_empty() && (tools_clash(&p.tools, &p.commands) || tools_clash(&p.tools, &p.windows)) {
        notes.push(format!(
            "prefixes.tools {:?} clashes with prefixes.commands or prefixes.windows: the Tools jump is off (prefixes.tools = \"\" silences this note; set prefixes.tools to a prefix of its own to turn the jump on)",
            p.tools
        ));
        p.tools.clear();
    }
    // The same for the `files` default `~`, which also gives way to `tools`.
    let files_clash = |f: &str| [&p.commands, &p.windows, &p.tools].into_iter().any(|o| !o.is_empty() && tools_clash(f, o));
    if !set("files") && !p.files.is_empty() && files_clash(&p.files) {
        notes.push(format!(
            "prefixes.files {:?} clashes with another prefix: the Files jump is off (prefixes.files = \"\" silences this note; set prefixes.files to a prefix of its own to turn the jump on)",
            p.files
        ));
        p.files.clear();
    }
    // One a prefix of another ("w" and "w "): a query starting with the longer one
    // would match both modes. An empty `tools` is off and takes part in no pair.
    let named = [("commands", &p.commands), ("windows", &p.windows), ("tools", &p.tools), ("files", &p.files)];
    for (i, (a, x)) in named.iter().enumerate() {
        for (b, y) in &named[i + 1..] {
            if !x.is_empty() && !y.is_empty() && (x.starts_with(y.as_str()) || y.starts_with(x.as_str())) {
                return Err(format!("prefixes.{a} {x:?} and prefixes.{b} {y:?}: a query starting with both is ambiguous"));
            }
        }
    }
    Ok(())
}
