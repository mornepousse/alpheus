start_all()
machine.wait_for_unit("multi-user.target")

with step("session up"):
    machine.wait_until_tty_matches("1", "Username", timeout=120)
    type_text(USER)
    machine.send_key("ret")
    machine.wait_until_tty_matches("1", "Password", timeout=30)
    type_text(PASSWORD)
    machine.send_key("ret")
    machine.wait_until_succeeds(f"pgrep -u {USER} -x alpheus-demon", timeout=120)
    machine.sleep(5)
    machine.screenshot("session-up-probe")
    assert canary_fraction("session-up-probe", (0, 0.2, 1, 1)) > 0.9, "the wallpaper is not drawn below the bar"
    assert canary_fraction("session-up-probe", (0, 0, 1, 0.03)) < 0.5, "the bar does not cover the top edge"
