//! `[captures]` and `[shield]`, with their checks.

use super::*;

/// `[captures]`: where a screenshot is saved and the external tools of the captures.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CapturesConfig {
    /// Absolute or `~/…`; empty: `$XDG_PICTURES_DIR/screenshots`, else `~/Pictures/screenshots`.
    pub dir: String,
    /// `{file}` and `{out}` are whole elements, once each; empty: no annotation.
    pub annotate: Vec<String>,
    /// `{file}` once; the text on its standard output is what is copied; empty: no OCR.
    pub ocr: Vec<String>,
    /// `{out}` once and `{geometry}` at most once, whole elements; `{geometry}` is the area, or the
    /// whole focused output for `record`; empty: no recording. The recorder must stay in the process
    /// group alpheus starts it in: a stop goes to that group, and a program that leaves it
    /// (`setsid`) gets the signal alone, without what it started. Without `{geometry}` the area is
    /// not passed: `record-area` records whatever the tool picks, and wf-recorder with several
    /// outputs asks on its standard input, which is `/dev/null`, so it would not record as asked.
    pub record: Vec<String>,
    /// The colour picker's text, with `{r}`, `{g}`, `{b}` and `{hex}`.
    pub pick_format: String,
}

impl Default for CapturesConfig {
    fn default() -> Self {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect();
        CapturesConfig {
            dir: String::new(),
            // satty 0.20.1, flags read in its `--help` and its source: `--early-exit` ends it at the
            // first copy or save; its own copy writes the whole image to `sh -c <--copy-command>`
            // and saves to `{out}` (`--save-after-copy`) only if that succeeded. The command here,
            // `cat >/dev/null`, reads the image to its end and throws it away: one that does not
            // read (`true`) breaks the pipe of any image past 64 KiB, satty then saves nothing and
            // the annotation is lost as a silent cancel. So a copy or a save in satty comes back to
            // alpheus, which copies it; the notice is alpheus's (`--disable-notifications`). See
            // docs/decisions.md, "A capture never touches the clipboard unless it succeeded".
            annotate: argv(&[
                "satty",
                "--filename",
                "{file}",
                "--output-filename",
                "{out}",
                "--early-exit",
                "--copy-command",
                "cat >/dev/null",
                "--save-after-copy",
                "--disable-notifications",
            ]),
            ocr: argv(&["tesseract", "{file}", "-", "-l", "eng"]),
            record: argv(&["wf-recorder", "-g", "{geometry}", "-f", "{out}"]),
            pick_format: "{hex}".into(),
        }
    }
}

/// `[captures]` checked: the hard errors of the file.
pub(super) fn check_captures(c: &CapturesConfig) -> Result<(), String> {
    if !c.dir.is_empty() && (!(c.dir.starts_with('/') || c.dir.starts_with("~/")) || c.dir.contains('\0')) {
        return Err("captures.dir: must be an absolute path (\"/…\" or \"~/…\")".into());
    }
    for (key, command) in [("captures.annotate", &c.annotate), ("captures.ocr", &c.ocr), ("captures.record", &c.record)] {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}: an argument holds a NUL"));
        }
    }
    // How many times each tool must name each placeholder, as (at least, at most).
    let rules = [
        ("captures.annotate", &c.annotate, [("{file}", 1, 1), ("{out}", 1, 1), ("{geometry}", 0, 0)]),
        ("captures.ocr", &c.ocr, [("{file}", 1, 1), ("{out}", 0, 0), ("{geometry}", 0, 0)]),
        ("captures.record", &c.record, [("{file}", 0, 0), ("{out}", 1, 1), ("{geometry}", 0, 1)]),
    ];
    for (key, command, placeholders) in rules {
        check_placeholders(key, command, &placeholders)?;
    }
    check_pick_format(&c.pick_format)
}

/// A tool's placeholders: each a whole argument, never the program, never inside a longer argument,
/// and named between its `(least, most)` times. An empty command (the tool off) has none to check.
/// The message names the key and the placeholder, never the command.
pub(super) fn check_placeholders(key: &str, command: &[String], placeholders: &[(&str, usize, usize)]) -> Result<(), String> {
    let Some(program) = command.first() else { return Ok(()) };
    for (placeholder, least, most) in placeholders {
        if program == placeholder {
            return Err(format!("{key}: the program must not be \"{placeholder}\""));
        }
        if command.iter().any(|a| a.contains(placeholder) && a != placeholder) {
            return Err(format!("{key}: \"{placeholder}\" must be a whole argument"));
        }
        let count = command.iter().filter(|a| a == placeholder).count();
        if count > 0 && *most == 0 {
            return Err(format!("{key}: \"{placeholder}\" is not accepted here"));
        }
        if count < *least || count > *most {
            let wanted = match (least, most) {
                (1, 1) => "exactly once".to_string(),
                _ => format!("at most {most} time"),
            };
            return Err(format!("{key}: \"{placeholder}\" must be there {wanted}"));
        }
    }
    Ok(())
}

/// The longest `[captures] pick_format`, in bytes: one short line on the clipboard.
pub const PICK_FORMAT_MAX: usize = 256;

/// `pick_format`: one line of at most `PICK_FORMAT_MAX` bytes holding at least one placeholder, and
/// only `{r}`, `{g}`, `{b}` and `{hex}` between braces, so a mistyped one is said, never copied as is.
fn check_pick_format(format: &str) -> Result<(), String> {
    const KEY: &str = "captures.pick_format";
    if format.len() > PICK_FORMAT_MAX {
        return Err(format!("{KEY}: longer than {PICK_FORMAT_MAX} bytes"));
    }
    if format.chars().any(char::is_control) {
        return Err(format!("{KEY}: holds a control character"));
    }
    let mut rest = format;
    let mut placeholders = 0;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return Err(format!("{KEY}: a '{{' is never closed"));
        };
        if !matches!(&after[..close], "r" | "g" | "b" | "hex") {
            return Err(format!("{KEY}: unknown placeholder (expected {{r}}, {{g}}, {{b}} or {{hex}})"));
        }
        placeholders += 1;
        rest = &after[close + 1..];
    }
    if placeholders == 0 {
        return Err(format!("{KEY}: no placeholder (expected {{r}}, {{g}}, {{b}} or {{hex}})"));
    }
    Ok(())
}

/// The longest `[shield] on_text` or `off_text`, in bytes.
pub const SHIELD_TEXT_MAX: usize = 256;

/// `[shield]`: empty by default, no Shield anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShieldConfig {
    /// Absolute path; the mode is on while this file exists.
    pub flag: String,
    pub on: Vec<String>,
    pub off: Vec<String>,
    /// `{id}` as one whole element; empty: the blocked devices cannot be allowed from alpheus.
    pub allow: Vec<String>,
    /// None: USBGuard's own command; `[]`: no device list.
    pub blocked: Option<Vec<String>>,
    pub on_text: Option<String>,
    pub off_text: Option<String>,
}

impl ShieldConfig {
    /// `flag`, `on` and `off` all set.
    pub fn configured(&self) -> bool {
        !self.flag.is_empty() && !self.on.is_empty() && !self.off.is_empty()
    }

    /// The command printing the blocked devices; empty: none.
    pub fn blocked_argv(&self) -> &[String] {
        const DEFAULT: &[&str] = &["usbguard", "list-devices", "--blocked"];
        match &self.blocked {
            Some(v) => v,
            None => {
                static OWNED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
                OWNED.get_or_init(|| DEFAULT.iter().map(|s| s.to_string()).collect())
            }
        }
    }

    pub fn on_body(&self) -> &str {
        self.on_text.as_deref().unwrap_or("Protections for public networks are on.")
    }

    pub fn off_body(&self) -> &str {
        self.off_text.as_deref().unwrap_or("Back to the usual settings.")
    }
}

/// `[shield]` checked: the hard errors of the file.
pub(super) fn check_shield(sh: &ShieldConfig) -> Result<(), String> {
    if !sh.flag.is_empty() {
        let p = Path::new(&sh.flag);
        if !p.is_absolute() || p.file_name().is_none() || sh.flag.ends_with('/') || sh.flag.contains('\0') {
            return Err("shield.flag: must be an absolute path to a file".into());
        }
    }
    for (key, command) in [
        ("shield.on", sh.on.as_slice()),
        ("shield.off", sh.off.as_slice()),
        ("shield.allow", sh.allow.as_slice()),
        ("shield.blocked", sh.blocked.as_deref().unwrap_or(&[])),
    ] {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}: an argument holds a NUL"));
        }
    }
    if !sh.allow.is_empty() {
        let whole = sh.allow.iter().filter(|a| a.as_str() == "{id}").count();
        let any = sh.allow.iter().filter(|a| a.contains("{id}")).count();
        if whole != 1 || any != 1 {
            return Err("shield.allow: {id} must be a whole element, once".into());
        }
    }
    for (key, t) in [("shield.on_text", &sh.on_text), ("shield.off_text", &sh.off_text)] {
        if t.as_ref().is_some_and(|t| t.len() > SHIELD_TEXT_MAX || t.chars().any(|c| c.is_control() || format_char(c))) {
            return Err(format!("{key}: at most {SHIELD_TEXT_MAX} bytes, no control or format character"));
        }
    }
    Ok(())
}

/// A Unicode format character (Cf) that hides or reorders text: bidi controls, zero width, soft
/// hyphen, word joiner and invisible operators, BOM. (ZWNJ and ZWJ are shaping, but a notice body
/// has no use for them either.)
fn format_char(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}
