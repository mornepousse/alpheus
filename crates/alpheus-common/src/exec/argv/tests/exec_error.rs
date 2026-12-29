use crate::exec::argv::ArgvError;
use crate::exec::error::ExecError;

/// A command that is not one fails as its start did: nothing to find, or words no program takes.
#[test]
fn a_refused_command_is_the_failure_of_its_start() {
    assert_eq!(ExecError::from(ArgvError::Empty), ExecError::NotFound);
    assert_eq!(ExecError::from(ArgvError::BlankProgram), ExecError::NotFound);
    assert_eq!(ExecError::from(ArgvError::Nul), ExecError::Io("an argument of a command holds a NUL".into()));
}
