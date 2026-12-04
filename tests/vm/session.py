# Helpers of the session scenario (the globals `machine`, USER, PASSWORD, LAYOUT, CANARY_RGB come
# from the driver and the header).
import os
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
