use super::*;

fn config(text: &str) -> BarConfig {
    BarConfig::from_text(text).unwrap_or_else(|e| panic!("fixture: {e}"))
}

/// `after` over `before`, both from a `bar.toml` text.
fn restart(before: &str, after: &str) -> Option<&'static str> {
    restarts(&config(before), &config(after))
}

const OSD_VOLUME: &str = "modules = [\"osd\"]\n[osd]\nkinds = [\"volume\"]";

#[test]
fn restart_decision_table() {
    // The order of the modules starts nothing.
    assert_eq!(restart(r#"modules = ["clock", "volume"]"#, r#"modules = ["volume", "clock"]"#), None);
    // A module that brings a source.
    assert_eq!(restart(r#"modules = ["clock"]"#, r#"modules = ["clock", "bluetooth"]"#), Some("to start the Bluetooth reader"));
    // The last user of a source goes.
    assert_eq!(restart(r#"modules = ["clock", "volume"]"#, r#"modules = ["clock"]"#), Some("to stop the sound reader"));
    // Another user of the source stays: nothing stops.
    assert_eq!(restart(r#"modules = ["clock", "volume", "osd"]"#, r#"modules = ["clock", "osd"]"#), None);
    // An OSD kind brings the source it reads, when the module is there.
    assert_eq!(
        restart(OSD_VOLUME, "modules = [\"osd\"]\n[osd]\nkinds = [\"volume\", \"bluetooth\"]"),
        Some("to start the Bluetooth reader")
    );
    // Brightness is read on request: no source.
    assert_eq!(restart(OSD_VOLUME, "modules = [\"osd\"]\n[osd]\nkinds = [\"volume\", \"brightness\"]"), None);
    // The OSD's kinds bring nothing without the module.
    assert_eq!(restart(r#"modules = ["clock"]"#, "modules = [\"clock\"]\n[osd]\nkinds = [\"bluetooth\"]"), None);
    // The power saver reads the battery and the profile: UPower was not asked before.
    assert_eq!(restart(r#"modules = ["clock"]"#, "modules = [\"clock\"]\n[auto]\npower_saver = 20"), Some("to start the battery reader"));
    // The battery and the quick panel already read both: nothing to start.
    assert_eq!(restart("modules = [\"battery\", \"quick\"]", "modules = [\"battery\", \"quick\"]\n[auto]\npower_saver = 20"), None);
    // A format is not a source.
    assert_eq!(restart(r#"modules = ["clock"]"#, "modules = [\"clock\"]\n[clock]\nformat = \"%H:%M:%S\""), None);
    // The bar's own keys that are not sources: nothing starts or stops.
    assert_eq!(restart(r#"modules = ["clock"]"#, "modules = [\"clock\"]\nheight = 30"), None);
    assert_eq!(restart(r#"modules = ["clock"]"#, "modules = [\"clock\"]\n[font]\nsize = 14.0"), None);
    let resources = "modules = [\"resources\"]\n[resources]\nshow = ";
    assert_eq!(restart(&format!("{resources}[\"cpu\"]"), &format!("{resources}[\"cpu\", \"gpu\", \"disk\"]")), None, "the reader stays");
    assert_eq!(restart(&format!("{resources}[\"cpu\"]"), r#"modules = ["clock"]"#), Some("to stop the resources reader"));
    assert_eq!(restart(r#"modules = ["clock"]"#, &format!("{resources}[\"cpu\"]")), Some("to start the resources reader"));
}

#[test]
fn a_module_wired_at_start_restarts_the_bar() {
    // The output manager is bound with the other globals, the focus timer restored with its state.
    assert_eq!(restart(r#"modules = ["clock"]"#, r#"modules = ["clock", "displays"]"#), Some("to start the display manager"));
    assert_eq!(restart(r#"modules = ["clock", "displays"]"#, r#"modules = ["clock"]"#), Some("to stop the display manager"));
    assert_eq!(restart(r#"modules = ["clock"]"#, r#"modules = ["timer", "clock"]"#), Some("to start the focus timer"));
    assert_eq!(restart(r#"modules = ["timer", "clock"]"#, r#"modules = ["clock", "timer"]"#), None, "its place is not its wiring");
}
