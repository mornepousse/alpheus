//! `Argv`, a command line checked once: a program that is not blank, its arguments, no NUL.
//!
//! Never:
//! - hold a command that was not checked: the list is private, and every way in goes through the
//!   check (`an_empty_command_is_refused`, `fill_checks_what_it_built`);
//! - quote a refused value in an error: a command line can hold anything
//!   (`what_is_not_a_list_is_refused_without_its_value`).
//!
//! See: docs/decisions.md ("A command from a file is an Argv, checked where it is read").

mod de;
mod error;
mod fill;
mod r#override;

pub use de::optional;
pub(crate) use de::read_words;
pub use error::ArgvError;
pub use fill::substitute;
pub use r#override::Override;

#[cfg(test)]
mod tests;

/// A command line: the program first, then its arguments. There is no way to it but the check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argv(Vec<String>);

impl Argv {
    /// `words` as a command: the program first, not blank, and no NUL anywhere.
    pub fn new(words: Vec<String>) -> Result<Self, ArgvError> {
        check(&words)?;
        Ok(Self(words))
    }

    /// A command written in the code, for a default. A wrong one fails the test that builds it.
    pub fn fixed(words: &[&'static str]) -> Self {
        let words: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        debug_assert!(check(&words).is_ok(), "not a command");
        Self(words)
    }

    pub fn program(&self) -> &str {
        &self.0[0]
    }

    pub fn args(&self) -> &[String] {
        &self.0[1..]
    }

    /// The program and its arguments, as one list.
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }

    /// `f` given the program apart from its arguments, the shape the executor takes.
    pub fn with<T>(&self, f: impl FnOnce(&str, &[&str]) -> T) -> T {
        let args: Vec<&str> = self.args().iter().map(String::as_str).collect();
        f(self.program(), &args)
    }

    /// The command with each element that is a placeholder of `values` replaced whole, checked again.
    pub fn fill(&self, values: &[(&str, &str)]) -> Result<Self, ArgvError> {
        Self::new(fill::whole(&self.0, values))
    }

    /// The command with the placeholders replaced inside each element (`substitute`), checked again.
    pub fn substitute(&self, values: &[(&str, &str)]) -> Result<Self, ArgvError> {
        Self::new(self.0.iter().map(|a| substitute(a, values)).collect())
    }

    /// This command with `arg` as its last argument, checked again (a path or a URL built at run
    /// time).
    pub fn with_arg(&self, arg: &str) -> Result<Self, ArgvError> {
        Self::new(self.0.iter().cloned().chain([arg.to_string()]).collect())
    }

    /// This command run by `front` (a terminal, `systemd-run`): `front`'s words, then these.
    pub fn after(&self, front: &Self) -> Self {
        Self(front.0.iter().chain(&self.0).cloned().collect())
    }

    /// This command with `options` between its program and its arguments: words the caller writes
    /// itself, with no NUL, so what comes out is still a command.
    pub(crate) fn with_options(&self, options: Vec<String>) -> Self {
        debug_assert!(options.iter().all(|o| !o.contains('\0')), "not a command");
        Self([self.0[0].clone()].into_iter().chain(options).chain(self.args().iter().cloned()).collect())
    }
}

/// The words of a command that may be turned off, none for one that is: for a config check that
/// counts placeholders. What starts a command takes the `Option<&Argv>` itself.
pub fn words(command: Option<&Argv>) -> &[String] {
    command.map_or(&[], Argv::as_slice)
}

/// Whether `words` can be a command.
fn check(words: &[String]) -> Result<(), ArgvError> {
    let Some(program) = words.first() else { return Err(ArgvError::Empty) };
    if program.trim().is_empty() {
        return Err(ArgvError::BlankProgram);
    }
    if words.iter().any(|w| w.contains('\0')) {
        return Err(ArgvError::Nul);
    }
    Ok(())
}
