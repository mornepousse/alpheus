use super::*;

fn settings() -> VoiceSettings {
    VoiceSettings {
        feed: FeedKind::Lines,
        speed: 150,
        speed_saved: true,
        speed_at: SpeedPlace::Engine,
        voice: Some(VoicePick { index: 1, from: VoiceFrom::Saved }),
        lexicon: Some("/home/user/.config/alpheus/lexicon.txt".into()),
        voices: vec!["Alpha".into(), "Beta".into()],
    }
}

#[test]
fn voice_body_round_trips() {
    let max_names: Vec<String> = (0..MAX_VOICES).map(|i| format!("{i:0>MAX_VOICE_NAME$}")).collect();
    let bodies = [
        VoiceBody::Off,
        VoiceBody::On(settings()),
        VoiceBody::On(VoiceSettings {
            feed: FeedKind::Run,
            speed: 50,
            speed_saved: false,
            speed_at: SpeedPlace::Nowhere,
            voice: None,
            lexicon: None,
            voices: vec![],
        }),
        VoiceBody::On(VoiceSettings { speed: 300, speed_at: SpeedPlace::Player, ..settings() }),
        VoiceBody::On(VoiceSettings { voice: Some(VoicePick { index: 31, from: VoiceFrom::Stale }), voices: max_names, ..settings() }),
        VoiceBody::On(VoiceSettings { voices: vec!["Développeuse".into(), "Beta".into()], ..settings() }),
    ];
    for b in bodies {
        assert_eq!(decode(&encode(&b).unwrap()), Ok(b.clone()), "{b:?}");
    }
    let text = encode(&VoiceBody::On(settings())).unwrap();
    assert!(text.starts_with("reads yes\nfeed lines\nspeed 150 saved\nspeed-at engine\nvoice 1 saved\n"), "{text}");
    assert!(text.ends_with("voices 2\nAlpha\nBeta\n"), "{text}");
}

#[test]
fn voice_body_refuses_bad_text() {
    let ok = encode(&VoiceBody::On(settings())).unwrap();
    let twice = format!("{ok}reads yes\n");
    let head = "reads yes\nfeed lines\nspeed 150 saved\nspeed-at engine\n";
    let bad33 = format!("{head}voice 0 config\nvoices 33\n{}", "A\n".repeat(33));
    let long = format!("{head}lexicon {}\nvoices 0\n", "x".repeat(4097));
    let tail = |extra: &str| format!("{head}{extra}");
    for bad in [
        String::new(),
        "reads maybe\n".into(),
        "feed lines\nreads yes\n".into(),
        "reads yes\n".into(),
        twice,
        bad33,
        long,
        tail("voice 0 config\nvoices 0\n"),
        tail("voice 3 config\nvoices 2\nAlpha\nBeta\n"),
        tail("voices 2\nAlpha\nBeta\n"),
        tail("voice 0 config\nvoices 2\nAlpha\n"),
        tail("voice 0 config\nvoices 1\nAlpha\nfeed run\n"),
        tail("voice 0 later\nvoices 1\nAlpha\n"),
        tail("volume 3\nvoices 0\n"),
        "reads yes\nfeed lines\nspeed 152 saved\nspeed-at engine\nvoices 0\n".into(),
        "reads yes\nfeed lines\nspeed 305 saved\nspeed-at engine\nvoices 0\n".into(),
        "reads yes\nfeed lines\nspeed 45 saved\nspeed-at engine\nvoices 0\n".into(),
        "reads yes\nfeed lines\nspeed 150 maybe\nspeed-at engine\nvoices 0\n".into(),
        "reads yes\nfeed loud\nspeed 150 saved\nspeed-at engine\nvoices 0\n".into(),
        "reads yes\nfeed lines\nspeed 150 saved\nspeed-at there\nvoices 0\n".into(),
        tail("voice 0 config\nvoices 1\nA\u{7}\n"),
        tail("voice 0 config\nvoices 1\nxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n"),
    ] {
        assert!(decode(&bad).is_err(), "{:?}", &bad[..bad.len().min(120)]);
    }
}

/// Review Focus 4: a name that would add a line or a field never reaches a body, from either end.
#[test]
fn a_name_with_a_newline_is_refused_both_ways() {
    assert!(name_ok("Alpha") && name_ok("Développeuse"));
    for bad in ["A\nB", "A\tB", "", "A\0B", &"x".repeat(MAX_VOICE_NAME + 1)] {
        assert!(!name_ok(bad), "{bad:?}");
        let body = VoiceBody::On(VoiceSettings {
            voices: vec![bad.into()],
            voice: Some(VoicePick { index: 0, from: VoiceFrom::Config }),
            ..settings()
        });
        assert!(encode(&body).is_err(), "{bad:?}");
    }
    assert!(name_ok(&"x".repeat(MAX_VOICE_NAME)));
    // The forged text: a name's newline would have put a field after the names.
    assert!(decode("voices 1\nAlpha\nreads no\n").is_err());
    let forged = "reads yes\nfeed lines\nspeed 150 saved\nspeed-at engine\nvoice 0 config\nvoices 1\nAlpha\nlexicon /etc/passwd\n";
    assert!(decode(forged).is_err(), "nothing follows the names");
}

#[test]
fn reads_no_is_the_whole_off_body() {
    assert_eq!(decode("reads no\n"), Ok(VoiceBody::Off));
    assert_eq!(decode("reads no"), Ok(VoiceBody::Off));
    assert!(decode("reads no\nspeed 100 config\n").is_err());
    assert_eq!(encode(&VoiceBody::Off).unwrap(), "reads no\n");
}

#[test]
fn speed_is_in_range_and_a_multiple_of_five() {
    assert!(speed_ok(50) && speed_ok(300) && speed_ok(155));
    assert!(!speed_ok(45) && !speed_ok(305) && !speed_ok(152) && !speed_ok(0));
}
