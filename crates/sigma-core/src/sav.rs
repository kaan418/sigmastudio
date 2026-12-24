use crate::dataset::{parse_missing_range, ColumnData, Dataset, Measure, VarType, VariableMeta};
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

#[derive(Clone)]
struct SavVarSlot {
    short_name: String,
    long_name: String,
    var_type: i32, // 0 = numeric, >0 = string width in bytes
    width_slots: usize,
    decimals: u8,
    label: String,
    value_labels: BTreeMap<String, String>,
    missing_codes: Vec<String>,
    measure: Measure,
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
                let short_name = String::from_utf8_lossy(name_raw).trim().to_string();

                let label = if has_label == 1 {
                    let lbl_len = cur.read_i32()?.max(0) as usize;
                    let raw_lbl = cur.read_bytes(lbl_len)?;
                    let pad = (4 - (lbl_len % 4)) % 4;
                    if pad > 0 { cur.skip(pad)?; }
                    String::from_utf8_lossy(raw_lbl).trim().to_string()
                } else {
                    String::new()
                };

                let mut missing_codes = Vec::new();
                let abs_miss = n_missing.unsigned_abs() as usize;
                if vtype > 0 {
                    // Text variables store each missing value as 8 padded characters
                    for _ in 0..abs_miss {
                        let code = String::from_utf8_lossy(cur.read_bytes(8)?).trim().to_string();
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
                    let txt = String::from_utf8_lossy(cur.read_bytes(len)?).trim().to_string();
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
                                        String::from_utf8_lossy(vb).trim().to_string()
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
                        let text = String::from_utf8_lossy(payload);
                        let mut map = HashMap::new();
                        for pair in text.split('\t') {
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
                    let s = String::from_utf8_lossy(&raw[..raw.len().min(v.var_type as usize)])
                        .trim_end()
                        .to_string();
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
                    let s = String::from_utf8_lossy(&buf[..buf.len().min(v.var_type as usize)])
                        .trim_end()
                        .to_string();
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
        slots: usize,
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
        let (str_width, slots) = match &ds.columns[i] {
            ColumnData::Numeric(_) => (0, 1),
            ColumnData::Text(vec) => {
                let max_len = vec
                    .iter()
                    .filter_map(|o| o.as_ref())
                    .map(|s| s.len())
                    .max()
                    .unwrap_or(8)
                    .clamp(8, 255);
                let sl = max_len.div_ceil(8);
                (sl * 8, sl)
            }
        };
        wmetas.push(WriteMeta {
            short_name,
            str_width,
            slots,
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
        // The format holds three single codes, or one range plus one single code
        let mut missing_slots: Vec<[u8; 8]> = Vec::new();
        let mut n_missing = 0i32;
        if is_num {
            let range = meta.missing_codes.iter().find_map(|c| parse_missing_range(c));
            if let Some((lo, hi)) = range {
                missing_slots.push((if lo.is_finite() { lo } else { LOWEST_F64 }).to_le_bytes());
                missing_slots.push((if hi.is_finite() { hi } else { f64::MAX }).to_le_bytes());
            }
            let singles = meta.missing_codes.iter().filter_map(|c| Dataset::parse_number(c));
            missing_slots.extend(singles.take(if range.is_some() { 1 } else { 3 }).map(f64::to_le_bytes));
            n_missing = missing_slots.len() as i32 * if range.is_some() { -1 } else { 1 };
        } else if wm.str_width == 8 {
            for code in meta.missing_codes.iter().filter(|c| c.len() <= 8).take(3) {
                let mut slot = [b' '; 8];
                slot[..code.len()].copy_from_slice(code.as_bytes());
                missing_slots.push(slot);
            }
            n_missing = missing_slots.len() as i32;
        }
        let fmt: i32 = if is_num {
            (5 << 16) | (10 << 8) | (meta.decimals as i32 & 0xFF)
        } else {
            (1 << 16) | ((wm.str_width as i32) << 8)
        };

        push_i32(&mut out, 2);
        push_i32(&mut out, wm.str_width as i32);
        push_i32(&mut out, has_lbl);
        push_i32(&mut out, n_missing);
        push_i32(&mut out, fmt);
        push_i32(&mut out, fmt);
        out.extend_from_slice(&pad_ascii(&wm.short_name, 8));

        if has_lbl == 1 {
            push_i32(&mut out, lbl_bytes.len() as i32);
            out.extend_from_slice(lbl_bytes);
            let pad = (4 - (lbl_bytes.len() % 4)) % 4;
            out.extend(std::iter::repeat_n(b' ', pad));
        }

        for slot in missing_slots {
            out.extend_from_slice(&slot);
        }

        // String continuation slots
        for _ in 1..wm.slots {
            push_i32(&mut out, 2);
            push_i32(&mut out, -1);
            push_i32(&mut out, 0);
            push_i32(&mut out, 0);
            push_i32(&mut out, 0);
            push_i32(&mut out, 0);
            out.extend_from_slice(b"        ");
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
            continue; // SPSS type-3 value labels apply to numeric or <=8-byte strings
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
    push_i32(&mut out, (ds.variables.len() * 3) as i32);
    for meta in &ds.variables {
        let m_code = match meta.measure {
            Measure::Nominal => 1,
            Measure::Ordinal => 2,
            Measure::Scale => 3,
        };
        push_i32(&mut out, m_code);
        push_i32(&mut out, 10); // column display width
        push_i32(&mut out, if meta.var_type == VarType::Numeric { 1 } else { 0 });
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
                    out.extend_from_slice(&pad_ascii(s, wm.str_width));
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
