//! The production locker: always fully hardened, always the system PAM.
fn main() {
    std::process::exit(alpheus_lock::run(alpheus_lock::Hardening::Full, alpheus_lock::pam::Pam::for_current_user));
}
