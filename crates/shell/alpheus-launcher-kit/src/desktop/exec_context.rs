//! `ExecContext`, what the field codes of an `Exec` value expand to, and the argument list built from it.

use super::bad_exec::BadExec;
use alpheus_common::exec::argv::Argv;
use std::path::Path;

pub struct ExecContext<'a> {
    pub name: &'a str,
    pub icon: Option<&'a str>,
    pub path: &'a Path,
}

/// Exec quoting as GLib/KDE do it (g_shell_parse_argv): double quotes (`\"` `` \` `` `\$` `\\`
/// inside them), single quotes (literal), a backslash outside quotes escapes the next character;
/// then field codes, outside quotes and inside double quotes alike:
/// %f %F %u %U and deprecated %d %D %n %N %v %m → removed (no file passed);
/// %i → "--icon" + icon when icon is Some, removed otherwise; %c → name; %k → path; %% → "%";
/// any other %x, and a lone trailing `%`, are rejected (`Err`) — unlike GLib, which silently
/// drops an unknown or malformed field code and runs whatever argument is left. The launcher
/// is strict here on purpose: a misinterpreted field code could launch the wrong command, so
/// the whole file is treated as invalid instead (the scan skips it and logs it, rather than
/// risk running something other than what was asked for).
/// An argument that was only removed codes (quoted or not) disappears.
/// The Desktop Entry spec forbids field codes inside quotes; real files have them and GLib expands them
/// there too. `%i` must be an unquoted argument of its own.
pub fn exec_argv(exec: &str, ctx: &ExecContext) -> Result<Vec<String>, BadExec> {
    let bad = |m: &str| Err(BadExec(m.to_string()));
    let mut argv = Vec::new();
    let mut chars = exec.chars().peekable();
    loop {
        while chars.next_if(|c| *c == ' ' || *c == '\t').is_some() {}
        if chars.peek().is_none() {
            break;
        }
        let mut arg = String::new();
        let (mut quoted, mut code, mut icon) = (false, false, false);
        let mut quote: Option<char> = None;
        loop {
            let Some(c) = chars.next() else {
                if quote.is_some() {
                    return bad("unterminated quote");
                }
                break;
            };
            match (quote, c) {
                (Some('\''), '\'') | (Some('"'), '"') => quote = None,
                // Single quotes: everything literal, field codes included.
                (Some('\''), _) => arg.push(c),
                (Some(_), '\\') => match chars.next() {
                    Some(e @ ('"' | '`' | '$' | '\\')) => arg.push(e),
                    Some(other) => {
                        arg.push('\\');
                        arg.push(other);
                    }
                    None => return bad("unterminated quote"),
                },
                (None, ' ' | '\t') => break,
                (None, '"' | '\'') => {
                    quote = Some(c);
                    quoted = true;
                }
                (None, '\\') => match chars.next() {
                    Some(e) => arg.push(e),
                    None => return bad("lone \\ at the end"),
                },
                // Unquoted or inside double quotes.
                (_, '%') => {
                    code = true;
                    match chars.next() {
                        Some('%') => arg.push('%'),
                        Some('f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm') => {}
                        Some('c') => arg.push_str(ctx.name),
                        Some('k') => arg.push_str(&ctx.path.to_string_lossy()),
                        Some('i') => icon = true,
                        Some(x) => return Err(BadExec(format!("unknown field code %{x}"))),
                        None => return bad("lone % at the end"),
                    }
                }
                _ => arg.push(c),
            }
        }
        if icon {
            if !arg.is_empty() || quoted {
                return bad("%i must be an argument of its own");
            }
            if let Some(i) = ctx.icon {
                argv.push("--icon".to_string());
                argv.push(i.to_string());
            }
            continue;
        }
        // `"%f"` disappears like `%f`; an explicit `""` (no code) stays an empty argument.
        if arg.is_empty() && code {
            continue;
        }
        argv.push(arg);
    }
    if argv.first().is_none_or(|p| p.is_empty()) {
        return bad("no program");
    }
    Ok(argv)
}

/// `exec_argv` as a command: one that is none (a blank program, a NUL) is a bad Exec too.
/// Words from another program's file, built at run time: they are checked here.
pub fn exec_command(exec: &str, ctx: &ExecContext) -> Result<Argv, BadExec> {
    Argv::new(exec_argv(exec, ctx)?).map_err(|e| BadExec(e.to_string()))
}
