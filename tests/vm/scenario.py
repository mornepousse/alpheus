start_all()
machine.wait_for_unit("multi-user.target")

# What the layer changed, printed first and kept with the screenshots.
print("== target changes (to copy into the host configuration)")
print(TARGET_CHANGES)
print("== VM-only changes (never copied)")
print(VM_CHANGES)
with open(os.path.join(str(machine.out_dir), "target-changes.txt"), "w") as f:
    f.write(TARGET_CHANGES)

with step("session up"):
    machine.wait_until_tty_matches("1", "Username", timeout=180)
    type_text(USER)
    machine.send_key("ret")
    machine.wait_until_tty_matches("1", "Password", timeout=30)
    type_text(PASSWORD)
    machine.send_key("ret")
    machine.wait_until_succeeds(f"pgrep -u {USER} -x alpheus-demon", timeout=120)
    # Software rendering on a loaded builder may draw the wallpaper seconds after the bar starts.
    _wait(lambda: fraction(BELOW_BAR) > 0.9, TIMEOUTS["login"], "the wallpaper is not drawn below the bar")
    machine.screenshot("session-up-probe")
    assert canary_fraction("session-up-probe", (0, 0, 1, 0.03)) < 0.5, "the bar does not cover the top edge"

# Units that fail in the VM, listed with the VM-only changes: never asserted on.
failed = machine.execute("systemctl --failed --no-legend")[1].strip()
failed_user = machine.execute(f"systemctl --user -M {USER}@ --failed --no-legend")[1].strip()
with open(os.path.join(str(machine.out_dir), "vm-changes.txt"), "w") as f:
    f.write(VM_CHANGES)
    f.write("\nUnits that failed in the VM (not asserted on):\n" + failed + "\n" + failed_user + "\n")
print("== units that failed in the VM")
print(failed + "\n" + failed_user)

with step("one polkit agent"):
    gnome_cmd = f"pgrep -c -u {USER} -f '[p]olkit-gnome-authentication-agent-1' || true"
    ours_cmd = f"pgrep -c -u {USER} -x alpheus-polkit || true"
    machine.wait_until_succeeds(
        f"pgrep -u {USER} -x alpheus-polkit || pgrep -u {USER} -f '[p]olkit-gnome-authentication-agent-1'", timeout=60
    )
    machine.sleep(5)
    gnome = int(machine.succeed(gnome_cmd).strip())
    ours = int(machine.succeed(ours_cmd).strip())
    if gnome + ours > 1:
        raise Exception("two polkit agents: the configuration must drop one")
    if ours == 0:
        raise Exception("alpheus-polkit does not run")
    # An agent that lost the registration to ours restarts in a loop: its unit is not inactive, and
    # the journal keeps its refusal, even if no process of it exists at this instant.
    gnome_state = machine.succeed(
        f"systemctl --user -M {USER}@ show -p ActiveState --value polkit-gnome-authentication-agent-1.service"
    ).strip()
    refused = machine.execute("journalctl -b --no-pager | grep -q 'Cannot register authentication agent'")[0] == 0
    if gnome_state != "inactive" or refused:
        raise Exception("two polkit agents: the configuration must drop one")
    # polkitd's own registration lines, when it logs them (it does not at its default level), must
    # balance to one; our agent's line proves its registration reached polkitd.
    journal = machine.succeed("journalctl -b -u polkit --no-pager")
    if journal.count("Registered Authentication Agent") - journal.count("Unregistered Authentication Agent") > 1:
        raise Exception("two polkit agents: the configuration must drop one")
    machine.succeed("journalctl -b --no-pager | grep -q 'alpheus-polkit: registered'")

with step("one wallpaper"):
    for setter in ("swaybg", "wbg", "swww-daemon"):
        if machine.execute(f"pgrep -x {setter}")[0] == 0:
            raise Exception(f"{setter} runs beside the daemon's wallpaper")

with step("lock via shell-ctl"):
    assert is_unlocked(), "the session is not unlocked before locking"
    in_session("shell-ctl lock", background=True)
    wait_locked()
    enter_wrong_password()
    machine.sleep(5)
    assert is_locked(), "the session unlocked on a wrong password"
    enter_password(PASSWORD)
    wait_unlocked()

with step("lock via loginctl"):
    assert is_unlocked(), "the session is not unlocked before locking"
    machine.succeed(f"loginctl lock-session {session_id()}")
    wait_locked()
    enter_wrong_password()
    machine.sleep(5)
    assert is_locked(), "the session unlocked on a wrong password"
    enter_password(PASSWORD)
    wait_unlocked()

with step("layout"):
    if LAYOUT != CONSOLE_LAYOUT:
        raise Exception("console and Wayland layouts differ")

with step("twenty failures"):
    assert is_unlocked(), "the session is not unlocked before locking"
    in_session("shell-ctl lock", background=True)
    wait_locked()
    for _ in range(20):
        enter_wrong_password()
    assert is_locked(), "the session unlocked on a wrong password"
    enter_password(PASSWORD)
    wait_unlocked()

with step("caps lock"):
    assert is_unlocked(), "the session is not unlocked before locking"
    in_session("shell-ctl lock", background=True)
    wait_locked()
    machine.send_key("caps_lock")
    # The right password typed with Caps Lock on is a wrong one.
    enter_wrong_password(PASSWORD)
    machine.sleep(2)
    assert is_locked(), "the session unlocked with Caps Lock on"
    machine.send_key("caps_lock")
    enter_password(PASSWORD)
    wait_unlocked()

with step("fail closed"):
    assert is_unlocked(), "the session is not unlocked before locking"
    in_session("shell-ctl lock", background=True)
    wait_locked()
    machine.succeed("kill -9 $(pgrep -x alpheus-lock)")
    # Premise: the locker is really gone (its children included) before the screen is judged.
    _wait(lambda: not locker_alive(), 5, "the locker did not die")
    for _ in range(10):
        # A locker that came back (respawned) would paint the screen and fake the result.
        assert not locker_alive(), "a locker came back after it died"
        if fraction(FULL) >= 0.01:
            raise Exception("session unlocked after the locker died")
        machine.sleep(1)

    # Recovery from a virtual terminal: the keyboard types plain words only, so the command is a
    # script in the user's home, run as `sh recover`.
    vt = session_vt()
    tty = 2 if vt != 2 else 3
    home = machine.succeed(f"getent passwd {USER} | cut -d: -f6").strip()
    display = machine.succeed(f"ls /run/user/{uid()} | grep -E '^wayland-[0-9]+$' | head -n 1").strip()
    machine.succeed(
        f"printf '%s\\n' "
        f"'WAYLAND_DISPLAY={display} XDG_RUNTIME_DIR=/run/user/{uid()} setsid sh -c \"alpheus-lock; echo \\$? > recover.status\" >recover.log 2>&1 &' "
        f"> {home}/recover && chown {USER}: {home}/recover && rm -f {home}/recover.status"
    )
    tty_login(tty)
    type_text("sh recover")
    machine.send_key("ret")
    _wait(lambda: locker_alive() or machine.execute(f"test -e {home}/recover.status")[0] == 0, 15, "no locker started from the terminal")
    if not locker_alive():
        status = machine.succeed(f"cat {home}/recover.status").strip()
        if status == "2":
            raise Exception("recovery: the compositor refuses a new locker")
        raise Exception(f"recovery: the new locker exited (status {status})")
    machine.send_key(f"ctrl-alt-f{vt}")
    # Measured: the switch back takes seconds, and the keys typed while it finishes are lost (3 and
    # 5 dots of 6, then a wrong password, with a fixed 5 s wait; 6 dots and the unlock once the
    # lock answers a probe key). Stuck modifiers are not the cause: no tapping is needed.
    wait_lock_takes_keys()
    assert is_locked(), "the session is not locked again by the new locker"
    enter_password(PASSWORD)
    wait_unlocked()
    # Leave the terminal clean: log it out and drop the recovery files.
    # Keys typed during the switch of terminal are lost: type `exit` again until the shell is gone
    # (the old `login:` line on that terminal proves nothing).
    machine.send_key(f"ctrl-alt-f{tty}")

    def tty_logged_out() -> bool:
        if machine.execute(f"pgrep -u {USER} -t tty{tty}")[0] != 0:
            return True
        type_text("exit")
        machine.send_key("ret")
        return False

    _wait(tty_logged_out, TIMEOUTS["unlock"], "the recovery shell does not log out")
    machine.send_key(f"ctrl-alt-f{vt}")
    machine.succeed(f"rm -f {home}/recover {home}/recover.log {home}/recover.status")
    # The switch back takes seconds: the next step starts on the unlocked session, not the console.
    wait_unlocked()

with step("polkit"):
    assert is_unlocked(), "the session is not unlocked before pkexec"
    assert not prompt_alive(), "a polkit prompt is left over"

    # Right password: the prompt appears and pkexec succeeds.
    out = start_pkexec()
    wait_prompt_takes_keys()
    assert prompt_visible(), "the polkit prompt is not drawn"
    enter_password(PASSWORD)
    _wait(lambda: pkexec_status(out) is not None, TIMEOUTS["pkexec"], "pkexec does not finish after the right password")
    status = pkexec_status(out)
    assert status == "rc=0", f"pkexec failed with the right password ({status})"
    _wait(lambda: not prompt_alive(), 10, "the polkit prompt stays after the right password")

    # Wrong password: the prompt may ask again (three tries), then Escape; pkexec must fail cleanly.
    out = start_pkexec()
    # Each try is typed only once the prompt answers a probe key, so a refusal proves a wrong
    # password was typed and read, not that the keys were lost.
    for _ in range(3):
        wait_prompt_takes_keys()
        enter_password(WRONG_PASSWORD)
        machine.sleep(3)
        if pkexec_status(out) is not None or not prompt_alive():
            break
        assert prompt_visible(), "the polkit prompt vanished without an answer"
    if pkexec_status(out) is None:
        machine.send_key("esc")
    _wait(lambda: pkexec_status(out) is not None, TIMEOUTS["pkexec"], "pkexec does not finish after the wrong password")
    status = pkexec_status(out)
    assert status not in (None, "rc=0"), f"pkexec succeeded with a wrong password ({status})"
    _wait(lambda: not prompt_alive(), 10, "the polkit prompt stays after a wrong password")
    assert "ok" in in_session("echo ok"), "the session is not usable after the failed pkexec"
