//! Tests of the text a displays snapshot and a desired state travel in.

use crate::displays::active::Active;
use crate::displays::mode::Mode;
use crate::displays::output::Output;
use crate::displays::scale::Scale;
use crate::displays::step::Step;
use crate::displays::wire::status::Status;
use crate::displays::wire::trial_end::TrialEnd;
use crate::displays::wire::trial_state::TrialState;
use crate::displays::wire::*;

fn mode(w: u32, h: u32, r: u32) -> Mode {
    Mode { width: w, height: h, refresh: r }
}

fn active(m: Mode, x: i32, y: i32, scale: u32, transform: u8) -> Active {
    Active { mode: m, x, y, scale: Scale(scale), transform }
}

fn output(name: &str, identity: &str, active: Option<Active>, displaylink: bool) -> Output {
    Output {
        name: name.into(),
        description: identity.into(),
        compositor_description: format!("{identity} (compositor)"),
        modes: vec![mode(1920, 1080, 60), mode(1280, 720, 60)],
        displaylink,
        active,
    }
}

fn sample() -> Snapshot {
    Snapshot {
        status: Status::Ready,
        outputs: vec![
            output("eDP-1", "Laptop panel", Some(active(mode(2560, 1600, 165), 0, 0, 1250, 0)), false),
            output("DVI-I-1", "Acme ALPHA", Some(active(mode(1920, 1080, 60), -1920, 120, 1000, 3)), true),
            output("HDMI-A-1", "Acme BRAVO", None, false),
        ],
        trial: TrialState::Open { seconds_left: 12 },
    }
}

#[test]
fn snapshot_round_trips() {
    let s = sample();
    assert_eq!(decode_snapshot(&encode_snapshot(&s)), Ok(s));
    for status in Status::ALL {
        for trial in [TrialState::None, TrialState::Busy, TrialState::Open { seconds_left: 0 }]
            .into_iter()
            .chain(TrialEnd::ALL.into_iter().map(TrialState::Ended))
        {
            let s = Snapshot { status, outputs: vec![], trial };
            assert_eq!(decode_snapshot(&encode_snapshot(&s)), Ok(s.clone()), "{s:?}");
        }
    }
    // An output with no mode at all keeps its empty last field.
    let mut bare = sample();
    bare.outputs[2].modes.clear();
    assert_eq!(decode_snapshot(&encode_snapshot(&bare)), Ok(bare));
    // A refresh the compositor does not know (0 mHz: headless and virtual outputs).
    let mut virt = sample();
    virt.outputs[0].modes = vec![Mode { width: 1280, height: 720, refresh: 0 }];
    virt.outputs[0].active.as_mut().unwrap().mode = Mode { width: 1280, height: 720, refresh: 0 };
    assert_eq!(decode_snapshot(&encode_snapshot(&virt)), Ok(virt));
}

#[test]
fn the_wire_text_is_the_documented_one() {
    let text = encode_snapshot(&sample());
    assert_eq!(
        text.lines().take(4).collect::<Vec<_>>(),
        [
            "status ready",
            "trial open 12",
            "output\teDP-1\tLaptop panel\tLaptop panel (compositor)\t0\t2560x1600@165 0 0 1250 0\t1920x1080@60,1280x720@60",
            "output\tDVI-I-1\tAcme ALPHA\tAcme ALPHA (compositor)\t1\t1920x1080@60 -1920 120 1000 3\t1920x1080@60,1280x720@60",
        ]
    );
    assert!(text.contains("\toff\t1920x1080@60,1280x720@60\n"));
}

#[test]
fn control_characters_never_reach_the_wire() {
    let mut s = sample();
    s.outputs[0].name = "DP-1\t1\nstatus off".into();
    s.outputs[0].description = "evil\x1b[2J\r\ndesc".into();
    s.outputs[0].compositor_description = "a\tb".into();
    let text = encode_snapshot(&s);
    assert_eq!(text.lines().count(), 5, "one line per output, nothing injected: {text:?}");
    assert!(text.chars().all(|c| !c.is_control() || c == '\n' || c == '\t'), "{text:?}");
    let back = decode_snapshot(&text).unwrap();
    assert_eq!(back.outputs[0].name, "DP-1 1 status off");
    assert_eq!(back.outputs[0].description, "evil [2J  desc");
    assert_eq!(back.outputs[0].compositor_description, "a b");
    let steps = [Step { output: "DP-1\n\tx".into(), active: None }];
    assert_eq!(decode_desired(&encode_desired(&steps)), Ok(vec![Step { output: "DP-1  x".into(), active: None }]));
    // What is read is checked too: a control character that was never cleaned is refused.
    assert!(decode_snapshot("status ready\ntrial none\noutput\ta\x1b\tb\tc\t0\toff\t\n").is_err());
}

#[test]
fn a_wrong_field_count_is_refused() {
    let ok = "status ready\ntrial none\noutput\tA\tB\tC\t0\toff\t1920x1080@60\n";
    assert!(decode_snapshot(ok).is_ok());
    for bad in [
        "status ready\ntrial none\noutput\tA\tB\tC\t0\toff\n",
        "status ready\ntrial none\noutput\tA\tB\tC\t0\toff\t1920x1080@60\textra\n",
        "status ready\ntrial none\noutput\tA\tB\tC\t2\toff\t\n",
        "status ready\ntrial none\noutput\tA\tB\tC\t0\t1920x1080@60 0 0 1000\t\n",
        "status ready\ntrial none\noutput\tA\tB\tC\t0\t1920x1080@60 0 0 1000 0 9\t\n",
        "status ready\ntrial none\noutput\tA\tB\tC\t0\toff\tnot-a-mode\n",
        "status ready\ntrial none\nsomething\tA\tB\tC\t0\toff\t\n",
        "status ready\ntrial none\n\n",
        "status ready\n",
        "",
        "status maybe\ntrial none\n",
        "trial none\nstatus ready\n",
        "status ready\ntrial open\n",
        "status ready\ntrial open x\n",
        "status ready\ntrial ended nobody\n",
        "status ready\ntrial later\n",
        "status ready\ntrial busy 3\n",
        "status ready\ntrial busy\tx\n",
    ] {
        assert!(decode_snapshot(bad).is_err(), "{bad:?}");
    }
    assert!(decode_desired("step\tA\n").is_err());
    assert!(decode_desired("step\tA\toff\tx\n").is_err());
    assert!(decode_desired("output\tA\toff\n").is_err());
    assert!(decode_desired("step\tA\t1920x1080@60 0 0 1000\n").is_err());
}

#[test]
fn desired_round_trips() {
    let steps = vec![
        Step { output: "DVI-I-1".into(), active: Some(active(mode(1920, 1080, 60), -1920, 0, 1000, 0)) },
        Step { output: "eDP-1".into(), active: Some(active(mode(2560, 1600, 165), 0, 0, 1250, 4)) },
        Step { output: "HDMI-A-1".into(), active: None },
    ];
    assert_eq!(decode_desired(&encode_desired(&steps)), Ok(steps));
    assert_eq!(decode_desired(&encode_desired(&[])), Ok(vec![]));
}

#[test]
fn the_body_is_capped() {
    // Counts: encoding cuts, decoding refuses.
    let mut big = sample();
    big.outputs = (0..40).map(|i| output(&format!("DP-{i}"), "x", None, false)).collect();
    big.outputs.iter_mut().for_each(|o| o.modes = vec![mode(800, 600, 60); 300]);
    let text = encode_snapshot(&big);
    assert!(text.len() <= MAX_OUTPUTS_BODY, "{} bytes", text.len());
    let back = decode_snapshot(&text).unwrap();
    assert!(back.outputs.len() <= MAX_OUTPUTS && back.outputs.iter().all(|o| o.modes.len() == MAX_MODES));
    let line = |modes: usize| format!("output\tA\tB\tC\t0\toff\t{}\n", vec!["800x600@60"; modes].join(","));
    assert!(decode_snapshot(&format!("status ready\ntrial none\n{}", line(MAX_MODES))).is_ok());
    assert!(decode_snapshot(&format!("status ready\ntrial none\n{}", line(MAX_MODES + 1))).is_err());
    let many = |n: usize| format!("status ready\ntrial none\n{}", "output\tA\tB\tC\t0\toff\t\n".repeat(n));
    assert!(decode_snapshot(&many(MAX_OUTPUTS)).is_ok());
    assert!(decode_snapshot(&many(MAX_OUTPUTS + 1)).is_err());
    // Bytes: a body past the cap is refused whatever it holds.
    let huge = format!("status ready\ntrial none\n{}", "#".repeat(MAX_OUTPUTS_BODY));
    assert!(decode_snapshot(&huge).is_err());
    assert!(decode_desired(&"#".repeat(MAX_OUTPUTS_BODY + 1)).is_err());
    // Otherwise well-formed, but one byte too long: only the size refuses it.
    let name = "n".repeat(MAX_OUTPUTS_BODY);
    assert!(decode_snapshot(&format!("status ready\ntrial none\noutput\t{name}\tB\tC\t0\toff\t\n")).is_err());
    assert!(decode_desired(&format!("step\t{name}\toff\n")).is_err());
    let steps: Vec<Step> = (0..40).map(|i| Step { output: format!("DP-{i}"), active: None }).collect();
    assert_eq!(decode_desired(&encode_desired(&steps)).unwrap().len(), MAX_OUTPUTS);
    assert!(decode_desired(&"step\tA\toff\n".repeat(MAX_OUTPUTS + 1)).is_err());
    // A long identity is kept whole.
    let mut s = sample();
    s.outputs[0].description = "é".repeat(200);
    s.outputs[0].compositor_description = "c".repeat(300);
    s.outputs[0].name = "n".repeat(150);
    assert_eq!(decode_snapshot(&encode_snapshot(&s)), Ok(s));
    // Over the cap, modes go from the longest list, every output line stays.
    let mut full = sample();
    full.outputs = (0..MAX_OUTPUTS).map(|i| output(&format!("DP-{i}"), &"i".repeat(600), None, false)).collect();
    for (i, o) in full.outputs.iter_mut().enumerate() {
        o.compositor_description = "c".repeat(600);
        o.modes = (0..MAX_MODES as u32).map(|k| mode(7680, 4320, 100 + k % 100 + i as u32 % 2)).collect();
    }
    let text = encode_snapshot(&full);
    assert!(text.len() <= MAX_OUTPUTS_BODY && text.len() > MAX_OUTPUTS_BODY - 64, "{} bytes", text.len());
    let back = decode_snapshot(&text).unwrap();
    assert_eq!(back.outputs.len(), MAX_OUTPUTS, "no output dropped");
    assert!(back.outputs.iter().all(|o| o.description.len() == 600 && !o.modes.is_empty() && o.modes.len() < MAX_MODES));
    let counts: Vec<usize> = back.outputs.iter().map(|o| o.modes.len()).collect();
    assert!(counts.iter().max().unwrap() - counts.iter().min().unwrap() <= 1, "the longest lists lose first: {counts:?}");
}
