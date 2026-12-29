//! What the Appearance tab reads when it is shown.

use crate::app::center::App;
use crate::app::center::tabs::appearance::focus::Focus;
use crate::look::entry::{WALLPAPER, entries};
use alpheus_common::theme::mode_file::read_mode;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::load_settings_over;
use alpheus_common::theme::settings::source::ThemeSource;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;

impl App {
    /// The tab is being shown: reads theme.toml (what is in effect), the daemon's mode and the
    /// preview. Everything the tab computes starts here.
    pub(crate) fn appearance_open(&mut self) {
        let a = &mut self.appearance;
        a.entries = entries();
        let saved = a.state.as_deref().map(ThemeSaved::read).unwrap_or_default();
        let (settings, _) = match &a.dir {
            Some(dir) => load_settings_over(dir, &saved),
            None => (ThemeSettings::default(), Vec::new()),
        };
        let key = match &settings.source {
            ThemeSource::Wallpaper => WALLPAPER,
            ThemeSource::Preset(name) => name,
        };
        a.overrides = settings.overrides.clone();
        a.applied = a.entries.iter().position(|e| e.key == key);
        a.cursor = a.applied.unwrap_or(0);
        a.mode = settings.mode;
        a.applied_mode = settings.mode;
        a.focus = Focus::List;
        a.module_colors = settings.module_colors;
        a.applied_module_colors = settings.module_colors;
        a.style = settings.style;
        a.applied_style = settings.style;
        a.opacity = settings.opacity;
        a.auto_mode = read_mode(a.runtime.as_deref());
        a.wallpaper = None;
        a.refresh_preview();
    }
}
