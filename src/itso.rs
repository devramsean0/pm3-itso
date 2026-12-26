// Exclude helper methods from build warnings
#![allow(dead_code)]

use crate::cvend::NFCFile;
use std::collections::BTreeMap;

// ======================================================================= input / output

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub shell: Shell,
    /// `None` for a compact shell or when file 0 is missing.
    pub directory: Option<Directory>,
    /// Products (IPEs) in directory order.
    pub products: Vec<Product>,
    /// Cyclic log (tap) records; `None` is an empty slot.
    pub log: Vec<Option<Ttr>>,
    /// Index into `log` of the most recent record.
    pub log_latest: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shell {
    pub length_blocks: u8,
    pub bitmap: u8,
    pub format_revision: u8,
    /// Format Version Code (7 = CMD7 DESFire).
    pub fvc: u8,
    /// `None` for a compact shell.
    pub details: Option<ShellDetails>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellDetails {
    /// ISRN, 18 digits: IIN (6), owner OID (4), serial (7), check digit (1).
    pub isrn: String,
    pub isrn_check_ok: bool,
    pub ksc: u8,
    pub kvc: u8,
    pub expiry: ItsoDate,
    pub sector_size: u8,
    pub sectors: u8,
    pub dir_entries: u8,
    pub sct_len: u8,
    pub mcrn: Option<Vec<u8>>,
    pub crc_ok: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Directory {
    pub format_revision: u8,
    pub shell_blocked: bool,
    pub sequence: u8,
    pub entries: Vec<DirEntry>,
    /// Sector Chain Table: `sct[i - 1]` is the sector after sector `i`.
    pub sct: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirEntry {
    Product(ProductEntry),
    Log(LogEntry),
}

/// A product directory entry. `typ` 0 is a private application; see [`PRODUCT_TYPES`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductEntry {
    /// 1-based entry number, also the product's first sector.
    pub index: usize,
    pub ef: bool,
    pub oid: u16,
    pub typ: u8,
    pub ptyp: u8,
    /// Has Value Groups.
    pub vgp: bool,
    pub iinl: bool,
    pub expiry: ItsoDate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub index: usize,
    pub normal_mode: bool,
    pub ptr_dir_entry: u8,
    /// Closed-system nesting level (0 = outside).
    pub eei: u8,
    pub dts: Dts,
    pub ro_next_to_write: u8,
    pub passback_time: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    pub entry: ProductEntry,
    pub status: ChainStatus,
    pub sector_chain: Vec<usize>,
    /// Chain sectors whose files were not supplied; when non-empty, nothing else is decoded.
    pub missing_sectors: Vec<usize>,
    pub ipe: Option<Ipe>,
    /// Value Groups in chain order: the first is current.
    pub value_groups: Vec<ValueGroup>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainStatus {
    Virgin,
    Blocked,
    Used,
    /// `SCT(at) = next` points somewhere invalid.
    Broken {
        at: usize,
        next: usize,
    },
}

/// The product's fixed data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ipe {
    pub format_revision: u8,
    pub bitmap: u8,
    /// Undecoded body (after the 2-byte header).
    pub body: Vec<u8>,
    /// Decoded body; `None` when the TYP / format revision has no schema.
    pub fields: Option<Fields>,
    pub iin: Option<Vec<u8>>,
}

/// The product's changing data (balance, remaining rides...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueGroup {
    pub format_revision: u8,
    pub records: Vec<Fields>,
    /// Index into `records` of the newest record (highest `TS#`).
    pub latest: Option<usize>,
    pub extension: Option<Vgx>,
}

/// Value Group Extension; refs 1 and 2 are fare-capping accumulators.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vgx {
    pub vgx_ref: u16,
    pub body: Vec<u8>,
    pub fields: Option<Fields>,
}

/// Transient Ticket Record: one tap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ttr {
    pub format_revision: u8,
    pub transaction_type: Code,
    pub date_time: Dts,
    pub payment: Option<Payment>,
    pub destination: Option<Location>,
    /// Directory entry of the product used.
    pub ipe_pointer: Option<u8>,
    pub origin: Option<Location>,
    pub routing_code: Option<Location>,
    pub iin: Option<Vec<u8>>,
    pub candidate_ipes: Option<CandidateIpes>,
    pub entry: Option<Entry>,
    pub entry_operator_oid: Option<u16>,
    pub entry_iin_index: Option<u8>,
    pub user_defined: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payment {
    pub method: Code,
    pub currency_code: u8,
    pub amount: u16,
    /// FR 2+ only.
    pub companion_travelled: Option<bool>,
    /// FR 2+ only.
    pub return_ticket: Option<bool>,
    pub no_fare_charged: bool,
    /// VAT rate in 0.01 % steps.
    pub vat: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateIpes {
    pub ipes: [u8; 4],
    pub invalid_travel: bool,
    pub inspected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub isam_id: IsamId,
    pub isam_seq: u32,
    pub date_time: Dts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields(pub Vec<(&'static str, Value)>);

impl Fields {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Int(u64),
    Signed(i64),
    Bytes(Vec<u8>),
    Text(String),
    Date(ItsoDate),
    Time(Time),
    Dts(Dts),
    IsamId(IsamId),
    Code(Code),
    Location(Location),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    Null,
    BusFareStage {
        machine: u32,
        stage: u8,
    },
    /// Rail National Location Code.
    RailNlc(String),
    Zones {
        zone_to_zone: bool,
        zones: Vec<u16>,
    },
    Naptan(String),
    Zone(u32),
    RailUicNlc {
        uic_country: String,
        nlc: String,
    },
    ServiceStage {
        operator_oid: u16,
        service: String,
        stage: u8,
    },
    Services(Vec<String>),
    Atco(String),
    NaptanList(Vec<String>),
    ServiceStop {
        operator_oid: u16,
        service: String,
        naptan: String,
    },
    /// Unknown, RFU or EN 1545 types, or data too short to decode.
    Raw {
        loc_def_type: u8,
        data: Vec<u8>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItsoDate(pub u16);

impl ItsoDate {
    pub fn ymd(self) -> (i64, u32, u32) {
        let days = if self.0 == 0 {
            16_384
        } else {
            i64::from(self.0)
        };
        civil_from_days(days_from_civil(1997, 1, 1) + days)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dts(pub u32);

impl Dts {
    /// `(year, month, day, hour, minute)`.
    pub fn civil(self) -> (i64, u32, u32, u32, u32) {
        let minutes = i64::from(((self.0 << 8) as i32) >> 8);
        let t = days_from_civil(2028, 11, 24) * 1440 + 20 * 60 + 16 + minutes;
        let (y, m, d) = civil_from_days(t.div_euclid(1440));
        let mins = t.rem_euclid(1440) as u32;
        (y, m, d, mins / 60, mins % 60)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Time(pub u16);

impl Time {
    /// `(hour, minute, next_day)`.
    pub fn hm(self) -> (u16, u16, bool) {
        let v = self.0 % 1440;
        (v / 60, v % 60, self.0 >= 1440)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IsamId(pub u32);

impl IsamId {
    /// `(operator OID, ISAM serial)`.
    pub fn split(self) -> (u16, u32) {
        let (v, oid) = (self.0, (self.0 >> 19) as u16);
        match v >> 16 & 7 {
            0..=3 => (oid, v & 0x3FFFF),
            4 | 5 => (0x2000 | oid, v & 0x1FFFF),
            6 => (0x6000 | oid, v & 0xFFFF),
            _ => (0xE000 | oid, v & 0xFFFF),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Code {
    pub value: u8,
    pub name: Option<&'static str>,
}

impl Code {
    fn new(value: u8, names: &'static [&'static str]) -> Self {
        Code {
            value,
            name: names.get(usize::from(value)).copied(),
        }
    }
}

pub fn pence(amount: i64, currency_code: u8) -> Option<i64> {
    (currency_code & 3 == 0).then(|| amount * 10i64.pow(u32::from(currency_code >> 2 & 3)))
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * i64::from((m + 9) % 12) + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

struct Bits<'a>(&'a [u8]);

impl Bits<'_> {
    fn get(&self, off: usize, n: usize) -> u64 {
        (off..off + n).fold(0, |v, i| {
            v << 1 | u64::from(byte(self.0, i / 8) >> (7 - i % 8) & 1)
        })
    }
}

/// Dataset header: (length in 4-byte blocks, bitmap, format revision).
fn header(d: &[u8]) -> (u8, u8, u8) {
    let b = Bits(d);
    (b.get(0, 6) as u8, b.get(6, 6) as u8, b.get(12, 4) as u8)
}

fn byte(d: &[u8], i: usize) -> u8 {
    d.get(i).copied().unwrap_or(0)
}

fn slice(d: &[u8], start: usize, end: usize) -> &[u8] {
    let end = end.min(d.len());
    &d[start.min(end)..end]
}

fn uint(d: &[u8], start: usize, end: usize) -> u64 {
    slice(d, start, end)
        .iter()
        .fold(0, |v, &b| v << 8 | u64::from(b))
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02X}")).collect()
}

fn bcd(v: u64, digits: usize) -> String {
    (0..digits)
        .map(|i| {
            char::from_digit((v >> (4 * (digits - 1 - i)) & 0xF) as u32, 16)
                .unwrap()
                .to_ascii_uppercase()
        })
        .collect()
}

fn ascii(d: &[u8]) -> String {
    d.iter()
        .map(|&b| {
            if b.is_ascii() {
                char::from(b)
            } else {
                '\u{FFFD}'
            }
        })
        .collect()
}

fn crc_b(d: &[u8]) -> [u8; 2] {
    let crc = d.iter().fold(0xFFFFu32, |crc, &b| {
        let ch = (u32::from(b) ^ crc) & 0xFF;
        let ch = (ch ^ ch << 4) & 0xFF;
        (crc >> 8 ^ ch << 8 ^ ch << 3 ^ ch >> 4) & 0xFFFF
    });
    (!crc as u16).to_le_bytes()
}

fn luhn_ok(digits: &str) -> bool {
    let sum = digits.bytes().rev().enumerate().try_fold(0, |sum, (i, c)| {
        let x = c.checked_sub(b'0').filter(|&x| x <= 9)? as u32 * (1 + i as u32 % 2);
        Some(sum + if x > 9 { x - 9 } else { x })
    });
    !digits.is_empty() && sum.is_some_and(|s| s % 10 == 0)
}

pub fn decode_card(files: &[NFCFile]) -> Option<Card> {
    let mut sectors = BTreeMap::new();
    let mut log_file: &[u8] = &[];
    for f in files {
        let sector = match f.id as usize {
            15 => 0,
            0 => 15,
            1 => {
                log_file = &f.data[..];
                continue;
            }
            n @ 2..=14 => 15 - n,
            _ => continue,
        };
        sectors.insert(sector, &f.data[..]);
    }
    let shell = parse_shell(sectors.get(&0)?);
    let mut card = Card {
        shell,
        directory: None,
        products: vec![],
        log: vec![],
        log_latest: None,
    };
    let Some(sh) = &card.shell.details else {
        return Some(card);
    };
    let (s, b, e, sct_len) = (
        sh.sectors as usize,
        sh.sector_size as usize,
        sh.dir_entries as usize,
        sh.sct_len as usize,
    );
    let Some(dir) = s.checked_sub(1).and_then(|k| sectors.get(&k)) else {
        return Some(card);
    };
    let dir = parse_directory(dir, e, sct_len, s);
    let blocks = |d: &[u8]| (usize::from(header(d).0) * 4 + 16).div_ceil(b.max(1));

    for entry in &dir.entries {
        let e = match entry {
            DirEntry::Log(log) => {
                card.log = log_file.chunks(48).map(decode_ttr).collect();
                card.log_latest =
                    (log.ro_next_to_write <= 1).then(|| usize::from(1 - log.ro_next_to_write));
                continue;
            }
            DirEntry::Product(e) if e.typ != 0 => e,
            DirEntry::Product(_) => continue,
        };
        let (sector_chain, status) = walk_chain(&dir, e.index, s);
        let missing_sectors: Vec<usize> = sector_chain
            .iter()
            .copied()
            .filter(|k| !sectors.contains_key(k))
            .collect();
        let mut p = Product {
            entry: e.clone(),
            status,
            sector_chain,
            missing_sectors,
            ipe: None,
            value_groups: vec![],
        };
        if p.missing_sectors.is_empty() {
            let blob: Vec<&[u8]> = p
                .sector_chain
                .iter()
                .map(|k| slice(sectors[k], 0, b))
                .collect();
            let n_ipe = blocks(blob[0]).min(blob.len());
            let ipe = decode_ipe(&blob[..n_ipe].concat(), e.typ);
            let mut k = n_ipe;
            while e.vgp && k < blob.len() {
                let end = (k + blocks(blob[k])).min(blob.len());
                p.value_groups.push(decode_value_group(
                    &blob[k..end].concat(),
                    e.typ,
                    ipe.format_revision,
                ));
                k += blocks(blob[k]);
            }
            p.ipe = Some(ipe);
        }
        card.products.push(p);
    }
    card.directory = Some(dir);
    Some(card)
}

fn parse_shell(d: &[u8]) -> Shell {
    let b = Bits(d);
    let (length_blocks, bitmap, format_revision) = header(d);
    let compact = bitmap & 1 == 0;
    let details = (!compact).then(|| {
        let isrn = [
            bcd(b.get(16, 24), 6),
            bcd(b.get(40, 16), 4),
            bcd(b.get(56, 28), 7),
            bcd(b.get(84, 4), 1),
        ]
        .concat();
        let n = usize::from(length_blocks) * 4;
        ShellDetails {
            isrn_check_ok: luhn_ok(&isrn),
            isrn,
            ksc: byte(d, 12),
            kvc: byte(d, 13),
            expiry: ItsoDate(b.get(114, 14) as u16),
            sector_size: byte(d, 16),
            sectors: byte(d, 17),
            dir_entries: byte(d, 18),
            sct_len: byte(d, 19),
            mcrn: (bitmap & 2 != 0).then(|| slice(d, 20, 30).to_vec()),
            crc_ok: n >= 2 && d.len() >= n && crc_b(&d[..n - 2])[..] == d[n - 2..n],
        }
    });
    Shell {
        length_blocks,
        bitmap,
        format_revision,
        fvc: byte(d, if compact { 2 } else { 11 }),
        details,
    }
}

fn parse_directory(d: &[u8], e_max: usize, sct_len: usize, sectors: usize) -> Directory {
    let b = Bits(d);
    let (_, bm, format_revision) = header(d);
    let log_last = matches!(bm >> 1 & 3, 1 | 2);
    let mut entries = vec![];
    for index in 1..=e_max {
        let raw = slice(d, 5 * index - 3, 5 * index + 2);
        let e = Bits(raw);
        if log_last && index == e_max {
            entries.push(DirEntry::Log(LogEntry {
                index,
                normal_mode: e.get(0, 1) == 1,
                ptr_dir_entry: e.get(1, 5) as u8,
                eei: e.get(6, 2) as u8,
                dts: Dts(e.get(8, 24) as u32),
                ro_next_to_write: e.get(32, 2) as u8,
                passback_time: e.get(34, 6) as u8,
            }));
        } else if raw.iter().any(|&x| x != 0) {
            entries.push(DirEntry::Product(ProductEntry {
                index,
                ef: e.get(0, 1) == 1,
                oid: e.get(1, 13) as u16,
                typ: e.get(14, 5) as u8,
                ptyp: e.get(19, 5) as u8,
                vgp: e.get(24, 1) == 1,
                iinl: e.get(25, 1) == 1,
                expiry: ItsoDate(e.get(26, 14) as u16),
            }));
        }
    }
    let psi = (usize::BITS - (sectors as isize - 1).unsigned_abs().leading_zeros()).max(1) as usize;
    let sct = (1..sectors.saturating_sub(2))
        .map(|i| b.get((2 + 5 * e_max) * 8 + (i - 1) * psi, psi) as u16)
        .collect();
    let seq = 2 + 5 * e_max + sct_len;
    Directory {
        format_revision,
        shell_blocked: bm & 1 != 0,
        sequence: byte(d, seq),
        entries,
        sct,
    }
}

/// Follow the Sector Chain Table from `start`.
fn walk_chain(dir: &Directory, start: usize, sectors: usize) -> (Vec<usize>, ChainStatus) {
    let next = |i: usize| {
        i.checked_sub(1)
            .and_then(|k| dir.sct.get(k))
            .map(|&v| usize::from(v))
    };
    let (mut chain, mut cur) = (vec![start], start);
    loop {
        let nxt = next(cur).unwrap_or(0);
        let status = match nxt {
            _ if nxt == cur => ChainStatus::Virgin,
            _ if nxt + 2 == sectors => ChainStatus::Blocked,
            _ if nxt + 1 == sectors => ChainStatus::Used,
            _ if nxt == 0 || chain.contains(&nxt) || next(nxt).is_none() => {
                ChainStatus::Broken { at: cur, next: nxt }
            }
            _ => {
                chain.push(nxt);
                cur = nxt;
                continue;
            }
        };
        return (chain, status);
    }
}

fn decode_ipe(d: &[u8], typ: u8) -> Ipe {
    let (length, bitmap, format_revision) = header(d);
    let ds = usize::from(length) * 4;
    let iin_len = if bitmap & 1 != 0 { 3 } else { 0 };
    Ipe {
        format_revision,
        bitmap,
        body: slice(d, 2, ds).to_vec(),
        fields: ipe_schema(typ, format_revision)
            .map(|s| parse(d, 16, s, bitmap, ds.saturating_sub(iin_len) * 8)),
        iin: (iin_len > 0).then(|| slice(d, ds.saturating_sub(3), ds).to_vec()),
    }
}

fn decode_value_group(d: &[u8], typ: u8, ipe_rev: u8) -> ValueGroup {
    let (length, bitmap, format_revision) = header(d);
    let n = (bitmap >> 1).count_ones() as usize;
    let records: Vec<Fields> = (0..n)
        .map(|k| {
            let vr = slice(d, 2 + 15 * k, 17 + 15 * k);
            let mut f = parse(vr, 0, COMMON_VR, 0, 80);
            match vr_schema(typ, ipe_rev) {
                Some(s) => f.0.extend(parse(vr, 80, s, 0, 120).0),
                None => f.0.push(("body", Value::Bytes(slice(vr, 10, 15).to_vec()))),
            }
            f
        })
        .collect();
    let ts = |i: usize| match records[i].get("TS#") {
        Some(Value::Int(v)) => *v,
        _ => 0,
    };
    let latest = (0..n).fold(None, |best, i| match best {
        Some(b) if ts(b) >= ts(i) => Some(b),
        _ => Some(i),
    });
    let ds = usize::from(length) * 4;
    ValueGroup {
        format_revision,
        latest,
        extension: (bitmap & 1 != 0).then(|| decode_vgx(slice(d, 2 + 15 * n, ds))),
        records,
    }
}

fn decode_vgx(x: &[u8]) -> Vgx {
    let b = Bits(x);
    let (len, vgx_ref) = (b.get(0, 6) as usize * 4, b.get(6, 10) as u16);
    Vgx {
        vgx_ref,
        body: slice(x, 2, len).to_vec(),
        fields: vgx_schema(vgx_ref).map(|s| parse(x, 16, s, 0, len * 8)),
    }
}

fn decode_ttr(rec: &[u8]) -> Option<Ttr> {
    if rec.iter().all(|&b| b == 0) {
        return None;
    }
    let b = Bits(rec);
    let (length, _, fr) = header(rec);
    let groups = b.get(16, 12);
    let mut t = Ttr {
        format_revision: fr,
        transaction_type: Code::new(b.get(28, 4) as u8, EVENT_TYPES),
        date_time: Dts(b.get(32, 24) as u32),
        payment: None,
        destination: None,
        ipe_pointer: None,
        origin: None,
        routing_code: None,
        iin: None,
        candidate_ipes: None,
        entry: None,
        entry_operator_oid: None,
        entry_iin_index: None,
        user_defined: None,
    };
    let mut p = 7;
    let mut take = |n: usize| {
        p += n;
        slice(rec, p - n, p)
    };
    if groups & 1 != 0 {
        let g = Bits(take(5));
        t.payment = Some(Payment {
            method: Code::new(g.get(0, 4) as u8, PAYMENT_METHODS),
            currency_code: g.get(4, 4) as u8,
            amount: g.get(8, 16) as u16,
            companion_travelled: (fr >= 2).then(|| g.get(24, 1) == 1),
            return_ticket: (fr >= 2).then(|| g.get(25, 1) == 1),
            no_fare_charged: g.get(27, 1) == 1,
            vat: g.get(28, 12) as u16,
        });
    }
    if groups & 2 != 0 {
        t.destination = Some(decode_loc2(take(7)));
    }
    if groups & 4 != 0 {
        t.ipe_pointer = Some(byte(take(1), 0) & 0x1F);
    }
    if groups & 8 != 0 {
        t.origin = Some(decode_loc2(take(7)));
    }
    if groups & 32 != 0 {
        t.routing_code = Some(decode_loc2(take(7)));
    }
    if groups & 128 != 0 {
        t.iin = Some(take(3).to_vec());
    }
    if groups & 256 != 0 && fr >= 3 {
        let g = Bits(take(3));
        t.candidate_ipes = Some(CandidateIpes {
            ipes: [0, 1, 2, 3].map(|i| g.get(i * 5, 5) as u8),
            invalid_travel: g.get(23, 1) == 1,
            inspected: g.get(22, 1) == 1,
        });
    }
    if groups & 512 != 0 && fr >= 4 {
        let g = take(10);
        t.entry = Some(Entry {
            isam_id: IsamId(uint(g, 0, 4) as u32),
            isam_seq: uint(g, 4, 7) as u32,
            date_time: Dts(uint(g, 7, 10) as u32),
        });
    }
    if groups & 1024 != 0 && fr >= 4 {
        let g = take(3);
        t.entry_operator_oid = Some(uint(g, 0, 2) as u16);
        t.entry_iin_index = Some(byte(g, 2));
    }
    let ds = usize::from(length) * 4;
    if groups & 2048 != 0 {
        t.user_defined = Some(slice(rec, p, ds).to_vec());
    }
    Some(t)
}

// ======================================================================= locations

const SNCODE: &[u8] = b"0123456789ABCDEFGHKLMNPRSTVWXYZ ";
const SNCODE2: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Service number: `n` characters of `bits` bits each; an all-ones character is a space.
fn service(v: u64, n: usize, bits: usize, table: &[u8]) -> String {
    let mask = (1 << bits) - 1;
    let s: String = (0..n)
        .map(|i| match v >> (bits * (n - 1 - i)) & mask {
            c if c == mask => ' ',
            c => table.get(c as usize).map_or('?', |&b| char::from(b)),
        })
        .collect();
    s.trim().to_string()
}

fn decode_loce(t: u8, d: &[u8]) -> Location {
    let b = Bits(d);
    match t {
        255 => Location::Null,
        202 if d.len() >= 4 => Location::BusFareStage {
            machine: uint(d, 0, 3) as u32,
            stage: d[3],
        },
        203 => Location::RailNlc(ascii(slice(d, 0, 4))),
        204 | 205 => Location::Zones {
            zone_to_zone: t == 205,
            zones: (0..32)
                .filter(|&z| byte(d, z / 8) >> (z % 8) & 1 == 1)
                .map(|z| z as u16 + 1)
                .collect(),
        },
        206 => Location::Naptan(hex(slice(d, 0, 4))),
        207 => Location::Zone(uint(d, 0, 4) as u32),
        208 => Location::RailUicNlc {
            uic_country: bcd(b.get(4, 12), 3),
            nlc: ascii(slice(d, 2, 6)),
        },
        209 if d.len() >= 6 => Location::ServiceStage {
            operator_oid: uint(d, 0, 2) as u16,
            service: service(b.get(16, 20), 4, 5, SNCODE),
            stage: d[5],
        },
        210 => Location::Services(
            (0..d.len() * 8 / 20)
                .map(|i| service(b.get(20 * i, 20), 4, 5, SNCODE))
                .filter(|s| !s.is_empty())
                .collect(),
        ),
        211 => Location::Atco(ascii(d).trim_end_matches('\0').to_string()),
        212 => Location::NaptanList(d.chunks_exact(4).map(hex).collect()),
        216 => Location::ServiceStop {
            operator_oid: uint(d, 0, 2) as u16,
            service: service(uint(d, 2, 5), 4, 6, SNCODE2),
            naptan: hex(slice(d, 5, 9)),
        },
        217 if d.len() >= 6 => Location::ServiceStage {
            operator_oid: uint(d, 0, 2) as u16,
            service: service(uint(d, 2, 5), 4, 6, SNCODE2),
            stage: d[5],
        },
        218 => Location::Services(
            d.chunks_exact(3)
                .map(|c| service(uint(c, 0, 3), 4, 6, SNCODE2))
                .filter(|s| !s.is_empty())
                .collect(),
        ),
        _ => Location::Raw {
            loc_def_type: t,
            data: d.to_vec(),
        },
    }
}

fn decode_loc2(b7: &[u8]) -> Location {
    decode_loce(byte(b7, 0), slice(b7, 1, 7))
}

// ======================================================================= field schemas

#[derive(Clone, Copy)]
enum Ty {
    Int,
    Signed,
    Bytes,
    Date,
    Time,
    Dts,
    IsamId,
    List(&'static [&'static str]),
    Loc1,
    AsciiL,
    Rfu,
}

#[derive(Clone, Copy)]
struct FieldDef {
    name: &'static str,
    ty: Ty,
    bits: u8,
    cond: Option<u8>,
}

const fn f(name: &'static str, ty: Ty, bits: u8) -> FieldDef {
    FieldDef {
        name,
        ty,
        bits,
        cond: None,
    }
}

const fn c(name: &'static str, ty: Ty, bits: u8, cond: u8) -> FieldDef {
    FieldDef {
        name,
        ty,
        bits,
        cond: Some(cond),
    }
}

include!(concat!(env!("OUT_DIR"), "/itso_values.rs"));

fn ipe_schema(typ: u8, rev: u8) -> Option<&'static [FieldDef]> {
    IPE_SCHEMAS
        .iter()
        .find(|s| s.0 == typ && s.1 == rev)
        .map(|s| s.2)
}

fn vr_schema(typ: u8, ipe_rev: u8) -> Option<&'static [FieldDef]> {
    VR_SCHEMAS
        .iter()
        .find(|s| s.0 == typ && s.1.is_none_or(|r| r == ipe_rev))
        .map(|s| s.2)
}

fn vgx_schema(vgx_ref: u16) -> Option<&'static [FieldDef]> {
    VGX_SCHEMAS.iter().find(|s| s.0 == vgx_ref).map(|s| s.1)
}

/// Decode `schema` from bit `pos`, honouring the dataset bitmap and stopping at `limit_bits`.
fn parse(d: &[u8], mut pos: usize, schema: &[FieldDef], bitmap: u8, limit_bits: usize) -> Fields {
    let mut out = vec![];
    let mut prev = 0;
    for fd in schema {
        if fd.cond.is_some_and(|c| bitmap >> c & 1 == 0) {
            continue;
        }
        let value = match fd.ty {
            Ty::Loc1 => {
                let o = pos / 8;
                if !pos.is_multiple_of(8) || o + 2 > limit_bits / 8 {
                    break;
                }
                let len = usize::from(byte(d, o + 1));
                pos += 8 * (2 + len);
                Value::Location(decode_loce(byte(d, o), slice(d, o + 2, o + 2 + len)))
            }
            Ty::AsciiL => {
                let n = prev as usize;
                pos += 8 * n;
                Value::Text(ascii(slice(d, pos / 8 - n, pos / 8)))
            }
            ty => {
                let bits = usize::from(fd.bits);
                if pos + bits > limit_bits {
                    break;
                }
                let v = Bits(d).get(pos, bits);
                pos += bits;
                prev = v;
                match ty {
                    Ty::Rfu => continue,
                    Ty::Signed => Value::Signed(((v << (64 - bits)) as i64) >> (64 - bits)),
                    Ty::Bytes => Value::Bytes(v.to_be_bytes()[8 - bits.div_ceil(8)..].to_vec()),
                    Ty::Date => Value::Date(ItsoDate(v as u16)),
                    Ty::Time => Value::Time(Time(v as u16)),
                    Ty::Dts => Value::Dts(Dts(v as u32)),
                    Ty::IsamId => Value::IsamId(IsamId(v as u32)),
                    Ty::List(names) => Value::Code(Code::new(v as u8, names)),
                    _ => Value::Int(v),
                }
            }
        };
        out.push((fd.name, value));
    }
    Fields(out)
}
