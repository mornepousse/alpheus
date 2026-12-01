use super::*;

// ---- the Tools menu ----

/// A bar that makes every built-in shown (quick, notifications, timer, the two toggles, the
/// session commands, the clipboard) and a launcher.toml with 40 user entries in 6 categories,
/// the first 16 with a `state` (the reader's bound), the other 24 with 5 fixed choices (a state
/// and choices exclude each other).
fn tools_mem_config(on: &Path, run: &Path) -> (String, String) {
    let bar = format!(
        "modules = [\"workspaces\", \"window\", \"quick\", \"notifications\", \"timer\", \"clock\"]\n[clipboard]\nenabled = true\n\
         [quick]\nkeep_awake = {{ toggle = [{run:?}], state = \"process:sleep\" }}\n\
         night_light = {{ toggle = [{run:?}], state = \"file:/nonexistent\" }}\n",
        run = run.display().to_string()
    );
    let mut launcher = String::from("[tools]\n");
    for c in 0..6 {
        launcher.push_str(&format!("[[tools.category]]\nname = \"Category {c}\"\n"));
    }
    // A state excludes choices (validation): the first 16 entries carry a state, the other 24 five choices.
    for i in 0..40 {
        let run_line = if i < 16 {
            format!("[{:?}]", run.display().to_string())
        } else {
            format!("[{:?}, \"{{choice}}\"]", run.display().to_string())
        };
        launcher.push_str(&format!("[[tools.entry]]\nname = \"Entry {i}\"\ncategory = \"Category {}\"\nrun = {run_line}\n", i % 6));
        if i < 16 {
            launcher.push_str(&format!("state = [{:?}]\n", on.display().to_string()));
        } else {
            launcher.push_str("choices = [\"one\", \"two\", \"three\", \"four\", \"five\"]\n");
        }
    }
    (bar, launcher)
}

fn tools_mem_start(name: &str, bus: &PrivateBus) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    let on = tools_mem_script(&sway, "fake-on", "exit 0");
    wait_until_executable(&on);
    let run = tools_mem_script(&sway, "fake-run", "exit 0");
    wait_until_executable(&run);
    let (bar, mut launcher_toml) = tools_mem_config(&on, &run);
    // `[wallpaper]` set (its entry shown, its folder never stat'ed nor read): only for a
    // daemon that knows the table (a base build would refuse the whole file).
    if binary_knows(&daemon_binary(), "wallpaper.dir must be") {
        let walls = sway.runtime.join("walls");
        std::fs::create_dir_all(&walls).unwrap();
        for i in 0..20 {
            std::fs::write(walls.join(format!("{i:02}.png")), b"").unwrap();
        }
        launcher_toml.push_str(&format!(
            "[wallpaper]\ndir = {:?}\nset = [{:?}, \"{{file}}\"]\n",
            walls.display().to_string(),
            run.display().to_string()
        ));
    }
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(&bar),
            launcher_toml: Some(&launcher_toml),
            system_bus: Some(&bus.address),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    (sway, d)
}

/// One `--tools` cycle: four moves through the panel's rows (the typist then holds its
/// keyboard, so no focus loss closes the box), the box closed by the verb; the n-th open waits for
/// its states line. Returns the reading taken with the menu open and drawn after the moves: (PSS,
/// anonymous, shm pools) in KB.
fn tools_cycle(sway: &Sway, d: &Daemon, n: usize) -> (u64, u64, u64) {
    assert_eq!(launcher(sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(sway, &["-s", "300", "-k", "Down", "-k", "Right", "-k", "Down", "-k", "Left", "-s", "10000"]);
    assert!(d.wait_for_count("tools: states read (", n, DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE + Duration::from_millis(700));
    let (pss, pools) = d.pss_and_shm_kb();
    let open = (pss, anon_kb(d), pools);
    assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    assert_eq!(launcher(sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher closed (toggle)", n, DELAY), "{:?}", d.log());
    drop(typing);
    std::thread::sleep(Duration::from_secs(1));
    open
}

/// The Tools menu with every built-in, 40 user entries and 16 states: open, closed again, 20 more
/// cycles. `closed` is read after one cycle (what that first open leaves behind is not
/// attributed here). Total PSS moves with the page cache (fault-around), so the bounds are on the
/// daemon's anonymous memory (every mapping but the shm pools); PSS and the pools are printed,
/// the open reading's pools included, so the open delta can be split into pools and anonymous.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn tools_pss_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("tools-cost");
    let _workstation = Workstation::serve(&bus);
    let (sway, d) = tools_mem_start("tools-cost", &bus);
    std::thread::sleep(Duration::from_secs(3));
    let threads = d.threads();
    let cold = (d.pss_kb(), anon_kb(&d));
    let first_open = tools_cycle(&sway, &d, 1);
    let closed = (d.pss_kb(), anon_kb(&d));
    let (_, closed_pools) = d.pss_and_shm_kb();
    assert_eq!(d.threads(), threads, "the reader thread is gone once the box closed");
    let open = tools_cycle(&sway, &d, 2);
    let again = (d.pss_kb(), anon_kb(&d));
    let (_, again_pools) = d.pss_and_shm_kb();
    for n in 3..=22 {
        tools_cycle(&sway, &d, n);
    }
    let cycled = (d.pss_kb(), anon_kb(&d));
    eprintln!(
        "tools PSS (KB): cold {}, first open {}, closed {}, open {} (+{}), closed again {}, after 20 more {}",
        cold.0,
        first_open.0,
        closed.0,
        open.0,
        open.0.saturating_sub(closed.0),
        again.0,
        cycled.0
    );
    eprintln!(
        "tools anonymous (KB): cold {}, closed {}, open {} (+{}), closed again {} ({:+}), after 20 more {} ({:+})",
        cold.1,
        closed.1,
        open.1,
        open.1 as i64 - closed.1 as i64,
        again.1,
        again.1 as i64 - closed.1 as i64,
        cycled.1,
        cycled.1 as i64 - again.1 as i64
    );
    eprintln!(
        "tools shm pools (KB): closed {closed_pools}, open {} (+{}), closed again {again_pools}; threads {threads} -> {}",
        open.2,
        open.2 as i64 - closed_pools as i64,
        d.threads()
    );
    assert!(again.1 <= closed.1 + 256, "closed again {} KB anon vs {} KB before: more than 256 KB kept", again.1, closed.1);
    assert!(cycled.1 <= again.1 + 128, "20 more cycles: {} KB anon vs {} KB: more than 128 KB kept", cycled.1, again.1);
    assert!(again_pools <= closed_pools + 128, "the pools closed again {again_pools} KB vs {closed_pools} KB: the box's pool kept");
    assert_eq!(d.threads(), threads, "no thread left behind");
}

/// One Keybindings cycle: `--tools`, its letter on the pinned Keybindings (the level reads the
/// 100-bind fixture), Esc back to the panel, the box closed by the verb. Returns the reading taken
/// with the level open and drawn: (PSS, anonymous) in KB.
fn binds_cycle(sway: &Sway, d: &Daemon, n: usize) -> (u64, u64) {
    assert_eq!(launcher(sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(sway, &["-s", "300", "-k", "y", "-s", "3000", "-k", "Escape", "-s", "10000"]);
    assert!(d.wait_for_count("tools: binds shown (100 binds, 5 groups)", n, DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE + Duration::from_millis(700));
    let open = (d.pss_kb(), anon_kb(d));
    eprintln!("binds shm pools open (KB): PSS {}, mapped {}", d.pss_and_shm_kb().1, d.shm_size_kb());
    assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    // Past the Escape: back on the panel, then closed.
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(launcher(sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher closed (toggle)", n, DELAY), "{:?}", d.log());
    drop(typing);
    std::thread::sleep(Duration::from_secs(1));
    open
}

/// The Keybindings level on Mango (a FakeMango is the compositor read) with `binds_files` naming
/// an invented 100-bind file in 5 groups: open, Esc, closed, 20 cycles. The bindings are read at
/// each open and dropped with their level: the bounds are on the daemon's anonymous memory, as
/// for `tools_pss_open_and_closed`.
#[test]
#[ignore = "headless sway (nix develop)"]
fn binds_pss_open_and_closed() {
    binds_cost(false, false);
}

/// The same on Sway (the harness's sway is the compositor read), the 100 binds written in Sway's
/// dialect with a `set` variable.
#[test]
#[ignore = "headless sway (nix develop)"]
fn binds_pss_open_and_closed_on_sway() {
    binds_cost(true, false);
}

/// The same on Mango, the level opened alone by `alpheus-launch --binds` and closed by a second
/// `--binds`: the verb's own cost, against `binds_pss_open_and_closed` on a base without it.
#[test]
#[ignore = "headless sway (nix develop)"]
fn binds_pss_open_and_closed_by_the_verb() {
    binds_cost(false, true);
}

/// One `--binds` cycle: the verb opens the level alone (the 100-bind fixture read), the reading
/// is taken with it drawn, a second `--binds` past the debounce closes the box. Returns that
/// reading: (PSS, anonymous) in KB.
fn binds_verb_cycle(sway: &Sway, d: &Daemon, n: usize) -> (u64, u64) {
    assert_eq!(launcher(sway, &Request::Binds), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("tools: binds shown (100 binds, 5 groups)", n, DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE + Duration::from_millis(700));
    let open = (d.pss_kb(), anon_kb(d));
    eprintln!("binds shm pools open (KB): PSS {}, mapped {}", d.pss_and_shm_kb().1, d.shm_size_kb());
    assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    assert_eq!(launcher(sway, &Request::Binds), Reply::Done);
    assert!(d.wait_for_count("launcher closed (toggle)", n, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    open
}

/// `binds_pss_open_and_closed`, on Sway's dialect when `on_sway`, else on Mango's; each cycle
/// through the Tools menu, or through `--binds` when `by_verb`.
fn binds_cost(on_sway: bool, by_verb: bool) {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start(if on_sway { "binds-cost-sway" } else { "binds-cost" }, 1);
    let mango = FakeMango::start(&sway.runtime);
    let file = sway.runtime.join("binds.conf");
    let mut text = String::from("# Invented key bindings for the memory test.\n");
    if on_sway {
        text.push_str("set $mod Mod4\n");
    }
    for g in 0..5 {
        text.push_str(&format!("# ── Group {g} ──\n"));
        for k in 0..20 {
            text.push_str(&if on_sway {
                format!("bindsym $mod+Shift+k{g}{k} exec foo-term --class tool-{g}-{k} # Open tool {g} {k}\n")
            } else {
                format!("bind=SUPER+SHIFT,k{g}{k},spawn,foo-term --class tool-{g}-{k} # Open tool {g} {k}\n")
            });
        }
    }
    std::fs::write(&file, &text).unwrap();
    let toml = format!(
        "[tools]\nroot = [\"tools.binds\"]\nkeys = {{ \"tools.binds\" = \"y\" }}\nbinds_files = [{:?}]\n",
        file.display().to_string()
    );
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(AT_REST_NO_RESOURCES),
            launcher_toml: Some(&toml),
            backend: if on_sway { Backend::Sway } else { Backend::Mango(&mango.socket) },
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(3));
    let cycle = if by_verb { binds_verb_cycle } else { binds_cycle };
    let threads = d.threads();
    let cold = (d.pss_kb(), anon_kb(&d));
    let first_open = cycle(&sway, &d, 1);
    let closed = (d.pss_kb(), anon_kb(&d));
    eprintln!("binds shm pools closed (KB): PSS {}, mapped {}", d.pss_and_shm_kb().1, d.shm_size_kb());
    let open = cycle(&sway, &d, 2);
    let again = (d.pss_kb(), anon_kb(&d));
    // A reading half way through the 20 more: a plateau or a trend.
    for n in 3..=12 {
        cycle(&sway, &d, n);
    }
    let ten = (d.pss_kb(), anon_kb(&d));
    for n in 13..=22 {
        cycle(&sway, &d, n);
    }
    let cycled = (d.pss_kb(), anon_kb(&d));
    eprintln!("binds anonymous after 10 more cycles (KB): {} ({:+}); PSS {}", ten.1, ten.1 as i64 - again.1 as i64, ten.0);
    eprintln!(
        "binds PSS (KB): cold {}, first open {}, closed {}, open {} (+{}), closed again {}, after 20 more {}",
        cold.0,
        first_open.0,
        closed.0,
        open.0,
        open.0.saturating_sub(closed.0),
        again.0,
        cycled.0
    );
    eprintln!(
        "binds anonymous (KB): cold {}, closed {}, open {} ({:+}), closed again {} ({:+}), after 20 more {} ({:+}); threads {threads} -> {}",
        cold.1,
        closed.1,
        open.1,
        open.1 as i64 - closed.1 as i64,
        again.1,
        again.1 as i64 - closed.1 as i64,
        cycled.1,
        cycled.1 as i64 - again.1 as i64,
        d.threads()
    );
    assert!(again.1 <= closed.1 + 256, "closed again {} KB anon vs {} KB before: more than 256 KB kept", again.1, closed.1);
    assert!(cycled.1 <= again.1 + 128, "20 more cycles: {} KB anon vs {} KB: more than 128 KB kept", cycled.1, again.1);
    assert_eq!(d.threads(), threads, "no thread left behind");
    assert!(!d.log().iter().any(|l| l.contains("tools: binds cut") || l.contains("not understood")), "{:?}", d.log());
}

/// A `choices_cmd` printing 2,000 lines of 200 bytes (400 KB: past the reader's 256 KiB cap, so
/// the cap is what is measured), drilled into, then closed.
fn choices_cycle(sway: &Sway, d: &Daemon, n: usize) -> (u64, u64) {
    assert_eq!(launcher(sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(sway, &["-s", "300", "-k", "Return", "-s", "4000", "-k", "Escape", "-k", "Escape"]);
    assert!(d.wait_for_count("tools: entry 1: choices output cap reached", n, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(1000));
    let open = (d.pss_kb(), anon_kb(d));
    assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for_count("launcher closed (escape)", n, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    open
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn tools_choices_2000_lines() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("tools-choices", 1);
    let data = sway.runtime.join("choices.txt");
    let lines: String = (0..2000).map(|i| format!("{i:04} {}\n", "x".repeat(194))).collect();
    std::fs::write(&data, &lines).unwrap();
    let lister = tools_mem_script(&sway, "fake-lister", &format!("cat '{}'", data.display()));
    let run = tools_mem_script(&sway, "fake-run", "exit 0");
    wait_until_executable(&run);
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Pick\"\nrun = [{:?}, \"{{choice}}\"]\nchoices_cmd = [{:?}]\n",
        run.display().to_string(),
        lister.display().to_string()
    );
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(AT_REST_NO_RESOURCES),
            launcher_toml: Some(&toml),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(3));
    let threads = d.threads();
    let first_open = choices_cycle(&sway, &d, 1);
    let closed = (d.pss_kb(), anon_kb(&d));
    let open = choices_cycle(&sway, &d, 2);
    let again = (d.pss_kb(), anon_kb(&d));
    for n in 3..=7 {
        choices_cycle(&sway, &d, n);
    }
    let cycled = (d.pss_kb(), anon_kb(&d));
    eprintln!(
        "tools choices_cmd 2,000 lines PSS (KB): first open {}, closed {}, open {} (+{}), closed again {}, after 5 more {}",
        first_open.0,
        closed.0,
        open.0,
        open.0.saturating_sub(closed.0),
        again.0,
        cycled.0
    );
    eprintln!(
        "tools choices_cmd anonymous (KB): closed {}, open {} (+{}), closed again {} ({:+}), after 5 more {} ({:+})",
        closed.1,
        open.1,
        open.1 as i64 - closed.1 as i64,
        again.1,
        again.1 as i64 - closed.1 as i64,
        cycled.1,
        cycled.1 as i64 - again.1 as i64
    );
    // A read of 2,000 capped lines leaves the allocator's high-water
    // behind once (measured +152…+272 KB over 3 runs, flat after), so the bounds are 384 KB for the
    // first close and 128 KB over five more cycles (a leak per open grows with them). The
    // 384 KB is accepted: the first read grows the heap to hold the
    // lines (+1.9–2.0 MB anonymous open, freed at close). Most likely (attributed by elimination, not
    // by smaps): glibc cannot return the heap's top, pinned by chunks that outlive the read, and
    // keeps the rest on its free lists, so the first close sits above the pre-open heap; a second
    // read reuses those free chunks instead of growing, which is why the high-water rises once and
    // is flat after (+36 KB over five more cycles). The five-cycle bound is what guards a leak.
    assert!(again.1 <= closed.1 + 384, "closed again {} KB anon vs {} KB before: more than 384 KB kept", again.1, closed.1);
    assert!(cycled.1 <= again.1 + 128, "5 more cycles: {} KB anon vs {} KB: more than 128 KB kept", cycled.1, again.1);
    assert_eq!(d.threads(), threads, "no thread left behind");
}

/// The Wallpaper tool on a folder of 2,000 images (the listing's bound): `/wall`, Enter (the names
/// read on the reader thread), then Escape twice; the reading taken with the names drawn.
fn wallpaper_cycle(sway: &Sway, d: &Daemon, n: usize) -> (u64, u64) {
    assert_eq!(launcher(sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(sway, &["-s", "300", "/wall", "-k", "Return", "-s", "4000", "-k", "Escape", "-k", "Escape"]);
    // No log line says the names arrived (none is written for a read that worked): 2.5 s is far
    // past one `read_dir` of 2,000 entries and the redraw.
    std::thread::sleep(Duration::from_millis(2500));
    let open = (d.pss_kb(), anon_kb(d));
    assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for_count("launcher closed (escape)", n, DELAY), "{:?}", d.log());
    assert_eq!(d.count("tools: folder read failed"), 0, "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    open
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn tools_wallpaper_2000_files() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("tools-wallpaper", 1);
    let walls = sway.runtime.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    for i in 0..2000 {
        std::fs::write(walls.join(format!("{i:04}.png")), b"").unwrap();
    }
    let setter = tools_mem_script(&sway, "fake-setter", "exit 0");
    wait_until_executable(&setter);
    let toml = format!(
        "[tools]\nbuiltins = true\n[wallpaper]\ndir = {:?}\nset = [{:?}, \"{{file}}\"]\n",
        walls.display().to_string(),
        setter.display().to_string()
    );
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(AT_REST_NO_RESOURCES),
            launcher_toml: Some(&toml),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(3));
    let threads = d.threads();
    let first_open = wallpaper_cycle(&sway, &d, 1);
    let closed = (d.pss_kb(), anon_kb(&d));
    let open = wallpaper_cycle(&sway, &d, 2);
    let again = (d.pss_kb(), anon_kb(&d));
    for n in 3..=7 {
        wallpaper_cycle(&sway, &d, n);
    }
    let cycled = (d.pss_kb(), anon_kb(&d));
    eprintln!(
        "tools wallpaper 2,000 files PSS (KB): first open {}, closed {}, open {} (+{}), closed again {}, after 5 more {}",
        first_open.0,
        closed.0,
        open.0,
        open.0.saturating_sub(closed.0),
        again.0,
        cycled.0
    );
    eprintln!(
        "tools wallpaper anonymous (KB): closed {}, open {} (+{}), closed again {} ({:+}), after 5 more {} ({:+})",
        closed.1,
        open.1,
        open.1 as i64 - closed.1 as i64,
        again.1,
        again.1 as i64 - closed.1 as i64,
        cycled.1,
        cycled.1 as i64 - again.1 as i64
    );
    // The open figure is read after a fixed wait: a listing still on its way would read low and
    // pass every bound below, so the names must show in it (+0.8 to +0.95 MB measured).
    assert!(open.1 >= closed.1 + 300, "open {} KB anon vs {} KB closed: the names were not drawn yet when read", open.1, closed.1);
    // The bounds of `tools_choices_2000_lines` (the same level, the same delivery).
    assert!(again.1 <= closed.1 + 384, "closed again {} KB anon vs {} KB before: more than 384 KB kept", again.1, closed.1);
    assert!(cycled.1 <= again.1 + 128, "5 more cycles: {} KB anon vs {} KB: more than 128 KB kept", cycled.1, again.1);
    assert_eq!(d.threads(), threads, "no thread left behind");
    assert!(d.log().iter().all(|l| !l.contains("0001.png")), "never a name in the log");
}

// ---- the wallpaper ----

/// A folder of three empty images and a fake setter (never a real one) that, handed a file,
/// appends its PID to `<runtime>/setter-pids` and sleeps as swaybg would (`wait_until_executable`
/// runs it bare once: it then exits at once); `remembered` saved in the harness's own state
/// directory. Returns the daemon's launcher.toml.
fn wallpaper_mem_setup(sway: &Sway, remembered: Option<&str>) -> String {
    let walls = sway.runtime.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    for f in ["a.png", "b.png", "c.png"] {
        std::fs::write(walls.join(f), b"").unwrap();
    }
    let pids = sway.runtime.join("setter-pids");
    let setter =
        tools_mem_script(sway, "fake-setter", &format!("[ -n \"$1\" ] || exit 0\necho $$ >> '{}'\nexec sleep 600", pids.display()));
    wait_until_executable(&setter);
    if let Some(name) = remembered {
        alpheus_daemon::state_file::save_wallpaper(&sway.runtime.join("state/alpheus"), name).unwrap();
    }
    format!("[wallpaper]\ndir = {:?}\nset = [{:?}, \"{{file}}\"]\n", walls.display().to_string(), setter.display().to_string())
}

/// The fake setters' PIDs, in the order they started (this test's own children, the only
/// processes it reads).
fn setter_pids(sway: &Sway) -> Vec<i32> {
    std::fs::read_to_string(sway.runtime.join("setter-pids")).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect()
}

/// Whether this test's fake setter `pid` still runs (a zombie does not).
fn setter_alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|s| s.rsplit_once(')').is_some_and(|(_, rest)| !rest.trim_start().starts_with('Z')))
}

/// A daemon on headless sway with the clock bar and this launcher.toml, its socket ready.
fn wallpaper_daemon(sway: &Sway, launcher_toml: &str) -> Daemon {
    let d = start_daemon_with(
        sway,
        &DaemonOptions {
            bar_toml: Some(AT_REST_NO_RESOURCES),
            launcher_toml: Some(launcher_toml),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    d
}

/// A setter running (the remembered wallpaper applied at start, a fake setter asleep): its pidfd is
/// a calloop source silent until the setter ends, so the loop does not wake in 5 s and no thread is
/// added.
#[test]
#[ignore = "headless sway (nix develop)"]
fn at_rest_no_wakeups_with_a_wallpaper_setter() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("wallpaper-rest", 1);
    let toml = wallpaper_mem_setup(&sway, Some("b.png"));
    let d = wallpaper_daemon(&sway, &toml);
    assert!(d.wait_for("wallpaper: applied", DELAY), "the remembered wallpaper was not applied: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    let pids = setter_pids(&sway);
    assert_eq!(pids.len(), 1, "one setter started at start");
    const REST: Duration = Duration::from_secs(5);
    away_from_the_minute(REST);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "the daemon with a wallpaper setter running");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest with a wallpaper setter (5 s): {delta} whole daemon, {main_delta} loop thread; {} threads", d.threads());
    assert!(setter_alive(pids[0]), "the setter still runs: {:?}", d.log());
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s with a setter running (no clock tick in the window)");
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest with a setter running");
}

/// 50 `--wallpaper next` (each a setter started, the old one ended by its handle and reaped, the
/// name saved): one setter left, no thread left, and the daemon's anonymous memory back within
/// 128 KB. What `next` keeps between calls is this figure.
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_setter_replaced_50_times_no_growth() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("wallpaper-cycles", 1);
    let toml = wallpaper_mem_setup(&sway, None);
    let d = wallpaper_daemon(&sway, &toml);
    std::thread::sleep(Duration::from_secs(3));
    let next = |n: usize| {
        assert_eq!(launcher(&sway, &Request::Wallpaper(WallpaperVerb::Next)), Reply::Done, "{:?}", d.log());
        assert!(d.wait_for_count("wallpaper: applied", n, DELAY), "{:?}", d.log());
        // "applied" is logged at the spawn: wait for this setter's own PID too, or the next call
        // could end it before its script ran.
        let deadline = Instant::now() + DELAY;
        while setter_pids(&sway).len() < n && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(setter_pids(&sway).len(), n, "setter {n} never ran: {:?}", d.log());
    };
    let cold = (d.pss_kb(), anon_kb(&d));
    // Two first: the setter, its source and the state file's first write exist from then on.
    next(1);
    next(2);
    std::thread::sleep(Duration::from_secs(1));
    let (threads, warm) = (d.threads(), (d.pss_kb(), anon_kb(&d)));
    for n in 3..=52 {
        next(n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = (d.pss_kb(), anon_kb(&d));
    let pids = setter_pids(&sway);
    let deadline = Instant::now() + DELAY;
    while pids.iter().filter(|&&p| setter_alive(p)).count() > 1 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    eprintln!(
        "wallpaper next x50 PSS (KB): cold {}, after 2 {}, after 50 more {} ({:+}); anonymous cold {}, after 2 {}, after 50 more {} ({:+}); threads {} -> {}",
        cold.0,
        warm.0,
        end.0,
        end.0 as i64 - warm.0 as i64,
        cold.1,
        warm.1,
        end.1,
        end.1 as i64 - warm.1 as i64,
        threads,
        d.threads()
    );
    assert_eq!(pids.len(), 52, "a setter per next: {:?}", d.log());
    assert_eq!(pids.iter().filter(|&&p| setter_alive(p)).count(), 1, "one setter left running");
    assert!(setter_alive(pids[51]), "the last one");
    assert_eq!(d.threads(), threads, "no thread left behind");
    // 128 KB, as `small_features_cost_nothing_at_start`: measured +0 KB, so a real leak per call shows.
    assert!(end.1 <= warm.1 + 128, "50 nexts: {} KB anon vs {} KB: more than 128 KB kept", end.1, warm.1);
    assert!(
        d.log().iter().all(|l| ["a.png", "b.png", "c.png", "walls"].iter().all(|w| !l.contains(w))),
        "never a name or the folder: {:?}",
        d.log()
    );
}

/// Nothing at rest after a Tools cycle that read states and asked a question, the box closed by
/// the `--tools` verb (past the debounce) with the question still pending, after one left to
/// expire, and after moves and a root entry's letter that ran it: no loop wake-up in 5 s (SCTK's key-repeat firing, once ~0.6 s after a key, is past
/// before the window starts), the thread count where it was.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn at_rest_no_wakeups_after_tools() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("tools-rest", 1);
    let on = tools_mem_script(&sway, "fake-on", "exit 0");
    wait_until_executable(&on);
    let run = tools_mem_script(&sway, "fake-run", "exit 0");
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Fake\"\n[[tools.entry]]\nname = \"Danger\"\ncategory = \"Fake\"\n\
         run = [{:?}]\nconfirm = true\nstate = [{:?}]\n\
         [[tools.entry]]\nname = \"Plain\"\ncategory = \"Fake\"\nrun = [{:?}]\nkey = \"p\"\n",
        run.display().to_string(),
        on.display().to_string(),
        run.display().to_string()
    );
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(AT_REST_NO_RESOURCES),
            launcher_toml: Some(&toml),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    let threads = d.threads();
    const REST: Duration = Duration::from_secs(5);
    let rest = |what: &str| {
        std::thread::sleep(Duration::from_millis(1500));
        away_from_the_minute(REST);
        let (before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
        std::thread::sleep(REST);
        assert_no_spin(d.cpu_ticks() - ticks, REST, what);
        let delta = d.main_thread_wakeups().saturating_sub(before);
        eprintln!("loop-thread wake-ups at rest {what} (5 s): {delta}");
        assert_eq!(delta, 0, "{delta} loop-thread wake-ups in 5 s {what}: {:?}", d.log());
    };
    // A question asked (Enter on Danger, the panel's first tool, then a second Enter inside 0.4 s
    // that does not answer it), the box closed by the verb with it pending (0.3 s after the open, past the debounce; the question lives 3 s). The typist stays alive for 2.5 s so that no focus loss
    // closes the box before the verb.
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 1, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(&sway, &["-s", "300", "-k", "Return", "-k", "Return", "-s", "2500"]);
    assert!(d.wait_for("tools: states read (1 on, 0 off, 0 unknown)", DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE + Duration::from_millis(300));
    assert_eq!(d.count("launcher closed ("), 0, "the box is still open with its question: {:?}", d.log());
    // The entry asks (`confirm`): the second Return did not run it, so a question is pending.
    assert_eq!(d.count("tools: entry 1 run"), 0, "the question was never asked, the entry ran: {:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher closed (toggle)", 1, DELAY), "{:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert_eq!(d.count("tools: entry 1 run"), 0, "closing with the question pending ran nothing: {:?}", d.log());
    rest("after a question closed with the box");
    // A question left to expire (3.5 s), then the box closed.
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 2, DELAY), "{:?}", d.log());
    assert!(
        wtype(&sway, &["-s", "300", "-k", "Return", "-k", "Return", "-s", "3500", "-k", "Escape", "-k", "Escape", "-k", "Escape"])
            .success()
    );
    assert!(d.wait_for_count("launcher closed (escape)", 1, DELAY), "{:?}", d.log());
    rest("after an expired question");
    // Moves through the panel's rows (Plain sits after Danger in Fake's section, its capsule
    // shown), then Plain's letter runs it and closes the box.
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 3, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Down", "-k", "Right", "-k", "Up", "-k", "Left", "-s", "100", "p"]).success());
    assert!(d.wait_for("tools: entry 2 run", DELAY), "the letter ran its entry: {:?}", d.log());
    assert!(d.wait_for_count("launcher closed (activated)", 1, DELAY), "{:?}", d.log());
    rest("after moves and a letter");
    assert_eq!(d.threads(), threads, "no thread left behind");
}

/// Mod+Space's open latency with a `process:` keep-awake configured: a plain open reads no state
///, and the catalog it builds costs next to nothing. The same body runs on the
/// base commit (no Tools menu there), so the figures compare.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_open_latency_with_a_process_state_toggle() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("latency-tools");
    let bar = "modules = [\"workspaces\", \"window\", \"quick\", \"clock\"]\n[quick]\n\
               keep_awake = { toggle = [\"/bin/true\"], state = \"process:sleep\" }\n";
    let (sway, _hypr, d) = start_launcher("latency-tools", &bus, Some(bar), &many_apps(), None);
    std::thread::sleep(Duration::from_secs(2));
    let mut us = Vec::new();
    for n in 1..=20 {
        cycle(&sway, &d, n);
        us.push(d.last_open_latency_us().expect("the latency is logged"));
    }
    us.sort_unstable();
    let (median, max) = (us[us.len() / 2], us[us.len() - 1]);
    eprintln!("launcher open latency with a process: keep-awake, 20 opens: median {median} µs, max {max} µs; {us:?}");
    assert!(median < 20_000, "median {median} µs >= 20 ms: report it with these figures");
}
