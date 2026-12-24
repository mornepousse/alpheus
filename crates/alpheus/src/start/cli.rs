//! `Cli`, the command line: the options of the control center, and `--terminal`.

use alpheus_center::app::center::run::options::{Options, parse_options};

/// The command line: the options of the control center, and `--terminal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub options: Options,
    pub terminal: bool,
}

/// `--terminal` is taken out; the rest goes to `parse_options` (which owns the usage text).
pub fn parse_cli(args: &[String]) -> Result<Cli, String> {
    let terminal = args.iter().any(|a| a == "--terminal");
    let rest: Vec<String> = args.iter().filter(|a| *a != "--terminal").cloned().collect();
    Ok(Cli { options: parse_options(&rest)?, terminal })
}

/// Whether the command line names a tab (`--tab X` or `--tab=X`): a Home that was asked for is
/// not the Home of no option.
pub fn tab_given(args: &[String]) -> bool {
    args.iter().any(|a| a == "--tab" || a.starts_with("--tab="))
}
