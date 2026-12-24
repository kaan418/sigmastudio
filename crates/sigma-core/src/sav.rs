use crate::dataset::{parse_missing_range, ColumnData, Dataset, Measure, VarType, VariableMeta};
use encoding_rs::{Encoding, UTF_8, WINDOWS_1254};
use flate2::read::ZlibDecoder;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;

const SYSMIS_F64: f64 = -f64::MAX;
/// LOWEST in missing-value ranges: the double just above the system-missing value.
const LOWEST_F64: f64 = f64::from_bits(0xFFEF_FFFF_FFFF_FFFE);
/// Range ends beyond this stand for LOWEST / HIGHEST.
const OPEN_RANGE: f64 = 1e300;

fn missing_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e14 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
    big_endian: bool,
}

impl<'a> Cursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0, big_endian: false }
    }

    fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.buf.len() {
            return Err(format!("Unexpected EOF reading {n} bytes at offset {}", self.pos));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn read_i32(&mut self) -> Result<i32, String> {
        let b: [u8; 4] = self
            .read_bytes(4)?
            .try_into()
            .map_err(|_| "Failed to read 4-byte integer".to_string())?;
        Ok(if self.big_endian { i32::from_be_bytes(b) } else { i32::from_le_bytes(b) })
    }

    fn read_f64(&mut self) -> Result<f64, String> {
        let b: [u8; 8] = self
            .read_bytes(8)?
            .try_into()
            .map_err(|_| "Failed to read 8-byte float".to_string())?;
        Ok(if self.big_endian { f64::from_be_bytes(b) } else { f64::from_le_bytes(b) })
    }

    fn read_i64(&mut self) -> Result<i64, String> {
        let b: [u8; 8] = self
            .read_bytes(8)?
            .try_into()
            .map_err(|_| "Failed to read 8-byte integer".to_string())?;
        Ok(if self.big_endian { i64::from_be_bytes(b) } else { i64::from_le_bytes(b) })
    }

    fn skip(&mut self, n: usize) -> Result<(), String> {
        self.read_bytes(n)?;
        Ok(())
    }
}

/// Text longer than 255 bytes is stored in pieces: each holds 255 bytes, but only 252 count
/// towards the declared width.
const PIECE: usize = 255;
const PIECE_WIDTH: usize = 252;
const MAX_TEXT: usize = 32767;

fn piece_count(width: usize) -> usize {
    if width <= PIECE { 1 } else { width.div_ceil(PIECE_WIDTH) }
}

/// The letters of a .sav file: a name such as `windows-1254` (record 7/20), or a code page number
/// (record 7/3) in older files. `None` when the file does not say.
fn declared_encoding(bytes: &[u8], big_endian: bool) -> Option<&'static Encoding> {
    let mut cur = Cursor { buf: bytes, pos: 176, big_endian };
    let mut found = None;
    loop {
        match cur.read_i32().ok()? {
            2 => {
                cur.skip(4).ok()?;
                let has_label = cur.read_i32().ok()?;
                let n_missing = cur.read_i32().ok()?;
                cur.skip(16).ok()?;
                if has_label == 1 {
                    let len = cur.read_i32().ok()?.max(0) as usize;
                    cur.skip(len.div_ceil(4) * 4).ok()?;
                }
                cur.skip(n_missing.unsigned_abs() as usize * 8).ok()?;
            }
            3 => {
                for _ in 0..cur.read_i32().ok()?.max(0) {
                    cur.skip(8).ok()?;
                    let len = cur.read_bytes(1).ok()?[0] as usize;
                    cur.skip((1 + len).div_ceil(8) * 8 - 1).ok()?;
                }
            }
            4 => {
                let n = cur.read_i32().ok()?.max(0) as usize;
                cur.skip(n * 4).ok()?;
            }
            6 => {
                let n = cur.read_i32().ok()?.max(0) as usize;
                cur.skip(n * 80).ok()?;
            }
            7 => {
                let subtype = cur.read_i32().ok()?;
                let size = cur.read_i32().ok()?.max(0) as usize;
                let count = cur.read_i32().ok()?.max(0) as usize;
                let payload = cur.read_bytes(size.checked_mul(count)?).ok()?;
                if subtype == 20 {
                    if let Some(e) = Encoding::for_label(payload.trim_ascii()) {
                        return Some(e);
                    }
                } else if subtype == 3 && payload.len() >= 32 {
                    let b: [u8; 4] = payload[28..32].try_into().ok()?;
                    let page = if big_endian { i32::from_be_bytes(b) } else { i32::from_le_bytes(b) };
                    let label = match page {
                        65001 => "utf-8".to_string(),
                        874 | 1250..=1258 => format!("windows-{page}"),
                        28591..=28605 => format!("iso-8859-{}", page - 28590),
                        932 => "shift_jis".to_string(),
                        936 => "gbk".to_string(),
                        949 => "euc-kr".to_string(),
                        950 => "big5".to_string(),
                        _ => String::new(),
                    };
                    found = Encoding::for_label(label.as_bytes());
                }
            }
            _ => return found,
        }
    }
}

/// Date formats hold seconds since 14 October 1582; shown like the dates of an Excel file.
fn date_text(format: u8, seconds: f64) -> Option<String> {
    let has_time = matches!(format, 22 | 41);
    let days = (seconds / 86400.0).floor();
    if !seconds.is_finite() || !(0.0..4_000_000.0).contains(&days) {
        return None;
    }
    // Civil date from days (Howard Hinnant), counted from 0000-03-01
    let z = days as i64 - 141_428 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let date = format!("{year:04}-{month:02}-{day:02}");
    let secs = (seconds - days * 86400.0).floor() as i64;
    if !has_time || secs == 0 {
        return Some(date);
    }
    let (h, m, sec) = (secs / 3600, secs / 60 % 60, secs % 60);
    Some(if sec == 0 { format!("{date} {h:02}:{m:02}") } else { format!("{date} {h:02}:{m:02}:{sec:02}") })
}

fn is_date_format(format: u8) -> bool {
    matches!(format, 20 | 22..=24 | 28..=30 | 38 | 39 | 41)
}

#[derive(Clone)]
struct SavVarSlot {
    short_name: String,
    long_name: String,
    var_type: i32, // 0 = numeric, >0 = string width in bytes
    width_slots: usize,
    format: u8,
    decimals: u8,
    label: String,
    value_labels: BTreeMap<String, String>,
    missing_codes: Vec<String>,
    measure: Measure,
}

impl SavVarSlot {
    /// The stored bytes of one text cell, joined across pieces and cut at the declared width.
    fn text_bytes(&self, raw: &[u8]) -> Vec<u8> {
        let width = self.var_type.max(0) as usize;
        if width <= PIECE {
            return raw[..raw.len().min(width)].to_vec();
        }
        let mut joined: Vec<u8> =
            raw.chunks(PIECE + 1).flat_map(|c| c[..c.len().min(PIECE)].iter().copied()).collect();
        joined.truncate(width);
        joined
    }
}

pub fn read_sav_file(path: &Path) -> Result<Dataset, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read .sav file: {e}"))?;
    read_sav_bytes(&bytes)
}

/// Pure-Rust reader for SPSS System Files (.sav) from raw bytes.
/// Supports uncompressed (compression=0) and bytecode-compressed (compression=1) files,
/// long variable names (subtype 13), value labels (records 3/4), and display measure (subtype 11).
pub fn read_sav_bytes(bytes: &[u8]) -> Result<Dataset, String> {
    if bytes.len() < 176 {
        return Err("File is too small to be a valid .sav file.".into());
    }
    let magic = &bytes[0..4];
    if magic != b"$FL2" && magic != b"$FL3" {
        return Err("Not a valid .sav file (missing $FL2 header).".into());
    }

    let mut cur = Cursor::new(bytes);
    cur.skip(64)?; // magic + product name
    let raw_layout = cur.read_i32()?;
    if raw_layout == 2i32.swap_bytes() || raw_layout == 3i32.swap_bytes() {
        cur.big_endian = true;
    } else if raw_layout != 2 && raw_layout != 3 {
        return Err(format!("Unsupported .sav layout code: {raw_layout}"));
    }

    let encoding = declared_encoding(bytes, cur.big_endian);
    // Files that do not name their encoding, or name it wrongly, fall back to UTF-8 or Turkish.
    let text = |b: &[u8]| -> String {
        let decoded = match (encoding, std::str::from_utf8(b)) {
            (Some(e), _) if e != UTF_8 => e.decode_without_bom_handling(b).0.into_owned(),
            (_, Ok(t)) => t.to_string(),
            (_, Err(_)) => WINDOWS_1254.decode_without_bom_handling(b).0.into_owned(),
        };
        decoded.trim_end_matches('\0').to_string()
    };

    let nominal_case_size = cur.read_i32()? as usize;
    let compression = cur.read_i32()?;
    let _weight_index = cur.read_i32()?;
    let ncases_hdr = cur.read_i32()?;
    let bias = cur.read_f64()?;
    cur.skip(9 + 8 + 64 + 3)?; // date, time, file_label, padding (total header = 176)

    let mut vars: Vec<SavVarSlot> = Vec::new();
    let mut slot_to_var: HashMap<i32, usize> = HashMap::new();
    let mut current_slot: i32 = 0;
    let mut sysmis_val = SYSMIS_F64;
    let mut long_widths: Vec<(String, usize)> = Vec::new();
    let mut long_labels: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut long_missing: Vec<(String, Vec<String>)> = Vec::new();

    loop {
        if cur.remaining() < 4 {
            return Err("Unexpected EOF in .sav dictionary.".into());
        }
        let rec_type = cur.read_i32()?;
        match rec_type {
            2 => {
                // Variable record
                current_slot += 1;
                let vtype = cur.read_i32()?;
                let has_label = cur.read_i32()?;
                let n_missing = cur.read_i32()?;
                let print_fmt = cur.read_i32()?;
                let _write_fmt = cur.read_i32()?;
                let name_raw = cur.read_bytes(8)?;
                let short_name = text(name_raw).trim().to_string();

                let label = if has_label == 1 {
                    let lbl_len = cur.read_i32()?.max(0) as usize;
                    let raw_lbl = cur.read_bytes(lbl_len)?;
                    let pad = (4 - (lbl_len % 4)) % 4;
                    if pad > 0 { cur.skip(pad)?; }
                    text(raw_lbl).trim().to_string()
                } else {
                    String::new()
                };

                let mut missing_codes = Vec::new();
                let abs_miss = n_missing.unsigned_abs() as usize;
                if vtype > 0 {
                    // Text variables store each missing value as 8 padded characters
                    for _ in 0..abs_miss {
                        let code = text(cur.read_bytes(8)?).trim().to_string();
                        if !code.is_empty() {
                            missing_codes.push(code);
                        }
                    }
                } else {
                    let mut values = Vec::new();
                    for _ in 0..abs_miss {
                        values.push(cur.read_f64()?);
                    }
                    // A negative count means a range (low, high), then at most one single code
                    if n_missing < 0 && values.len() >= 2 {
                        let hi = values.remove(1);
                        let lo = values.remove(0);
                        let lo = if lo <= -OPEN_RANGE { "LO".to_string() } else { missing_number(lo) };
                        let hi = if hi >= OPEN_RANGE { "HI".to_string() } else { missing_number(hi) };
                        missing_codes.push(format!("{lo} THRU {hi}"));
                    }
                    missing_codes.extend(values.into_iter().filter(|v| v.is_finite()).map(missing_number));
                }

                if vtype == -1 {
                    // String continuation slot — attaches to previous variable
                    if let Some(last) = vars.last_mut() {
                        last.width_slots += 1;
                    }
                } else {
                    let dec = ((print_fmt & 0xFF) as u8).min(8);
                    let idx = vars.len();
                    slot_to_var.insert(current_slot, idx);
                    vars.push(SavVarSlot {
                        short_name: short_name.clone(),
                        long_name: short_name,
                        var_type: vtype,
                        width_slots: 1,
                        format: ((print_fmt >> 16) & 0xFF) as u8,
                        decimals: if vtype == 0 { dec } else { 0 },
                        label,
                        value_labels: BTreeMap::new(),
                        missing_codes,
                        measure: if vtype == 0 { Measure::Scale } else { Measure::Nominal },
                    });
                }
            }
            3 => {
                // Value labels record
                let count = cur.read_i32()?.max(0) as usize;
                let mut pairs: Vec<([u8; 8], String)> = Vec::with_capacity(count.min(1024));
                for _ in 0..count {
                    let val_bytes: [u8; 8] = cur
                        .read_bytes(8)?
                        .try_into()
                        .map_err(|_| "Invalid value label key length".to_string())?;
                    let len = cur.read_bytes(1)?[0] as usize;
                    let txt = text(cur.read_bytes(len)?).trim().to_string();
                    let rem = (1 + len) % 8;
                    if rem != 0 {
                        cur.skip(8 - rem)?;
                    }
                    pairs.push((val_bytes, txt));
                }
                // Next record should be rec_type 4 (variable index list)
                if cur.remaining() >= 4 {
                    let next_type = cur.read_i32()?;
                    if next_type == 4 {
                        let vcount = cur.read_i32()?.max(0) as usize;
                        for _ in 0..vcount {
                            let slot = cur.read_i32()?;
                            if let Some(&vi) = slot_to_var.get(&slot) {
                                let is_num = vars[vi].var_type == 0;
                                for (vb, txt) in &pairs {
                                    let key = if is_num {
                                        let v = if cur.big_endian { f64::from_be_bytes(*vb) } else { f64::from_le_bytes(*vb) };
                                        if v.fract() == 0.0 && v.abs() < 1e14 {
                                            format!("{}", v as i64)
                                        } else {
                                            format!("{v}")
                                        }
                                    } else {
                                        text(vb).trim().to_string()
                                    };
                                    vars[vi].value_labels.insert(key, txt.clone());
                                }
                            }
                        }
                    }
                }
            }
            6 => {
                // Document record: n_lines * 80 bytes
                let n_lines = cur.read_i32()?.max(0) as usize;
                let skip_bytes = n_lines
                    .checked_mul(80)
                    .ok_or_else(|| "Corrupt document record size in .sav file.".to_string())?;
                cur.skip(skip_bytes)?;
            }
            7 => {
                // Extension record
                let subtype = cur.read_i32()?;
                let elem_size = cur.read_i32()?.max(0) as usize;
                let elem_count = cur.read_i32()?.max(0) as usize;
                let total = elem_size
                    .checked_mul(elem_count)
                    .ok_or_else(|| "Corrupt extension record size in .sav file.".to_string())?;
                let payload = cur.read_bytes(total)?;

                match subtype {
                    4 if total >= 8 => {
                        // Machine floating-point info: first 8 bytes = SYSMIS
                        if let Ok(b) = <[u8; 8]>::try_from(&payload[0..8]) {
                            sysmis_val = if cur.big_endian { f64::from_be_bytes(b) } else { f64::from_le_bytes(b) };
                        }
                    }
                    11 if elem_size == 4 => {
                        // Variable display parameters: 3 i32s per variable (measure, width, alignment)
                        let stride = if elem_count == vars.len() * 3 { 3 } else { 2 };
                        for (i, v) in vars.iter_mut().enumerate() {
                            let off = i * stride * 4;
                            if off + 4 <= payload.len() {
                                if let Ok(b) = <[u8; 4]>::try_from(&payload[off..off + 4]) {
                                    let m = if cur.big_endian { i32::from_be_bytes(b) } else { i32::from_le_bytes(b) };
                                    v.measure = match m {
                                        1 => Measure::Nominal,
                                        2 => Measure::Ordinal,
                                        3 => Measure::Scale,
                                        _ => v.measure,
                                    };
                                }
                            }
                        }
                    }
                    13 => {
                        // Long variable names: "SHORT=LongName\tSHORT2=LongName2"
                        let names = text(payload);
                        let mut map = HashMap::new();
                        for pair in names.split('\t') {
                            if let Some((s, l)) = pair.split_once('=') {
                                map.insert(s.trim().to_uppercase(), l.trim().to_string());
                            }
                        }
                        for v in &mut vars {
                            if let Some(ln) = map.get(&v.short_name.to_uppercase()) {
                                if !ln.is_empty() {
                                    v.long_name = ln.clone();
                                }
                            }
                        }
                    }
                    14 => {
                        // Declared widths of text longer than 255 bytes: "SHORT=00300\0\t"
                        for pair in text(payload).split('\t') {
                            if let Some((s, w)) = pair.split_once('=') {
                                if let Ok(w) = w.trim_matches(['\0', ' ']).parse::<usize>() {
                                    long_widths.push((s.trim().to_uppercase(), w.min(MAX_TEXT)));
                                }
                            }
                        }
                    }
                    // Value labels and missing values of text wider than 8 bytes
                    21 | 22 => {
                        let mut c = Cursor { buf: payload, pos: 0, big_endian: cur.big_endian };
                        while c.remaining() >= 4 {
                            let Ok(len) = c.read_i32() else { break };
                            let Ok(name) = c.read_bytes(len.max(0) as usize) else { break };
                            let name = text(name).trim().to_string();
                            let take = |c: &mut Cursor| -> Option<String> {
                                let len = c.read_i32().ok()?.max(0) as usize;
                                Some(text(c.read_bytes(len).ok()?).trim().to_string())
                            };
                            if subtype == 21 {
                                let (Ok(_width), Ok(n)) = (c.read_i32(), c.read_i32()) else { break };
                                let mut pairs = Vec::new();
                                for _ in 0..n.max(0) {
                                    let (Some(value), Some(label)) = (take(&mut c), take(&mut c)) else { break };
                                    pairs.push((value, label));
                                }
                                long_labels.push((name, pairs));
                            } else {
                                let Ok(n) = c.read_bytes(1).map(|b| b[0] as usize) else { break };
                                let Ok(len) = c.read_i32() else { break };
                                let mut codes = Vec::new();
                                for _ in 0..n {
                                    let Ok(b) = c.read_bytes(len.max(0) as usize) else { break };
                                    codes.push(text(b).trim().to_string());
                                }
                                long_missing.push((name, codes));
                            }
                        }
                    }
                    _ => {}
                }
            }
            999 => {
                // Dictionary termination record
                let _filler = cur.read_i32()?;
                break;
            }
            other => {
                return Err(format!("Unsupported .sav dictionary record type: {other}"));
            }
        }
    }

    if vars.is_empty() {
        return Err("No variables found in .sav file.".into());
    }
    // Join the pieces of long text back into one variable
    for (short, width) in long_widths {
        let Some(i) = vars.iter().position(|v| v.var_type > 0 && v.short_name.to_uppercase() == short) else {
            continue;
        };
        let end = i + piece_count(width);
        if width > PIECE && end <= vars.len() && vars[i..end].iter().all(|v| v.var_type > 0) {
            vars[i].width_slots = vars[i..end].iter().map(|v| v.width_slots).sum();
            vars[i].var_type = width as i32;
            vars.drain(i + 1..end);
        }
    }
    for (name, pairs) in long_labels {
        if let Some(v) = vars.iter_mut().find(|v| v.long_name == name || v.short_name == name) {
            v.value_labels.extend(pairs);
        }
    }
    for (name, codes) in long_missing {
        if let Some(v) = vars.iter_mut().find(|v| v.long_name == name || v.short_name == name) {
            v.missing_codes.extend(codes);
        }
    }

    // Prepare columnar storage
    let mut columns: Vec<ColumnData> = vars
        .iter()
        .map(|v| {
            if v.var_type == 0 {
                ColumnData::Numeric(Vec::new())
            } else {
                ColumnData::Text(Vec::new())
            }
        })
        .collect();

    // Decode data cases
    let total_slots: usize = vars.iter().map(|v| v.width_slots).sum();
    let slots_per_case = if nominal_case_size > 0 { nominal_case_size } else { total_slots };
    let mut n_rows = 0usize;

    if compression == 0 {
        while cur.remaining() >= slots_per_case * 8 {
            if ncases_hdr >= 0 && n_rows >= ncases_hdr as usize {
                break;
            }
            for (vi, v) in vars.iter().enumerate() {
                if v.var_type == 0 {
                    let val = cur.read_f64()?;
                    let opt = if !val.is_finite() || (val - sysmis_val).abs() < 1e300 || val <= -1e300 {
                        None
                    } else {
                        Some(val)
                    };
                    if let ColumnData::Numeric(ref mut vec) = columns[vi] {
                        vec.push(opt);
                    }
                } else {
                    let raw = cur.read_bytes(v.width_slots * 8)?;
                    let s = text(&v.text_bytes(raw)).trim_end().to_string();
                    if let ColumnData::Text(ref mut vec) = columns[vi] {
                        vec.push(if s.is_empty() { None } else { Some(s) });
                    }
                }
            }
            n_rows += 1;
        }
    } else if compression == 1 || compression == 2 {
        // For ZLIB compression (mode 2 / .zsav), inflate all ZLIB blocks into the standard mode-1 bytecode stream.
        let decompressed_buf: Vec<u8>;
        let big_end = cur.big_endian;
        let mut stream_cur = if compression == 2 {
            const MAX_ZSAV_DECOMPRESSED_BYTES: usize = 512 * 1024 * 1024;
            let _zheader_ofs = cur.read_i64()?;
            let ztrailer_ofs_raw = cur.read_i64()?;
            let _ztrailer_len = cur.read_i64()?;
            if ztrailer_ofs_raw < 0 {
                return Err("Corrupt ZLIB trailer offset in .sav file.".into());
            }
            let ztrailer_ofs = usize::try_from(ztrailer_ofs_raw)
                .map_err(|_| "Corrupt ZLIB trailer offset in .sav file.".to_string())?;
            let trailer_end = ztrailer_ofs
                .checked_add(24)
                .ok_or_else(|| "Corrupt ZLIB trailer offset in .sav file.".to_string())?;
            if trailer_end > bytes.len() {
                return Err("Corrupt ZLIB trailer offset in .sav file.".into());
            }
            let mut tcur = Cursor { buf: bytes, pos: ztrailer_ofs, big_endian: big_end };
            let _zbias = tcur.read_i64()?;
            let _zzero = tcur.read_i64()?;
            let _block_size = tcur.read_i32()?;
            let n_blocks = tcur.read_i32()?.max(0) as usize;
            let mut out_raw = Vec::new();
            for _ in 0..n_blocks {
                let _uncomp_ofs = tcur.read_i64()?;
                let comp_ofs_raw = tcur.read_i64()?;
                let _uncomp_sz = tcur.read_i32()?;
                let comp_sz = tcur.read_i32()?.max(0) as usize;
                if comp_ofs_raw < 0 {
                    return Err("Corrupt ZLIB block bounds in .sav file.".into());
                }
                let comp_ofs = usize::try_from(comp_ofs_raw)
                    .map_err(|_| "Corrupt ZLIB block bounds in .sav file.".to_string())?;
                let comp_end = comp_ofs
                    .checked_add(comp_sz)
                    .ok_or_else(|| "Corrupt ZLIB block bounds in .sav file.".to_string())?;
                if comp_end > bytes.len() {
                    return Err("Corrupt ZLIB block bounds in .sav file.".into());
                }
                let remaining_budget = MAX_ZSAV_DECOMPRESSED_BYTES.saturating_sub(out_raw.len());
                let dec = ZlibDecoder::new(&bytes[comp_ofs..comp_end]);
                dec.take((remaining_budget as u64).saturating_add(1))
                    .read_to_end(&mut out_raw)
                    .map_err(|e| format!("ZLIB decompression failed: {e}"))?;
                if out_raw.len() > MAX_ZSAV_DECOMPRESSED_BYTES {
                    return Err(
                        "Decompressed .zsav stream exceeds 512 MB safety limit.".into(),
                    );
                }
            }
            decompressed_buf = out_raw;
            Cursor { buf: &decompressed_buf, pos: 0, big_endian: big_end }
        } else {
            Cursor { buf: bytes, pos: cur.pos, big_endian: big_end }
        };

        // Bytecode-compressed data reader
        let mut ctrl = [0u8; 8];
        let mut ctrl_idx = 8usize;

        type SlotVal = (Option<f64>, [u8; 8]);
        let mut next_slot = |c: &mut Cursor| -> Result<Option<SlotVal>, String> {
            loop {
                if ctrl_idx >= 8 {
                    if c.remaining() < 8 {
                        return Ok(None);
                    }
                    ctrl.copy_from_slice(c.read_bytes(8)?);
                    ctrl_idx = 0;
                }
                let code = ctrl[ctrl_idx];
                ctrl_idx += 1;
                match code {
                    0 => continue,
                    1..=251 => {
                        let v = (code as f64) - bias;
                        let b = if c.big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
                        return Ok(Some((Some(v), b)));
                    }
                    252 => {
                        return Ok(None);
                    }
                    253 => {
                        if c.remaining() < 8 {
                            return Ok(None);
                        }
                        let raw: [u8; 8] = c
                            .read_bytes(8)?
                            .try_into()
                            .map_err(|_| "Unexpected compressed 8-byte block length".to_string())?;
                        let v = if c.big_endian { f64::from_be_bytes(raw) } else { f64::from_le_bytes(raw) };
                        let opt = if !v.is_finite() || (v - sysmis_val).abs() < 1e300 || v <= -1e300 {
                            None
                        } else {
                            Some(v)
                        };
                        return Ok(Some((opt, raw)));
                    }
                    254 => return Ok(Some((None, *b"        "))),
                    255 => return Ok(Some((None, [0u8; 8]))),
                }
            }
        };

        loop {
            if ncases_hdr >= 0 && n_rows >= ncases_hdr as usize {
                break;
            }
            let mut row_slots: Vec<(Option<f64>, [u8; 8])> = Vec::with_capacity(slots_per_case);
            let mut hit_eof = false;
            for _ in 0..slots_per_case {
                match next_slot(&mut stream_cur)? {
                    Some(s) => row_slots.push(s),
                    None => { hit_eof = true; break; }
                }
            }
            if hit_eof || row_slots.len() < total_slots {
                break;
            }
            let mut pos = 0;
            for (vi, v) in vars.iter().enumerate() {
                if v.var_type == 0 {
                    if let ColumnData::Numeric(ref mut vec) = columns[vi] {
                        vec.push(row_slots[pos].0);
                    }
                    pos += 1;
                } else {
                    let mut buf = Vec::with_capacity(v.width_slots * 8);
                    for _ in 0..v.width_slots {
                        buf.extend_from_slice(&row_slots[pos].1);
                        pos += 1;
                    }
                    let s = text(&v.text_bytes(&buf)).trim_end().to_string();
                    if let ColumnData::Text(ref mut vec) = columns[vi] {
                        vec.push(if s.is_empty() { None } else { Some(s) });
                    }
                }
            }
            n_rows += 1;
        }
    } else {
        return Err(format!("Unsupported .sav compression mode: {compression} (only 0, 1, and 2 supported)."));
    }

    // Dates become readable text, unless a value is out of the calendar's range
    for (v, col) in vars.iter_mut().zip(columns.iter_mut()) {
        let ColumnData::Numeric(vals) = &*col else { continue };
        if !is_date_format(v.format) {
            continue;
        }
        let texts: Vec<Option<String>> = vals.iter().map(|o| o.and_then(|s| date_text(v.format, s))).collect();
        if texts.iter().zip(vals).any(|(t, s)| t.is_none() && s.is_some()) {
            continue;
        }
        let as_date = |code: &String| code.parse::<f64>().ok().and_then(|s| date_text(v.format, s)).unwrap_or(code.clone());
        v.missing_codes = v.missing_codes.iter().map(as_date).collect();
        v.value_labels = v.value_labels.iter().map(|(k, l)| (as_date(k), l.clone())).collect();
        v.measure = Measure::Nominal;
        v.decimals = 0;
        v.var_type = 1;
        *col = ColumnData::Text(texts);
    }

    let variables: Vec<VariableMeta> = vars
        .into_iter()
        .map(|v| VariableMeta {
            name: v.long_name,
            var_type: if v.var_type == 0 { VarType::Numeric } else { VarType::Text },
            decimals: v.decimals,
            label: v.label,
            value_labels: v.value_labels,
            missing_codes: v.missing_codes,
            measure: v.measure,
        })
        .collect();

    Ok(Dataset {
        variables,
        columns,
        n_rows,
    })
}

/// Truncates a UTF-8 string cleanly at a character boundary so it fits in <= `max_bytes`.
fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &[u8] {
    if s.len() <= max_bytes {
        return s.as_bytes();
    }
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        let next = idx + ch.len_utf8();
        if next > max_bytes {
            break;
        }
        end = next;
    }
    &s.as_bytes()[..end]
}

fn pad_ascii(s: &str, len: usize) -> Vec<u8> {
    let mut b = truncate_utf8_bytes(s, len).to_vec();
    while b.len() < len {
        b.push(b' ');
    }
    b
}

/// Missing values a .sav variable can hold: three single codes, or one range plus one single code;
/// for text, codes of up to 8 bytes. Returns them (with `true` for a range) and the codes left out.
#[allow(clippy::type_complexity)]
fn storable_missing(meta: &VariableMeta) -> ((Vec<[u8; 8]>, bool), Vec<String>) {
    let mut slots: Vec<[u8; 8]> = Vec::new();
    let mut left_out = Vec::new();
    let mut is_range = false;
    if meta.var_type == VarType::Numeric {
        if let Some((lo, hi)) = meta.missing_codes.iter().find_map(|c| parse_missing_range(c)) {
            slots.push((if lo.is_finite() { lo } else { LOWEST_F64 }).to_le_bytes());
            slots.push((if hi.is_finite() { hi } else { f64::MAX }).to_le_bytes());
            is_range = true;
        }
        let mut range_used = false;
        for code in &meta.missing_codes {
            if parse_missing_range(code).is_some() && !std::mem::replace(&mut range_used, true) {
                continue;
            }
            match Dataset::parse_number(code) {
                Some(v) if slots.len() < 3 => slots.push(v.to_le_bytes()),
                _ => left_out.push(code.clone()),
            }
        }
    } else {
        for code in &meta.missing_codes {
            if code.len() <= 8 && slots.len() < 3 {
                let mut slot = [b' '; 8];
                slot[..code.len()].copy_from_slice(code.as_bytes());
                slots.push(slot);
            } else {
                left_out.push(code.clone());
            }
        }
    }
    ((slots, is_range), left_out)
}

/// What a .sav file has no room for, in words for the user.
pub fn sav_losses(ds: &Dataset) -> Vec<String> {
    let mut notes = Vec::new();
    for (meta, col) in ds.variables.iter().zip(&ds.columns) {
        let left_out = storable_missing(meta).1;
        if !left_out.is_empty() {
            notes.push(format!(
                "'{}': a .sav file has no room for all its missing codes, so {} became ordinary values",
                meta.name,
                left_out.join(", ")
            ));
        }
        if let ColumnData::Text(v) = col {
            let cut = v.iter().flatten().filter(|s| s.len() > MAX_TEXT).count();
            if cut > 0 {
                notes.push(format!("'{}': {cut} very long text(s) were shortened", meta.name));
            }
        }
    }
    notes
}

/// Pure-Rust writer for standards-compliant SPSS System Files (.sav) returning raw bytes.
/// Preserves long variable names (subtype 13), variable labels, missing value codes,
/// value labels (1 ⇄ A), decimals, measurement levels (subtype 11), and numeric/text data.
pub fn write_sav_bytes(ds: &Dataset) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    let push_i32 = |buf: &mut Vec<u8>, v: i32| buf.extend_from_slice(&v.to_le_bytes());
    let push_f64 = |buf: &mut Vec<u8>, v: f64| buf.extend_from_slice(&v.to_le_bytes());

    // Precompute string widths & guaranteed-unique uppercase <= 8-char short names
    struct WriteMeta {
        short_name: String,
        str_width: usize, // 0 for numeric, >=8 for text
        /// Short name, width and 8-byte slots of every stored piece; text over 255 bytes has several.
        pieces: Vec<(String, usize, usize)>,
        slot_1based: i32,
    }
    let mut wmetas: Vec<WriteMeta> = Vec::with_capacity(ds.variables.len());
    let mut used_short: HashSet<String> = HashSet::with_capacity(ds.variables.len());
    let mut next_slot = 1i32;

    for (i, meta) in ds.variables.iter().enumerate() {
        let raw_base: String = meta
            .name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect::<String>()
            .to_uppercase();
        let valid_start = raw_base
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic());
        let mut candidate = if valid_start && raw_base.len() <= 8 {
            raw_base.clone()
        } else if valid_start {
            format!("{}{}", &raw_base[..4], i + 1)
        } else {
            format!("V{:04}", i + 1)
        };
        if candidate.len() > 8 {
            candidate = format!("V{:07}", i + 1);
        }
        let mut suffix = 1usize;
        while !used_short.insert(candidate.clone()) {
            let suf = suffix.to_string();
            let prefix_len = 8usize.saturating_sub(suf.len());
            let prefix = if valid_start {
                &raw_base[..raw_base.len().min(prefix_len)]
            } else {
                "V"
            };
            candidate = format!("{prefix}{suf}");
            suffix += 1;
        }
        let short_name = candidate;
        let str_width = match &ds.columns[i] {
            ColumnData::Numeric(_) => 0,
            ColumnData::Text(vec) => {
                let longest = vec.iter().flatten().map(|s| s.len()).max().unwrap_or(8).clamp(8, MAX_TEXT);
                if longest > PIECE { longest } else { (longest.div_ceil(8) * 8).min(PIECE) }
            }
        };
        let n_pieces = piece_count(str_width);
        let mut pieces = Vec::with_capacity(n_pieces);
        for p in 0..n_pieces {
            let width = if p + 1 < n_pieces { PIECE } else { str_width - p * PIECE_WIDTH };
            let name = if p == 0 {
                short_name.clone()
            } else {
                // Any unused name will do: readers find the pieces by their order
                (i * 200 + p..)
                    .map(|n| format!("P{n:X}"))
                    .find(|n| used_short.insert(n.clone()))
                    .unwrap_or_default()
            };
            pieces.push((name, width, width.div_ceil(8).max(1)));
        }
        let slots: usize = pieces.iter().map(|p| p.2).sum();
        wmetas.push(WriteMeta {
            short_name,
            str_width,
            pieces,
            slot_1based: next_slot,
        });
        next_slot += slots as i32;
    }

    let nominal_case_size = next_slot - 1;

    // 1. Header Record (176 bytes)
    out.extend_from_slice(b"$FL2");
    out.extend_from_slice(&pad_ascii("@(#) SPSS DATA FILE SigmaStudio Desktop (Rust)", 60));
    push_i32(&mut out, 2); // layout_code = 2
    push_i32(&mut out, nominal_case_size);
    push_i32(&mut out, 0); // compression = 0 (uncompressed for maximum compatibility)
    push_i32(&mut out, 0); // weight_index
    push_i32(&mut out, ds.n_rows as i32);
    push_f64(&mut out, 100.0); // bias
    out.extend_from_slice(&pad_ascii("01 Dec 26", 9));
    out.extend_from_slice(&pad_ascii("12:00:00", 8));
    out.extend_from_slice(&pad_ascii("SigmaStudio Dataset", 64));
    out.extend_from_slice(&[0u8; 3]);

    // 2. Variable Records (type 2)
    for (i, meta) in ds.variables.iter().enumerate() {
        let wm = &wmetas[i];
        let is_num = wm.str_width == 0;
        let lbl_bytes = truncate_utf8_bytes(&meta.label, 255);
        let has_lbl = if lbl_bytes.is_empty() { 0 } else { 1 };
        let (missing_slots, is_range) = if wm.str_width <= 8 { storable_missing(meta).0 } else { (Vec::new(), false) };
        let n_missing = missing_slots.len() as i32 * if is_range { -1 } else { 1 };

        for (p, (piece_name, width, slots)) in wm.pieces.iter().enumerate() {
            let has_lbl = if p == 0 { has_lbl } else { 0 };
            let fmt: i32 = if is_num {
                (5 << 16) | (10 << 8) | (meta.decimals as i32 & 0xFF)
            } else {
                (1 << 16) | ((*width as i32) << 8)
            };

            push_i32(&mut out, 2);
            push_i32(&mut out, *width as i32);
            push_i32(&mut out, has_lbl);
            push_i32(&mut out, n_missing);
            push_i32(&mut out, fmt);
            push_i32(&mut out, fmt);
            out.extend_from_slice(&pad_ascii(piece_name, 8));

            if has_lbl == 1 {
                push_i32(&mut out, lbl_bytes.len() as i32);
                out.extend_from_slice(lbl_bytes);
                let pad = (4 - (lbl_bytes.len() % 4)) % 4;
                out.extend(std::iter::repeat_n(b' ', pad));
            }

            for slot in &missing_slots {
                out.extend_from_slice(slot);
            }

            // String continuation slots
            for _ in 1..*slots {
                push_i32(&mut out, 2);
                push_i32(&mut out, -1);
                push_i32(&mut out, 0);
                push_i32(&mut out, 0);
                push_i32(&mut out, 0);
                push_i32(&mut out, 0);
                out.extend_from_slice(b"        ");
            }
        }
    }

    // 3. Value Labels Records (type 3 + type 4)
    for (i, meta) in ds.variables.iter().enumerate() {
        if meta.value_labels.is_empty() {
            continue;
        }
        let wm = &wmetas[i];
        let is_num = wm.str_width == 0;
        if !is_num && wm.str_width > 8 {
            continue; // wider text goes to extension record 21 below
        }
        let mut valid_pairs: Vec<([u8; 8], String)> = Vec::new();
        for (k, v) in &meta.value_labels {
            if is_num {
                if let Some(num) = Dataset::parse_number(k) {
                    valid_pairs.push((num.to_le_bytes(), v.clone()));
                }
            } else {
                let padded = pad_ascii(k, 8);
                let mut b = [b' '; 8];
                b.copy_from_slice(&padded[..8]);
                valid_pairs.push((b, v.clone()));
            }
        }
        if valid_pairs.is_empty() {
            continue;
        }
        push_i32(&mut out, 3);
        push_i32(&mut out, valid_pairs.len() as i32);
        for (vb, txt) in &valid_pairs {
            out.extend_from_slice(vb);
            let tb = truncate_utf8_bytes(txt, 120);
            let tlen = tb.len();
            out.push(tlen as u8);
            out.extend_from_slice(tb);
            let rem = (1 + tlen) % 8;
            if rem != 0 {
                out.extend(std::iter::repeat_n(b' ', 8 - rem));
            }
        }
        push_i32(&mut out, 4);
        push_i32(&mut out, 1);
        push_i32(&mut out, wm.slot_1based);
    }

    // 4. Machine Integer Info (type 7, subtype 3)
    push_i32(&mut out, 7);
    push_i32(&mut out, 3);
    push_i32(&mut out, 4);
    push_i32(&mut out, 8);
    for v in [1, 0, 0, -1, 2, 1, 2, 65001] {
        push_i32(&mut out, v);
    }

    // 5. Machine Float Info (type 7, subtype 4)
    push_i32(&mut out, 7);
    push_i32(&mut out, 4);
    push_i32(&mut out, 8);
    push_i32(&mut out, 3);
    push_f64(&mut out, SYSMIS_F64);
    push_f64(&mut out, f64::MAX);
    push_f64(&mut out, LOWEST_F64);

    // 6. Display Parameters (type 7, subtype 11 — Measure)
    push_i32(&mut out, 7);
    push_i32(&mut out, 11);
    push_i32(&mut out, 4);
    push_i32(&mut out, (wmetas.iter().map(|w| w.pieces.len()).sum::<usize>() * 3) as i32);
    for (meta, wm) in ds.variables.iter().zip(&wmetas) {
        let m_code = match meta.measure {
            Measure::Nominal => 1,
            Measure::Ordinal => 2,
            Measure::Scale => 3,
        };
        for _ in &wm.pieces {
            push_i32(&mut out, m_code);
            push_i32(&mut out, 10); // column display width
            push_i32(&mut out, if meta.var_type == VarType::Numeric { 1 } else { 0 });
        }
    }

    // 7. Long Variable Names (type 7, subtype 13)
    let long_map: String = ds
        .variables
        .iter()
        .enumerate()
        .map(|(i, m)| format!("{}={}", wmetas[i].short_name, m.name))
        .collect::<Vec<_>>()
        .join("\t");
    let lb = long_map.as_bytes();
    push_i32(&mut out, 7);
    push_i32(&mut out, 13);
    push_i32(&mut out, 1);
    push_i32(&mut out, lb.len() as i32);
    out.extend_from_slice(lb);

    // Extension records carry a block of bytes
    let extension = |out: &mut Vec<u8>, subtype: i32, data: &[u8]| {
        if !data.is_empty() {
            for v in [7, subtype, 1, data.len() as i32] {
                push_i32(out, v);
            }
            out.extend_from_slice(data);
        }
    };
    let push_text = |buf: &mut Vec<u8>, t: &[u8]| {
        push_i32(buf, t.len() as i32);
        buf.extend_from_slice(t);
    };

    // Widths of text over 255 bytes (subtype 14); labels and missing values of text wider than 8 (21, 22)
    let mut widths = Vec::new();
    let mut labels = Vec::new();
    let mut missing = Vec::new();
    for (meta, wm) in ds.variables.iter().zip(&wmetas) {
        if wm.str_width > PIECE {
            widths.extend_from_slice(format!("{}={:05}\0\t", wm.short_name, wm.str_width).as_bytes());
        }
        if wm.str_width <= 8 {
            continue;
        }
        if !meta.value_labels.is_empty() {
            push_text(&mut labels, meta.name.as_bytes());
            push_i32(&mut labels, wm.str_width as i32);
            push_i32(&mut labels, meta.value_labels.len() as i32);
            for (k, v) in &meta.value_labels {
                push_text(&mut labels, &pad_ascii(k, wm.str_width));
                push_text(&mut labels, truncate_utf8_bytes(v, 120));
            }
        }
        let codes = storable_missing(meta).0 .0;
        if !codes.is_empty() {
            push_text(&mut missing, meta.name.as_bytes());
            missing.push(codes.len() as u8);
            push_i32(&mut missing, 8);
            codes.iter().for_each(|c| missing.extend_from_slice(c));
        }
    }
    extension(&mut out, 14, &widths);
    extension(&mut out, 21, &labels);
    extension(&mut out, 22, &missing);

    // 8. Character Encoding (type 7, subtype 20 = UTF-8)
    let enc = b"UTF-8";
    push_i32(&mut out, 7);
    push_i32(&mut out, 20);
    push_i32(&mut out, 1);
    push_i32(&mut out, enc.len() as i32);
    out.extend_from_slice(enc);

    // 9. Dictionary Termination (type 999)
    push_i32(&mut out, 999);
    push_i32(&mut out, 0);

    // 10. Uncompressed Data Records
    for r in 0..ds.n_rows {
        for (i, col) in ds.columns.iter().enumerate() {
            let wm = &wmetas[i];
            match col {
                ColumnData::Numeric(v) => {
                    let val = v.get(r).copied().flatten().unwrap_or(SYSMIS_F64);
                    push_f64(&mut out, if val.is_finite() { val } else { SYSMIS_F64 });
                }
                ColumnData::Text(v) => {
                    let s = v.get(r).and_then(|o| o.as_deref()).unwrap_or("");
                    let bytes = truncate_utf8_bytes(s, wm.str_width);
                    for (p, (_, _, slots)) in wm.pieces.iter().enumerate() {
                        let part = bytes.get(p * PIECE..).unwrap_or(&[]);
                        let part = &part[..part.len().min(PIECE)];
                        out.extend_from_slice(part);
                        out.extend(std::iter::repeat_n(b' ', slots * 8 - part.len()));
                    }
                }
            }
        }
    }

    Ok(out)
}

pub fn write_sav_file(ds: &Dataset, path: &Path) -> Result<(), String> {
    let out = write_sav_bytes(ds)?;
    fs::write(path, out).map_err(|e| format!("Failed to write .sav file: {e}"))?;
    Ok(())
}
