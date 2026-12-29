//! Tests of the sound through `wpctl`: its status and volume read, the exact commands.

use crate::backends::sound::node_ref::NodeRef;
use crate::backends::sound::volume::Volume;
use crate::backends::sound::wpctl::*;
use crate::backends::sound::*;
use alpheus_common::backends::error::BackendError;
use alpheus_common::exec::fake::FakeExecutor;
use std::sync::Arc;

const STATUS: &str = include_str!("../../../tests/fixtures/wpctl-status.txt");

#[test]
fn parses_the_real_sinks() {
    let st = parse_status(STATUS).unwrap();
    assert_eq!(st.sinks.len(), 6);
    let def: Vec<_> = st.sinks.iter().filter(|n| n.default).collect();
    assert_eq!(def.len(), 1);
    assert_eq!(def[0].id, 116);
    assert_eq!(def[0].name, "CasqueBT");
    assert_eq!(def[0].volume, Volume { percent: 62, muted: false });
    assert_eq!(st.sinks[0].name, "Dock D6000 Dell");
    assert_eq!(st.sinks[0].volume.percent, 75);
    assert_eq!(st.sinks[1].name, "600 Series Chipset Family HD Audio HDMI / DisplayPort 1 Output");
}

#[test]
fn parses_sources_without_a_default_and_ignores_video() {
    let st = parse_status(STATUS).unwrap();
    assert_eq!(st.sources.len(), 3);
    assert!(st.sources.iter().all(|n| !n.default));
    assert_eq!(st.sources[2].id, 121);
    assert_eq!(st.sources[2].volume.percent, 35);
    assert!(!st.sinks.iter().chain(&st.sources).any(|n| n.name.contains("Camera")));
}

#[test]
fn muted_node() {
    let out = "Audio\n ├─ Sinks:\n │  *   50. Casque                [vol: 0.40 MUTED]\n";
    let st = parse_status(out).unwrap();
    assert_eq!(st.sinks[0].volume, Volume { percent: 40, muted: true });
    assert!(st.sinks[0].default);
}

#[test]
fn no_audio_section_is_unreadable() {
    assert!(matches!(parse_status("nothing useful\n"), Err(BackendError::Unparsable { .. })));
}

#[test]
fn get_volume() {
    assert_eq!(parse_get_volume("Volume: 0.62\n").unwrap(), Volume { percent: 62, muted: false });
    assert_eq!(parse_get_volume("Volume: 0.30 [MUTED]\n").unwrap(), Volume { percent: 30, muted: true });
    assert!(parse_get_volume("anything at all").is_err());
    assert!(parse_get_volume("Volume: abc").is_err());
}

#[test]
fn exact_commands() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.62\n");
    f.ok("wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 0.65", "");
    f.ok("wpctl set-volume -l 1.0 64 1.00", "");
    f.ok("wpctl set-default 116", "");
    let s = WpctlSound::new(f);
    assert_eq!(s.volume().unwrap().percent, 62);
    s.set_volume(NodeRef::DefaultSink, 65).unwrap();
    s.set_volume(NodeRef::Id(64), 150).unwrap(); // clamped to 100%
    s.set_default(116).unwrap();
}

/// `wpctl set-mute <node> toggle`: by id for a node, by the default's name for the defaults (the
/// quick panel's own lines), never an explicit `0` or `1`.
#[test]
fn mute_toggles_by_the_nodes_own_name() {
    let f = Arc::new(FakeExecutor::new());
    for target in ["64", "@DEFAULT_AUDIO_SINK@", "@DEFAULT_AUDIO_SOURCE@"] {
        f.ok(&format!("wpctl set-mute {target} toggle"), "");
    }
    let s = WpctlSound::new(f.clone());
    s.toggle_mute(NodeRef::Id(64)).unwrap();
    s.toggle_mute(NodeRef::DefaultSink).unwrap();
    s.toggle_mute(NodeRef::DefaultSource).unwrap();
    assert_eq!(
        f.calls(),
        ["wpctl set-mute 64 toggle", "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle", "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"]
    );
}

#[test]
fn missing_tool() {
    let s = WpctlSound::new(Arc::new(FakeExecutor::new()));
    assert_eq!(s.status(), Err(BackendError::Missing { tool: "wpctl".into() }));
}
