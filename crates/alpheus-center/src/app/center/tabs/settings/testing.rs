//! Fixtures of the Settings tab's tests. They are a reply with every key, an app on the tab, and a pump that
//! runs the app's requests through the worker's own functions against `FakeSettings`.

use super::SettingsTab;
use crate::app::center::App;
use crate::app::center::testing::ready_app;
use crate::backends::set::Backends;
use crate::backends::settings::testing::FakeSettings;
use crate::run::worker;
use crate::run::worker::request::Request;
use crate::state::tab::Tab;
use alpheus_common::settings::keys::widget::Widget;
use alpheus_common::settings::keys::{KEYS, Key};
use alpheus_common::wire::settings::SettingsBody;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::row::Row;
use std::sync::Arc;
use std::time::Instant;

/// A placeholder value for a widget: the lowest slider step, the first word, nothing listed.
fn placeholder(k: &Key) -> String {
    match k.widget {
        Widget::Switch => "false".into(),
        Widget::Slider { min, step, .. } => super::rows::number(min, step, step.fract() != 0.0),
        Widget::Chooser(words) if words == ["on", "off"] => "false".into(),
        Widget::Chooser(words) => format!("\"{}\"", words[0]),
        Widget::Text { .. } => match k.path {
            "font.family" => "\"Example Sans\"".into(),
            "clock.format" => "\"%H:%M\"".into(),
            "clock.date" => "\"%a %d %b\"".into(),
            "launcher.search" => "\"https://example.org/?q=%s\"".into(),
            _ => "\"example\"".into(),
        },
        Widget::Path => "\"~/Pictures\"".into(),
        Widget::Words { all, .. } => format!("[\"{}\", \"{}\"]", all[0], all[1]),
        Widget::Strings { .. } | Widget::Rules => "[]".into(),
        Widget::NightLight => "\"off\"".into(),
    }
}

/// Every key at its placeholder, the default origin, `[shield]` configured.
pub fn body() -> SettingsBody {
    let rows = KEYS.iter().map(|k| Row { key: k, origin: Origin::Default, value: placeholder(k), file_value: None, note: None });
    SettingsBody { rows: rows.collect(), shield: true }
}

/// Sets what the daemon says of `path`.
pub fn set(b: &mut SettingsBody, path: &str, origin: Origin, value: &str, file_value: Option<&str>) {
    let r = b.rows.iter_mut().find(|r| r.key.path == path).expect("a key of the table");
    (r.origin, r.value, r.file_value) = (origin, value.to_string(), file_value.map(Into::into));
}

/// The Settings tab shown, over `body`.
pub fn app(body: SettingsBody) -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Settings, Instant::now());
    a.take_requests();
    a.settings = SettingsTab::default();
    a.settings.load(Ok(body));
    a
}

/// An app on `page` and a daemon that answers like `FakeSettings` over `body`.
pub fn rig(page: alpheus_common::settings::keys::page::Page, body: SettingsBody) -> (App, Arc<FakeSettings>, Backends) {
    let fake = Arc::new(FakeSettings::new(body.clone()));
    let mut b = Backends::system_isolated(
        Arc::new(crate::exec::fake::FakeExecutor::new()),
        std::env::temp_dir().join("alpheus-settings-no-runtime"),
    );
    b.settings = fake.clone();
    let mut a = app(body);
    a.settings.set_page(page);
    (a, fake, b)
}

/// Runs what the app asked, as the worker would, and feeds the answers back, until it asks no more.
pub fn pump(a: &mut App, b: &Backends) {
    let now = Instant::now();
    for _ in 0..8 {
        let reqs = a.take_requests();
        if reqs.is_empty() {
            return;
        }
        for r in reqs {
            match r {
                Request::Do(op) => a.on_update(worker::respond(b, op), now),
                Request::Refresh(ds) => {
                    for d in ds {
                        for u in worker::fetch::fetch_all(b, d, &|_| None) {
                            a.on_update(u, now);
                        }
                    }
                }
                Request::Diag(_) => {}
            }
        }
    }
}
