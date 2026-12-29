use crate::app::center::tabs::settings::night::{Field, adjust, edited, entries, fields, next_mode, summary, text_of};

const OFF: &str = "false";
const HOURS: &str = r#"{ from = "22:00", temperature = 4000, to = "06:30" }"#;
const SUN: &str = "{ latitude = 48.9, longitude = 2.3, temperature = 3500 }";

fn texts(raw: &str) -> Vec<String> {
    entries(raw).into_iter().map(|e| e.text).collect()
}

#[test]
fn the_row_says_what_the_night_is() {
    assert_eq!(summary(OFF), "off");
    assert_eq!(summary(HOURS), "22:00 → 06:30 · 4000 K");
    assert_eq!(summary(SUN), "sun 48.90, 2.30 · 3500 K");
    assert_eq!(summary("garbage"), "off", "a value that is not a table reads as off");
}

#[test]
fn the_group_shows_the_fields_of_its_mode() {
    assert_eq!(texts(OFF), ["Mode         off"]);
    assert_eq!(texts(HOURS), ["Mode         hours", "From         22:00", "To           06:30", "Temperature  4000 K"]);
    assert_eq!(texts(SUN), ["Mode         sun", "Latitude     48.90", "Longitude    2.30", "Temperature  3500 K"]);
    assert_eq!(fields(HOURS), [Field::Mode, Field::From, Field::To, Field::Temperature]);
    assert_eq!(fields(SUN), [Field::Mode, Field::Latitude, Field::Longitude, Field::Temperature]);
}

#[test]
fn the_mode_cycles_off_hours_sun_and_is_saved_as_one_value() {
    let hours = next_mode(OFF, 1).unwrap();
    assert_eq!(hours, r#"{ from = "21:00", temperature = 4000, to = "07:00" }"#, "the file's own defaults, both ends together");
    let sun = next_mode(&hours, 1).unwrap();
    assert_eq!(sun, "{ latitude = 0.00, longitude = 0.00, temperature = 4000 }", "the place goes together, from/to are gone");
    assert_eq!(next_mode(&sun, 1).unwrap(), "false");
    assert_eq!(next_mode(OFF, -1).unwrap(), sun, "the other way round");
    assert_eq!(next_mode(HOURS, 1).unwrap(), "{ latitude = 0.00, longitude = 0.00, temperature = 4000 }", "the temperature goes along");
    assert_eq!(next_mode(SUN, -1).unwrap(), r#"{ from = "21:00", temperature = 3500, to = "07:00" }"#);
}

#[test]
fn arrows_step_the_times_by_a_quarter_hour_and_the_temperature_by_a_hundred() {
    assert_eq!(adjust(HOURS, 1, 1).unwrap(), r#"{ from = "22:15", temperature = 4000, to = "06:30" }"#);
    assert_eq!(adjust(HOURS, 2, -1).unwrap(), r#"{ from = "22:00", temperature = 4000, to = "06:15" }"#);
    let late = r#"{ from = "23:45", temperature = 4000, to = "06:30" }"#;
    assert_eq!(adjust(late, 1, 1).unwrap(), r#"{ from = "00:00", temperature = 4000, to = "06:30" }"#, "past midnight");
    assert_eq!(adjust(HOURS, 3, -1).unwrap(), r#"{ from = "22:00", temperature = 3900, to = "06:30" }"#);
    let hot = r#"{ from = "22:00", temperature = 6499, to = "06:30" }"#;
    assert_eq!(adjust(hot, 3, 1), None, "6499 is the warmest the file takes");
    let cold = r#"{ from = "22:00", temperature = 1000, to = "06:30" }"#;
    assert_eq!(adjust(cold, 3, -1), None);
    assert_eq!(adjust(SUN, 1, 1).unwrap(), "{ latitude = 49.90, longitude = 2.30, temperature = 3500 }", "a degree a step");
    assert_eq!(adjust(OFF, 0, 1).unwrap(), next_mode(OFF, 1).unwrap(), "the mode steps with the arrows too");
}

#[test]
fn the_text_box_edits_one_field_and_keeps_the_others() {
    assert_eq!(text_of(HOURS, Field::From), "22:00");
    assert_eq!(text_of(SUN, Field::Latitude), "48.90");
    assert_eq!(text_of(HOURS, Field::Temperature), "4000");
    assert_eq!(edited(HOURS, Field::From, "23:15").unwrap(), r#"{ from = "23:15", temperature = 4000, to = "06:30" }"#);
    assert_eq!(edited(SUN, Field::Longitude, "-3.5").unwrap(), "{ latitude = 48.90, longitude = -3.50, temperature = 3500 }");
    assert_eq!(edited(HOURS, Field::Temperature, "3000").unwrap(), r#"{ from = "22:00", temperature = 3000, to = "06:30" }"#);
    // A time the daemon will refuse is still sent, so its words are the ones under the box.
    assert_eq!(edited(HOURS, Field::To, "6:30").unwrap(), r#"{ from = "22:00", temperature = 4000, to = "6:30" }"#);
    assert_eq!(edited(SUN, Field::Latitude, "north").unwrap_err(), "a number");
    assert_eq!(edited(HOURS, Field::Temperature, "warm").unwrap_err(), "a whole number of kelvin");
}
