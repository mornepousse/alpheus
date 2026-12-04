# Helpers of the session scenario (the globals `machine`, USER, PASSWORD, LAYOUT, CANARY_RGB come
# from the driver and the header).
import os
import shlex
import time
from contextlib import contextmanager

from PIL import Image


def _shot_path(name: str) -> str:
    return os.path.join(str(machine.out_dir), name.replace(" ", "-") + ".png")


def diagnose():
    """What to read when a step fails: printed to the test log, never asserted on."""
    home = f"$(getent passwd {USER} | cut -d: -f6)"
    for cmd in [
        "systemctl --failed --no-legend",
        "loginctl list-sessions --no-legend",
        f"ps -u {USER} -o pid,comm | head -40",
        f"grep -v -e xkbcomp -e '^>' -e Warning -e '^Errors' {home}/.local/state/mango/mango.log | tail -n 40",
        f"ls -la {home}/.config/mango {home}/.config/alpheus",
        "journalctl -b -u 'home-manager-*' --no-pager | tail -n 30",
        f"systemd-run --user -M {USER}@ --wait --pipe /run/current-system/sw/bin/sh -c 'command -v shell-ctl restore-wallpaper alpheus-demon; echo $PATH'",
        "journalctl -b -t shell-ctl --no-pager | tail -n 20",
        "journalctl -b -u greetd --no-pager | tail -n 20",
        f"journalctl -b _UID=$(id -u {USER}) --no-pager | grep -v hypridle | tail -n 40",
    ]:
        print(f"--- {cmd.split('|')[0]}")
        print(machine.execute(cmd)[1])
    print("--- tty1")
    print(machine.get_tty_text("1"))


@contextmanager
def step(name: str):
    """Run a scenario step: a screenshot named after it, a fixed message naming it on failure."""
    try:
        yield
    except Exception as e:
        try:
            machine.screenshot(name.replace(" ", "-") + "-failed")
            diagnose()
        except Exception:
            pass
        raise Exception(f"step '{name}' failed: {e}") from None
    machine.screenshot(name.replace(" ", "-"))


def type_text(text: str):
    for key in keys_for(text, LAYOUT):
        machine.send_key(key)


def canary_fraction(shot: str, box) -> float:
    """Share of the canary colour in `box` (fractions of the screenshot: x0, y0, x1, y1)."""
    img = Image.open(_shot_path(shot)).convert("RGB")
    w, h = img.size
    x0, y0, x1, y1 = box
    crop = img.crop((int(x0 * w), int(y0 * h), max(int(x1 * w), int(x0 * w) + 1), max(int(y1 * h), int(y0 * h) + 1)))
    crop = crop.resize((min(crop.width, 64), min(crop.height, 64)), Image.Resampling.NEAREST)
    raw = crop.tobytes()  # RGB, three bytes a pixel
    total = len(raw) // 3
    r, g, b = CANARY_RGB
    near = sum(
        1
        for i in range(0, len(raw), 3)
        if abs(raw[i] - r) <= 8 and abs(raw[i + 1] - g) <= 8 and abs(raw[i + 2] - b) <= 8
    )
    return near / total


# Seconds every wait may take before its step fails.
# Each wait fails with its step's message once its seconds are spent; "session" bounds one command
# run in the user's session.
TIMEOUTS = {"login": 300, "session": 60, "lock": 30, "unlock": 30, "pkexec": 60}

# What the whole screen and the part below the bar look like, as boxes of `canary_fraction`.
FULL = (0, 0, 1, 1)
BELOW_BAR = (0, 0.2, 1, 1)


def in_session(cmd: str, background: bool = False) -> str:
    """Run `cmd` in the user's session (login shell, so the user's PATH). A background command
    keeps its output in the journal, where the lock logs its fixed words."""
    run = f"systemd-run --user -M {USER}@ --collect "
    run += "--no-block " if background else "--wait --pipe "
    return machine.succeed(f"{run}/run/current-system/sw/bin/bash -lc {shlex.quote(cmd)}", timeout=TIMEOUTS["session"])


def fraction(box) -> float:
    machine.screenshot("probe")
    return canary_fraction("probe", box)


def locker_alive() -> bool:
    return machine.execute("pgrep -x alpheus-lock")[0] == 0


def is_locked() -> bool:
    return locker_alive() and fraction(FULL) < 0.01


def is_unlocked() -> bool:
    return (not locker_alive()) and fraction(BELOW_BAR) > 0.9


def _wait(cond, seconds: int, what: str):
    # A deadline, not a count of tries: each `cond` may take a screenshot, which takes time too.
    deadline = time.monotonic() + seconds
    while True:
        if cond():
            return
        if time.monotonic() >= deadline:
            raise Exception(f"{what} within {seconds} s")
        machine.sleep(1)


# The lock's field, as fractions of the screenshot: a black console has nothing there, the lock a framed box.
LOCK_FIELD = (0.33, 0.54, 0.67, 0.63)


def _field_pixels() -> bytes:
    machine.screenshot("probe")
    img = Image.open(_shot_path("probe")).convert("RGB")
    w, h = img.size
    x0, y0, x1, y1 = LOCK_FIELD
    return img.crop((int(x0 * w), int(y0 * h), int(x1 * w), int(y1 * h))).tobytes()


def wait_lock_takes_keys():
    """Wait until the lock is on screen and reads the keyboard, after a switch back to its terminal:
    the switch takes seconds, and keys typed meanwhile go to the console or are lost. One probe
    character must change the field, then Escape must empty it again."""
    for _ in range(TIMEOUTS["lock"]):
        machine.send_key("esc")
        empty = _field_pixels()
        if any(empty):
            type_text("a")
            machine.sleep(1)
            if _field_pixels() != empty:
                machine.send_key("esc")
                machine.sleep(1)
                if _field_pixels() == empty:
                    return
        machine.sleep(1)
    raise Exception(f"the lock does not take keys within {TIMEOUTS['lock']} s")


def _centre_pixels() -> bytes:
    machine.screenshot("probe")
    img = Image.open(_shot_path("probe")).convert("RGB")
    w, h = img.size
    x0, y0, x1, y1 = CENTRE
    return img.crop((int(x0 * w), int(y0 * h), int(x1 * w), int(y1 * h))).tobytes()


def wait_prompt_takes_keys():
    """Wait until the polkit prompt is up and reads the keyboard (keys typed right after a switch
    of terminal are lost): one probe character must change the centre, then BackSpace (never Escape,
    which cancels the prompt) must bring it back. A caller types its password right after."""
    _wait(prompt_alive, TIMEOUTS["pkexec"], "the polkit prompt does not appear")
    deadline = time.monotonic() + TIMEOUTS["pkexec"]
    while time.monotonic() < deadline:
        empty = _centre_pixels()
        type_text("a")
        machine.sleep(1)
        if _centre_pixels() != empty:
            machine.send_key("backspace")
            machine.sleep(1)
            if _centre_pixels() == empty:
                return
        machine.sleep(1)
    raise Exception(f"the polkit prompt does not take keys within {TIMEOUTS['pkexec']} s")


def wait_locked():
    _wait(is_locked, TIMEOUTS["lock"], "the screen is not locked")


def wait_unlocked():
    _wait(is_unlocked, TIMEOUTS["unlock"], "the session is not unlocked")


def enter_password(pw: str):
    type_text(pw)
    machine.send_key("ret")


def failed_attempts() -> int:
    """How many wrong passwords the lock has logged since boot (it logs a fixed word, never the text)."""
    out = machine.succeed("journalctl -b -o cat --no-pager _COMM=alpheus-lock | grep -c 'authentication failed' || true")
    return int(out.strip() or 0)


def enter_wrong_password(pw: str | None = None):
    """Type a wrong password and wait until the lock has answered, then check it is still locked."""
    before = failed_attempts()
    enter_password(WRONG_PASSWORD if pw is None else pw)
    _wait(lambda: failed_attempts() > before, TIMEOUTS["unlock"], "the lock does not answer a wrong password")
    assert locker_alive(), "the locker exited on a wrong password"


def session_id() -> str:
    return machine.succeed(f"loginctl show-user {USER} -p Display --value").strip()


def uid() -> str:
    return machine.succeed(f"id -u {USER}").strip()


def session_vt() -> int:
    return int(machine.succeed(f"loginctl show-session {session_id()} -p VTNr --value").strip())


def tty_login(vt: int):
    """Switch to a virtual terminal and log in there with the keyboard."""
    machine.send_key(f"ctrl-alt-f{vt}")
    machine.wait_until_tty_matches(str(vt), "login:", timeout=TIMEOUTS["login"])
    type_text(USER)
    machine.send_key("ret")
    machine.wait_until_tty_matches(str(vt), "Password", timeout=TIMEOUTS["unlock"])
    type_text(PASSWORD)
    machine.send_key("ret")
    machine.wait_until_succeeds(f"pgrep -u {USER} -t tty{vt}", timeout=TIMEOUTS["login"])


# The middle of the screen, where the polkit card is drawn over the dimmed canary.
CENTRE = (0.4, 0.4, 0.6, 0.6)


def prompt_alive() -> bool:
    return machine.execute(f"pgrep -u {USER} -f '[a]lpheus-polkit-prompt'")[0] == 0


def prompt_visible() -> bool:
    return prompt_alive() and fraction(CENTRE) < 0.01


def start_pkexec() -> str:
    """Run `pkexec true` in the session, in the background; its status lands in the returned file."""
    home = machine.succeed(f"getent passwd {USER} | cut -d: -f6").strip()
    out = f"{home}/pkexec.out"
    machine.succeed(f"rm -f {out}")
    in_session(f"pkexec true; echo rc=$? > {shlex.quote(out)}", background=True)
    return out


def pkexec_status(out: str) -> str | None:
    """The `rc=N` line once pkexec has finished, else None."""
    code, text = machine.execute(f"cat {shlex.quote(out)}")
    return text.strip() if code == 0 and text.strip() else None
