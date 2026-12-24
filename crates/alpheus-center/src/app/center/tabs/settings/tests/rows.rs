//! Tests of what a row shows and what a step sends.

use crate::app::center::tabs::settings::rows::{
    RowView, chooser_next, chooser_value, display, list_of, row_view, step, switch_value, unquote,
};
use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::key;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::row::Row;

fn k(path: &str) -> &'static Key {
    key(path).unwrap()
}

fn row(path: &str, origin: Origin, value: &str, file_value: Option<&str>, note: Option<&str>) -> Row {
    Row { key: k(path), origin, value: value.into(), file_value: file_value.map(Into::into), note: note.map(Into::into) }
}

fn view(path: &str, origin: Origin, value: &str, file_value: Option<&str>) -> RowView {
    row_view(k(path), &row(path, origin, value, file_value, None))
}

#[test]
fn tags_follow_the_origin() {
    assert_eq!(view("height", Origin::Saved, "30", None).tag, Some("saved"));
    assert_eq!(view("height", Origin::File, "24", None).tag, Some("bar.toml"));
    assert_eq!(view("launcher.rows", Origin::File, "10", None).tag, Some("launcher.toml"));
    assert_eq!(view("height", Origin::Default, "22", None).tag, None);
    assert_eq!(view("height", Origin::Stale, "99", None).tag, Some("not applied"));
}

#[test]
fn hint_says_what_reset_goes_back_to() {
    // Saved over the default: Reset lands on the default.
    assert_eq!(view("height", Origin::Saved, "30", None).hint, "Reset: 30, the default");
    // Saved over a different value in the file: the file says so, and Reset lands on it.
    assert_eq!(view("height", Origin::Saved, "30", Some("24")).hint, "bar.toml says 24 · Reset: 24 from bar.toml");
    // Nothing saved: nothing to reset.
    assert_eq!(view("height", Origin::File, "24", None).hint, "");
    assert_eq!(view("height", Origin::Default, "22", None).hint, "");
    // A stale row shows the check's words first.
    let r = row("height", Origin::Stale, "99", Some("24"), Some("height must be between 12 and 64"));
    assert_eq!(row_view(k("height"), &r).hint, "height must be between 12 and 64 · bar.toml says 24 · Reset: 24 from bar.toml");
}

#[test]
fn values_read_as_a_person_says_them() {
    assert_eq!(display(k("clock.calendar"), "true"), "on");
    assert_eq!(display(k("clock.calendar"), "false"), "off");
    assert_eq!(display(k("font.family"), "\"Example Sans\""), "Example Sans");
    assert_eq!(display(k("font.family"), "\"a\\\"b\""), "a\"b");
    assert_eq!(display(k("font.size"), "12.0"), "12.0");
    assert_eq!(display(k("launcher.skin_tone"), "\"medium\""), "medium");
    assert_eq!(display(k("battery.charge_limit"), "true"), "on");
    assert_eq!(display(k("modules"), "[\"clock\", \"battery\"]"), "2 shown");
    assert_eq!(display(k("resources.disk_mounts"), "[]"), "none");
    assert_eq!(display(k("notifications.rules"), "[{ app = \"Fictional {Chat}\" }, { app = \"Example Mail\" }]"), "2 rules");
}

#[test]
fn slider_off_value_reads_off() {
    assert_eq!(display(k("notifications.history"), "0"), "0");
    assert_eq!(display(k("launcher.query_history"), "0"), "off");
    assert_eq!(display(k("launcher.recent_files"), "0"), "off");
    assert_eq!(display(k("auto.power_saver"), "0"), "off");
    assert_eq!(display(k("auto.power_saver"), "20"), "20");
}

#[test]
fn a_step_is_one_step_clamped() {
    assert_eq!(step(k("height"), "22", 1).as_deref(), Some("23"));
    assert_eq!(step(k("height"), "22", -1).as_deref(), Some("21"));
    assert_eq!(step(k("height"), "64", 1), None, "at the top");
    assert_eq!(step(k("height"), "12", -1), None, "at the bottom");
    assert_eq!(step(k("font.size"), "12.0", 1).as_deref(), Some("12.5"));
    assert_eq!(step(k("theme.opacity"), "0.55", 1).as_deref(), Some("0.60"));
    assert_eq!(step(k("theme.opacity"), "1.00", 1), None);
}

#[test]
fn the_off_value_is_left_and_entered_at_the_lowest_step() {
    assert_eq!(step(k("auto.power_saver"), "off", 1).as_deref(), Some("5"));
    assert_eq!(step(k("auto.power_saver"), "off", -1), None);
    assert_eq!(step(k("auto.power_saver"), "5", -1).as_deref(), Some("0"), "below the lowest step is off");
    assert_eq!(step(k("launcher.query_history"), "off", 1).as_deref(), Some("5"));
    assert_eq!(step(k("launcher.query_history"), "5", -1).as_deref(), Some("0"));
    assert_eq!(step(k("height"), "garbage", 1), None);
    assert_eq!(step(k("clock.calendar"), "on", 1), None, "a switch has no step");
}

#[test]
fn a_chooser_moves_and_stops_at_its_ends() {
    assert_eq!(chooser_next(k("launcher.skin_tone"), "medium", 1).as_deref(), Some("medium-dark"));
    assert_eq!(chooser_next(k("launcher.skin_tone"), "none", -1), None);
    assert_eq!(chooser_next(k("launcher.skin_tone"), "dark", 1), None);
    assert_eq!(chooser_value(k("launcher.skin_tone"), "medium"), "\"medium\"");
    assert_eq!(chooser_value(k("battery.charge_limit"), "on"), "true");
    assert_eq!(chooser_value(k("battery.charge_limit"), "off"), "false");
}

#[test]
fn lists_read_back_with_their_escapes() {
    assert_eq!(list_of("[\"a\", \"b,c\", \"d\\\"e\"]"), ["a", "b,c", "d\"e"]);
    assert_eq!(list_of("[]"), Vec::<String>::new());
    assert_eq!(list_of("nonsense"), Vec::<String>::new());
    assert_eq!(unquote("\"\\u00e9\\t\""), Some("é\t".into()));
    assert_eq!(unquote("bare"), None);
}

#[test]
fn a_switch_flips_what_it_shows() {
    assert_eq!(switch_value("on"), "false");
    assert_eq!(switch_value("off"), "true");
}
