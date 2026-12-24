//! The keys down on the bound keyboard and the rule that decides when it may be released
//! (`App::keyboard_release`, in the parent module).

/// Most keys `KeysDown` follows at once (more than a hand can hold).
pub(super) const MAX_KEYS_DOWN: usize = 16;

/// The keys down on the bound keyboard, by raw code: those `enter` reports already held, then each
/// press until its release; a leave clears them. A set, so a release of a key never counted (held
/// before the keyboard was bound and not reported) cannot make another one look up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KeysDown {
    codes: Vec<u32>,
}

impl KeysDown {
    pub(crate) fn entered(&mut self, held: &[u32]) {
        self.codes.clear();
        for &c in held {
            self.pressed(c);
        }
    }

    /// Full, the oldest code goes: the key just pressed is the one whose release matters.
    pub(crate) fn pressed(&mut self, code: u32) {
        if self.codes.contains(&code) {
            return;
        }
        if self.codes.len() >= MAX_KEYS_DOWN {
            self.codes.remove(0);
        }
        self.codes.push(code);
    }

    pub(crate) fn released(&mut self, code: u32) {
        self.codes.retain(|&c| c != code);
    }

    pub(crate) fn clear(&mut self) {
        self.codes.clear();
    }

    pub(crate) fn any(&self) -> bool {
        !self.codes.is_empty()
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.codes.len()
    }
}

impl super::Keyboard {
    /// A press: the key goes down, and may start or go on with a compose sequence (`Composing`).
    pub(crate) fn pressed(&mut self, event: &smithay_client_toolkit::seat::keyboard::KeyEvent) {
        self.keys_down.pressed(event.raw_code);
        self.composing.pressed(event.keysym, event.utf8.as_deref());
    }
}

/// What `keyboard_release` does with the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Release {
    /// The launcher or a grabbing popup still needs it.
    Keep,
    /// A key is down on a live focus: kept until every key is up or the focus leaves.
    Defer,
    Now,
}

/// SCTK repeats a held key on a calloop timer that stops only on that key's release, a leave, or
/// the focused surface dying. Under a grab on sway or niri the focus is the bar's own layer surface
/// (`exclusive_during_grab`), which lives on: a keyboard released while the key that closed the
/// popup is still down gets neither event, and its timer repeats that key forever — so the release
/// waits. A dead focus (the launcher's box, a popup on Hyprland) already stops the repeat, and may
/// never bring the key-up nor a leave: released at once.
pub(super) fn release_decision(wanted: bool, keys: &KeysDown, focus_alive: bool) -> Release {
    if wanted {
        Release::Keep
    } else if keys.any() && focus_alive {
        Release::Defer
    } else {
        Release::Now
    }
}
