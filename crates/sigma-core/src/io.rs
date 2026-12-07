use crate::dataset::{ColumnData, Dataset, Measure, VariableMeta};
#[cfg(feature = "excel")]
use calamine::{open_workbook_auto, Data, Reader};
#[cfg(feature = "excel")]
use rust_xlsxwriter::Workbook;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn read_csv_str(raw: &str) -> Result<Dataset, String> {
    let cleaned = raw.trim_start_matches('\u{feff}');
    let first_line = cleaned.lines().next().unwrap_or("");
    let delimiter = if first_line.matches(';').count() > first_line.matches(',').count() {
        b';'
    } else {
        b','
    };

    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .from_reader(cleaned.as_bytes());

    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| format!("CSV header error: {e}"))?
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let t = h.trim();
            if t.is_empty() {
                format!("VAR{:02}", i + 1)
            } else {
                t.to_string()
            }
        })
        .collect();

    let mut str_rows: Vec<Vec<String>> = Vec::new();
    for rec in rdr.records() {
        let r = rec.map_err(|e| format!("CSV row error: {e}"))?;
        let mut row = Vec::with_capacity(headers.len());
        for i in 0..headers.len() {
            row.push(r.get(i).unwrap_or("").trim().to_string());
        }
        str_rows.push(row);
    }

    Ok(build_dataset_from_strings(headers, str_rows))
}

pub fn read_csv_file(path: &Path) -> Result<Dataset, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Failed to read CSV: {e}"))?;
    read_csv_str(&raw)
}

pub fn write_csv_string(ds: &Dataset) -> Result<String, String> {
    let mut wtr = csv::Writer::from_writer(Vec::new());
    let headers: Vec<&str> = ds.variables.iter().map(|v| v.name.as_str()).collect();
    wtr.write_record(&headers)
        .map_err(|e| format!("CSV write error: {e}"))?;
    for r in 0..ds.n_rows {
        let rec: Vec<String> = ds.columns.iter().map(|c| c.raw_string(r)).collect();
        wtr.write_record(&rec)
            .map_err(|e| format!("CSV row write error: {e}"))?;
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| format!("CSV flush error: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("CSV UTF-8 error: {e}"))
}

pub fn write_csv_file(ds: &Dataset, path: &Path) -> Result<(), String> {
    let csv_str = write_csv_string(ds)?;
    fs::write(path, csv_str.as_bytes()).map_err(|e| format!("Failed to create CSV: {e}"))
}

#[cfg(feature = "excel")]
pub fn read_xlsx_file(path: &Path) -> Result<Dataset, String> {
    let mut wb = open_workbook_auto(path).map_err(|e| format!("Failed to open Excel: {e}"))?;
    let sheet_name = wb
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| "Excel workbook has no sheets".to_string())?;
    let range = wb
        .worksheet_range(&sheet_name)
        .map_err(|e| format!("Failed to read sheet: {e}"))?;

    let mut rows_iter = range.rows();
    let header_row = rows_iter
        .next()
        .ok_or_else(|| "Excel sheet is empty".to_string())?;
    let headers: Vec<String> = header_row
        .iter()
        .enumerate()
        .map(|(i, cell)| {
            let s = cell_to_string(cell);
            if s.is_empty() {
                format!("VAR{:02}", i + 1)
            } else {
                s
            }
        })
        .collect();

    let mut str_rows: Vec<Vec<String>> = Vec::new();
    for row in rows_iter {
        let mut r = Vec::with_capacity(headers.len());
        for i in 0..headers.len() {
            r.push(row.get(i).map(cell_to_string).unwrap_or_default());
        }
        if r.iter().all(|s| s.is_empty()) {
            continue;
        }
        str_rows.push(r);
    }

    Ok(build_dataset_from_strings(headers, str_rows))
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
    serde_json::from_str(&raw).map_err(|e| format!("Invalid .sigmastudio file: {e}"))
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
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 1e14 {
                format!("{}", *f as i64)
            } else {
                format!("{f}")
            }
        }
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(_) => String::new(),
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
        for row in &rows {
            let s = row.get(c).map(|x| x.trim()).unwrap_or("");
            if !is_missing_token(s) {
                non_missing += 1;
                if Dataset::parse_number_with_hint(s, comma_hint).is_some() {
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
                .map(|row| {
                    let s = row.get(c).map(|x| x.trim()).unwrap_or("");
                    if is_missing_token(s) {
                        None
                    } else {
                        Dataset::parse_number_with_hint(s, comma_hint)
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
