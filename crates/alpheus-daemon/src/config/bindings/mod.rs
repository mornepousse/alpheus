//! The button bindings of `[bindings.<module>]` and their checks.

use super::*;

/// A built-in action a button can be bound to instead of a command (`[bindings.<module>]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    /// Nothing: the button's default silenced.
    None,
    /// The module's own popup (it must have one; the quick panel needs `quick` in `modules`).
    Popup,
    /// The quick panel (needs `quick` in `modules`).
    Quick,
    /// `[actions] open_tab` with the module's control-center tab (it must have one).
    OpenTab,
    /// Toggles the launcher, as its button does.
    Launcher,
    /// Toggles do not disturb (needs `notifications` in `modules`).
    Dnd,
    /// Toggles the default sink's mute.
    Mute,
}

/// What one button of a module does: a verb (a TOML string) or an argv run as written (a list),
/// `{tab}` and `{output}` replaced in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding {
    Verb(Verb),
    Command(Vec<String>),
}

impl<'de> Deserialize<'de> for Binding {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Binding;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a verb (none, popup, quick, open_tab, launcher, dnd, mute) or an argument list")
            }

            // Both errors are fixed words: serde's own would echo the value, and a string here may
            // be a command written without its brackets, which the log must never carry.
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Binding, E> {
                Verb::deserialize(serde::de::value::StrDeserializer::<E>::new(v)).map(Binding::Verb).map_err(|_| {
                    E::custom("unknown verb (expected none, popup, quick, open_tab, launcher, dnd or mute; a command is a list)")
                })
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Binding, A::Error> {
                use serde::de::Error;
                let mut argv = Vec::new();
                while let Some(a) = seq.next_element::<String>().map_err(|_| A::Error::custom("every argument must be a string"))? {
                    argv.push(a);
                }
                Ok(Binding::Command(argv))
            }
        }
        d.deserialize_any(V)
    }
}

/// `[bindings.<module>]`: the five buttons of one module; one left out keeps today's behaviour.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ButtonBindings {
    pub left: Option<Binding>,
    pub middle: Option<Binding>,
    pub right: Option<Binding>,
    pub wheel_up: Option<Binding>,
    pub wheel_down: Option<Binding>,
}

impl ButtonBindings {
    /// Every button with its TOML key, in field order.
    pub fn buttons(&self) -> [(&'static str, Option<&Binding>); 5] {
        [
            ("left", self.left.as_ref()),
            ("middle", self.middle.as_ref()),
            ("right", self.right.as_ref()),
            ("wheel_up", self.wheel_up.as_ref()),
            ("wheel_down", self.wheel_down.as_ref()),
        ]
    }
}

/// The longest argv a binding takes, program included.
pub const BINDING_ARGV_MAX: usize = 16;

/// The words a binding's argv may not hold, as a whole word in any case: a suspend froze the
/// DisplayLink dock, and the power rows never offer one either. `hybrid-sleep` is the word pair
/// `hybrid` `sleep` or the one word `hybridsleep`; `rtcwake` and `zzz` are the suspend tools of
/// util-linux and Void. A best-effort list, not a sandbox: a script of the user's own is not read.
const SLEEP_WORDS: [&str; 5] = ["suspend", "hibernate", "hybridsleep", "rtcwake", "zzz"];

/// `systemd-inhibit`'s options that only describe the lock it takes (`--what=handle-suspend-key`
/// for keep-awake): their values are not read for sleep words.
const INHIBIT_LABELS: [&str; 3] = ["--what", "--who", "--why"];

/// The words of `arg`, lowercased: runs of letters, digits and `_`, also cut where a lowercase
/// letter meets a capital (`SuspendThenHibernate` is three words, `HIBERNATE` one).
fn words(arg: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut prev_lower = false;
    for c in arg.chars() {
        let in_word = c.is_alphanumeric() || c == '_';
        if (!in_word || (prev_lower && c.is_uppercase())) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if in_word {
            word.extend(c.to_lowercase());
        }
        prev_lower = c.is_lowercase();
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Whether `argv` would put the machine to sleep, as far as its words tell: one of `SLEEP_WORDS`
/// as a whole word (`suspend-then-hibernate`, `/usr/bin/suspend`, `HybridSleep` do; `suspended`
/// and `my_suspend` do not), or `systemctl` or `loginctl` whose next argument that is no option is
/// `sleep` (arguments split at blanks too, for a `sh -c` string). When the program is
/// `systemd-inhibit`, the values of `INHIBIT_LABELS` are skipped; the command it runs is still read.
fn sleeps(argv: &[String]) -> bool {
    let inhibit = argv.first().and_then(|p| p.rsplit('/').next()) == Some("systemd-inhibit");
    let mut label_next = false;
    let by_word = argv.iter().any(|a| {
        let is_label = inhibit && INHIBIT_LABELS.iter().any(|l| a.split_once('=').map_or(a == l, |(k, _)| k == *l));
        let value = std::mem::replace(&mut label_next, is_label && !a.contains('='));
        if is_label || value {
            return false;
        }
        let w = words(a);
        w.iter().any(|w| SLEEP_WORDS.contains(&w.as_str())) || w.windows(2).any(|p| p[0] == "hybrid" && p[1] == "sleep")
    });
    let tokens: Vec<&str> = argv.iter().flat_map(|a| a.split_whitespace()).collect();
    let by_pair = tokens
        .iter()
        .enumerate()
        .any(|(i, t)| matches!(t.rsplit('/').next(), Some("systemctl" | "loginctl")) && verb_is_sleep(&tokens[i + 1..]));
    by_word || by_pair
}

/// Whether the first argument of `rest` that is neither an option nor an option's value is `sleep`.
/// Which options take a value is not known here: the word right after a `-x` or `--name` (no `=`)
/// may be its value, so `sleep` there or just after it counts (`--check-inhibitors yes sleep`).
fn verb_is_sleep(rest: &[&str]) -> bool {
    let mut after_option = false;
    for t in rest {
        if t.starts_with('-') {
            after_option = !t.contains('=');
            continue;
        }
        if t.eq_ignore_ascii_case("sleep") {
            return true;
        }
        if !std::mem::take(&mut after_option) {
            return false;
        }
    }
    false
}

/// `[bindings]` checked: bindable modules only; an argv of 1 to `BINDING_ARGV_MAX` items with a
/// non-blank program, no NUL, `{tab}` (only where the module has a tab) and `{output}` each a whole
/// argument at most once; a verb only where what it acts on exists. A table for a module absent from
/// `modules` is accepted (it costs nothing). The message names the key, never the command.
pub(super) fn check_bindings(b: &BTreeMap<ModuleId, ButtonBindings>, modules: &[ModuleId]) -> Result<(), String> {
    let has = |m: ModuleId| modules.contains(&m);
    for (&m, buttons) in b {
        if !m.bindable() {
            return Err(format!("bindings.{}: this module takes no binding", m.name()));
        }
        let spec = m.spec();
        for (button, binding) in buttons.buttons() {
            let key = format!("bindings.{}.{button}", m.name());
            match binding {
                None => {}
                Some(Binding::Command(argv)) => {
                    if argv.is_empty() {
                        return Err(format!("{key}: empty (use \"none\" to silence a button)"));
                    }
                    if argv.len() > BINDING_ARGV_MAX {
                        return Err(format!("{key}: more than {BINDING_ARGV_MAX} arguments"));
                    }
                    if argv[0].trim().is_empty() {
                        return Err(format!("{key}: the program is blank"));
                    }
                    if argv.iter().any(|a| a.contains('\0')) {
                        return Err(format!("{key}: an argument holds a NUL"));
                    }
                    if sleeps(argv) {
                        return Err(format!("{key}: a binding never puts the machine to sleep"));
                    }
                    let tab = usize::from(spec.tab.is_some());
                    check_placeholders(&key, argv, &[("{tab}", 0, tab), ("{output}", 0, 1)])?;
                }
                Some(Binding::Verb(verb)) => {
                    let missing = match verb {
                        Verb::Popup if spec.popup.is_none() => Some("this module has no popup"),
                        Verb::Popup if spec.popup_needs_quick && !has(ModuleId::Quick) => Some("its popup needs \"quick\" in modules"),
                        Verb::Quick if !has(ModuleId::Quick) => Some("needs \"quick\" in modules"),
                        Verb::OpenTab if spec.tab.is_none() => Some("this module has no control center tab"),
                        Verb::Dnd if !has(ModuleId::Notifications) => Some("needs \"notifications\" in modules"),
                        Verb::None | Verb::Launcher | Verb::Mute | Verb::Popup | Verb::Quick | Verb::OpenTab | Verb::Dnd => None,
                    };
                    if let Some(why) = missing {
                        return Err(format!("{key}: {why}"));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
