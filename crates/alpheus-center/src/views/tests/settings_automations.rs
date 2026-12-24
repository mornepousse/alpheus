//! The Automations page as a snapshot: the night light group open on its hours, a saved power
//! saver, a charge limit left alone, and a timer that is not there.

use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::testing::{app, body, set};
use crate::state::item::Item;
use crate::ui::testing::draw;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::wire::settings::origin::Origin;

#[test]
fn settings_automations_page() {
    let mut b = body();
    set(&mut b, "modules", Origin::Default, r#"["battery", "displays", "clock"]"#, None);
    set(&mut b, "auto.night_light", Origin::Saved, r#"{ from = "22:00", temperature = 4000, to = "06:30" }"#, Some("false"));
    set(&mut b, "auto.power_saver", Origin::Saved, "20", None);
    set(&mut b, "battery.charge_limit", Origin::Default, "\"\"", None);
    let mut a = app(b);
    a.settings.set_page(Page::Automations);
    a.settings.open = Some("auto.night_light");
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("auto.night_light", 1))).unwrap();
    insta::assert_snapshot!("automations_page_87x30", draw(&a, 87, 30).0.join("\n"));
}
