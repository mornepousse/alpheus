//! `Chord`, one key with its modifiers, written and read as text ("ctrl+p", "shift+tab", "f1").

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// A key with its modifiers, normalized: a character never carries Shift (see `from_event`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    pub code: KeyCode,
    pub mods: KeyModifiers,
}

impl Chord {
    /// Normalizes an event: for a character, Shift is already baked into the
    /// character ("?", "+", "D") and Shift+Tab arrives as BackTab, so SHIFT
    /// is removed — otherwise "?" would never match.
    pub fn from_event(e: &KeyEvent) -> Chord {
        let mut mods = e.modifiers & (KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT);
        if matches!(e.code, KeyCode::Char(_) | KeyCode::BackTab) {
            mods.remove(KeyModifiers::SHIFT);
        }
        let code = match e.code {
            // Ctrl+P may arrive as uppercase "P" depending on the terminal.
            KeyCode::Char(c) if mods.contains(KeyModifiers::CONTROL) => KeyCode::Char(c.to_ascii_lowercase()),
            c => c,
        };
        Chord { code, mods }
    }

    /// "ctrl+p", "f1", "?", "shift+tab", "space", "pageup", "-", "+"…
    pub fn parse(s: &str) -> Result<Chord, String> {
        let s = s.trim();
        if s.is_empty() {
            return Err("empty key".into());
        }
        let (mods_part, key) = split_chord(s);
        let mut mods = parse_mods(mods_part)?;
        let mut code = parse_code(key)?;
        // Same normalization as from_event.
        if code == KeyCode::Tab && mods.contains(KeyModifiers::SHIFT) {
            code = KeyCode::BackTab;
        }
        if let KeyCode::Char(c) = code {
            if mods.contains(KeyModifiers::SHIFT) {
                code = KeyCode::Char(c.to_ascii_uppercase());
            }
            if mods.contains(KeyModifiers::CONTROL) {
                code = KeyCode::Char(c.to_ascii_lowercase());
            }
        }
        if matches!(code, KeyCode::Char(_) | KeyCode::BackTab) {
            mods.remove(KeyModifiers::SHIFT);
        }
        Ok(Chord { code, mods })
    }

    /// Displayed label: "Ctrl+P", "F1", "Esc", "Shift+Tab", "q"…
    pub fn label(&self) -> String {
        let key = match self.code {
            KeyCode::Char(' ') => "Space".to_string(),
            KeyCode::Char(c) if self.mods.contains(KeyModifiers::CONTROL) => c.to_ascii_uppercase().to_string(),
            KeyCode::Char(c) => c.to_string(),
            KeyCode::F(n) => format!("F{n}"),
            KeyCode::Esc => "Esc".into(),
            KeyCode::Enter => "Enter".into(),
            KeyCode::Tab => "Tab".into(),
            KeyCode::BackTab => "Shift+Tab".into(),
            KeyCode::Backspace => "Backspace".into(),
            KeyCode::Up => "↑".into(),
            KeyCode::Down => "↓".into(),
            KeyCode::Left => "←".into(),
            KeyCode::Right => "→".into(),
            KeyCode::PageUp => "Page↑".into(),
            KeyCode::PageDown => "Page↓".into(),
            KeyCode::Home => "Home".into(),
            KeyCode::End => "End".into(),
            _ => "?".into(),
        };
        let mut s = String::new();
        if self.mods.contains(KeyModifiers::CONTROL) {
            s.push_str("Ctrl+");
        }
        if self.mods.contains(KeyModifiers::ALT) {
            s.push_str("Alt+");
        }
        if self.mods.contains(KeyModifiers::SHIFT) {
            s.push_str("Shift+");
        }
        s + &key
    }
}

/// `s` split at the last `+` into the modifiers and the key; a lone "+" or "ctrl++" has "+" as its key.
fn split_chord(s: &str) -> (&str, &str) {
    if s == "+" {
        ("", "+")
    } else if let Some(p) = s.strip_suffix("++") {
        (p, "+")
    } else {
        match s.rsplit_once('+') {
            Some(pair) => pair,
            None => ("", s),
        }
    }
}

/// The modifiers of a chord's `ctrl+alt`-like prefix.
fn parse_mods(mods_part: &str) -> Result<KeyModifiers, String> {
    let mut mods = KeyModifiers::NONE;
    for m in mods_part.split('+').filter(|m| !m.is_empty()) {
        match m.to_lowercase().as_str() {
            "ctrl" | "control" => mods |= KeyModifiers::CONTROL,
            "alt" => mods |= KeyModifiers::ALT,
            "shift" => mods |= KeyModifiers::SHIFT,
            other => return Err(format!("unknown modifier: {other}")),
        }
    }
    Ok(mods)
}

/// The key of a chord: a named key, an `F` key, or one character.
fn parse_code(key: &str) -> Result<KeyCode, String> {
    let lower = key.to_lowercase();
    Ok(match lower.as_str() {
        "esc" => KeyCode::Esc,
        "enter" => KeyCode::Enter,
        "space" => KeyCode::Char(' '),
        "tab" => KeyCode::Tab,
        "backspace" => KeyCode::Backspace,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        f if f.len() > 1 && f.starts_with('f') && f[1..].chars().all(|c| c.is_ascii_digit()) => {
            KeyCode::F(f[1..].parse().map_err(|_| format!("unknown key: {key}"))?)
        }
        _ => {
            let mut cs = key.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) => KeyCode::Char(c),
                _ => return Err(format!("unknown key: {key}")),
            }
        }
    })
}
