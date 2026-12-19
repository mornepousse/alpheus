# UX pass 4: configuration errors on screen, implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** an invalid `bar.toml`, an invalid `launcher.toml` and a bar click whose command cannot start
are said on screen, once, instead of only in the log.

**Architecture:** a new daemon feature `features/config_errors/` holds the armed `bar.toml` notice and
the clicks already said; it builds `Incoming` bubbles that existing `App` methods hand to the
daemon's own server through `notify_act`, like the failed-units notice. The launcher puts its file's
error in `Launcher::message`, which the help line already draws until the next key.

**Tech Stack:** Rust, the daemon crate (`crates/alpheus-daemon`), `toml` 0.9's `DeTable` spans.

**Spec:** `docs/superpowers/specs/2026-12-19-ux-errors-pass-design.md`

## Global Constraints

- No new dependency, thread, timer, watch or polling. Nothing resident beyond one `Option<String>` and
  a short `Vec<(ModuleId, Button)>`.
- Log lines do not change their words beyond gaining `line N: ` (fixed words; never a command, an
  argv or a value). No new log line.
- `App` gains exactly one field, `config_errors: crate::features::config_errors::ConfigErrorsApp`, and
  **no new method** (`tests/ratchets.rs` pins `APP_METHODS = 530` exactly): the new logic is methods on
  `ConfigErrorsApp` and lines inside existing `App` methods.
- Bubble copy, verbatim: app name `alpheus`, normal urgency, `expire_ms: -1`, no actions (as
  `features/auto/app.rs::bubble`).
  - `bar.toml`: summary `bar.toml ignored, defaults in use`; body the screen text of the error.
  - click: summary `Could not start the command of this click`; body `<module> · <button> click: <word>`,
    `<module>` the config name (`ModuleId::name`), `<button>` one of `left`, `right`, `middle`,
    `wheel up`, `wheel down`, `<word>` from `log::exec_word` (`not found`, `timeout`, `io`).
  - launcher help line: `launcher.toml ignored: <screen text>`.
- **Screen text** of a file warning: the warning without its `bar.toml invalid: ` / `launcher.toml
  invalid: ` prefix (or without the bare `bar.toml ` / `launcher.toml ` prefix for `unreadable: …`),
  cut before the first `, expected` (the derive's list of every valid key).
- Everything in English; one change per commit; tests first, each mutated once to prove it bites.

## Review Focus

1. `bar.toml` absent or valid: no bubble ever (Task 2 test `no_notice_without_an_error`).
2. Another notification server holds the name for the whole session: no bubble, no error; if alpheus
   acquires the name later, the notice goes out then, once (Task 2 test `given_once_when_served`).
3. An unknown key: the bubble's body is short, not a list of 40 keys (Task 1 test
   `screen_text_cuts_the_expected_list`).
4. `launcher.toml` invalid while saved launcher settings exist (`load_over` with a non-empty table):
   the help line still says it (Task 3 test `message_with_saved_values`).
5. A bubble's own click opening a tab (`bubbles_surface.rs:181`, `run_action`) is not a bar click: a
   failure there gives no click bubble (Task 4: only the three bar-click sites report).

---

### Task 1: errors carry their line, and a screen text

**Files:**
- Modify: `crates/alpheus-daemon/src/config/assemble.rs` (`read`, `Raw::from_table`)
- Modify: `crates/alpheus-daemon/src/config.rs` (new helpers, near `BarConfig::load`)
- Modify: `crates/alpheus-daemon/src/features/launcher/config/` (the parse behind `from_text`/`file_table`)
- Test: `crates/alpheus-daemon/src/config/tests.rs` (or the existing config test module) and
  `crates/alpheus-daemon/src/features/launcher/config/tests.rs`

**Interfaces:**
- Produces: `pub(crate) fn at_line(text: &str, offset: usize, message: &str) -> String` in `crate::config`
  → `"line {n}: {message}"`, `n` 1-based (count of `\n` before `offset`, plus one).
- Produces: `pub(crate) fn screen_text(warning: &str) -> &str` in `crate::config` (rule in Global
  Constraints).

- [ ] **Step 1: failing tests**

```rust
#[test]
fn bar_error_names_its_line() {
    let e = BarConfig::from_text("[clock]\nformat = \"%H\"\n\nmodles = []\n").unwrap_err();
    assert!(e.starts_with("line 4: unknown field `modles`"), "{e}");
}
#[test]
fn bar_value_error_names_its_line() {
    let e = BarConfig::from_text("\n[notifications]\nwidth = \"wide\"\n").unwrap_err();
    assert!(e.starts_with("line 3: "), "{e}");
}
#[test]
fn bar_parse_error_names_its_line() {
    let e = BarConfig::from_text("a = 1\nb = \n").unwrap_err();
    assert!(e.starts_with("line 2: "), "{e}");
}
#[test]
fn screen_text_cuts_the_expected_list() {
    assert_eq!(screen_text("bar.toml invalid: line 4: unknown field `modles`, expected one of `a`, `b`"), "line 4: unknown field `modles`");
    assert_eq!(screen_text("bar.toml unreadable: permission denied"), "unreadable: permission denied");
    assert_eq!(screen_text("launcher.toml invalid: line 2: x"), "line 2: x");
}
// launcher/config/tests.rs
#[test]
fn launcher_error_names_its_line() {
    let e = LauncherConfig::from_text("\nrowz = 3\n").unwrap_err();
    assert!(e.starts_with("line 2: "), "{e}");
}
```

Adjust the sample keys to ones that exist (`[notifications] width` is a number; pick any typed key
the derive refuses). A validation error after parsing (`check_*`) keeps no line: no test asks one.

- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon line` → the four line tests and
  `screen_text_cuts…` FAIL.
- [ ] **Step 3:** in `from_table`, prefix the three errors with `at_line`: `DeTable::parse`'s error
  (`e.span()`), the unknown key (`key.span()`), and `read(value)`'s error (the value's span; `read`
  takes the `Spanned` value or its start offset). In the launcher's parse, the same with the
  `toml::de::Error`'s `span()` when it has one. Add `screen_text`.
- [ ] **Step 4:** same command → PASS; then the whole daemon suite (`cargo test -q -p alpheus-daemon
  2>&1 | tail`): fix the existing assertions on exact error strings that now start with `line N: `
  (e.g. `launcher/config/tests.rs:174` still holds, as it uses `contains`).
- [ ] **Step 5:** commit `feat(config): bar.toml and launcher.toml errors name their line`.

### Task 2: the `bar.toml` bubble

**Files:**
- Create: `crates/alpheus-daemon/src/features/config_errors/mod.rs` (+ `tests.rs`), register in
  `features/mod.rs`
- Modify: `crates/alpheus-daemon/src/startup.rs` (`settings`, `Loaded`, `load_settings`)
- Modify: `crates/alpheus-daemon/src/wayland.rs` (the `App` field and its construction)
- Modify: `crates/alpheus-daemon/src/features/notify/app.rs:172-179` (the "name just acquired" block)

**Interfaces:**
- Consumes: `screen_text` (Task 1).
- Produces:
  ```rust
  pub struct ConfigErrorsApp { bar_toml: Option<String>, said: Vec<(ModuleId, Button)> }
  impl ConfigErrorsApp {
      pub fn new(bar_toml_warning: Option<String>) -> Self;
      /// The bar.toml notice, once: Some the first call after an error, None ever after.
      pub fn take_bar_notice(&mut self) -> Option<Incoming>;
  }
  ```
  `startup::settings` returns a fourth item, `Option<String>`: `bar.toml`'s own warning (still also
  in the logged `Vec`). `Loaded` carries it to the `App`'s construction.

- [ ] **Step 1: failing tests** (`config_errors/tests.rs`)

```rust
#[test]
fn given_once_when_served() {
    let mut c = ConfigErrorsApp::new(Some("bar.toml invalid: line 4: unknown field `modles`, expected one of `a`".into()));
    let n = c.take_bar_notice().expect("first");
    assert_eq!((n.app_name.as_str(), n.summary.as_str(), n.body.as_str()), ("alpheus", "bar.toml ignored, defaults in use", "line 4: unknown field `modles`"));
    assert!(c.take_bar_notice().is_none(), "said once");
}
#[test]
fn no_notice_without_an_error() {
    assert!(ConfigErrorsApp::new(None).take_bar_notice().is_none());
}
```

Plus in `startup.rs`'s tests: `settings` on a temp dir with an invalid `bar.toml` returns
`Some(w)` with `w.starts_with("bar.toml invalid")`; with no file, `None`; with an invalid
`launcher.toml` only, `None` (the launcher's warning is not bar.toml's).

- [ ] **Step 2:** run them → FAIL (no module).
- [ ] **Step 3:** implement. The take is called only in notify/app.rs's "name was just acquired"
  block, beside `failed_deliver(true)`, handed to `notify_act` like `auto/app.rs:224-229`: the name is
  never held at construction, so that block is the first moment it can be given, and the `take`
  makes a later reacquisition silent. No new `App` method.
- [ ] **Step 4:** run the new tests, then `cargo test -q -p alpheus-daemon --test ratchets --test guardrails` → PASS
  (if a feature must have a guardrail entry or a docs page by test, add it as that test asks; never
  loosen one).
- [ ] **Step 5:** commit `feat(config_errors): an invalid bar.toml is said in a bubble at start`.

### Task 3: `launcher.toml` on the help line

**Files:**
- Modify: `crates/alpheus-daemon/src/features/launcher/host.rs` (`read_config`, the opens at
  `:435, :525, :533, :540, :551, :714`, or `launcher_open` if all pass through it)
- Modify: `crates/alpheus-daemon/src/features/launcher/config/` (`LauncherConfig` gains
  `pub ignored: Option<String>`, skipped by serde, set only by `read_config`)
- Test: `crates/alpheus-daemon/src/features/launcher/host/tests.rs` or the host test module

**Interfaces:**
- Consumes: `screen_text` (Task 1).
- Produces: `read_config` keeps its signature; its result's `ignored` is `Some("launcher.toml ignored:
  <screen text>")` when the file was invalid or unreadable, `None` when absent or valid. Every
  launcher open sets `model.message = config.ignored.clone()` when `model.message` is `None`.
  `read_config`'s other callers (voice, captures, notes, processes) ignore the field.

- [ ] **Step 1: failing tests**

```rust
#[test]
fn ignored_names_the_file_and_its_line() {
    let dir = tempdir(); write(dir.join("launcher.toml"), "\nrowz = 3\n");
    let c = read_config(&dir, &Table::new(), &mut |_| {});
    assert!(c.ignored.as_deref().is_some_and(|m| m.starts_with("launcher.toml ignored: line 2: ") && !m.contains("expected")), "{:?}", c.ignored);
}
#[test]
fn message_with_saved_values() { /* same file, saved = a valid launcher key: ignored still Some */ }
#[test]
fn nothing_ignored_when_valid_or_absent() { /* empty dir → None; valid file → None */ }
```

And a model test: a `Launcher` opened with `config.ignored = Some(..)` shows it as `message`, and
one key press clears it (the existing "until the next key" behaviour).

- [ ] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** run → PASS.
- [ ] **Step 5:** commit `feat(launcher): an invalid launcher.toml is said on the help line`.

### Task 4: a bar click whose command cannot start

**Files:**
- Modify: `crates/alpheus-daemon/src/actions.rs` (`run`, `run_logged`, a `clicked` beside `click`)
- Modify: `crates/alpheus-daemon/src/features/config_errors/mod.rs`
- Modify: `crates/alpheus-daemon/src/wayland.rs:607-613` (`bound_click`) and `:667-671` (bar click)
- Modify: `crates/alpheus-daemon/src/popup/verb.rs:104` (a bound verb)
- Docs: `docs/features/bar.md`, `docs/configuration.md` (the "never abort" note: now also said in a
  bubble), `docs/features/launcher.md`, `CHANGELOG.md` (Unreleased)

**Interfaces:**
- Produces: `pub fn run(exec: &dyn Executor, argv: &[String]) -> Result<(), &'static str>` (Err is the
  `exec_word`; still logs as today; an empty argv is `Ok`). Existing callers that ignore it write
  `let _ =`.
- Produces: `pub fn clicked(bar, output, grid, x_logical, scale, advance, b) -> Option<(ModuleId, Action)>`;
  `click` becomes `clicked(..).map(|(_, a)| a)`.
- Produces on `ConfigErrorsApp`:
  `pub fn click_result(&mut self, module: ModuleId, button: Button, result: Result<(), &'static str>, serving: bool) -> Option<Incoming>`:
  `Ok` forgets `(module, button)` and returns None; `Err` when serving and not yet said records it and
  returns the bubble; otherwise None (not recorded when not serving, so it is said once a server is there).
- Callers: the three bar-click sites only (bar click with `Action::Run`, `bound_click`'s `Bound::Run`,
  `popup_verb`'s `Bound::Run`); `serving` is `self.notifications().is_some_and(|n| n.held())`; a
  returned bubble goes to `notify_act` as in Task 2. `run_action` and its bubble caller are unchanged.

- [ ] **Step 1: failing tests**

```rust
#[test]
fn a_click_is_said_once_per_module_and_button() {
    let mut c = ConfigErrorsApp::new(None);
    let n = c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true).expect("first");
    assert_eq!((n.summary.as_str(), n.body.as_str()), ("Could not start the command of this click", "resources · right click: not found"));
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true).is_none());
    assert!(c.click_result(ModuleId::Volume, Button::Middle, Err("not found"), true).is_some(), "another click");
    assert!(c.click_result(ModuleId::Resources, Button::Right, Ok(()), true).is_none());
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("io"), true).is_some(), "again after a success");
}
#[test]
fn not_said_without_a_server_and_kept_for_later() {
    let mut c = ConfigErrorsApp::new(None);
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), false).is_none());
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true).is_some());
}
#[test]
fn wheel_words() { /* WheelUp → "volume · wheel up click: timeout" */ }
// actions.rs tests
#[test]
fn run_reports_the_kind() { /* FakeExecutor refusing spawn with NotFound → Err("not found"); spawning → Ok(()) */ }
#[test]
fn the_bubble_never_holds_the_argv() { /* argv ["secret-prog", "--token=x"] failing: body contains neither */ }
```

- [ ] **Step 2:** run → FAIL. **Step 3:** implement and wire the three sites. **Step 4:** run the
  daemon suite, `--test ratchets --test guardrails`, clippy and fmt → PASS.
- [ ] **Step 5:** docs: `bar.md` (a click that cannot start is said once), `configuration.md` (an
  invalid `bar.toml` is said in a bubble when alpheus serves notifications), `launcher.md` (the help
  line), `CHANGELOG.md` Unreleased, one line each.
- [ ] **Step 6:** commit `feat(bar): a click whose command cannot start is said once` (docs in the same
  commit, or a `docs(...)` commit right after).

### End of pass

- [ ] `nix develop -c cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace -q`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items`.
- [ ] `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored`
  (the start path changed); afterwards `pgrep -u "$USER" -f 'target/.*alpheus'` shows nothing of ours.
- [ ] Memory: one `startup_*` total-PSS test of `--test memory` in release, back to back with the base,
  to show the delta is noise (the feature holds two empty fields).
