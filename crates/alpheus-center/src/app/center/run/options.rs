//! `Options`, the command line of the control center, parsed.

use crate::state::intent::external::External;
use crate::state::tab::Tab;
use alpheus_common::center_control;
use alpheus_common::diagnostics::query::preset::Preset;
use alpheus_common::settings::keys::page::Page;

/// Command-line options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Tab shown on startup (`--tab <name>`).
    pub tab: Tab,
    /// The Settings page to open on (`--page <slug>`, or `--tab settings/<slug>`, which is how the
    /// daemon passes it on); an unknown page is none, which opens the first.
    pub page: Option<Page>,
    /// The Diag tab's preset to open on startup (`--preset <slug>`, only with `--tab diagnostics`).
    pub preset: Option<Preset>,
    /// The tool to run before the first draw (`--tool <mixer|network|bluetooth|connections>`).
    pub tool: Option<External>,
    /// The token of the window the daemon manages (`--managed <token>`, internal): it names the
    /// control socket and the busy lock this process serves.
    pub managed: Option<String>,
}

/// `alpheus [--tab <name>] [--preset <slug> | --tool <name>] [--managed <token>]`, also the
/// `--option=value` forms; a preset needs `--tab diagnostics`. The error is a message for the user: main shows it and exits with code 2.
pub fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut tab = Tab::Home;
    let mut page = None;
    let mut asked_page = false;
    let mut preset = None;
    let mut tool = None;
    let mut managed = None;
    let mut i = 0;
    while i < args.len() {
        if let Some(value) = option_value(args, &mut i, "--tab", "a tab name")? {
            // `settings/notifications`: the page rides on the tab's name.
            let (name, on) = value.split_once('/').map_or((value, None), |(t, p)| (t, Some(p)));
            tab = Tab::from_slug(name).ok_or_else(|| unknown("tab", value, Tab::ALL.iter().map(|t| t.slug())))?;
            if let Some(on) = on {
                (page, asked_page) = (crate::app::center::tabs::settings::listed_page(on), true);
            }
        } else if let Some(value) = option_value(args, &mut i, "--page", "a page name")? {
            (page, asked_page) = (crate::app::center::tabs::settings::listed_page(value), true);
        } else if let Some(value) = option_value(args, &mut i, "--preset", "a preset name")? {
            preset = Some(Preset::from_slug(value).ok_or_else(|| unknown("preset", value, Preset::ALL.iter().map(|p| p.slug())))?);
        } else if let Some(value) = option_value(args, &mut i, "--tool", "a tool name")? {
            tool = Some(External::from_slug(value).ok_or_else(|| unknown("tool", value, External::ALL.iter().map(|e| e.slug())))?);
        } else if let Some(value) = option_value(args, &mut i, "--managed", "a token")? {
            if !center_control::token::token_ok(value) {
                return Err("--managed expects the daemon's token".to_string());
            }
            managed = Some(value.to_string());
        } else {
            let a = &args[i];
            return Err(format!("unknown option: \"{a}\" (usage: alpheus [--terminal] [--tab <name>] [--preset <slug> | --tool <name>])"));
        }
        i += 1;
    }
    if asked_page && tab != Tab::Settings {
        return Err("--page needs --tab settings".to_string());
    }
    if preset.is_some() && tab != Tab::Diagnostics {
        return Err("--preset needs --tab diagnostics".to_string());
    }
    if preset.is_some() && tool.is_some() {
        return Err("--tool cannot go with --preset".to_string());
    }
    Ok(Options { tab, page, preset, tool, managed })
}

/// The value of option `name` when `args[*i]` is it, as `--name=value` or `--name value` (then `*i`
/// moves onto the value); None when `args[*i]` is another argument.
fn option_value<'a>(args: &'a [String], i: &mut usize, name: &str, expects: &str) -> Result<Option<&'a str>, String> {
    let a = args[*i].as_str();
    if a == name {
        *i += 1;
        let value = args.get(*i).map(String::as_str).ok_or_else(|| format!("{name} expects {expects}"))?;
        return Ok(Some(value));
    }
    Ok(a.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')))
}

/// The error for a `kind` ("tab", "preset", "tool") that `value` is not one of.
fn unknown<'a>(kind: &str, value: &str, names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    format!("unknown {kind}: \"{value}\" (expected: {})", names.join(", "))
}
