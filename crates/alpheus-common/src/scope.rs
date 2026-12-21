//! Where a program the user asked for is started: in its own `systemd-run --user --scope`, or bare
//! when systemd's user manager is not reachable. Shared by the daemon (the launcher, the hooks, the
//! session rows) and the control center's Power tab, whose locker must outlive a daemon restart.
//!
//! See: docs/decisions.md ("Everything a built-in spawns runs in its own scope").

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spawner {
    SystemdScope,
    Detached,
}

/// Decided once per open: SystemdScope iff "<runtime_dir>/systemd/private" exists.
pub fn spawner(runtime_dir: &Path) -> Spawner {
    if runtime_dir.join("systemd/private").exists() { Spawner::SystemdScope } else { Spawner::Detached }
}

pub const SYSTEMD_RUN: [&str; 6] = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--"];

/// SystemdScope → SYSTEMD_RUN + argv; Detached → argv.
pub fn wrap(spawner: Spawner, argv: Vec<String>) -> Vec<String> {
    match spawner {
        Spawner::SystemdScope => SYSTEMD_RUN.iter().map(|s| s.to_string()).chain(argv).collect(),
        Spawner::Detached => argv,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scope_follows_the_private_socket() {
        let dir = crate::temp_path::TempPath::new("scope");
        std::fs::create_dir_all(dir.join("systemd")).unwrap();
        assert_eq!(spawner(&dir), Spawner::Detached);
        std::fs::write(dir.join("systemd/private"), "").unwrap();
        assert_eq!(spawner(&dir), Spawner::SystemdScope);
        let argv = vec!["alpheus-lock".to_string()];
        assert_eq!(wrap(Spawner::Detached, argv.clone()), argv);
        let scoped = wrap(Spawner::SystemdScope, argv);
        assert_eq!(scoped[..6], SYSTEMD_RUN);
        assert_eq!(scoped[6], "alpheus-lock");
    }
}
