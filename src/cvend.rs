use std::{
    io,
    time::{Duration, Instant},
};

use crc::{Crc, CRC_32_JAMCRC, CRC_8_MAXIM_DOW};
use serialport::SerialPort;

const CRC8: Crc<u8> = Crc::<u8>::new(&CRC_8_MAXIM_DOW);
const CRC32: Crc<u32> = Crc::<u32>::new(&CRC_32_JAMCRC);

static DEVICE: &'static str = "/dev/ttymxc3";

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum MsgType {
    VersionReply = 0x03,
    StatusReply = 0x05,
    Heartbeat = 0x07,
    Startup = 0x0f,
    ResetReply = 0x11,
    DesfireRead = 0xb9,
    DesfireCardRemoved = 0xbb,
    DesfireCommandReply = 0xbd,
    DesfireCommand = 0xbc,
    UnhandledCard = 0xbe,
    EMV = 0xd0,
    EMVStatus = 0xd1,
    UltralightReply = 0xd5,
    ProxCardFunction = 0xd4,
    ProxCardFunctionReply = 0xe5,
    Log = 0xed,
    Status = 0x04,
    LEDs = 0x20,
    Buzzer = 0x22,
    Restart = 0x10,
    Unknown = 0x00,
}

impl From<u8> for MsgType {
    fn from(msg_type: u8) -> Self {
        match msg_type {
            0x03 => MsgType::VersionReply,
            0x05 => MsgType::StatusReply,
            0x07 => MsgType::Heartbeat,
            0x0f => MsgType::Startup,
            0x11 => MsgType::ResetReply,
            0xb9 => MsgType::DesfireRead,
            0xbb => MsgType::DesfireCardRemoved,
            0xbd => MsgType::DesfireCommandReply,
            0xbc => MsgType::DesfireCommand,
            0xbe => MsgType::UnhandledCard,
            0xd1 => MsgType::EMVStatus,
            0xd5 => MsgType::UltralightReply,
            0xe5 => MsgType::ProxCardFunctionReply,
            0xed => MsgType::Log,
            _ => MsgType::Unknown,
        }
    }
}

pub struct Reader {
    port: Box<dyn SerialPort>,
    seq: u8,
    buf: Vec<u8>,
}

impl Reader {
    pub fn open() -> io::Result<Self> {
        let port = serialport::new(DEVICE, 115_200)
            .timeout(Duration::from_millis(100))
            .open()?;
        Ok(Self {
            port,
            seq: 0,
            buf: vec![],
        })
    }

    pub fn send(&mut self, msg_type: MsgType, data: &[u8]) -> io::Result<()> {
        self.seq = if self.seq == 255 { 1 } else { self.seq + 1 }; // Skips 0, loops to 1 if 255
        self.port.write_all(
            &Packet {
                seq: self.seq,
                reply_to: 0,
                msg_type: msg_type,
                data: data.to_vec(),
            }
            .encode(),
        );
        self.port.flush()
    }

    pub fn recv(&mut self, timeout: Duration) -> io::Result<Option<Packet>> {
        let end = Instant::now() + timeout;
        let mut tmp = [0u8; 4096];
        loop {
            if let Some(p) = self.next_packet() {
                return Ok(Some(p));
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            self.port.set_timeout(left)?;
            match self.port.read(&mut tmp) {
                Ok(0) => {}
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                    ) => {}
                Err(e) => return Err(e),
            }
        }
    }

    fn next_packet(&mut self) -> Option<Packet> {
        loop {
            match self
                .buf
                .iter()
                .position(|&b| b == MsgType::DesfireCommand as u8)
            {
                Some(n) => {
                    self.buf.drain(..n);
                }
                None => {
                    self.buf.clear();
                    return None;
                }
            }

            let &[_, seq, reply_to, msg_type, len_hi, len_lo, hdr_crc, ..] = self.buf.as_slice()
            else {
                return None;
            };
            if CRC8.checksum(&self.buf[..6]) != hdr_crc {
                self.buf.drain(..1);
                continue;
            }

            let len = usize::from(u16::from_be_bytes([len_hi, len_lo]));
            let crc_len = if msg_type >= 0x80 { 4 } else { 0 };
            let total = 7 + len + crc_len;
            if self.buf.len() < total {
                return None; // wait for the rest
            }

            let data = self.buf[7..7 + len].to_vec();
            if crc_len == 4 && self.buf[7 + len..total] != CRC32.checksum(&data).to_le_bytes() {
                eprintln!("!! msgCRC mismatch (type 0x{msg_type:02x})");
            }
            self.buf.drain(..total);
            return Some(Packet {
                seq,
                reply_to,
                msg_type: msg_type.into(),
                data,
            });
        }
    }

    pub fn recv_raw(&mut self, timeout: Duration) -> io::Result<Vec<u8>> {
        let mut tmp = [0u8; 4096];
        self.port.set_timeout(timeout)?;
        match self.port.read(&mut tmp) {
            Ok(n) => Ok(tmp[..n].to_vec()),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }
}

#[derive(Debug)]
pub struct Packet {
    pub seq: u8,
    pub reply_to: u8,
    pub msg_type: MsgType,
    pub data: Vec<u8>,
}

impl Packet {
    fn encode(&self) -> Vec<u8> {
        let len = u16::try_from(self.data.len()).expect("payload too large for u16 length");
        let mut out = vec![0xBC, self.seq, self.reply_to, self.msg_type as u8];
        out.extend_from_slice(&len.to_be_bytes());
        out.push(CRC8.checksum(&out));
        out.extend_from_slice(&self.data);
        if self.msg_type as u8 >= 0x80 {
            out.extend_from_slice(&CRC32.checksum(&self.data).to_le_bytes());
        }
        out
    }
}
