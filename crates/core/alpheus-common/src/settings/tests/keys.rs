//! Tests of the table of settable keys.

use crate::settings::keys::class::Class;
use crate::settings::keys::file::File;
use crate::settings::keys::page::Page;
use crate::settings::keys::widget::Widget;
use crate::settings::keys::*;
use std::collections::HashSet;

fn paths(page: Page) -> Vec<&'static str> {
    on_page(page).map(|k| k.path).collect()
}

fn slider(path: &str) -> (f64, f64, f64, Option<f64>) {
    match key(path).unwrap_or_else(|| panic!("no key {path}")).widget {
        Widget::Slider { min, max, step, off } => (min, max, step, off),
        w => panic!("{path} is {w:?}, not a slider"),
    }
}

#[test]
fn the_style_chooser_offers_the_default_style() {
    assert_eq!(BAR_STYLES.first(), Some(&crate::theme::settings::style::BarStyle::default().name()));
}

#[test]
fn every_path_is_unique_and_dotted() {
    let mut seen = HashSet::new();
    for k in KEYS {
        assert!(seen.insert(k.path), "{} twice", k.path);
        assert!(!k.path.starts_with('.') && !k.path.ends_with('.') && !k.path.contains(".."), "{}", k.path);
        assert!(k.path.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'.'), "{}", k.path);
        assert_eq!(key(k.path).map(|f| f.path), Some(k.path));
    }
    assert_eq!(key("height").map(|k| k.page), Some(Page::Bar));
    assert!(key("nope").is_none() && key("").is_none());
}

#[test]
fn each_page_has_its_keys_in_the_spec_order() {
    assert_eq!(
        paths(Page::Bar),
        [
            "modules",
            "height",
            "font.family",
            "font.size",
            "font.fallback",
            "clock.format",
            "clock.date",
            "clock.calendar",
            "clock.week_numbers",
            "resources.show",
            "resources.disk_mounts",
        ]
    );
    assert_eq!(
        paths(Page::Launcher),
        [
            "launcher.rows",
            "launcher.search",
            "launcher.history",
            "launcher.query_history",
            "launcher.recent_files",
            "launcher.skin_tone",
            "launcher.wallpaper.dir",
            "launcher.wallpaper.remember",
        ]
    );
    assert_eq!(
        paths(Page::Notifications),
        [
            "notifications.timeout",
            "notifications.timeout_min",
            "notifications.timeout_max",
            "notifications.max_visible",
            "notifications.width",
            "notifications.history",
            "notifications.dnd_while_sharing",
            "notifications.rules",
            "failed.notify",
            "osd.timeout_ms",
            "osd.kinds",
        ]
    );
    assert_eq!(
        paths(Page::Automations),
        [
            "auto.night_light",
            "auto.power_saver",
            "auto.headset_pause",
            "auto.shield.trusted_wifi",
            "battery.charge_limit",
            "displays.auto",
            "clipboard.enabled",
            "timer.work",
            "timer.short_break",
            "timer.long_break",
            "timer.rounds",
        ]
    );
    assert_eq!(paths(Page::Appearance), ["theme.opacity", "theme.theme", "theme.mode", "theme.style", "theme.module_colors"]);
    let total: usize =
        [Page::Bar, Page::Launcher, Page::Notifications, Page::Automations, Page::Appearance].map(|p| paths(p).len()).iter().sum();
    assert_eq!(total, KEYS.len(), "every key is on a page");
}

#[test]
fn each_key_is_in_the_file_of_its_words() {
    for k in KEYS {
        let want = if k.path.starts_with("launcher.") {
            File::Launcher
        } else if k.path.starts_with("theme.") {
            File::Theme
        } else {
            File::Bar
        };
        assert_eq!(k.file, want, "{}", k.path);
    }
    assert_eq!([File::Bar, File::Launcher, File::Theme].map(File::name), ["bar.toml", "launcher.toml", "theme.toml"]);
}

#[test]
fn sliders_have_min_below_max_and_a_step_that_divides_the_range() {
    let mut sliders = 0;
    for k in KEYS {
        let Widget::Slider { min, max, step, off } = k.widget else { continue };
        sliders += 1;
        assert!(min < max && step > 0.0, "{}", k.path);
        let n = (max - min) / step;
        assert!((n - n.round()).abs() < 1e-9, "{}: {step} does not divide {min}..{max}", k.path);
        if let Some(off) = off {
            assert!(off <= min, "{}: off is at or below the minimum", k.path);
        }
    }
    assert!(sliders >= 15);
}

#[test]
#[allow(clippy::float_cmp, reason = "the bounds are whole numbers, stored exactly")]
fn slider_bounds_match_the_spec() {
    assert_eq!(slider("height"), (12.0, 64.0, 1.0, None));
    assert_eq!(slider("font.size"), (6.0, 48.0, 0.5, None));
    assert_eq!(slider("osd.timeout_ms"), (600.0, 5000.0, 100.0, None));
    assert_eq!(slider("theme.opacity"), (0.3, 1.0, 0.05, None));
    assert_eq!((slider("notifications.history").0, slider("notifications.history").1), (0.0, 200.0));
    assert_eq!(slider("auto.power_saver"), (5.0, 50.0, 1.0, Some(0.0)));
    assert_eq!(slider("launcher.rows").0, 3.0);
    assert_eq!(slider("launcher.rows").1, 30.0);
    assert_eq!(slider("notifications.max_visible").1, 8.0);
    assert_eq!((slider("notifications.width").0, slider("notifications.width").1), (24.0, 80.0));
    assert_eq!((slider("timer.rounds").0, slider("timer.rounds").1), (1.0, 12.0));
    for zero_is_off in ["launcher.query_history", "launcher.recent_files"] {
        assert_eq!(slider(zero_is_off).0, 0.0);
        assert_eq!(slider(zero_is_off).3, Some(0.0));
    }
}

#[test]
fn page_slugs_round_trip() {
    assert_eq!(Page::LISTED.map(Page::slug), ["bar", "launcher", "notifications", "automations"]);
    assert_eq!(Page::LISTED.map(Page::title), ["Bar", "Launcher", "Notifications", "Automations"]);
    for p in Page::LISTED.into_iter().chain([Page::Appearance]) {
        assert_eq!(Page::from_slug(p.slug()), Some(p));
    }
    assert_eq!(Page::from_slug("settings"), None);
    assert_eq!(Page::from_slug("Bar"), None);
    assert_eq!(Page::from_slug(""), None);
}

#[test]
fn no_out_of_scope_key() {
    for k in KEYS {
        for last in k.path.split('.') {
            assert!(
                !["command", "commands", "hooks", "bindings", "actions", "sources", "colors", "tts", "stt"].contains(&last),
                "{} is file-only",
                k.path
            );
        }
    }
}

#[test]
fn the_keys_a_thread_keeps_for_its_life_are_asked_about_first() {
    // The daemon restarts for a change of these (`settings::class`): the center must `check` first,
    // and it only does for `MayRestart`.
    for path in ["auto.shield.trusted_wifi", "battery.charge_limit", "auto.power_saver", "auto.headset_pause"] {
        assert_eq!(key(path).unwrap().class, Class::MayRestart, "{path}");
    }
}
