use std::{
    collections::VecDeque,
    fs::{File, OpenOptions},
    io::{self, ErrorKind, Write},
    time::{Duration, Instant},
};

use crc::{Crc, CRC_32_JAMCRC, CRC_8_MAXIM_DOW};
use tokio::sync::mpsc::Sender;

use crate::message::{ITCMessageType, Message, MessageData};

static DEVICE: &'static str = "/dev/ttymxc3";
static IPP_FIRST: u8 = 0xbc;

const CRC_8: Crc<u8> = Crc::<u8>::new(&CRC_8_MAXIM_DOW);
const CRC_32: Crc<u32> = Crc::<u32>::new(&CRC_32_JAMCRC);

#[derive(Debug)]
enum CardReadState {
    Initial,
    Detected,
    ApplicationFound,
    ApplicationSelected,
    FilesFound,
    Rejected,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum MessageType {
    Reset = 0x10,
    ResetReply = 0x11,
    Startup = 0x0f,
    Log = 0xed,
    EMVStatus = 0xd1,
    Heartbeat = 0x07,
    Buzzer = 0x22,
    ProxCardFunction = 0xe4,
    ProxCardFunctionReply = 0xe5,
    LEDs = 0x20,
    Version = 0x02,
    VersionReply = 0x03,
    DesfireRead = 0xb9,
    DesfireCardRemoved = 0xbb,
    DesfireCommand = 0xbc,
    DesfireCommandReply = 0xbd,
    Unknown = 0x00,
}

impl From<u8> for MessageType {
    fn from(msg_type: u8) -> Self {
        match msg_type {
            0x0f => MessageType::Startup,
            0x11 => MessageType::ResetReply,
            0xed => MessageType::Log,
            0xd1 => MessageType::EMVStatus,
            0x07 => MessageType::Heartbeat,
            0xe5 => MessageType::ProxCardFunctionReply,
            0x03 => MessageType::VersionReply,
            0xb9 => MessageType::DesfireRead,
            0xbb => MessageType::DesfireCardRemoved,
            0xbd => MessageType::DesfireCommandReply,
            _ => {
                eprintln!(
                    "Message Type not expected to be received, received {}",
                    msg_type
                );
                MessageType::Unknown
            }
        }
    }
}
pub struct Cvend {
    port: Box<dyn serialport::SerialPort>,
    seq: u8,
    last_heartbeat: Option<Instant>,
    leds: Leds,
    buf: Vec<u8>,
    log_file: File,
    tx: Sender<Message>,
}

struct Packet {
    seq: Option<u8>,
    reply_to: Option<u8>,
    msg_type: MessageType,
    data: Vec<u8>,
}

#[derive(Debug)]
pub struct Card {
    state: CardReadState,
    aids: Vec<[u8; 3]>,
    fids: VecDeque<u8>,
    pub files: Vec<NFCFile>,
    active_file: u8,
    tx: Sender<Message>,
}

#[derive(Debug)]
pub struct NFCFile {
    pub id: u8,
    pub data: Vec<u8>,
}
impl Card {
    fn new(tx: &Sender<Message>) -> Self {
        Self {
            state: CardReadState::Initial,
            aids: vec![],
            fids: VecDeque::new(),
            files: vec![],
            active_file: 0,
            tx: tx.clone(),
        }
    }

    async fn detected(&mut self) {
        self.state = CardReadState::Detected;
        self.tx
            .send(Message {
                msg_type: ITCMessageType::CardDetected,
                data: MessageData::None,
            })
            .await
            .expect("failed to send over ITC");
    }

    async fn reject(&mut self, msg: &str) {
        self.state = CardReadState::Rejected;
        self.tx
            .send(Message {
                msg_type: ITCMessageType::Error,
                data: MessageData::Text(String::from(msg)),
            })
            .await
            .expect("failed to send over ITC");
        // Send message to UI
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Leds {
    row1_green: bool, // 0x01
    row2_green: bool, // 0x02
    row3_green: bool, // 0x04
    row4_green: bool, // 0x08
    row3_amber: bool, // 0x10 (same physical LED as row3_green)
    row4_red: bool,   // 0x20 (same physical LED as row4_green)
    nfc_right: bool,  // 0x40
    nfc_left: bool,   // 0x80
}

impl Leds {
    pub const ALL_OFF: Leds = Leds {
        row1_green: false,
        row2_green: false,
        row3_green: false,
        row4_green: false,
        row3_amber: false,
        row4_red: false,
        nfc_right: false,
        nfc_left: false,
    };

    /// Pack into u32 bitmap
    fn to_mask(self) -> u32 {
        [
            (self.row1_green, 0x01),
            (self.row2_green, 0x02),
            (self.row3_green, 0x04),
            (self.row4_green, 0x08),
            (self.row3_amber, 0x10),
            (self.row4_red, 0x20),
            (self.nfc_right, 0x40),
            (self.nfc_left, 0x80),
        ]
        .into_iter()
        .filter(|&(on, _)| on)
        .fold(0, |mask, (_, bit)| mask | bit)
    }
}

impl Cvend {
    pub fn new(tx: Sender<Message>) -> std::io::Result<Self> {
        let port = serialport::new(DEVICE, 115_200)
            .timeout(Duration::from_millis(100))
            .open()?;
        let log_file = OpenOptions::new()
            .append(true)
            .create(true)
            .open("/tmp/cvend.log")?;
        Ok(Self {
            port,
            seq: 0,
            last_heartbeat: None,
            leds: Leds::ALL_OFF,
            buf: vec![],
            log_file: log_file,
            tx,
        })
    }

    fn send_reset(&mut self) -> io::Result<bool> {
        self.send(Packet {
            seq: None,
            reply_to: None,
            msg_type: MessageType::Reset,
            data: vec![0x02],
        })?;
        let resp = self
            .wait_for_packet(Duration::from_secs(2))
            .expect("Not received Reset response");
        if resp.msg_type != MessageType::ResetReply {
            eprintln!("Expected ResetReply, got {:?}", resp.msg_type);
        }
        let resp = self
            .wait_for_packet(Duration::from_secs(90))
            .expect("Not received Startup response");
        if resp.msg_type != MessageType::Startup {
            eprintln!("Expected Startup, got {:?}", resp.msg_type);
            return Ok(false);
        } else {
            return Ok(true);
        }
    }

    fn send_config(&mut self) -> io::Result<bool> {
        self.send(Packet {
            seq: None,
            reply_to: None,
            msg_type: MessageType::ProxCardFunction,
            data: vec![0x00, 0x07, 0x01, 0x01],
        })?;

        let resp = self
            .wait_for_packet(Duration::from_secs(2))
            .expect("Not received ProxCardFunctionReply response");
        if resp.msg_type != MessageType::ProxCardFunctionReply {
            eprintln!("Expected ProxCardFunctionReply, got {:?}", resp.msg_type);
            return Ok(false);
        } else {
            self.leds.nfc_left = true;
            self.leds.nfc_right = true;

            self.update_leds()?;
            return Ok(true);
        }
    }

    pub fn update_leds(&mut self) -> io::Result<()> {
        self.send(Packet {
            seq: None,
            reply_to: None,
            msg_type: MessageType::LEDs,
            data: self.leds.to_mask().to_be_bytes().to_vec(),
        })
    }

    fn send(&mut self, pkt: Packet) -> io::Result<()> {
        self.seq = if self.seq == 255 { 1 } else { self.seq + 1 };

        let len = u16::try_from(pkt.data.len()).expect("payload too large for u16");
        let mut out = vec![
            IPP_FIRST,
            self.seq,
            pkt.reply_to.unwrap_or_else(|| 0),
            pkt.msg_type as u8,
        ];
        out.extend_from_slice(&len.to_be_bytes());
        out.push(CRC_8.checksum(&out));
        out.extend_from_slice(&pkt.data);
        if pkt.msg_type as u8 >= 0x80 {
            out.extend_from_slice(&CRC_32.checksum(&pkt.data).to_le_bytes());
        }

        write!(self.log_file, "S: {:?}\n", out)?;
        self.port.write_all(&out)?;
        self.port.flush()
    }

    pub async fn recv(&mut self) -> io::Result<()> {
        self.send_reset()?;
        self.send(Packet {
            seq: None,
            reply_to: None,
            msg_type: MessageType::Buzzer,
            data: vec![0x06, 0x00, 0x06, 0x00],
        })?;
        self.send_config()?;

        let mut card = Card::new(&self.tx);

        loop {
            let trigger_heartbeat = match self.last_heartbeat {
                Some(last) => last.elapsed() > Duration::from_secs(1),
                None => true,
            };
            if trigger_heartbeat {
                self.send(Packet {
                    seq: None,
                    reply_to: None,
                    msg_type: MessageType::Version,
                    data: vec![],
                })?;
                self.last_heartbeat = Some(Instant::now());
            }
            let pkt = self.wait_for_packet(Duration::from_millis(100));
            if pkt.is_some() {
                let pkt = pkt.unwrap();
                match pkt.msg_type {
                    MessageType::DesfireRead => {
                        println!("DesfireRead: {:?}", pkt.data);
                        card.detected().await;
                        self.send(Packet {
                            seq: None,
                            reply_to: None,
                            msg_type: MessageType::DesfireCommand,
                            data: vec![0x6A],
                        })?;
                        // We should send a message to UI
                    }
                    MessageType::DesfireCardRemoved => {
                        card.reject("Card removed from reader").await;
                        // We should send a message to UI
                    }
                    MessageType::DesfireCommandReply => {
                        let (status, body) = match pkt.data.as_slice() {
                            [_, status, body @ ..] => (*status, body),
                            _ => {
                                card.reject("card replied with short data").await;
                                eprintln!("short DESFire reply");
                                continue;
                            }
                        };
                        match card.state {
                            CardReadState::Detected => {
                                match status {
                                    0x00 | 0xaf => {
                                        card.aids.extend(
                                            body.chunks_exact(3).map(|c| [c[0], c[1], c[2]]),
                                        );
                                        if status == 0x00 {
                                            // Send next state
                                            println!("AIDs: {:?}", card.aids);
                                            match card
                                                .aids
                                                .iter()
                                                .find(|aid| **aid == [160 as u8, 2 as u8, 22 as u8])
                                            {
                                                Some(aid) => {
                                                    println!("ITSO AID Found");
                                                    card.state = CardReadState::ApplicationFound;
                                                    self.send(Packet {
                                                        seq: None,
                                                        reply_to: None,
                                                        msg_type: MessageType::DesfireCommand,
                                                        data: vec![0x5a, aid[0], aid[1], aid[2]],
                                                    })?;
                                                }
                                                None => {
                                                    card.reject("ITSO Application not found").await;
                                                    eprintln!("ITSO AID not found");
                                                    continue;
                                                }
                                            }
                                        } else {
                                            self.send(Packet {
                                                seq: None,
                                                reply_to: None,
                                                msg_type: MessageType::DesfireCommand,
                                                data: vec![0xaf],
                                            })?;
                                        }
                                    }
                                    _ => {
                                        card.reject("Error listing applications").await;
                                        eprintln!("Error listing applications {:02x?}", status);
                                        continue;
                                    }
                                }
                                //println!("DesireCommandReply {:02?}", pkt.data);
                            }
                            CardReadState::ApplicationFound => match status {
                                0x00 => {
                                    card.state = CardReadState::ApplicationSelected;
                                    println!("Application Selected!");
                                    self.send(Packet {
                                        seq: None,
                                        reply_to: None,
                                        msg_type: MessageType::DesfireCommand,
                                        data: vec![0x6f],
                                    })?;
                                }
                                _ => {
                                    card.reject("Error selecting ITSO application").await;
                                    eprintln!("Error selecting application {:02x?}", status);
                                    continue;
                                }
                            },
                            CardReadState::ApplicationSelected => match status {
                                0x00 => {
                                    println!("Files: {:?}", body);
                                    card.fids = body.to_vec().into();
                                    card.state = CardReadState::FilesFound;

                                    let fid = card.fids.pop_front();
                                    match fid {
                                        Some(id) => {
                                            println!("Reading file: {}", id);
                                            card.active_file = id;
                                            self.send(Packet {
                                                seq: None,
                                                reply_to: None,
                                                msg_type: MessageType::DesfireCommand,
                                                data: vec![
                                                    0xbd, id, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                                                ],
                                            })?;
                                        }
                                        None => {
                                            card.reject("Failed to read the files").await;
                                            eprintln!("Failed to pop FID");
                                            continue;
                                        }
                                    }
                                }
                                _ => {
                                    card.reject("Failed to read the files").await;
                                    eprintln!("Failed to list FIDs {:02x?}", status);
                                    continue;
                                }
                            },
                            CardReadState::FilesFound => match status {
                                0x00 | 0xaf => {
                                    if let Some(file) = card
                                        .files
                                        .iter_mut()
                                        .find(|file| file.id == card.active_file)
                                    {
                                        file.data.extend_from_slice(body);
                                    } else {
                                        card.files.push(NFCFile {
                                            id: card.active_file,
                                            data: body.to_vec(),
                                        });
                                    }

                                    if status == 0xaf {
                                        self.send(Packet {
                                            seq: None,
                                            reply_to: None,
                                            msg_type: MessageType::DesfireCommand,
                                            data: vec![0xaf],
                                        })?;
                                    } else {
                                        let fid = card.fids.pop_front();
                                        match fid {
                                            Some(id) => {
                                                println!("Reading file: {}", id);
                                                card.active_file = id;
                                                self.send(Packet {
                                                    seq: None,
                                                    reply_to: None,
                                                    msg_type: MessageType::DesfireCommand,
                                                    data: vec![
                                                        0xbd, id, 0x00, 0x00, 0x00, 0x00, 0x00,
                                                        0x00,
                                                    ],
                                                })?;
                                            }
                                            None => {
                                                let completed_card = std::mem::replace(
                                                    &mut card,
                                                    Card::new(&self.tx),
                                                );
                                                self.tx
                                                    .send(Message {
                                                        msg_type: ITCMessageType::CardResult,
                                                        data: MessageData::Card(completed_card),
                                                    })
                                                    .await
                                                    .expect("Failed to send over ITC");
                                                continue;
                                            }
                                        }
                                    }
                                }
                                _ => {
                                    card.reject("Failed to read file data").await;
                                    eprintln!("Error reading file {:02x?}", status);
                                    continue;
                                }
                            },
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn wait_for_packet(&mut self, timeout: Duration) -> Option<Packet> {
        loop {
            let pkt = self.next_packet(timeout)?;
            match pkt.msg_type {
                MessageType::Log => {
                    let level = pkt.data.first().copied().unwrap_or(0);
                    let text = String::from_utf8_lossy(pkt.data.get(1..).unwrap_or(&[]));
                    println!("[reader log L{level}] {}", text.trim_end_matches('\0'));
                }
                // Ignore these messages without returning them
                MessageType::EMVStatus => {}
                MessageType::Heartbeat => {}

                _ => {
                    return Some(pkt);
                }
            }
        }
    }
    fn next_packet(&mut self, timeout: Duration) -> Option<Packet> {
        if let Some(pkt) = self.parse_packet() {
            return Some(pkt);
        }
        let deadline = Instant::now() + timeout; // tune to your protocol
        let mut tmp = [0u8; 1048];
        while Instant::now() < deadline {
            match self.port.read(&mut tmp) {
                Ok(0) => {}
                Ok(n) => {
                    self.buf.extend_from_slice(&tmp[..n]);
                    if let Some(pkt) = self.parse_packet() {
                        return Some(pkt);
                    }
                }
                Err(e) if e.kind() == ErrorKind::TimedOut => {}
                Err(e) => {
                    eprintln!("serial read error: {e}");
                    return None;
                }
            }
        }
        return None;
    }

    fn parse_packet(&mut self) -> Option<Packet> {
        loop {
            // Resync on the 0xBC start byte.
            match self.buf.iter().position(|&b| b == 0xBC) {
                Some(n) => {
                    self.buf.drain(..n);
                }
                None => {
                    self.buf.clear();
                    return None;
                }
            }
            // Header: need 7 bytes, and slice patterns keep indexing panic-free.
            let &[_, seq, reply_to, msg_type, len_hi, len_lo, hdr_crc, ..] = self.buf.as_slice()
            else {
                return None; // wait for more data
            };
            if CRC_8.checksum(&self.buf[..6]) != hdr_crc {
                self.buf.drain(..1); // false start byte: slip one and retry
                return None;
            }
            let len = usize::from(u16::from_be_bytes([len_hi, len_lo]));
            let crc_len = if msg_type >= 0x80 { 4 } else { 0 };
            let total = 7 + len + crc_len;
            if self.buf.len() < total {
                return None; // wait for the rest
            }
            let data = self.buf[7..7 + len].to_vec();
            if crc_len == 4 && self.buf[7 + len..total] != CRC_32.checksum(&data).to_le_bytes() {
                eprintln!("!! msgCRC mismatch (type 0x{msg_type:02x})");
            }
            write!(self.log_file, "R: {:?}\n", &self.buf[..total]).ok();
            self.buf.drain(..total);
            return Some(Packet {
                seq: Some(seq),
                reply_to: Some(reply_to),
                msg_type: msg_type.into(),
                data,
            });
        }
    }
}
