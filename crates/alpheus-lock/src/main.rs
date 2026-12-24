//! The production locker: always fully hardened, always the system PAM.
fn main() {
    let dirs = alpheus_lock::auth::pam::SERVICE_DIRS.map(std::path::Path::new);
    if let Some(code) = alpheus_lock::auth::pam::preflight(&dirs) {
        std::process::exit(code);
    }
    std::process::exit(alpheus_lock::run(alpheus_lock::Hardening::Full, alpheus_lock::auth::pam::Pam::for_current_user));
}
