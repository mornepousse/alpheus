//! The voice feature's guardrails, read from the daemon's sources: its logs are fixed words, no text
//! reaches an argv, it names no data-control protocol, only the reader pauses, and the pill draws
//! no word of a reading. Separate from `guardrails.rs`, which sits at its ceiling; the scanners are
//! the same (`support/code.rs`). The files are read from the folder, so a new one is pinned the day
//! it exists.

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::{call_texts, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// Every production file of `features/voice/` with its path under `src/` (the `tests.rs` gone).
fn voice_files() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found: Vec<_> = files_under(&src.join("features/voice"))
        .into_iter()
        .filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs" && !p.ends_with("tests/mod.rs")))
        .map(|(p, t)| (p.strip_prefix(&src).unwrap().display().to_string(), production_code_without_comments(&t)))
        .collect();
    assert!(found.len() >= 10, "the voice files were found: {}", found.len());
    // The feature's config, which the config tree holds: read with the feature's files.
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-config/src/config/voice/mod.rs");
    let text = std::fs::read_to_string(&config).expect("alpheus-config/config/voice/mod.rs");
    found.push(("alpheus-config/config/voice/mod.rs".to_string(), production_code_without_comments(&text)));
    found
}

/// A log line is a string literal with no placeholder: never a text, a length, a path, a count.
fn fixed_log(call: &str) -> bool {
    let inner = call.strip_prefix("log(").and_then(|c| c.strip_suffix(')')).unwrap_or("");
    inner.starts_with('"') && inner.ends_with('"') && !inner.contains('{') && inner.matches('"').count() == 2
}

#[test]
fn voice_logs_are_fixed_words() {
    let mut seen = 0;
    for (name, code) in voice_files() {
        assert!(!code.contains("log::write("), "{name} logs in a way the scan does not read");
        for call in call_texts(&code, &["log("]) {
            seen += 1;
            assert!(fixed_log(&call), "a voice log that is not a fixed word in {name}: {call}");
        }
    }
    assert!(seen >= 3, "the voice log calls were found: {seen}");
}

/// A sentence or a transcript reaches a child by standard input only: `fill` takes no text, and
/// every start passes it an argv made of a filled template or of the configured one.
#[test]
fn voice_text_never_in_an_argv() {
    let files = voice_files();
    let argv = &files.iter().find(|(n, _)| n == "features/voice/argv/mod.rs").expect("argv.rs").1;
    let signature = &argv[argv.find("pub fn fill(").expect("fill")..];
    let signature = &signature[..signature.find(") ->").expect("fill returns")];
    for text in ["String", "&str", "Vec<u8>", "&[u8]", "Cow"] {
        assert!(!signature.replace("&[String]", "").contains(text), "fill takes a text ({text}): {signature}");
    }
    let mut starts = 0;
    for (name, code) in &files {
        for call in call_texts(code, &["start("]).iter().filter(|c| c.starts_with("start(cx.exec,")) {
            starts += 1;
            let argv = call.trim_start_matches("start(cx.exec,").trim_start();
            assert!(argv.starts_with("&fill(") || argv.starts_with("argv,"), "an argv not made by fill in {name}: {call}");
        }
        for call in call_texts(code, &["spawn_watched(", "spawn_watched_with_input("]) {
            assert!(call.contains("program, &args"), "a start not from a split argv in {name}: {call}");
            assert!(code.contains("argv.split_first()"), "{name} splits no argv");
        }
    }
    assert!(starts >= 4, "the starts were found: {starts}");
}

#[test]
fn voice_names_no_data_control_protocol() {
    for (name, code) in voice_files() {
        for word in ["data_control", "DataControl", "zwlr_data", "ext_data"] {
            assert!(!code.contains(word), "{word} in {name}: the protocol is named in features/clipboard/control.rs only");
        }
    }
}

/// SIGSTOP and SIGCONT go to the player the reader holds, nowhere else (the file exists with the
/// reading queue; until then the count is zero).
#[test]
fn only_the_reader_pauses() {
    for (name, code) in voice_files() {
        if name != "features/voice/app/read/mod.rs" {
            assert!(!code.contains(".pause()") && !code.contains(".resume()"), "{name} pauses or resumes a child");
        }
    }
}

/// What the pill draws is a state, a count, a speed or a fixed note, never a word of the reading.
#[test]
fn the_pill_draws_no_text_of_the_reading() {
    for (name, code) in voice_files() {
        if name.contains("pill") || name.ends_with("surface.rs") || name.ends_with("surface/mod.rs") {
            for word in ["sentence", "Sentence", "reading_text", "current_text"] {
                assert!(!code.contains(word), "{word} in {name}");
            }
        }
    }
}

/// The pill is one Overlay layer surface (the only layer Hyprland draws above a fullscreen window)
/// that takes no keyboard: a click is all it takes.
#[test]
fn the_pill_is_one_overlay_surface_without_the_keyboard() {
    let files = voice_files();
    let code = &files.iter().find(|(n, _)| n == "features/voice/surface/mod.rs").expect("surface.rs").1;
    assert_eq!(code.matches("create_layer_surface(").count(), 1, "one layer surface");
    let at = code.find("create_layer_surface(").unwrap();
    let call = &code[at..at + code[at..].find(';').unwrap()];
    assert!(call.contains("Layer::Overlay"), "{call}");
    assert!(code.contains("set_keyboard_interactivity(KeyboardInteractivity::None)"), "the pill takes no keyboard");
    assert!(code.contains("set_exclusive_zone(0)") && code.matches("set_exclusive_zone(").count() == 1, "no window moves for the pill");
    assert!(!code.contains("OnDemand") && !code.contains("Exclusive"), "no key focus, no exclusive zone but 0");
}

/// The body of `fn <name>(` of `code`: up to the first line that is a lone `}`.
fn body_of<'a>(code: &'a str, name: &str) -> &'a str {
    let start = code.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("fn {name} was found"));
    let rest = &code[start..];
    &rest[..rest.find("\n}\n").unwrap_or(rest.len())]
}

/// A loop callback of the feature (a child's pidfd, the one timer) runs the user's text through
/// code that may panic: it is guarded, so a panic never takes the daemon down.
#[test]
fn the_loop_callbacks_are_guarded() {
    let files = voice_files();
    let app = &files.iter().find(|(n, _)| n == "features/voice/app/mod.rs").expect("app.rs").1;
    assert!(body_of(app, "child_ended").contains("child_guard("), "the pidfd callback is not guarded");
    assert!(body_of(app, "due").contains("timer_guard("), "the timer callback is not guarded");
    let due = body_of(app, "due_step");
    assert!(due.contains("dictate_cap") && due.contains("dictate_stop_limit"), "the timer serves the cap and the stop limit");
    assert!(body_of(app, "child_guard").contains("guarded(\"voice child\""));
    assert!(body_of(app, "timer_guard").contains("guarded(\"voice timer\""));
}

/// A transcript that ends where it is dropped (typed, no copy command, a failed run) is wiped, not
/// just freed: each body of the model that lets one go says so.
#[test]
fn the_model_wipes_the_transcript_it_lets_go() {
    let files = voice_files();
    let model = &files.iter().find(|(n, _)| n == "features/voice/dictation/mod.rs").expect("dictation.rs").1;
    for (name, wipes) in [("recogniser_ended", 2), ("typer_ended", 1), ("copy", 1)] {
        let body = body_of_method(model, name);
        assert!(body.matches("wipe(&mut ").count() >= wipes, "{name} does not wipe the text it lets go");
    }
}

/// The body of `fn <name>(` in an `impl`: up to the first line that is a lone `    }`.
fn body_of_method<'a>(code: &'a str, name: &str) -> &'a str {
    let start = code.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("fn {name} was found"));
    let rest = &code[start..];
    &rest[..rest.find("\n    }\n").unwrap_or(rest.len())]
}

/// The two tests of the helpers (`guard`, `area_stamp`) say nothing of the real path; these read it.
/// A verb is answered through `guard` (the socket's `Route::Voice` calls `request`), and an area's
/// text is stamped with the press that was taken before the capture began, by the capture's step.
#[test]
fn the_real_paths_use_the_guard_and_the_stamp() {
    let files = voice_files();
    let app = &files.iter().find(|(n, _)| n == "features/voice/app/mod.rs").expect("app.rs").1;
    assert!(body_of(app, "request").contains("guard(|| answer_request("), "the verb is not guarded");
    let area = body_of(app, "read_area");
    let (press, begin) = (area.find("area_pressed = Some(Instant::now())"), area.find("capture_begin"));
    assert!(press.is_some() && press < begin, "the press is stamped before the capture begins");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let captures = production_code_without_comments(&std::fs::read_to_string(src.join("features/captures/app.rs")).unwrap());
    let read = &captures[captures.find("Step::Read(text) =>").expect("the read step")..];
    let read = &read[..read.find("Step::Record").expect("the next step")];
    assert!(
        read.contains("let stamp = self.voice.area_stamp();") && read.contains("Source::Area(stamp)"),
        "the stamp is not the press: {read}"
    );
    let glue = production_code_without_comments(&std::fs::read_to_string(src.join("shell/socket/glue/mod.rs")).unwrap());
    assert!(glue.contains("Route::Voice => reply_guarded(conn, &crate::features::voice::request(state, &request))"));
}

/// The feature signals nothing itself and looks into no process: every child is a watched handle of
/// the executor (as `captures/` and `wallpaper/`, `guardrails_captures.rs`).
#[test]
fn voice_signals_and_scans_no_process() {
    for (name, code) in voice_files() {
        for word in ["kill(", "SIGINT", "SIGTERM", "SIGKILL", "pkill", "killall", "pgrep", "pidof", "/proc/"] {
            assert!(!code.contains(word), "{word} in {name}");
        }
    }
}

#[test]
fn the_scans_bite() {
    assert!(fixed_log("log(\"voice: dictation failed\")"));
    assert!(!fixed_log("log(&format!(\"voice: {text}\"))"));
    assert!(!fixed_log("log(text)"));
    assert!(!fixed_log("log(\"a {}\")"));
}

/// A fed engine is written, closed and started by the reader's glue alone, and its argv is a filled
/// template: `.send(`, `.close_input(` and `spawn_fed(` appear in `features/voice/app/read/mod.rs` only.
#[test]
fn only_the_reader_feeds() {
    let mut starts = 0;
    for (name, code) in voice_files() {
        let reader = name == "features/voice/app/read/mod.rs";
        for word in [".send(", ".close_input(", "spawn_fed("] {
            assert!(reader || !code.contains(word), "{word} in {name}");
        }
        for call in call_texts(&code, &["start_fed("]).iter().filter(|c| !c.starts_with("start_fed(exec:")) {
            starts += 1;
            assert!(call.starts_with("start_fed(cx.exec, &fill("), "a fed argv not made by fill: {call}");
        }
    }
    assert!(starts >= 1, "the fed start was found");
    let read = &voice_files().into_iter().find(|(n, _)| n == "features/voice/app/read/mod.rs").expect("read.rs").1;
    assert_eq!(read.matches("spawn_fed(").count(), 1, "one place spawns a fed engine");
}

/// The reading's loop callbacks are guarded as the dictation's are, and `--read area` stops a
/// reading at the request, before the capture begins.
#[test]
fn the_reading_s_callbacks_are_guarded_and_area_stops_it() {
    let files = voice_files();
    let code = |n: &str| &files.iter().find(|(f, _)| f == n).unwrap_or_else(|| panic!("{n}")).1;
    let read = code("features/voice/app/read/mod.rs");
    for callback in ["child_ended", "engine_said"] {
        assert!(body_of(read, callback).contains("guarded(app"), "{callback} is not guarded");
    }
    assert!(body_of(read, "guarded").contains("child_guard("));
    // The pidfd and answers callbacks the loop holds are those guarded ones, never a bare step.
    let app = code("features/voice/app/mod.rs");
    assert!(body_of(app, "watch_pidfd").contains("read::child_ended(app, who, generation)"));
    assert!(body_of(app, "watch_read").contains("read::engine_said(app, generation)"));
    let area = body_of(code("features/voice/app/mod.rs"), "read_area");
    let (stop, begin) = (area.find("read::stop(app)"), area.find("capture_begin"));
    assert!(stop.is_some() && stop < begin, "the reading is stopped before the capture begins");
}

/// A `{voice}` argument is made from a configured entry and nothing else: `VoiceArg(` is built in
/// `alpheus-config/config/voice/mod.rs` only, so no request, state file or sentence can put a text in an argv through it.
#[test]
fn voice_args_are_built_only_from_the_config() {
    let mut built = 0;
    for (name, code) in voice_files() {
        let n = code.matches("VoiceArg(").count();
        if name == "alpheus-config/config/voice/mod.rs" {
            built += n;
        } else {
            assert_eq!(n, 0, "{name} builds a VoiceArg");
        }
    }
    assert!(built >= 1, "the builder was found: {built}");
}

/// The voice state reaches the disk only through `state_file.rs`'s three functions: no voice file
/// is written, removed or created from `features/voice/`, and the file's name is held there only.
#[test]
fn the_voice_state_is_written_only_through_state_file() {
    for (name, code) in voice_files() {
        for call in call_texts(&code, &["write_private(", "remove_private(", "File::create(", "fs::write(", "fs::remove_file("]) {
            assert!(!call.contains("\"voice\"") && !call.contains("VOICE_FILE"), "a voice file written in {name}: {call}");
        }
        assert!(!code.contains("VOICE_FILE"), "VOICE_FILE in {name}");
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (path, text) in files_under(&src) {
        let name = path.strip_prefix(&src).unwrap().display().to_string();
        if name != "state_file.rs" && !name.ends_with("tests.rs") && !name.ends_with("tests/mod.rs") {
            assert!(!production_code_without_comments(&text).contains("VOICE_FILE"), "VOICE_FILE in {name}");
        }
    }
}

/// The state file is read once, by one function, and only after it has seen read aloud on: with
/// `[voice] tts` unset nothing is opened.
#[test]
fn the_voice_state_is_read_only_when_read_aloud_is_on() {
    for (name, code) in voice_files() {
        let reads = code.matches("read_voice(").count();
        if name == "features/voice/app/mod.rs" {
            assert_eq!(reads, 1, "one read of the voice state");
            let body = body_of(&code, "load_held");
            let (guard, read) = (body.find(".reads()"), body.find("read_voice("));
            assert!(guard.is_some() && read.is_some() && guard < read, "the read is not behind the reads() check:\n{body}");
        } else {
            assert_eq!(reads, 0, "{name} reads the voice state");
        }
    }
}
