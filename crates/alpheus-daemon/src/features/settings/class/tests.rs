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
    // A kind whose source the modules already start applies in place (the pills read the kinds at each change).
    assert_eq!(
        restart(
            "modules = [\"osd\", \"bluetooth\"]\n[osd]\nkinds = [\"volume\"]",
            "modules = [\"osd\", \"bluetooth\"]\n[osd]\nkinds = [\"volume\", \"bluetooth\"]"
        ),
        None
    );
    // The keyboard layout's pill brings the keyboard reader.
    assert_eq!(restart(OSD_VOLUME, "modules = [\"osd\"]\n[osd]\nkinds = [\"volume\", \"layout\"]"), Some("to start the keyboard reader"));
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
}

#[test]
fn power_saver_needing_upower_restarts_otherwise_in_place() {
    // Nothing reads the battery: the saver brings the battery and the profile readers.
    assert_eq!(restart(r#"modules = ["clock"]"#, "modules = [\"clock\"]\n[auto]\npower_saver = 20"), Some("to start the battery reader"));
    // The battery module already reads both: the threshold and the switch off are in place.
    let on = "modules = [\"battery\", \"quick\"]\n[auto]\npower_saver = 20";
    assert_eq!(restart(on, "modules = [\"battery\", \"quick\"]\n[auto]\npower_saver = 35"), None);
    assert_eq!(restart(on, "modules = [\"battery\", \"quick\"]"), None);
    // The last reader of the battery going with the saver stops it.
    assert_eq!(restart("modules = [\"clock\"]\n[auto]\npower_saver = 20", r#"modules = ["clock"]"#), Some("to stop the battery reader"));
}

#[test]
fn headset_pause_needing_sound_restarts() {
    assert_eq!(restart(r#"modules = ["clock"]"#, "modules = [\"clock\"]\n[auto]\nheadset_pause = true"), Some("to start the sound reader"));
    let volume = "modules = [\"volume\", \"media\"]";
    assert_eq!(restart(volume, &format!("{volume}\n[auto]\nheadset_pause = true")), None, "the sound and the media are read already");
}

#[test]
fn a_trusted_wifi_list_is_read_by_the_network_thread_so_a_change_restarts() {
    let shield = "[shield]\nflag = \"/var/lib/shield/on\"\non = [\"true\"]\noff = [\"true\"]\n";
    let with = |list: &str| format!("modules = [\"network\"]\n{shield}[auto.shield]\ntrusted_wifi = {list}");
    assert_eq!(restart(&with(r#"["home-5g"]"#), &with(r#"["home-5g"]"#)), None);
    assert_eq!(restart(&with(r#"["home-5g"]"#), &with(r#"["home-5g", "cafe-guest"]"#)), Some("to read the trusted Wi-Fi networks again"));
}

#[test]
fn the_charge_limit_is_kept_by_the_battery_thread_so_a_change_restarts() {
    let with = |limit: &str| format!("modules = [\"battery\"]\n[battery]\n{limit}");
    assert_eq!(restart(&with("charge_limit = true"), &with("charge_limit = true")), None);
    assert_eq!(restart(&with(""), &with("charge_limit = true")), Some("to ask UPower for the charge limit again"));
    assert_eq!(restart(&with("charge_limit = true"), &with("charge_limit = false")), Some("to ask UPower for the charge limit again"));
}
