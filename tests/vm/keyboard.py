# QEMU key names that type a text on a given keyboard layout (`us` or `fr`).

_LETTERS = "abcdefghijklmnopqrstuvwxyz"
# AZERTY moves four letters; every other letter keeps its key.
_FR_LETTERS = {"a": "q", "q": "a", "z": "w", "w": "z", "m": "semicolon"}


def _key(ch: str, layout: str) -> str:
    if ch == " ":
        return "spc"
    if ch == "-":
        return "minus" if layout == "us" else "6"
    if ch in _LETTERS or ch.lower() in _LETTERS:
        base = ch.lower()
        key = _FR_LETTERS.get(base, base) if layout == "fr" else base
        return ("shift-" + key) if ch != base else key
    if ch.isdigit() and ch.isascii():
        return ("shift-" + ch) if layout == "fr" else ch
    raise ValueError(f"unsupported character: {ch!r}")


def keys_for(text: str, layout: str) -> list[str]:
    if layout not in ("us", "fr"):
        raise ValueError(f"unsupported layout: {layout}")
    return [_key(ch, layout) for ch in text]
