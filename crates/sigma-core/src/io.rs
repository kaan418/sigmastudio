use crate::dataset::{ColumnData, Dataset, Measure, VariableMeta, MISSING_WORDS};
#[cfg(feature = "excel")]
use calamine::{open_workbook_auto_from_rs, Data, ExcelDateTime, Range, Reader, SheetType, SheetVisible};
use encoding_rs::{Encoding, WINDOWS_1254};
#[cfg(feature = "excel")]
use rust_xlsxwriter::Workbook;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

/// Decodes the bytes of an external text file: UTF-16 LE/BE when a BOM says so
/// (Excel "Unicode Text"), then UTF-8 (BOM optional), otherwise Windows-1254
/// (legacy Turkish Excel "CSV").
pub fn decode_text_bytes(bytes: &[u8]) -> String {
    if let Some((encoding, bom_len)) = Encoding::for_bom(bytes) {
        return encoding.decode_without_bom_handling(&bytes[bom_len..]).0.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => WINDOWS_1254.decode_without_bom_handling(bytes).0.into_owned(),
    }
}

pub fn read_csv_bytes(bytes: &[u8]) -> Result<Dataset, String> {
    read_csv_str(&decode_text_bytes(bytes))
}

/// Makes repeated column names unique (`score`, `score_2`), because analyses find a variable by
/// its name. Returns the new names, so the user can be told.
fn rename_repeated_headers(headers: &mut [String]) -> Vec<String> {
    let mut taken: HashSet<String> = headers.iter().cloned().collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut renamed = Vec::new();
    for h in headers.iter_mut() {
        if seen.insert(h.clone()) {
            continue;
        }
        let new_name = (2..).map(|n| format!("{h}_{n}")).find(|c| !taken.contains(c)).unwrap_or_default();
        taken.insert(new_name.clone());
        seen.insert(new_name.clone());
        renamed.push(new_name.clone());
        *h = new_name;
    }
    renamed
}

/// Turns the first row of a file into column names. Returns the names, whether that row is data
/// after all (a file without names), and what the user should know about it.
fn column_names(first_row: &[String], second_row: &[String], n_cols: usize) -> (Vec<String>, bool, Vec<String>) {
    let auto_name = |i: usize| format!("VAR{:02}", i + 1);
    let filled: Vec<&String> = first_row.iter().filter(|h| !h.is_empty()).collect();
    let numbers: Vec<f64> = filled.iter().filter_map(|h| Dataset::parse_number(h)).collect();
    let mut notes = Vec::new();
    if !filled.is_empty() && numbers.len() == filled.len() {
        // Numbers counting up by one (1, 2, 3) are names, and so are different years above values
        // that are not years; other numbers are data
        let counting = numbers.len() > 1 && numbers.windows(2).all(|w| w[1] - w[0] == 1.0);
        let is_year = |v: &f64| v.fract() == 0.0 && (1900.0..=2100.0).contains(v);
        let below: Vec<f64> = second_row.iter().filter_map(|v| Dataset::parse_number(v)).collect();
        let years = numbers.iter().enumerate().all(|(i, v)| is_year(v) && !numbers[..i].contains(v))
            && !below.is_empty()
            && !below.iter().all(is_year);
        if !counting && !years {
            notes.push(format!(
                "The first row holds only numbers, so it was kept as data and the columns were named {}...",
                auto_name(0)
            ));
            return ((0..n_cols).map(auto_name).collect(), true, notes);
        }
    }
    if !numbers.is_empty() {
        let shown: Vec<&str> = filled.iter().take(4).map(|h| h.as_str()).collect();
        notes.push(format!(
            "The first row was used as column names ({}). If it is data, add a row of names above it in the file",
            shown.join(", ")
        ));
    }
    let mut headers: Vec<String> = (0..n_cols)
        .map(|i| first_row.get(i).filter(|h| !h.is_empty()).cloned().unwrap_or_else(|| auto_name(i)))
        .collect();
    let renamed = rename_repeated_headers(&mut headers);
    if !renamed.is_empty() {
        notes.push(format!("Repeated column names were renamed: {}", renamed.join(", ")));
    }
    (headers, false, notes)
}

/// Values such as "NA" in a text column are marked as missing codes, so they stay visible in the
/// data but do not become a group of their own.
fn mark_missing_words(ds: &mut Dataset) -> Option<String> {
    let mut marked = Vec::new();
    for (meta, col) in ds.variables.iter_mut().zip(&ds.columns) {
        if let ColumnData::Text(v) = col {
            let found: Vec<&str> =
                MISSING_WORDS.into_iter().filter(|w| v.iter().any(|c| c.as_deref() == Some(*w))).collect();
            if !found.is_empty() {
                marked.push(format!("{} in {}", found.join(", "), meta.name));
                meta.missing_codes.extend(found.into_iter().map(String::from));
            }
        }
    }
    (!marked.is_empty()).then(|| format!("Marked as missing: {}", marked.join("; ")))
}

fn joined_notes(notes: Vec<String>) -> Option<String> {
    (!notes.is_empty()).then(|| notes.join(". "))
}

/// Never present in real data, so a single-column file is not split at all.
const NO_DELIMITER: u8 = 0x1f;

/// Splits off an Excel `sep=X` first line, returning the announced delimiter.
fn split_sep_line(text: &str) -> (Option<u8>, &str) {
    let end = text.find(['\r', '\n']).unwrap_or(text.len());
    let line = text[..end].trim_matches('"');
    let delimiter = match line.as_bytes() {
        [s, e, p, b'=', d @ (b',' | b';' | b'\t' | b'|')]
            if [*s, *e, *p].eq_ignore_ascii_case(b"sep") =>
        {
            *d
        }
        _ => return (None, text),
    };
    (Some(delimiter), text[end..].trim_start_matches(['\r', '\n']))
}

/// Picks tab, `;` or `,` by comparing how often each occurs outside quotes in the
/// header and in the following records. A delimiter must occur in the header; the
/// one whose count matches the header in the most records wins, ties going to
/// tab, then `;` (decimal commas), then `,`.
fn detect_delimiter(text: &str) -> u8 {
    // A stray opening quote would swallow the rest of the file; count again without quoting then.
    detect_delimiter_with(text, true).or_else(|| detect_delimiter_with(text, false)).unwrap_or(NO_DELIMITER)
}

fn detect_delimiter_with(text: &str, honor_quotes: bool) -> Option<u8> {
    const CANDIDATES: [u8; 3] = *b"\t;,";
    const SAMPLE_RECORDS: usize = 100;

    let mut records: Vec<[usize; 3]> = Vec::new();
    let mut counts = [0usize; 3];
    let mut has_content = false;
    let mut quoted = false;
    let mut field_start = true;
    let mut bytes = text.bytes().peekable();
    while let Some(b) = bytes.next() {
        if quoted {
            if b == b'"' && bytes.next_if_eq(&b'"').is_none() {
                quoted = false;
            }
            continue;
        }
        if b == b'\n' || b == b'\r' {
            if has_content {
                records.push(counts);
                if records.len() == SAMPLE_RECORDS {
                    break;
                }
            }
            counts = [0; 3];
            has_content = false;
            field_start = true;
            continue;
        }
        has_content = true;
        if let Some(i) = CANDIDATES.iter().position(|&d| d == b) {
            counts[i] += 1;
            field_start = true;
        } else if honor_quotes && b == b'"' && field_start {
            quoted = true;
            field_start = false;
        } else {
            field_start = false;
        }
    }
    if quoted {
        return None;
    }
    if has_content && records.len() < SAMPLE_RECORDS {
        records.push(counts);
    }

    let Some((header, rows)) = records.split_first() else {
        return Some(NO_DELIMITER);
    };
    let mut best = NO_DELIMITER;
    let mut best_score = None;
    for (i, &delimiter) in CANDIDATES.iter().enumerate() {
        if header[i] == 0 || (!rows.is_empty() && rows.iter().all(|r| r[i] == 0)) {
            continue;
        }
        let score = rows.iter().filter(|r| r[i] == header[i]).count();
        if best_score.is_none_or(|s| score > s) {
            best = delimiter;
            best_score = Some(score);
        }
    }
    Some(best)
}

pub fn read_csv_str(raw: &str) -> Result<Dataset, String> {
    read_csv_str_noted(raw).map(|(ds, _)| ds)
}

/// Like [`read_csv_bytes`], with a note for the user when column names had to change.
pub fn read_csv_bytes_noted(bytes: &[u8]) -> Result<(Dataset, Option<String>), String> {
    read_csv_str_noted(&decode_text_bytes(bytes))
}

fn read_csv_str_noted(raw: &str) -> Result<(Dataset, Option<String>), String> {
    let (announced, cleaned) = split_sep_line(raw.trim_start_matches('\u{feff}'));
    let delimiter = announced.unwrap_or_else(|| detect_delimiter(cleaned));

    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .has_headers(false)
        .from_reader(cleaned.as_bytes());
    let mut str_rows: Vec<Vec<String>> = Vec::new();
    for rec in rdr.records() {
        let r = rec.map_err(|e| format!("CSV row error: {e}"))?;
        str_rows.push(r.iter().map(|f| f.trim().to_string()).collect());
    }
    if str_rows.is_empty() {
        str_rows.push(Vec::new());
    }

    // Rows that are wider than the row of names keep their extra values in columns of their own
    let filled = |row: &Vec<String>| row.iter().rposition(|f| !f.is_empty()).map_or(0, |i| i + 1);
    let named = str_rows[0].len();
    let n_cols = str_rows.iter().map(filled).max().unwrap_or(0).max(named);
    let (headers, first_is_data, mut notes) =
        column_names(&str_rows[0], str_rows.get(1).map_or(&[], Vec::as_slice), n_cols);
    if n_cols > named {
        let row = str_rows.iter().position(|r| filled(r) > named).unwrap_or(0) + 1;
        let delimiter_hint = if delimiter == b',' {
            ". If those are decimal commas, save the file with ; between the columns"
        } else {
            ""
        };
        notes.push(format!(
            "Row {row} has more values than there are column names; the extra ones are in {}{delimiter_hint}",
            headers[named..].join(", ")
        ));
    }
    if !first_is_data {
        str_rows.remove(0);
    }
    for row in &mut str_rows {
        row.resize(n_cols, String::new());
    }

    let mut ds = build_dataset_from_strings(headers, str_rows);
    notes.extend(mark_missing_words(&mut ds));
    Ok((ds, joined_notes(notes)))
}

pub fn read_csv_file(path: &Path) -> Result<Dataset, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read CSV: {e}"))?;
    read_csv_bytes(&bytes)
}

pub fn write_csv_string(ds: &Dataset) -> Result<String, String> {
    write_csv_with(ds, false)
}

/// `decimal_comma` writes `3,5;4,25` as spreadsheets expect where a comma is the decimal sign.
fn write_csv_with(ds: &Dataset, decimal_comma: bool) -> Result<String, String> {
    let delimiter = if decimal_comma { b';' } else { b',' };
    let headers: Vec<&str> = ds.variables.iter().map(|v| v.name.as_str()).collect();
    // A lone column called "Boy, cm" must not look like two columns when the file is opened again
    let quote_name = headers.len() == 1 && headers[0].contains([',', ';', '\t']);
    let mut head = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .quote_style(if quote_name { csv::QuoteStyle::Always } else { csv::QuoteStyle::Necessary })
        .from_writer(Vec::new());
    head.write_record(&headers)
        .map_err(|e| format!("CSV write error: {e}"))?;
    let head = head
        .into_inner()
        .map_err(|e| format!("CSV flush error: {e}"))?;
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(head);
    for r in 0..ds.n_rows {
        let rec: Vec<String> = ds
            .columns
            .iter()
            .map(|c| match c {
                ColumnData::Numeric(_) if decimal_comma => c.raw_string(r).replace('.', ","),
                _ => c.raw_string(r),
            })
            .collect();
        wtr.write_record(&rec)
            .map_err(|e| format!("CSV row write error: {e}"))?;
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| format!("CSV flush error: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("CSV UTF-8 error: {e}"))
}

pub fn write_csv_file(ds: &Dataset, path: &Path) -> Result<(), String> {
    write_csv_file_for(ds, path, false)
}

/// Writes a CSV file that opens correctly in this computer's spreadsheet program: with `;` and
/// decimal commas where those are customary, and marked as UTF-8 when it has non-English letters.
pub fn write_csv_file_for(ds: &Dataset, path: &Path, decimal_comma: bool) -> Result<(), String> {
    let mut text = write_csv_with(ds, decimal_comma)?;
    if !text.is_ascii() {
        text.insert(0, '\u{feff}');
    }
    fs::write(path, text.as_bytes()).map_err(|e| format!("Failed to create CSV: {e}"))
}

/// A worksheet the user can open.
#[cfg(feature = "excel")]
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ExcelSheet {
    pub name: String,
    /// Rows below the header row.
    pub rows: usize,
    pub cols: usize,
}

/// Visible worksheets that hold data, in workbook order.
#[cfg(feature = "excel")]
pub fn list_excel_sheets(path: &Path) -> Result<Vec<ExcelSheet>, String> {
    list_excel_sheets_bytes(&read_excel_file(path)?)
}

#[cfg(feature = "excel")]
fn read_excel_file(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("Failed to open Excel: {e}"))
}

/// The text of a file that only carries an Excel ending: some programs save tab-separated text as
/// `.xls` or `.xlsx`. `None` for a real workbook.
#[cfg(feature = "excel")]
fn text_named_excel(bytes: &[u8]) -> Result<Option<String>, String> {
    const ZIP: &[u8] = b"PK\x03\x04";
    const OLE: &[u8] = &[0xd0, 0xcf, 0x11, 0xe0];
    if [ZIP, OLE].iter().any(|magic| bytes.starts_with(magic)) {
        return Ok(None);
    }
    let text = decode_text_bytes(bytes);
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if start.is_empty() {
        return Err("This file is empty.".into());
    }
    if start.starts_with('<') {
        return Err("This file has an Excel ending but holds a web page or XML. Open it in Excel and save it as .xlsx first.".into());
    }
    if text.contains('\0') {
        return Err("This file has an Excel ending but is not an Excel workbook, or it is damaged.".into());
    }
    Ok(Some(text))
}

/// Like [`list_excel_sheets`], for a file already in memory. Empty for a text file with an Excel ending.
#[cfg(feature = "excel")]
pub fn list_excel_sheets_bytes(bytes: &[u8]) -> Result<Vec<ExcelSheet>, String> {
    if text_named_excel(bytes)?.is_some() {
        return Ok(Vec::new());
    }
    let mut wb = open_workbook_auto_from_rs(std::io::Cursor::new(bytes))
        .map_err(|e| format!("Failed to open Excel: {e}"))?;
    let names: Vec<String> = wb
        .sheets_metadata()
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet && s.visible == SheetVisible::Visible)
        .map(|s| s.name.clone())
        .collect();
    let mut sheets = Vec::new();
    for name in names {
        let range = wb.worksheet_range(&name).map_err(|e| format!("Failed to read sheet '{name}': {e}"))?;
        if !range.is_empty() {
            let (rows, cols) = range.get_size();
            let row = |i: usize| -> Vec<String> { range.rows().nth(i).unwrap_or(&[]).iter().map(cell_to_string).collect() };
            let has_names = !column_names(&row(0), &row(1), cols).1;
            sheets.push(ExcelSheet { name, rows: rows - usize::from(has_names), cols });
        }
    }
    Ok(sheets)
}

/// Reads the first worksheet that holds data.
#[cfg(feature = "excel")]
pub fn read_xlsx_file(path: &Path) -> Result<Dataset, String> {
    read_xlsx_file_noted(path, None).map(|(ds, _)| ds)
}

/// Reads the named worksheet (or the first one with data), with a note for the user when column
/// names had to change.
#[cfg(feature = "excel")]
pub fn read_xlsx_file_noted(path: &Path, sheet: Option<&str>) -> Result<(Dataset, Option<String>), String> {
    read_xlsx_bytes_noted(&read_excel_file(path)?, sheet)
}

/// Like [`read_xlsx_file_noted`], for a file already in memory.
#[cfg(feature = "excel")]
pub fn read_xlsx_bytes_noted(bytes: &[u8], sheet: Option<&str>) -> Result<(Dataset, Option<String>), String> {
    if let Some(text) = text_named_excel(bytes)? {
        let (ds, note) = read_csv_str_noted(&text)?;
        let mut notes = vec!["This file has an Excel ending but holds plain text, so it was read as text".to_string()];
        notes.extend(note);
        return Ok((ds, joined_notes(notes)));
    }
    let sheet_name = match sheet {
        Some(name) => name.to_string(),
        None => list_excel_sheets_bytes(bytes)?
            .into_iter()
            .next()
            .map(|s| s.name)
            .ok_or_else(|| "Excel workbook has no sheet with data".to_string())?,
    };
    let mut wb = open_workbook_auto_from_rs(std::io::Cursor::new(bytes))
        .map_err(|e| format!("Failed to open Excel: {e}"))?;
    let range = wb
        .worksheet_range(&sheet_name)
        .map_err(|e| format!("Failed to read sheet: {e}"))?;
    dataset_from_range(&range)
}

#[cfg(feature = "excel")]
fn dataset_from_range(range: &Range<Data>) -> Result<(Dataset, Option<String>), String> {
    let mut rows_iter = range.rows().peekable();
    let first: Vec<String> = rows_iter
        .peek()
        .ok_or_else(|| "Excel sheet is empty".to_string())?
        .iter()
        .map(cell_to_string)
        .collect();
    let second: Vec<String> = range.rows().nth(1).unwrap_or(&[]).iter().map(cell_to_string).collect();
    let (headers, first_is_data, mut notes) = column_names(&first, &second, first.len());
    if !first_is_data {
        rows_iter.next();
    }

    let mut str_rows: Vec<Vec<String>> = Vec::new();
    let mut numbers: Vec<Vec<Option<f64>>> = Vec::new();
    for row in rows_iter {
        let r: Vec<String> = row.iter().map(cell_to_string).collect();
        if r.iter().all(|s| s.is_empty()) {
            continue;
        }
        str_rows.push(r);
        numbers.push(row.iter().map(cell_number).collect());
    }

    let mut ds = build_dataset(headers, str_rows, |r, c| numbers[r].get(c).copied().flatten());
    notes.extend(mark_missing_words(&mut ds));
    Ok((ds, joined_notes(notes)))
}

/// A cell that already is a number, whatever the text cells around it look like.
#[cfg(feature = "excel")]
fn cell_number(cell: &Data) -> Option<f64> {
    match cell {
        Data::Float(f) => Some(*f).filter(|v| v.is_finite()),
        Data::Int(i) => Some(*i as f64),
        _ => None,
    }
}

#[cfg(feature = "excel")]
pub fn write_xlsx_file(ds: &Dataset, path: &Path) -> Result<(), String> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    for (c, meta) in ds.variables.iter().enumerate() {
        ws.write_string(0, c as u16, &meta.name)
            .map_err(|e| format!("XLSX header error: {e}"))?;
    }
    for r in 0..ds.n_rows {
        for (c, col) in ds.columns.iter().enumerate() {
            match col {
                ColumnData::Numeric(v) => {
                    if let Some(val) = v[r] {
                        if val.is_finite() {
                            ws.write_number((r + 1) as u32, c as u16, val)
                                .map_err(|e| format!("XLSX write error: {e}"))?;
                        }
                    }
                }
                ColumnData::Text(v) => {
                    if let Some(ref s) = v[r] {
                        ws.write_string((r + 1) as u32, c as u16, s)
                            .map_err(|e| format!("XLSX write error: {e}"))?;
                    }
                }
            }
        }
    }
    wb.save(path).map_err(|e| format!("Failed to save XLSX: {e}"))?;
    Ok(())
}

pub fn read_project_file(path: &Path) -> Result<Dataset, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Failed to read project: {e}"))?;
    serde_json::from_str::<Dataset>(&raw)
        .map_err(|e| format!("Invalid .sigmastudio file: {e}"))?
        .checked()
}

pub fn write_project_file(ds: &Dataset, path: &Path) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(ds).map_err(|e| format!("Serialize error: {e}"))?;
    fs::write(path, raw).map_err(|e| format!("Failed to save project: {e}"))
}

/// Loads the deterministic golden sample dataset (JSON grid format exported from Python v5.0).
pub fn load_golden_grid_json(raw_json: &str) -> Result<Dataset, String> {
    #[derive(serde::Deserialize)]
    struct GoldenVar {
        #[allow(dead_code)]
        name: String,
        #[serde(default)]
        label: String,
        #[serde(default)]
        decimals: u8,
        #[serde(default)]
        values: BTreeMap<String, String>,
    }
    #[derive(serde::Deserialize)]
    struct GoldenGrid {
        columns: Vec<String>,
        variables: Vec<GoldenVar>,
        rows: Vec<Vec<serde_json::Value>>,
    }

    let g: GoldenGrid = serde_json::from_str(raw_json).map_err(|e| format!("JSON error: {e}"))?;
    let str_rows: Vec<Vec<String>> = g
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|v| match v {
                    serde_json::Value::Null => String::new(),
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    other => other.to_string(),
                })
                .collect()
        })
        .collect();

    let mut ds = build_dataset_from_strings(g.columns, str_rows);
    for (i, gv) in g.variables.into_iter().enumerate() {
        if let Some(meta) = ds.variables.get_mut(i) {
            meta.label = gv.label;
            meta.decimals = gv.decimals;
            if !gv.values.is_empty() {
                meta.value_labels = gv.values;
                meta.measure = Measure::Nominal;
            }
        }
    }
    Ok(ds)
}

#[cfg(feature = "excel")]
fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => excel_number(*f),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => excel_date(dt),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(_) => String::new(),
    }
}

#[cfg(feature = "excel")]
fn excel_number(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e14 {
        format!("{}", f as i64)
    } else {
        format!("{f}")
    }
}

/// Dates as `2026-12-24`, `2026-12-24 14:30` or `14:30`, which also sort correctly as text.
/// Elapsed times (`[h]:mm`) stay numbers, in days.
#[cfg(feature = "excel")]
fn excel_date(dt: &ExcelDateTime) -> String {
    let serial = dt.as_f64();
    if dt.is_duration() || serial < 0.0 {
        return excel_number(serial);
    }
    // Rounded to the millisecond, date and time together
    let (year, month, day, hour, min, sec, _) = dt.to_ymd_hms_milli();
    let time = if sec == 0 {
        format!("{hour:02}:{min:02}")
    } else {
        format!("{hour:02}:{min:02}:{sec:02}")
    };
    if serial < 1.0 {
        time
    } else if (hour, min, sec) == (0, 0, 0) {
        format!("{year:04}-{month:02}-{day:02}")
    } else {
        format!("{year:04}-{month:02}-{day:02} {time}")
    }
}

fn is_missing_token(s: &str) -> bool {
    let t = s.trim();
    t.is_empty()
        || t.eq_ignore_ascii_case("na")
        || t.eq_ignore_ascii_case("n/a")
        || t.eq_ignore_ascii_case("nan")
        || t.eq_ignore_ascii_case("null")
        || t == "."
}

fn build_dataset_from_strings(headers: Vec<String>, rows: Vec<Vec<String>>) -> Dataset {
    build_dataset(headers, rows, |_, _| None)
}

/// `number(row, column)` gives the value of a cell that is stored as a number; the others are read
/// from their text.
fn build_dataset(
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    number: impl Fn(usize, usize) -> Option<f64>,
) -> Dataset {
    let n_rows = rows.len();
    let n_cols = headers.len();
    let mut variables = Vec::with_capacity(n_cols);
    let mut columns = Vec::with_capacity(n_cols);

    for (c, header) in headers.iter().enumerate() {
        let comma_hint = Dataset::infer_column_comma_is_thousands(
            rows.iter()
                .map(|row| row.get(c).map(|x| x.trim()).unwrap_or(""))
                .filter(|s| !is_missing_token(s)),
        );
        let mut non_missing = 0usize;
        let mut numeric_ok = 0usize;
        let parse = |r: usize, s: &str| number(r, c).or_else(|| Dataset::parse_number_with_hint(s, comma_hint));
        for (r, row) in rows.iter().enumerate() {
            let s = row.get(c).map(|x| x.trim()).unwrap_or("");
            if !is_missing_token(s) {
                non_missing += 1;
                if parse(r, s).is_some() {
                    numeric_ok += 1;
                }
            }
        }
        // Only classify as Numeric when every non-missing cell parses cleanly as a finite number
        // so valid text labels are never silently wiped to None.
        let is_num = non_missing == 0 || numeric_ok == non_missing;
        if is_num {
            let vals: Vec<Option<f64>> = rows
                .iter()
                .enumerate()
                .map(|(r, row)| {
                    let s = row.get(c).map(|x| x.trim()).unwrap_or("");
                    if is_missing_token(s) {
                        None
                    } else {
                        parse(r, s)
                    }
                })
                .collect();
            variables.push(VariableMeta::numeric(header));
            columns.push(ColumnData::Numeric(vals));
        } else {
            let vals: Vec<Option<String>> = rows
                .iter()
                .map(|row| {
                    let s = row.get(c).map(|x| x.trim()).unwrap_or("");
                    if s.is_empty() {
                        None
                    } else {
                        Some(s.to_string())
                    }
                })
                .collect();
            variables.push(VariableMeta::text(header));
            columns.push(ColumnData::Text(vals));
        }
    }

    Dataset {
        variables,
        columns,
        n_rows,
    }
}
