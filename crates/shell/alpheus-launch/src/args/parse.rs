//! The command line into an `Invocation`: the modes and the options around them, checked together.

use super::custom_arg::{CustomArgs, bind_custom, parse_custom_id, parse_icon};
use super::end_arg::{EndArg, set_end};
use super::invocation::{Invocation, choose};
use super::options::{IGNORED, ignored, set_prompt, set_visible, utf8, verb_arg, verb_option};
use super::osd_arg::{OsdArgs, bind_osd};
use super::timer::timer_arg;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::limits::MAX_NOTES_APPEND;
use alpheus_ipc::launcher_ipc::verbs::center::then::CenterThen;
use alpheus_ipc::launcher_ipc::verbs::center::{CenterAsk, center_word_ok};
use alpheus_ipc::launcher_ipc::verbs::custom::CustomVerb;
use alpheus_ipc::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_ipc::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow;
use alpheus_ipc::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_ipc::launcher_ipc::verbs::quick::QuickVerb;
use std::ffi::OsString;

/// The arguments' iterator: `parse_args` walks a slice, and the optional words need a peek.
type Words<'a> = std::iter::Peekable<std::slice::Iter<'a, OsString>>;

/// What `parse_args` has read so far; `finish` checks that the pieces go together.
#[derive(Default)]
struct Parsed {
    mode: Option<Invocation>,
    prompt: Option<String>,
    flags: DmenuFlags,
    /// The first dmenu-only option seen, for the message when --dmenu is missing.
    dmenu_only: Option<&'static str>,
    /// `--for` / `--until`, as typed (the first one's flag and value, and whether both came).
    end: Option<(&'static str, EndArg)>,
    /// `--preset` / `--tool`, as typed (the first one's flag and its word).
    then: Option<(&'static str, CenterThen)>,
    /// `--icon` shared by `--osd show` and `--custom`.
    icon: Option<char>,
    /// `--level` / `--label` / `--word` for `--osd show`.
    osd: OsdArgs,
    /// `--text` / `--hue` / `--tooltip` / `--ttl` / `--clear` for `--custom`.
    custom: CustomArgs,
    /// `--tag TAG` for `--notes-append`.
    note_tag: Option<String>,
}

/// No argument or --toggle → Toggle; --close; --dmenu [--prompt TEXT | --prompt=TEXT | -p TEXT]
/// [--index] [--password] [--columns] [--placeholder TEXT] [--width N] [--lines N]; -h/--help. The last three
/// are fuzzel's, accepted (also as `--name=value`) and ignored: nothing of them is sent. A dmenu
/// option without --dmenu, unknown options, two modes, a second prompt → Err(usage message).
/// `args` excludes the program name.
pub fn parse_args(args: &[OsString]) -> Result<Invocation, String> {
    let mut parsed = Parsed::default();
    let mut it = args.iter().peekable();
    while let Some(arg) = it.next() {
        parsed.take(utf8(arg)?, &mut it)?;
    }
    parsed.finish()
}

impl Parsed {
    /// Reads one argument (and the words it takes).
    fn take(&mut self, arg: &str, it: &mut Words) -> Result<(), String> {
        if let Some(mode) = mode_word(arg, it)? {
            return choose(&mut self.mode, mode);
        }
        match arg {
            "--preset" => self.set_then("--preset", it),
            "--tool" => self.set_then("--tool", it),
            "--for" => {
                let value = it.next().ok_or_else(|| "--for needs a duration".to_string())?;
                set_end(&mut self.end, "--for", utf8(value)?)
            }
            "--until" => {
                let value = it.next().ok_or_else(|| "--until needs a time".to_string())?;
                set_end(&mut self.end, "--until", utf8(value)?)
            }
            "-p" | "--prompt" => {
                let value = it.next().ok_or_else(|| format!("{arg} needs a value"))?;
                self.set_prompt(utf8(value)?)
            }
            "--index" => {
                self.flags.index = true;
                self.dmenu_only.get_or_insert("--index");
                Ok(())
            }
            "--password" => {
                self.flags.password = true;
                self.dmenu_only.get_or_insert("--password");
                Ok(())
            }
            "--columns" => {
                self.flags.columns = true;
                self.dmenu_only.get_or_insert("--columns");
                Ok(())
            }
            "--visible" => {
                let value = it.next().ok_or_else(|| "--visible needs a number".to_string())?;
                self.set_visible(utf8(value)?)
            }
            "--icon" => {
                let value = it.next().ok_or_else(|| "--icon needs a character".to_string())?;
                parse_icon(&mut self.icon, utf8(value)?)
            }
            "--level" => {
                let value = it.next().ok_or_else(|| "--level needs a percentage".to_string())?;
                self.osd.set_level(utf8(value)?)
            }
            "--label" => {
                let value = it.next().ok_or_else(|| "--label needs text".to_string())?;
                self.osd.set_label(utf8(value)?)
            }
            "--word" => {
                let value = it.next().ok_or_else(|| "--word needs text".to_string())?;
                self.osd.set_word(utf8(value)?)
            }
            "--text" => {
                let value = it.next().ok_or_else(|| "--text needs text".to_string())?;
                self.custom.set_text(utf8(value)?)
            }
            "--hue" => {
                let value = it.next().ok_or_else(|| "--hue needs a colour name".to_string())?;
                self.custom.set_hue(utf8(value)?)
            }
            "--tooltip" => {
                let value = it.next().ok_or_else(|| "--tooltip needs text".to_string())?;
                self.custom.set_tooltip(utf8(value)?)
            }
            "--ttl" => {
                let value = it.next().ok_or_else(|| "--ttl needs seconds".to_string())?;
                self.custom.set_ttl(utf8(value)?)
            }
            "--clear" => self.custom.set_clear(),
            "--tag" => {
                let value = it.next().ok_or_else(|| "--tag needs a tag name".to_string())?;
                self.set_note_tag(utf8(value)?)
            }
            _ => self.long_option(arg, it),
        }
    }

    /// `--preset W` or `--tool W`: one of them, one time. Where it belongs (`--center TAB`) is
    /// checked once every argument is read.
    fn set_then(&mut self, flag: &'static str, it: &mut Words) -> Result<(), String> {
        let value = utf8(it.next().ok_or_else(|| format!("{flag} needs a word"))?)?;
        if !center_word_ok(value) {
            return Err(format!("{flag} takes a word of a-z, 0-9 and - (1 to 24 characters)"));
        }
        let word = value.to_string();
        let word = if flag == "--preset" { CenterThen::Preset(word) } else { CenterThen::Tool(word) };
        match &self.then {
            Some((first, _)) if *first == flag => Err(format!("{flag} given twice")),
            Some(_) => Err("--preset and --tool do not go together".into()),
            None => {
                self.then = Some((flag, word));
                Ok(())
            }
        }
    }

    fn set_prompt(&mut self, value: &str) -> Result<(), String> {
        set_prompt(&mut self.prompt, value)?;
        self.dmenu_only.get_or_insert("--prompt");
        Ok(())
    }

    fn set_visible(&mut self, value: &str) -> Result<(), String> {
        set_visible(&mut self.flags, value)?;
        self.dmenu_only.get_or_insert("--visible");
        Ok(())
    }

    fn set_note_tag(&mut self, value: &str) -> Result<(), String> {
        if self.note_tag.is_some() {
            return Err("--tag given twice".into());
        }
        self.note_tag = Some(parse_note_tag(value)?);
        Ok(())
    }

    /// An argument no mode or flag above names: `--name=value` of ours, a fuzzel option to ignore,
    /// or an unknown option.
    fn long_option(&mut self, arg: &str, it: &mut Words) -> Result<(), String> {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (arg, None),
        };
        match (name, inline) {
            ("--prompt", Some(value)) => return self.set_prompt(value),
            (flag @ ("--for" | "--until"), Some(value)) => {
                return set_end(&mut self.end, if flag == "--for" { "--for" } else { "--until" }, value);
            }
            ("--visible", Some(value)) => return self.set_visible(value),
            ("--icon", Some(value)) => return parse_icon(&mut self.icon, value),
            ("--level", Some(value)) => return self.osd.set_level(value),
            ("--label", Some(value)) => return self.osd.set_label(value),
            ("--word", Some(value)) => return self.osd.set_word(value),
            ("--text", Some(value)) => return self.custom.set_text(value),
            ("--hue", Some(value)) => return self.custom.set_hue(value),
            ("--tooltip", Some(value)) => return self.custom.set_tooltip(value),
            ("--ttl", Some(value)) => return self.custom.set_ttl(value),
            ("--tag", Some(value)) => return self.set_note_tag(value),
            ("--notes-append", Some(value)) => {
                return choose(&mut self.mode, Invocation::NotesAppend { text: notes_append_value(value)?, tag: None });
            }
            _ => {}
        }
        let Some(&name) = IGNORED.iter().find(|&&n| n == name) else {
            return Err(format!("unknown option {arg:?}"));
        };
        let value = match inline {
            Some(value) => value,
            None => utf8(it.next().ok_or_else(|| format!("{name} needs a value"))?)?,
        };
        ignored(name, value, &mut self.dmenu_only)
    }

    /// The pieces must go together: the end with `--dnd on`, the preset or tool with `--center
    /// TAB`, the dmenu options with `--dmenu`.
    fn finish(self) -> Result<Invocation, String> {
        let Parsed { mode, prompt, flags, dmenu_only, end, then, icon, osd, custom, note_tag } = self;
        if icon.is_some() && !matches!(mode, Some(Invocation::OsdShow(_) | Invocation::Custom(_))) {
            return Err("--icon only goes with --osd show or --custom".into());
        }
        let mode = bind_end(mode, end)?;
        let mode = bind_then(mode, then)?;
        let mode = bind_osd(mode, osd, icon)?;
        let mode = bind_custom(mode, custom, icon)?;
        let mode = bind_note_tag(mode, note_tag)?;
        match (mode, dmenu_only) {
            // A masked entry has no list to point into: refused rather than silently answered -1.
            (Some(Invocation::Dmenu { .. }), _) if flags.index && flags.password => Err("--password and --index do not go together".into()),
            (Some(Invocation::Dmenu { .. }), _) if flags.password && flags.visible.is_some() => {
                Err("--password and --visible do not go together".into())
            }
            (Some(Invocation::Dmenu { .. }), _) if flags.password && flags.columns => {
                Err("--password and --columns do not go together".into())
            }
            (Some(Invocation::Dmenu { .. }), _) => Ok(Invocation::Dmenu { prompt, flags }),
            (_, Some(option)) => Err(format!("{option} only goes with --dmenu")),
            (mode, None) => Ok(mode.unwrap_or(Invocation::Toggle)),
        }
    }
}

/// The mode an argument chooses, with the words it takes; `None` when the argument is no mode.
fn mode_word(arg: &str, it: &mut Words) -> Result<Option<Invocation>, String> {
    Ok(Some(match arg {
        "--toggle" => Invocation::Toggle,
        "--close" => Invocation::Close,
        "--dmenu" => Invocation::Dmenu { prompt: None, flags: DmenuFlags::default() },
        "--dnd" => Invocation::Dnd(verb_arg(it, "--dnd", "on, off or toggle", DndVerb::parse)?, None),
        "--clear-notifications" => Invocation::ClearNotifications,
        "--failed-refresh" => Invocation::FailedRefresh,
        "--osd" => osd_mode(it)?,
        "--custom" => {
            let arg = it.next().ok_or_else(|| "--custom needs a slot id".to_string())?;
            Invocation::Custom(CustomVerb::Clear { id: parse_custom_id(utf8(arg)?)? })
        }
        "--quick" => Invocation::Quick(quick_arg(it)),
        "--popup" => Invocation::Popup(popup_arg(it)?),
        "--center" => Invocation::Center(CenterAsk { tab: center_arg(it), then: None }),
        "--timer" => Invocation::Timer(timer_arg(it)?),
        "--calc" => Invocation::Calc,
        "--windows" => Invocation::Windows,
        "--notes" => Invocation::Notes,
        "--notes-append" => {
            let value = it.next().ok_or_else(|| "--notes-append needs text or -".to_string())?;
            Invocation::NotesAppend { text: notes_append_value(utf8(value)?)?, tag: None }
        }
        "--clipboard" => Invocation::Clipboard,
        "--clipboard-clear" => Invocation::ClipboardClear,
        "--tools" => Invocation::Tools,
        "--binds" => Invocation::Binds,
        "--kill" => Invocation::Kill,
        "--power" => Invocation::Power,
        "--bar" | "--shield" | "--capture" | "--wallpaper" => verb_option(arg, it)?,
        "-h" | "--help" => Invocation::Help,
        _ => return Ok(None),
    }))
}

/// `--notes-append` value: `-` means standard input, else non-empty UTF-8 up to `MAX_NOTES_APPEND`.
fn notes_append_value(value: &str) -> Result<Option<String>, String> {
    if value == "-" {
        return Ok(None);
    }
    if value.is_empty() {
        return Err("--notes-append text is empty".into());
    }
    if value.len() > MAX_NOTES_APPEND {
        return Err(format!("--notes-append text is longer than {MAX_NOTES_APPEND} bytes"));
    }
    Ok(Some(value.to_string()))
}

/// Validates `--tag` for `--notes-append`: optional leading `#`, starts with a letter, rest
/// alphanumeric / `-` / `_` / `/`, no trailing `/` or `//`, up to 48 bytes.
fn parse_note_tag(raw: &str) -> Result<String, String> {
    let tag = raw.strip_prefix('#').unwrap_or(raw);
    if tag.is_empty() || tag.len() > 48 {
        return Err("--tag takes 1 to 48 characters".into());
    }
    let mut chars = tag.chars();
    let Some(first) = chars.next() else {
        return Err("--tag is empty".into());
    };
    if !first.is_alphabetic() {
        return Err("--tag must start with a letter".into());
    }
    let mut prev_slash = false;
    for c in chars {
        let ok = c.is_alphanumeric() || matches!(c, '-' | '_' | '/');
        if !ok || (c == '/' && prev_slash) {
            return Err("--tag takes letters, digits, -, _ and /".into());
        }
        prev_slash = c == '/';
    }
    if prev_slash {
        return Err("--tag cannot end with /".into());
    }
    Ok(tag.to_string())
}

/// Binds `--tag` to `--notes-append` and enforces `MAX_NOTES_APPEND` on the combined inline text.
fn bind_note_tag(mode: Option<Invocation>, tag: Option<String>) -> Result<Option<Invocation>, String> {
    match (mode, tag) {
        (mode, None) => Ok(mode),
        (Some(Invocation::NotesAppend { text, .. }), Some(tag)) => {
            if let Some(ref s) = text
                && s.len() + 2 + tag.len() > MAX_NOTES_APPEND
            {
                return Err(format!("--notes-append text with --tag is longer than {MAX_NOTES_APPEND} bytes"));
            }
            Ok(Some(Invocation::NotesAppend { text, tag: Some(tag) }))
        }
        (_, Some(_)) => Err("--tag only goes with --notes-append".into()),
    }
}

/// `--osd brightness` or `--osd show` (its options are checked in `bind_osd`).
fn osd_mode(it: &mut Words) -> Result<Invocation, String> {
    let Some(arg) = it.next() else {
        return Err("--osd needs brightness or show".into());
    };
    let word = utf8(arg)?;
    if word == "show" {
        return Ok(Invocation::OsdShow(OsdShow::Level { icon: None, percent: 0 }));
    }
    OsdVerb::parse(word).map(Invocation::Osd).ok_or_else(|| format!("unknown option {word:?} (--osd takes brightness or show)"))
}

/// `--quick`'s one optional word: taken only when it is one of QuickVerb's.
fn quick_arg(it: &mut Words) -> QuickVerb {
    match it.peek().and_then(|a| a.to_str()).and_then(QuickVerb::parse) {
        Some(v) => {
            it.next();
            v
        }
        None => QuickVerb::Top,
    }
}

/// `--popup`'s one word: a bar module's name, never an option.
fn popup_arg(it: &mut Words) -> Result<PopupVerb, String> {
    let words = || PopupVerb::ALL.map(PopupVerb::word).join(", ");
    let Some(arg) = it.next_if(|a| !a.as_encoded_bytes().starts_with(b"-")) else {
        return Err(format!("--popup needs a module: {}", words()));
    };
    let word = utf8(arg)?;
    PopupVerb::parse(word).ok_or_else(|| format!("unknown option {word:?} (--popup takes {})", words()))
}

/// `--center`'s one optional word: taken only when it has a center word's shape and is no option.
fn center_arg(it: &mut Words) -> Option<String> {
    let w = it.peek().and_then(|a| a.to_str()).filter(|w| center_word_ok(w))?.to_string();
    it.next();
    Some(w)
}

/// The end belongs to `--dnd on` alone.
fn bind_end(mode: Option<Invocation>, end: Option<(&'static str, EndArg)>) -> Result<Option<Invocation>, String> {
    match (mode, end) {
        (mode, None) => Ok(mode),
        (Some(Invocation::Dnd(DndVerb::On, _)), Some((_, arg))) => Ok(Some(Invocation::Dnd(DndVerb::On, Some(arg)))),
        (_, Some((flag, _))) => Err(format!("{flag} only goes with --dnd on")),
    }
}

/// The preset or tool belongs to `--center` alone, and needs its tab.
fn bind_then(mode: Option<Invocation>, then: Option<(&'static str, CenterThen)>) -> Result<Option<Invocation>, String> {
    match (mode, then) {
        (mode, None) => Ok(mode),
        (Some(Invocation::Center(CenterAsk { tab: Some(tab), .. })), Some((_, then))) => {
            Ok(Some(Invocation::Center(CenterAsk { tab: Some(tab), then: Some(then) })))
        }
        (Some(Invocation::Center(_)), Some((flag, _))) => Err(format!("{flag} needs a tab after --center")),
        (_, Some((flag, _))) => Err(format!("{flag} only goes with --center")),
    }
}
