mod app;
mod cvend;
#[cfg(feature = "fb")]
mod fb;
mod ui;
mod utils;
mod views;
mod tap {
    //! Keeps the cVEND reader scanning and turns card taps into UIDs.
    //!
    //! Mirrors the known-good Python (`tap_demo.py` + `pm3.py`):
    //!   * keepalive: `Status` (0x04) about once a second
    //!   * NO init or arming (ProxCardFunction etc. stop the reader's autonomous scan)
    //!   * a tap arrives as a 0xBE `UnhandledCard` frame (0xD5 'entered' if the reader was initialised)
    //!   * a reader that has gone silent is woken with `Restart` (0x10, subcode 0x02), then we wait
    //!     for its 0x0F `Startup` frame; that puts it back in its fresh post-boot scanning state.
    //!     A bare 0x10 wedges the reader, so the subcode is always sent.

    use std::error::Error;
    use std::time::{Duration, Instant};

    use crate::cvend::{self, MsgType};

    const KEEPALIVE: Duration = Duration::from_secs(1);
    const SILENCE: Duration = Duration::from_secs(8);
    const MAX_AUTO_RESTARTS: u32 = 2;
    const DEBOUNCE: Duration = Duration::from_secs(2);
    const MSG_UNHANDLED_CARD: u8 = 0xBE;
    const MSG_CARD_EVENT: u8 = 0xD5;

    /// NFC logo LEDs + status row 1 (same bitmap main.rs always used; pm3.py's `nfc` is 0xC0).
    const LEDS_READY: u32 = 0xC1;

    /// A card tap, ready to show.
    pub struct Tap {
        pub uid: String,
        pub count: u32,
    }

    pub struct Watcher {
        /// How long without any frame (not even a status reply) before the reader is treated as asleep.
        pub silence: Duration,
        last_status: Option<Instant>,
        last_rx: Instant,
        restarts: u32,
        last_uid: Option<(String, Instant)>,
        count: u32,
    }

    impl Watcher {
        pub fn new() -> Self {
            Self {
                silence: SILENCE,
                last_status: None,
                last_rx: Instant::now(),
                restarts: 0,
                last_uid: None,
                count: 0,
            }
        }

        /// Service the reader once; call this every UI tick. `wait` is how long to block for a frame.
        ///
        /// Sends the keepalive when due, reads one frame, and returns a `Tap` for a new card. If no
        /// frame of any kind has arrived for `silence`, restarts the reader (at most twice in a row).
        pub fn poll(
            &mut self,
            rd: &mut cvend::Reader,
            wait: Duration,
        ) -> Result<Option<Tap>, Box<dyn Error>> {
            if self.last_status.map_or(true, |t| t.elapsed() >= KEEPALIVE) {
                rd.send(MsgType::Status, &[])?; // steady keepalive keeps scanning alive
                self.last_status = Some(Instant::now());
            }

            match rd.recv(wait)? {
                Some(p) => {
                    self.last_rx = Instant::now(); // any frame proves the reader is awake
                    self.restarts = 0;
                    let Some(uid) = card_uid(&p) else {
                        return Ok(None);
                    };
                    // debounce: the same card within 2 s is one tap
                    if let Some((last, at)) = &self.last_uid {
                        if *last == uid && at.elapsed() < DEBOUNCE {
                            return Ok(None);
                        }
                    }
                    self.count += 1;
                    self.last_uid = Some((uid.clone(), Instant::now()));
                    // tiny 35 ms chirp at 1800 Hz (quiet), same as tap_demo.py
                    rd.send(MsgType::Buzzer, &[0x07, 0x08, 0x00, 0x23])?;
                    Ok(Some(Tap {
                        uid,
                        count: self.count,
                    }))
                }
                None => {
                    if self.restarts < MAX_AUTO_RESTARTS && self.last_rx.elapsed() > self.silence {
                        self.restarts += 1;
                        eprintln!(
                            "no frames for {:.0}s: reader looks asleep (auto-restart {}/{})",
                            self.silence.as_secs_f32(),
                            self.restarts,
                            MAX_AUTO_RESTARTS
                        );
                        restart_reader(rd)?;
                        leds_on(rd)?; // a restart clears the LEDs
                        self.last_rx = Instant::now();
                        self.last_status = None; // keepalive straight away
                    }
                    Ok(None)
                }
            }
        }
    }

    /// Wake the reader exactly as `pm3.py cvend-restart` does: `Restart` (0x10) with subcode 0x02,
    /// then wait for the 0x0F `Startup` frame (~6 s). Returns whether Startup was seen.
    pub fn restart_reader(rd: &mut cvend::Reader) -> Result<bool, Box<dyn Error>> {
        eprintln!("restarting reader app (Restart 0x10, subcode 02) ...");
        rd.send(MsgType::Restart, &[0x02])?;
        let up = crate::wait_for(rd, Duration::from_secs(20), |p| {
            matches!(p.msg_type, MsgType::Startup)
        })?
        .is_some();
        if up {
            eprintln!("Startup seen: reader restarted, scanning fresh");
        } else {
            eprintln!("no Startup within 20s (rare; if it stays dead, power-cycle the unit)");
        }
        Ok(up)
    }

    /// Light the NFC LEDs. The u32 is sent four times, 100 ms apart, like `pm3.py leds`:
    /// one frame can drop and the reader ignores a short one.
    pub fn leds_on(rd: &mut cvend::Reader) -> Result<(), Box<dyn Error>> {
        for _ in 0..4 {
            rd.send(MsgType::LEDs, &LEDS_READY.to_be_bytes())?;
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    /// UID from a card frame, or None if the frame carries no tap. Gates on the frame type, never on
    /// "a 0x04 byte appeared": 0xD1/0xED frames carry 0x04 bytes too and would phantom-read.
    fn card_uid(p: &cvend::Packet) -> Option<String> {
        let d = &p.data;
        match p.msg_type as u8 {
            MSG_UNHANDLED_CARD => parse_card_be(d),
            // [0x00 entered][status][7-byte UID]; only after the reader was initialised
            MSG_CARD_EVENT if p.reply_to == 0 && d.first() == Some(&0) && d.len() >= 9 => {
                Some(colon_hex(&d[2..9]))
            }
            _ => None,
        }
    }

    /// Decode a 0xBE UnhandledCard payload: ATQA (LE u16) at 18..20 gives the UID length, and the
    /// UID sits immediately before it. Same fixed layout as `pm3.parse_card_be`.
    pub(crate) fn parse_card_be(d: &[u8]) -> Option<String> {
        if d.len() < 20 {
            return None;
        }
        let atqa = u16::from_le_bytes([d[18], d[19]]);
        let n = match (atqa >> 6) & 3 {
            0 => 4,
            1 => 7,
            2 => 10,
            _ => return None,
        };
        Some(colon_hex(&d[18 - n..18]))
    }

    fn colon_hex(b: &[u8]) -> String {
        b.iter()
            .map(|x| format!("{x:02X}"))
            .collect::<Vec<_>>()
            .join(":")
    }
}

use std::error::Error;
use std::io;
use std::time::{Duration, Instant};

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

    let mut rd = cvend::Reader::open()?;
    // 1. Is it alive? Any valid frame from the reader proves it (heartbeat is ~3s).
    eprint!("[1/4] checking reader is on");
    let mut alive = probe(&mut rd, 5)?;
    if !alive {
        // Asleep, or its scan stopped: wake it the way `pm3.py cvend-restart` does
        // (Restart 0x10, subcode 02, then wait for Startup 0x0F) before giving up.
        eprintln!(" no response, restarting the reader");
        alive = tap::restart_reader(&mut rd)?;
    }
    if !alive {
        eprintln!(" NO RESPONSE after ~15s and a restart");
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "reader silent: check power (pic32 valuewrite 0x07d9 1), that no other program \
             owns the port (fuser -v DEV), the device path, and that it has finished booting (~1 min)",
        ).into());
    }
    eprintln!(" alive");

    /*  // 2. Enable card types and wait for each ProxCardFunctionReply [0, func, 0, 0].
    // NOTE: leave this off for plain UID reads. Enabling card functions is nx's init handshake,
    // and it stops the reader's autonomous scan (taps then arrive as 0xD5/0xB1 events, not 0xBE).
    for &f in &[7] {
        rd.send(cvend::MsgType::ProxCardFunction, &[0x00, f, 0x01, 0x01])?;
        let ack = wait_for(&mut rd, Duration::from_secs(2), |p| p.msg_type == cvend::MsgType::ProxCardFunctionReply)?;
        match ack {
            Some(p) if p.data.first() == Some(&0) => eprintln!("[2/4] card function {f} enabled"),
            Some(p) => eprintln!("[2/4] card function {f}: unexpected reply {}", hex(&p.data)),
            None => eprintln!("[2/4] card function {f}: no ack (continuing)"),
        }
    } */

    // 4. Visible/audible "ready": NFC logo LEDs + status row 1, and a beep.
    tap::leds_on(&mut rd)?;
    rd.send(cvend::MsgType::Buzzer, &[0x06, 0x00, 0x01, 0x00])?;
    eprintln!("[4/4] READY: LEDs on + beep. Hold a card flat on the NFC logo (Ctrl-C to quit)");
    // From here the UI loop (run_app) owns the reader: it sends the keepalive Status about once
    // a second, reads the frames, and restarts the reader if it goes silent.

    #[cfg(feature = "fb")]
    {
        use clap::Parser;
        let args = Args::parse();
        run_framebuffer(&args.framebuffer, &mut rd)?;
    }

    #[cfg(all(feature = "emu", not(feature = "fb")))]
    {
        run_embedded(&mut rd)?;
    }

    #[cfg(not(any(feature = "fb", feature = "emu")))]
    compile_error!("You need either fb or emu feature built in");

    Ok(())
}

/// Development Backend: renders using embedded_graphics_simulator
#[cfg(feature = "emu")]
fn run_embedded(rd: &mut cvend::Reader) -> Result<(), Box<dyn Error>> {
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
    run_app(&mut terminal, rd)
}

/// Production backend: renders onto a Linux framebuffer device via mousefood.
#[cfg(feature = "fb")]
fn run_framebuffer(device: &str, rd: &mut cvend::Reader) -> Result<(), Box<dyn Error>> {
    use fb::FbDisplay;

    let mut display = FbDisplay::open(device)?;
    let config: EmbeddedBackendConfig<FbDisplay, Rgb888> = EmbeddedBackendConfig {
        flush_callback: Box::new(|display: &mut FbDisplay| display.present()),
        font_regular: fonts::mono_10x20_atlas(),
        ..Default::default()
    };
    let backend = EmbeddedBackend::new(&mut display, config);
    let mut terminal = Terminal::new(backend)?;

    run_app(&mut terminal, rd)
}

/// The event loop shared by both backends: draw the current screen, service the card reader,
/// then handle the next key press. Ratatui's `Frame` is backend-agnostic, so `ui::draw` doesn't
/// need to know whether it's painting a real terminal or a framebuffer.
fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    rd: &mut cvend::Reader,
) -> Result<(), Box<dyn Error>>
where
    B::Error: 'static,
{
    let mut app = App::new();
    let mut watcher = tap::Watcher::new();

    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, &mut app))?;

        // Keepalive + read one frame (waits up to 50 ms, so this also paces the loop).
        if let Some(t) = watcher.poll(rd, Duration::from_millis(50))? {
            eprintln!("tap #{}: {}", t.count, t.uid);
            // TODO: hand the UID to the UI, e.g. app.on_card(&t.uid) (app.rs wasn't shared).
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

/// Poke the reader up to `tries` times (3 s each); true as soon as any valid frame comes back.
fn probe(rd: &mut cvend::Reader, tries: u32) -> Result<bool, Box<dyn Error>> {
    for _ in 0..tries {
        rd.send(cvend::MsgType::Status, &[])?; // Status
        rd.send(cvend::MsgType::Heartbeat, &[])?; // Version
        eprint!(".");
        if let Some(p) = wait_for(rd, Duration::from_secs(3), |p| {
            matches!(
                p.msg_type,
                cvend::MsgType::VersionReply
                    | cvend::MsgType::StatusReply
                    | cvend::MsgType::Heartbeat
                    | cvend::MsgType::Startup
            )
        })? {
            show(&p);
            return Ok(true);
        }
    }
    Ok(false)
}

fn wait_for(
    rd: &mut cvend::Reader,
    dur: Duration,
    pred: impl Fn(&cvend::Packet) -> bool,
) -> io::Result<Option<cvend::Packet>> {
    let end = Instant::now() + dur;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        match rd.recv(left)? {
            Some(p) if pred(&p) => return Ok(Some(p)),
            Some(p) => show(&p),
            None => return Ok(None),
        }
    }
}

fn show(p: &cvend::Packet) {
    let extra = match (p.msg_type, p.data.split_first()) {
        // Log: level byte + null-terminated text
        (cvend::MsgType::Log, Some((_, text))) => {
            let text = text.split(|&b| b == 0).next().unwrap_or(&[]);
            format!(" {}", String::from_utf8_lossy(text).trim())
        }
        _ => String::new(),
    };
    println!(
        "seq={:3} reply={:3} type=0x{:02x} {:22} {}",
        p.seq,
        p.reply_to,
        p.msg_type as u8,
        hex(&p.data),
        extra
    );
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
