//! Without a daemon, launcher.toml's warning is said by the program that read it.

use crate::start::outcome::alone_command;

#[test]
fn a_launcher_toml_that_is_not_used_is_said() {
    let dir = std::env::temp_dir().join(format!("alpheus-alone-warning-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("launcher.toml");
    let said = |text: &str| {
        std::fs::write(&path, text).unwrap();
        let mut lines = Vec::new();
        let argv = alone_command(&path, &[], &mut |w| lines.push(w.to_string()));
        (argv[0].clone(), lines)
    };
    assert_eq!(said("terminal = []"), ("foot".to_string(), vec!["launcher.toml: invalid terminal, defaults used".to_string()]));
    assert_eq!(said("terminal = [\"kitty\"]"), ("kitty".to_string(), Vec::new()));
    std::fs::remove_dir_all(&dir).unwrap();
}
