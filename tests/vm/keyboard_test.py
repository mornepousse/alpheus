assert keys_for("azqwm2", "us") == ["a", "z", "q", "w", "m", "2"]
assert keys_for("azqwm2", "fr") == ["q", "w", "a", "z", "semicolon", "shift-2"]
assert keys_for("AZ", "fr") == ["shift-q", "shift-w"]
assert keys_for("a-1 b", "us") == ["a", "minus", "1", "spc", "b"]
try:
    keys_for("a", "de")
    raise SystemExit("de accepted")
except ValueError as e:
    assert "unsupported layout: de" in str(e)
