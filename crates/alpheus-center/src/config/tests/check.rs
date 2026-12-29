//! What a `run` that is not a list does to `config.toml`.

use crate::config::Config;
use alpheus_common::temp_path::TempPath;

#[test]
fn a_run_that_is_not_a_list_of_strings_drops_its_check_alone() {
    for run in ["\"tool --token secret-value\"", "3", "true", "{ a = \"secret-value\" }", "[\"x\", 3]"] {
        let text = format!(
            "[commands]\nmixer = [\"m\"]\n[[diagnostics.checks]]\nname = \"bad\"\nrun = {run}\n\
             [[diagnostics.checks]]\nname = \"fine\"\nrun = [\"x\"]\n"
        );
        let path = TempPath::dir("check-run").below("config.toml");
        std::fs::write(&path, text).unwrap();
        let (c, w) = Config::load(&path);
        assert_eq!(c.commands.mixer.program(), "m", "{run}: the rest of the file is kept");
        assert_eq!(c.diagnostics.checks.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["fine"], "{run}");
        assert_eq!(w.as_deref(), Some("[diagnostics] a check with a bad name or run, or a fix over 200 characters was ignored"), "{run}");
    }
}
