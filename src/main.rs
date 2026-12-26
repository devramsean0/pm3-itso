mod app;
mod cvend;
#[cfg(feature = "fb")]
mod fb;
mod itso;
mod message;
mod ui;
mod utils;
mod views;

use std::error::Error;
use std::ops::Deref;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use mousefood::{fonts, prelude::*};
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

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    RawModeGuard::new()?;

    let (cvend_tx, mut cvend_rx) = tokio::sync::mpsc::channel::<message::Message>(16);
    let cvend_task = tokio::spawn(async move {
        let mut cvend = match cvend::Cvend::new(cvend_tx) {
            Ok(cvend) => cvend,
            Err(_) => return,
        };

        loop {
            if cvend.recv().await.is_err() {
                return;
            }
        }
    });

    #[cfg(feature = "fb")]
    let app_result = {
        use clap::Parser;
        let args = Args::parse();
        run_framebuffer(&args.framebuffer, &mut cvend_rx)
    };

    #[cfg(all(feature = "emu", not(feature = "fb")))]
    let app_result = run_embedded(&mut cvend_rx);

    #[cfg(not(any(feature = "fb", feature = "emu")))]
    compile_error!("You need either fb or emu feature built in");

    drop(cvend_rx);
    cvend_task.abort();
    app_result?;

    Ok(())
}

/// Development Backend: renders using embedded_graphics_simulator
#[cfg(feature = "emu")]
fn run_embedded(
    cvend_rx: &mut tokio::sync::mpsc::Receiver<message::Message>,
) -> Result<(), Box<dyn Error>> {
    use embedded_graphics_simulator::{OutputSettings, SimulatorDisplay, SimulatorEvent, Window};
    use mousefood::embedded_graphics::geometry;
    let mut simulator_window = Window::new(
        "mousefood simulator",
        &OutputSettings {
            scale: 4,
            ..Default::default()
        },
    );
    simulator_window.set_max_fps(30);

    let cell = fonts::mono_6x10_atlas().character_size;
    // Define properties of the display which will be shown in the simulator window
    let mut display =
        SimulatorDisplay::<Bgr565>::new(geometry::Size::new(80 * cell.width, 24 * cell.height));

    let backend_config = EmbeddedBackendConfig {
        // Define how to display newly rendered widgets to the simulator window
        flush_callback: Box::new(move |display| {
            simulator_window.update(display);
            if simulator_window.events().any(|e| e == SimulatorEvent::Quit) {
                panic!("simulator window closed");
            }
        }),
        font_regular: fonts::mono_6x10_atlas(),
        ..Default::default()
    };
    let backend: EmbeddedBackend<SimulatorDisplay<_>, _> =
        EmbeddedBackend::new(&mut display, backend_config);

    // Start ratatui with our simulator backend
    let mut terminal = Terminal::new(backend)?;
    run_app(&mut terminal, cvend_rx)
}

/// Production backend: renders onto a Linux framebuffer device via mousefood.
#[cfg(feature = "fb")]
fn run_framebuffer(
    device: &str,
    cvend_rx: &mut tokio::sync::mpsc::Receiver<message::Message>,
) -> Result<(), Box<dyn Error>> {
    use fb::FbDisplay;

    let mut display = FbDisplay::open(device)?;
    let config: EmbeddedBackendConfig<FbDisplay, Rgb888> = EmbeddedBackendConfig {
        flush_callback: Box::new(|display: &mut FbDisplay| display.present()),
        font_regular: fonts::mono_10x20_atlas(),
        ..Default::default()
    };
    let backend = EmbeddedBackend::new(&mut display, config);
    let mut terminal = Terminal::new(backend)?;

    run_app(&mut terminal, cvend_rx)
}

/// The event loop shared by both backends: draw the current screen, service the card reader,
/// then handle the next key press. Ratatui's `Frame` is backend-agnostic, so `ui::draw` doesn't
/// need to know whether it's painting a real terminal or a framebuffer.
fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    cvend_rx: &mut tokio::sync::mpsc::Receiver<message::Message>,
) -> Result<(), Box<dyn Error>>
where
    B::Error: 'static,
{
    let mut app = App::new();
    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, &mut app))?;

        while let Ok(message) = cvend_rx.try_recv() {
            println!("ITC: {:?}, {:?}", message.msg_type, message.data);
            match message.msg_type {
                message::ITCMessageType::CardResult => {
                    if let message::MessageData::Card(card) = message.data {
                        let decoded_card = itso::decode_card(&card.files);
                        if decoded_card.is_some() {
                            app.card_data = decoded_card;
                            app.set_screen(app::Screen::Output);
                        } else {
                            app.err_msg = Some(String::from("Error parsing ITSO data from card"));
                            app.set_screen(app::Screen::Error);
                        }
                    }
                }
                message::ITCMessageType::Error => {
                    if let message::MessageData::Text(string) = message.data {
                        app.err_msg = Some(string);
                        app.set_screen(app::Screen::Error);
                    }
                }
                _ => {}
            }
        }

        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    app.on_key(key);
                }
            }
        }
    }

    Ok(())
}
