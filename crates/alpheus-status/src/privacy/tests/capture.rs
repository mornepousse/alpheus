//! Tests of what the sound graph says is captured, as the privacy model takes it.

use crate::privacy::ignoring::Ignoring as _;
use crate::privacy::tests::support::app_node;
use crate::privacy::tests::support::capture_of;
use crate::privacy::tests::support::graph_link;
use crate::privacy::tests::support::indicator;
use crate::privacy::tests::support::running_node;
use alpheus_sources::sound::pipewire::capture::kept;
use alpheus_sources::sound::pipewire::graph_node::GraphNode;

#[test]
fn the_microphone_is_a_source_linked_to_a_recording_stream() {
    for source in ["Audio/Source", "Audio/Source/Virtual"] {
        let c = capture_of(vec![(1, running_node(source)), (2, app_node("Stream/Input/Audio", "firefox"))], vec![graph_link(1, 2, true)]);
        assert_eq!(c.mic, indicator(&["firefox"], false), "{source}");
        assert!(!c.camera.active() && !c.screen.active());
    }
}

#[test]
fn a_stream_that_declares_itself_a_meter_or_a_filter_still_lights_it_unnamed() {
    // The properties are the client's own words: they never exempt a recorder, and the name that
    // comes with them is the client's too, so the holder is shown without one.
    let flags: [fn(&mut GraphNode); 4] = [|n| n.monitor = true, |n| n.capture_sink = true, |n| n.link_group = true, |n| n.passive = true];
    for set in flags {
        let mut consumer = app_node("Stream/Input/Audio", "pavucontrol");
        set(&mut consumer);
        let c = capture_of(vec![(1, running_node("Audio/Source")), (2, consumer)], vec![graph_link(1, 2, true)]);
        assert_eq!(c.mic, indicator(&[], true));
    }
    let c = capture_of(vec![(1, running_node("Audio/Source")), (2, app_node("Stream/Input/Audio/Foo", "x"))], vec![graph_link(1, 2, true)]);
    assert!(!c.mic.active());
}

#[test]
fn a_declared_passive_stream_cannot_hide_behind_an_ignored_name() {
    let mut consumer = app_node("Stream/Input/Audio", "easyeffects");
    consumer.passive = true;
    let c = capture_of(vec![(1, running_node("Audio/Source")), (2, consumer)], vec![graph_link(1, 2, true)]);
    assert!(c.without(&["easyeffects".to_string()]).mic.active());
}

#[test]
fn a_sink_monitor_is_no_microphone() {
    // A stream reading a playback sink's monitor links from an `Audio/Sink`, which is no producer.
    let mut consumer = app_node("Stream/Input/Audio", "cava");
    consumer.capture_sink = true;
    let c = capture_of(vec![(1, running_node("Audio/Sink")), (2, consumer)], vec![graph_link(1, 2, true)]);
    assert!(!c.mic.active());
}

#[test]
fn an_idle_link_lights_it_only_while_the_stream_runs() {
    let idle = |running| GraphNode { running, ..app_node("Stream/Input/Audio", "firefox") };
    let lit = |running, active| {
        capture_of(vec![(1, running_node("Audio/Source")), (2, idle(running))], vec![graph_link(1, 2, active)]).mic.active()
    };
    assert!(!lit(false, false));
    assert!(lit(true, false));
    assert!(lit(false, true));
}

#[test]
fn an_app_muted_stream_still_lights_the_microphone() {
    // The model has no per-stream mute: a running, linked stream holds the device.
    let mut consumer = app_node("Stream/Input/Audio", "firefox");
    consumer.passive = false;
    let c = capture_of(vec![(1, running_node("Audio/Source")), (2, consumer)], vec![graph_link(1, 2, true)]);
    assert_eq!(c.mic, indicator(&["firefox"], false));
}

#[test]
fn a_camera_is_a_device_video_source_linked_to_a_video_stream() {
    let cam = GraphNode { camera_device: true, ..running_node("Video/Source") };
    let c = capture_of(vec![(1, cam), (2, app_node("Stream/Input/Video", "org.chromium.Chromium"))], vec![graph_link(1, 2, true)]);
    assert_eq!(c.camera, indicator(&["org.chromium.Chromium"], false));
    assert!(!c.screen.active());
}

#[test]
fn a_running_camera_with_no_link_lights_it_unnamed() {
    let cam = GraphNode { camera_device: true, ..running_node("Video/Source") };
    let c = capture_of(vec![(1, cam.clone())], vec![]);
    assert_eq!(c.camera, indicator(&[], true));
    let idle = GraphNode { running: false, ..cam };
    assert!(!capture_of(vec![(1, idle)], vec![]).camera.active());
}

#[test]
fn a_portal_or_niri_producer_is_the_screen() {
    let c =
        capture_of(vec![(1, running_node("Video/Source")), (2, app_node("Stream/Input/Video", "firefox"))], vec![graph_link(1, 2, true)]);
    assert_eq!(c.screen, indicator(&["firefox"], false));
    assert!(!c.camera.active());
    let c = capture_of(vec![(1, running_node("Stream/Output/Video"))], vec![]);
    assert_eq!(c.screen, indicator(&[], true));
    let idle = GraphNode { running: false, ..running_node("Video/Source") };
    let c = capture_of(vec![(1, idle.clone()), (2, running_node("Stream/Input/Video"))], vec![graph_link(1, 2, false)]);
    assert!(!c.screen.active());
    assert!(!capture_of(vec![(1, idle)], vec![]).screen.active());
}

#[test]
fn only_the_classes_the_rules_need_are_kept() {
    for yes in ["Audio/Source", "Audio/Source/Virtual", "Stream/Input/Audio", "Stream/Input/Video", "Video/Source", "Stream/Output/Video"] {
        assert!(kept(yes), "{yes}");
    }
    for no in ["Audio/Sink", "Stream/Output/Audio", "Midi/Bridge"] {
        assert!(!kept(no), "{no}");
    }
}
