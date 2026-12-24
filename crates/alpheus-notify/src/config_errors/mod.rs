//! Configuration errors said on screen, once (docs/features/bar.md, "When a file is wrong"):
//! an invalid `bar.toml` (or its `[voice]` section left from a removed feature, the file kept) in
//! one bubble when the daemon's own server first holds the name, and a bar
//! click whose command could not start in one bubble per module and button.
//!
//! Never:
//! - put a command, a program or an argument in a bubble: the click's reason is the error's kind word;
//! - repeat a click's bubble while the same click keeps failing: a start forgets it;
//! - keep anything beyond the warning and the clicks already said: no timer, no watch.

use alpheus_bar::input::button::Button;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_vocab::vocab::{Incoming, Urgency};

mod out;
pub use out::Out;

/// What is still to be said, and what was.
#[derive(Debug, Default)]
pub struct ConfigErrorsApp {
    /// bar.toml's own warning, until it is said.
    bar_toml: Option<String>,
    /// The clicks whose failure was said and has not started since.
    said: Vec<(ModuleId, Button)>,
}

/// The bar.toml notice's last line: how a fixed file is applied (the Tools menu's Reload).
const FIXED: &str = "Fix it, then Reload the bar (Tools)";

/// The bar.toml notice's title when the file is wrong: nothing of it is in use.
const IGNORED_TITLE: &str = "bar.toml ignored, defaults in use";
/// Its title when the file is kept without a section of a removed feature (`[voice]`).
const KEPT_TITLE: &str = "bar.toml: a section is ignored";

impl ConfigErrorsApp {
    pub fn new(bar_toml_warning: Option<String>) -> Self {
        Self { bar_toml: bar_toml_warning, said: Vec::new() }
    }

    /// The bar.toml notice, once: Some the first call with `serving` (the daemon's own server holds
    /// the name) after an error, None ever after; without a server it stays armed.
    pub fn take_bar_notice(&mut self, serving: bool) -> Out {
        let Some(warning) = self.bar_toml.take_if(|_| serving) else { return Out::Nothing };
        let body = format!("{}\n{FIXED}", alpheus_config::bar::errors::screen_text(&warning));
        let kept = warning.starts_with(alpheus_config::bar::errors::KEPT);
        Out::say(bubble(if kept { KEPT_TITLE } else { IGNORED_TITLE }.into(), body))
    }
}

impl ConfigErrorsApp {
    /// A bar click's start: a failure is said once per module and button while it keeps failing
    /// (`serving`: only when the daemon's own server can show it, else it waits for the next
    /// click); a start forgets it.
    pub fn clicked(
        &mut self,
        exec: &dyn alpheus_common::exec::Executor,
        module: ModuleId,
        button: Button,
        argv: &[String],
        serving: bool,
    ) -> Out {
        self.click_result(module, button, alpheus_bar::input::actions::run::run(exec, argv), serving)
    }

    /// A click's command, run: see `click_result` for what is said.
    pub fn click_result(&mut self, module: ModuleId, button: Button, result: Result<(), &'static str>, serving: bool) -> Out {
        let key = (module, button);
        let Err(word) = result else {
            self.said.retain(|k| *k != key);
            return Out::Nothing;
        };
        if !serving || self.said.contains(&key) {
            return Out::Nothing;
        }
        self.said.push(key);
        let body = format!("{} · {} click: {word}", module.name(), button_word(button));
        Out::say(bubble("Could not start the command of this click".into(), body))
    }
}

fn button_word(b: Button) -> &'static str {
    match b {
        Button::Left => "left",
        Button::Right => "right",
        Button::Middle => "middle",
        Button::WheelUp => "wheel up",
        Button::WheelDown => "wheel down",
    }
}

/// A bubble from alpheus: normal urgency, kept by the server's usual rules.
fn bubble(summary: String, body: String) -> Incoming {
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary,
        body,
        actions: Vec::new(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
    }
}

#[cfg(test)]
mod tests;
