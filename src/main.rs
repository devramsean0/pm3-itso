mod app;
#[cfg(feature = "fb")]
mod fb;
mod ui;
mod utils;
mod views;

use std::error::Error;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use ratatui::backend::Backend;
use ratatui::Terminal;

use app::App;

#[cfg(feature = "fb")]
#[derive(clap::Parser, Debug)]
#[clap(author = "Sean Outram", version, about)]
struct Args {
    /// Path to the framebuffer device to render to.
    #[arg(long, default_value = "/dev/fb0")]
    framebuffer: String,
}

/// Enables terminal raw mode for the duration of the program, and restores it on drop
/// (including on panic), so a crash never leaves the user's shell in a broken state.
struct RawModeGuard;

impl RawModeGuard {
    fn new() -> std::io::Result<Self> {
        crossterm::terminal::enable_raw_mode()?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let _raw_mode = RawModeGuard::new()?;

    #[cfg(feature = "fb")]
    {
        use clap::Parser;
        let args = Args::parse();
        run_framebuffer(&args.framebuffer)
    }

    #[cfg(not(feature = "fb"))]
    {
        run_terminal()
    }
}

/// Development backend: renders straight to the current terminal via crossterm.
#[cfg(not(feature = "fb"))]
fn run_terminal() -> Result<(), Box<dyn Error>> {
    use crossterm::execute;
    use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
    use ratatui::backend::CrosstermBackend;
    use std::io::stdout;

    execute!(stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    terminal.clear()?;

    let result = run_app(&mut terminal);

    execute!(stdout(), LeaveAlternateScreen)?;
    result
}

/// Production backend: renders onto a Linux framebuffer device via mousefood.
#[cfg(feature = "fb")]
fn run_framebuffer(device: &str) -> Result<(), Box<dyn Error>> {
    use fb::FbDisplay;
    use mousefood::{fonts, prelude::*};

    let mut display = FbDisplay::open(device)?;
    let config: EmbeddedBackendConfig<FbDisplay, Rgb888> = EmbeddedBackendConfig {
        flush_callback: Box::new(|display: &mut FbDisplay| display.present()),
        font_regular: fonts::mono_10x20_atlas(),
        ..Default::default()
    };
    let backend = EmbeddedBackend::new(&mut display, config);
    let mut terminal = Terminal::new(backend)?;

    run_app(&mut terminal)
}

/// The event loop shared by both backends: draw the current screen, then handle the next
/// key press. Ratatui's `Frame` is backend-agnostic, so `ui::draw` doesn't need to know
/// whether it's painting a real terminal or a framebuffer.
fn run_app<B: Backend>(terminal: &mut Terminal<B>) -> Result<(), Box<dyn Error>>
where
    B::Error: 'static,
{
    let mut app = App::new();

    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, &mut app))?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    app.on_key(key);
                }
            }
        }
    }

    Ok(())
}
