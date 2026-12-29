//! The card's fonts and colours, read from the user's configuration.

use std::path::Path;

use alpheus_common::theme::mode_file::{read_mode, runtime_from};
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::resolved::resolve_dir;
use alpheus_paint::fonts::Fonts;

use super::unavailable::Unavailable;
use crate::log::log;
use crate::paint::style::{ROW_HEIGHT, font_config};

/// The card's fonts and colours, read from the user's configuration; `Unavailable` when no font loads.
pub(super) fn load_style() -> Result<(Fonts, Roles), Unavailable> {
    let config = alpheus_common::paths::config_dir();
    let runtime = runtime_from(|k| std::env::var_os(k));
    let roles = roles_in(&config, &alpheus_common::paths::state_dir(), runtime.as_deref());
    let Ok((fonts, _)) = Fonts::load(&font_config(&config), ROW_HEIGHT) else {
        log("no font");
        return Err(Unavailable::MissingGlobal);
    };
    Ok((fonts, roles))
}

/// The card's colours: theme.toml of `config` with the settings file's saved theme keys (from
/// `state`) over it, the mode from the daemon's file under `runtime` in mode auto.
pub(super) fn roles_in(config: &Path, state: &Path, runtime: Option<&Path>) -> Roles {
    let saved = ThemeSaved::read(state);
    resolve_dir(config, &saved, || Some(read_mode(runtime))).1.roles
}
