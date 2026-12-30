//! The terminal front: ratatui's drawing and crossterm's input in the control center's own window.
//! It also opens the external tools and the system units there.
//!
//! Never: draw or decide anything itself; `turn` and `App` do.
//!
//! See: docs/features/control-center.md.

use super::{control, launcher, process_env};
use crate::app::center::App;
use crate::app::center::run::front::Front;
use crate::run::tools::crossterm_screen::CrosstermScreen;
use crate::run::tools::hand_over;
use crate::ui;
use alpheus_common::exec::argv::Argv;
use ratatui::Terminal;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::crossterm::event::{self, Event};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{EnterAlternateScreen, enable_raw_mode};
use std::error::Error;
use std::io::{self, BufWriter, Stdout, Write};
use std::time::{Duration, Instant};

/// The room of the output buffer: a whole frame goes out in one write.
const OUTPUT: usize = 64 * 1024;

/// The terminal the control center draws on: stdout behind one buffer, flushed once per frame.
pub(super) type BufferedTerminal = Terminal<CrosstermBackend<BufWriter<Stdout>>>;

/// The terminal: ratatui's, crossterm's input, and the external tools in its own window.
pub(super) struct TerminalFront<'a, B: Backend = CrosstermBackend<BufWriter<Stdout>>> {
    /// Generic over the backend for the tests only: the program's is `BufferedTerminal`.
    pub(super) terminal: &'a mut Terminal<B>,
    pub(super) hits: ui::hit_map::HitMap,
    /// The daemon's control socket and busy lock, for a managed window.
    pub(super) control: Option<control::Control>,
}

impl<B: Backend> Front for TerminalFront<'_, B>
where
    B::Error: Error + Send + Sync + 'static,
{
    fn draw(&mut self, app: &App) -> io::Result<()> {
        self.terminal.draw(|f| self.hits = ui::render::render(f, app)).map_err(io::Error::other)?;
        Ok(())
    }

    fn tools(&mut self, app: &mut App) -> io::Result<bool> {
        if let Some(ext) = app.take_external() {
            let argv = app.external_argv(ext);
            // The `while_busy` wrapping and the launcher passed here (`launcher`, not a bare
            // `ProcessLauncher::new(None)`) are not covered by a test: they need this real front.
            let r =
                control::while_busy(self.control.as_ref(), || hand_over::open(&mut CrosstermScreen, &mut launcher(&process_env()), argv));
            self.terminal.clear().map_err(io::Error::other)?;
            app.external_done(ext, r, Instant::now());
            return Ok(true);
        }
        if let Some(job) = app.take_system_unit() {
            // In the TUI's own window, never through the executor: systemd asks for the password
            // on the terminal it is given.
            let argv = App::system_unit_argv(&job);
            let intro = App::system_unit_intro(&job);
            // Same: the `while_busy` wrapping and the launcher passed here are not covered by a test.
            let r = checked(argv).and_then(|argv| {
                control::while_busy(self.control.as_ref(), || {
                    hand_over::open_noticed(&mut CrosstermScreen, &mut launcher(&process_env()), &argv, &intro)
                })
            });
            self.terminal.clear().map_err(io::Error::other)?;
            app.system_unit_done(&job, r, Instant::now());
            return Ok(true);
        }
        if let Some(f) = app.take_foreground() {
            // Same: the `while_busy` wrapping and the launcher passed here are not covered by a test.
            let r = checked(f.argv.clone()).and_then(|argv| {
                control::while_busy(self.control.as_ref(), || match &f.intro {
                    Some(intro) => hand_over::open_noticed(&mut CrosstermScreen, &mut launcher(&process_env()), &argv, intro),
                    None => hand_over::open(&mut CrosstermScreen, &mut launcher(&process_env()), &argv),
                })
            });
            self.terminal.clear().map_err(io::Error::other)?;
            app.foreground_done(&f, r, Instant::now());
            return Ok(true);
        }
        Ok(false)
    }

    fn wait(&mut self, app: &mut App, limit: Duration) -> io::Result<bool> {
        let came = event::poll(limit)?;
        if came {
            let now = Instant::now();
            match event::read()? {
                Event::Key(k) => app.on_key(k, now),
                Event::Mouse(m) => app.on_mouse(m, &self.hits, now),
                Event::FocusGained => app.on_focus(true),
                Event::FocusLost => app.on_focus(false),
                _ => {} // resize: redrawn on the next turn
            }
        }
        if let Some(c) = &self.control {
            c.serve(app, Instant::now());
        }
        Ok(came)
    }
}

/// The backend that writes to `out` through the buffer; `Terminal::draw` flushes it.
fn backend<W: Write>(out: W) -> CrosstermBackend<BufWriter<W>> {
    CrosstermBackend::new(BufWriter::with_capacity(OUTPUT, out))
}

/// `ratatui::init` with the buffered backend: a panic restores the terminal before it is
/// reported, then raw mode and the alternate screen. `ratatui::restore` undoes it.
pub(super) fn init() -> io::Result<BufferedTerminal> {
    init_with(ratatui::restore, || {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;
        Terminal::new(backend(io::stdout()))
    })
}

/// `enter`s the terminal with the panic hook already in place: from here on a panic runs
/// `restore` first, then the hook that was there.
fn init_with<T>(restore: impl Fn() + Send + Sync + 'static, enter: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        hook(info);
    }));
    enter()
}

/// A line put together at run time (a unit's name, an editor's path), checked before it takes the
/// window.
fn checked(words: Vec<String>) -> Result<Argv, String> {
    Argv::new(words).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;
    use ratatui::widgets::Paragraph;
    use ratatui::{TerminalOptions, Viewport};
    use std::sync::{Arc, Mutex};
    use std::thread;

    /// What reached the terminal: one entry per write.
    #[derive(Clone, Default)]
    struct Writes(Arc<Mutex<Vec<Vec<u8>>>>);

    impl Write for Writes {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().push(bytes.to_vec());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_frame_goes_out_in_one_write() {
        let out = Writes::default();
        let viewport = Viewport::Fixed(Rect::new(0, 0, 80, 24));
        let mut terminal = Terminal::with_options(backend(out.clone()), TerminalOptions { viewport }).unwrap();
        let text = "a line of the frame\n".repeat(24);
        terminal.draw(|f| f.render_widget(Paragraph::new(text), f.area())).unwrap();
        let writes = out.0.lock().unwrap();
        assert_eq!(writes.len(), 1, "one frame, one write");
        assert!(writes[0].len() > 256, "the whole frame: {} bytes", writes[0].len());
    }

    /// The hook is the process's: what another test's thread panics with in between is left out.
    #[test]
    fn a_panic_while_entering_restores_the_terminal_before_it_is_reported() {
        let steps = Arc::new(Mutex::new(Vec::new()));
        let me = thread::current().id();
        let note = |step: &'static str| {
            let steps = steps.clone();
            move || {
                if thread::current().id() == me {
                    steps.lock().unwrap().push(step);
                }
            }
        };
        let original = std::panic::take_hook();
        let report = note("report");
        std::panic::set_hook(Box::new(move |_| report()));
        let caught = std::panic::catch_unwind(|| init_with::<()>(note("restore"), || panic!("a panic of the test")));
        std::panic::set_hook(original);
        assert!(caught.is_err());
        assert_eq!(*steps.lock().unwrap(), ["restore", "report"]);
    }
}
