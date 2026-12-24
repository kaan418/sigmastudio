use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VarType {
    Numeric,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Measure {
    Scale,
    Ordinal,
    Nominal,
}

pub const MAX_GRID_ROWS: usize = 1_000_000;
pub const MAX_GRID_COLS: usize = 5_000;

/// Written in many files where a value is missing.
pub const MISSING_WORDS: [&str; 9] = ["NA", "N/A", "n/a", "#N/A", "NaN", "nan", "NULL", "null", "."];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariableMeta {
    pub name: String,
    pub var_type: VarType,
    pub decimals: u8,
    pub label: String,
    pub value_labels: BTreeMap<String, String>,
    pub missing_codes: Vec<String>,
    pub measure: Measure,
}

impl VariableMeta {
    pub fn numeric(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            var_type: VarType::Numeric,
            decimals: 2,
            label: String::new(),
            value_labels: BTreeMap::new(),
            missing_codes: Vec::new(),
            measure: Measure::Scale,
        }
    }

    pub fn text(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            var_type: VarType::Text,
            decimals: 0,
            label: String::new(),
            value_labels: BTreeMap::new(),
            missing_codes: Vec::new(),
            measure: Measure::Nominal,
        }
    }

    pub fn format_label(&self, raw: &str) -> Option<&str> {
        if let Some(lbl) = self.value_labels.get(raw) {
            return Some(lbl.as_str());
        }
        if let Ok(v) = raw.parse::<f64>() {
            if v.fract() == 0.0 && v.abs() < 1e14 {
                let k = format!("{}", v as i64);
                if let Some(lbl) = self.value_labels.get(&k) {
                    return Some(lbl.as_str());
                }
            }
        }
        None
    }

    /// `raw` is a user-defined missing value: one of the listed codes or inside a listed range.
    pub fn is_missing_code(&self, raw: &str) -> bool {
        if self.missing_codes.is_empty() {
            return false;
        }
        let trimmed = raw.trim();
        if self.missing_codes.iter().any(|c| c.trim() == trimmed) {
            return true;
        }
        if let Ok(v) = trimmed.parse::<f64>() {
            return self
                .missing_codes
                .iter()
                .any(|c| match c.trim().parse::<f64>() {
                    Ok(mc) => (mc - v).abs() < 1e-12,
                    Err(_) => parse_missing_range(c).is_some_and(|(lo, hi)| lo <= v && v <= hi),
                });
        }
        false
    }
}

/// Reads a missing-value range: `97 THRU 99`, `LO THRU 0` or `90 THRU HI`.
pub fn parse_missing_range(code: &str) -> Option<(f64, f64)> {
    let mut words = code.split_whitespace();
    let (lo, thru, hi) = (words.next()?, words.next()?, words.next()?);
    if !thru.eq_ignore_ascii_case("thru") || words.next().is_some() {
        return None;
    }
    let bound = |s: &str, short: &str, long: &str, open: f64| {
        if s.eq_ignore_ascii_case(short) || s.eq_ignore_ascii_case(long) {
            Some(open)
        } else {
            Dataset::parse_number(s)
        }
    };
    let lo = bound(lo, "lo", "lowest", f64::NEG_INFINITY)?;
    let hi = bound(hi, "hi", "highest", f64::INFINITY)?;
    (lo <= hi).then_some((lo, hi))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "values")]
pub enum ColumnData {
    Numeric(Vec<Option<f64>>),
    Text(Vec<Option<String>>),
}

impl ColumnData {
    pub fn len(&self) -> usize {
        match self {
            ColumnData::Numeric(v) => v.len(),
            ColumnData::Text(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn push_empty(&mut self) {
        match self {
            ColumnData::Numeric(v) => v.push(None),
            ColumnData::Text(v) => v.push(None),
        }
    }

    pub fn insert_empty(&mut self, row: usize) {
        match self {
            ColumnData::Numeric(v) => {
                let idx = row.min(v.len());
                v.insert(idx, None);
            }
            ColumnData::Text(v) => {
                let idx = row.min(v.len());
                v.insert(idx, None);
            }
        }
    }

    pub fn raw_string(&self, row: usize) -> String {
        match self {
            ColumnData::Numeric(v) => match v.get(row).copied().flatten() {
                Some(x) if !x.is_nan() => {
                    if x.fract() == 0.0 && x.abs() < 1e14 {
                        format!("{}", x as i64)
                    } else {
                        format!("{x}")
                    }
                }
                _ => String::new(),
            },
            ColumnData::Text(v) => v.get(row).and_then(|s| s.clone()).unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dataset {
    pub variables: Vec<VariableMeta>,
    pub columns: Vec<ColumnData>,
    pub n_rows: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellEdit {
    pub row: usize,
    pub col: usize,
    pub old_value: String,
    pub new_value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridCellDto {
    pub raw: String,
    pub display: String,
    pub is_labeled: bool,
    pub is_numeric: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridSlice {
    pub row_start: usize,
    pub total_rows: usize,
    pub total_cols: usize,
    pub variables: Vec<VariableMeta>,
    pub rows: Vec<Vec<GridCellDto>>,
}

impl Dataset {
    pub fn new_blank(rows: usize, cols: usize) -> Self {
        let mut variables = Vec::with_capacity(cols);
        let mut columns = Vec::with_capacity(cols);
        for i in 0..cols {
            variables.push(VariableMeta::numeric(format!("VAR{:02}", i + 1)));
            columns.push(ColumnData::Numeric(vec![None; rows]));
        }
        Self {
            variables,
            columns,
            n_rows: rows,
        }
    }

    pub fn new_empty() -> Self {
        Self::new_blank(0, 0)
    }

    pub fn next_auto_var_name(&self) -> String {
        self.next_auto_var_name_excluding(None)
    }

    pub fn next_auto_var_name_excluding(&self, reserved: Option<&str>) -> String {
        let mut suffix = self.variables.len() + 1;
        loop {
            let candidate = format!("VAR{suffix:02}");
            if reserved != Some(candidate.as_str()) && self.col_index(&candidate).is_none() {
                return candidate;
            }
            suffix += 1;
        }
    }

    pub fn col_index(&self, name: &str) -> Option<usize> {
        self.variables.iter().position(|v| v.name == name)
    }

    pub fn get_slice(&self, row_start: usize, row_count: usize, show_labels: bool) -> GridSlice {
        let end = (row_start + row_count).min(self.n_rows);
        let mut rows = Vec::with_capacity(end.saturating_sub(row_start));

        for r in row_start..end {
            let mut row_cells = Vec::with_capacity(self.columns.len());
            for (c, col) in self.columns.iter().enumerate() {
                let meta = &self.variables[c];
                let raw = col.raw_string(r);
                let is_numeric = meta.var_type == VarType::Numeric;
                let (display, is_labeled) = if show_labels && !raw.is_empty() {
                    if let Some(lbl) = meta.format_label(&raw) {
                        (lbl.to_string(), true)
                    } else {
                        (format_display(&raw, is_numeric, meta.decimals), false)
                    }
                } else {
                    (format_display(&raw, is_numeric, meta.decimals), false)
                };
                row_cells.push(GridCellDto {
                    raw,
                    display,
                    is_labeled,
                    is_numeric,
                });
            }
            rows.push(row_cells);
        }

        GridSlice {
            row_start,
            total_rows: self.n_rows,
            total_cols: self.variables.len(),
            variables: self.variables.clone(),
            rows,
        }
    }

    pub fn set_cell(&mut self, row: usize, col: usize, value: &str) -> Result<CellEdit, String> {
        if row >= MAX_GRID_ROWS {
            return Err(format!("Row index exceeds maximum limit ({MAX_GRID_ROWS})."));
        }
        if col >= MAX_GRID_COLS {
            return Err(format!("Column index exceeds maximum limit ({MAX_GRID_COLS})."));
        }
        let trimmed = value.trim();
        if trimmed.is_empty() && (row >= self.n_rows || col >= self.columns.len()) {
            return Ok(CellEdit {
                row,
                col,
                old_value: String::new(),
                new_value: String::new(),
            });
        }
        while col >= self.columns.len() {
            let next_name = self.next_auto_var_name();
            self.add_column(next_name, VarType::Numeric)?;
        }
        while row >= self.n_rows {
            for c in &mut self.columns {
                c.push_empty();
            }
            self.n_rows += 1;
        }
        let old_value = self.columns[col].raw_string(row);

        match &mut self.columns[col] {
            ColumnData::Numeric(v) => {
                if trimmed.is_empty() {
                    v[row] = None;
                } else {
                    match Self::parse_number(trimmed) {
                        Some(num) => v[row] = Some(num),
                        None => {
                            // Promote column to Text if user enters a string
                            let mut text_vals: Vec<Option<String>> = v
                                .iter()
                                .map(|opt| opt.map(|x| format!("{x}")))
                                .collect();
                            text_vals[row] = Some(trimmed.to_string());
                            self.columns[col] = ColumnData::Text(text_vals);
                            self.variables[col].var_type = VarType::Text;
                            self.variables[col].measure = Measure::Nominal;
                        }
                    }
                }
            }
            ColumnData::Text(v) => {
                if trimmed.is_empty() {
                    v[row] = None;
                } else {
                    v[row] = Some(trimmed.to_string());
                }
            }
        }

        let new_value = self.columns[col].raw_string(row);
        Ok(CellEdit {
            row,
            col,
            old_value,
            new_value,
        })
    }

    pub fn add_rows(&mut self, count: usize) {
        for c in &mut self.columns {
            for _ in 0..count {
                c.push_empty();
            }
        }
        self.n_rows += count;
    }

    pub fn add_column(&mut self, name: String, var_type: VarType) -> Result<(), String> {
        let clean = name.trim().to_string();
        if clean.is_empty() {
            return Err("Variable name cannot be empty".into());
        }
        if self.col_index(&clean).is_some() {
            return Err(format!("Variable '{clean}' already exists"));
        }
        let meta = match var_type {
            VarType::Numeric => VariableMeta::numeric(clean),
            VarType::Text => VariableMeta::text(clean),
        };
        let col = match var_type {
            VarType::Numeric => ColumnData::Numeric(vec![None; self.n_rows]),
            VarType::Text => ColumnData::Text(vec![None; self.n_rows]),
        };
        self.variables.push(meta);
        self.columns.push(col);
        Ok(())
    }

    pub fn set_numeric_column(&mut self, name: String, mut values: Vec<Option<f64>>) {
        let clean = name.trim().to_string();
        if clean.is_empty() {
            return;
        }
        if values.len() > self.n_rows {
            let extra = values.len() - self.n_rows;
            self.add_rows(extra);
        }
        while values.len() < self.n_rows {
            values.push(None);
        }
        if let Some(idx) = self.col_index(&clean) {
            self.variables[idx].var_type = VarType::Numeric;
            self.variables[idx].measure = Measure::Scale;
            self.variables[idx].decimals = 4;
            self.columns[idx] = ColumnData::Numeric(values);
        } else {
            let mut meta = VariableMeta::numeric(clean);
            meta.decimals = 4;
            self.variables.push(meta);
            self.columns.push(ColumnData::Numeric(values));
        }
    }

    /// Check if `s` matches a single-comma thousands grouping like `"1,250"` or `"-12,345"`
    /// (1–3 leading digits followed by a comma and exactly 3 trailing digits, no dot).
    pub fn is_single_comma_thousands_shape(s: &str) -> bool {
        let t = s.trim();
        let body = t.strip_prefix('-').or_else(|| t.strip_prefix('+')).unwrap_or(t);
        if body.contains('.') {
            return false;
        }
        let mut parts = body.split(',');
        let (Some(left), Some(right), None) = (parts.next(), parts.next(), parts.next()) else {
            return false;
        };
        (1..=3).contains(&left.len())
            && right.len() == 3
            && left.bytes().all(|b| b.is_ascii_digit())
            && right.bytes().all(|b| b.is_ascii_digit())
            && !left.starts_with('0')
    }

    /// Infer column-level comma convention (`Some(true)` = comma is thousands separator,
    /// `Some(false)` = comma is decimal separator, `None` = ambiguous/not needed).
    /// "1.250" / "1.234.567": digit groups of three separated by dots.
    fn is_dot_thousands_shape(s: &str) -> bool {
        let body = s.trim_start_matches(['-', '+']);
        let mut groups = body.split('.');
        let first_ok = groups
            .next()
            .is_some_and(|g| (1..=3).contains(&g.len()) && !g.starts_with('0') && g.bytes().all(|b| b.is_ascii_digit()));
        let mut rest = 0usize;
        first_ok && groups.all(|g| {
            rest += 1;
            g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit())
        }) && rest > 0
    }

    /// Makes a dataset read from a project file safe to use: every column gets the same number of
    /// rows. A file whose columns and variables do not match cannot be used.
    pub fn checked(mut self) -> Result<Self, String> {
        if self.variables.len() != self.columns.len() {
            return Err(format!(
                "This file is damaged: it has {} variables but {} columns of data.",
                self.variables.len(),
                self.columns.len()
            ));
        }
        let len = |c: &ColumnData| match c {
            ColumnData::Numeric(v) => v.len(),
            ColumnData::Text(v) => v.len(),
        };
        self.n_rows = self.columns.iter().map(len).max().unwrap_or(self.n_rows);
        for (meta, col) in self.variables.iter_mut().zip(&mut self.columns) {
            match col {
                ColumnData::Numeric(v) => {
                    v.resize(self.n_rows, None);
                    meta.var_type = VarType::Numeric;
                }
                ColumnData::Text(v) => {
                    v.resize(self.n_rows, None);
                    meta.var_type = VarType::Text;
                }
            }
        }
        Ok(self)
    }

    pub fn infer_column_comma_is_thousands<'a, I: IntoIterator<Item = &'a str>>(cells: I) -> Option<bool> {
        let mut us_evidence = false;
        let mut eu_evidence = false;
        let mut dot_decimal = false;
        let mut single_thousands_like = false;

        for raw in cells {
            let s = raw.trim();
            if s.is_empty() {
                continue;
            }
            let has_c = s.contains(',');
            let has_d = s.contains('.');
            if has_c && has_d {
                let lc = s.rfind(',').unwrap_or(0);
                let ld = s.rfind('.').unwrap_or(0);
                if lc < ld {
                    us_evidence = true;
                } else {
                    eu_evidence = true;
                }
            } else if has_c {
                if s.matches(',').count() > 1 {
                    us_evidence = true;
                } else if Self::is_single_comma_thousands_shape(s) {
                    single_thousands_like = true;
                } else if s.replace(',', ".").parse::<f64>().is_ok() {
                    // e.g. "12,5", "0,125", "1234,56" -> unambiguously decimal comma
                    eu_evidence = true;
                }
            } else if has_d && s.parse::<f64>().is_ok() {
                dot_decimal = true;
            } else if s.matches('.').count() > 1 && Self::is_dot_thousands_shape(s) {
                eu_evidence = true;
            }
        }

        if us_evidence && !eu_evidence {
            Some(true)
        } else if eu_evidence && !us_evidence {
            Some(false)
        } else if single_thousands_like && dot_decimal && !eu_evidence {
            Some(true)
        } else {
            None
        }
    }

    pub fn parse_number(raw: &str) -> Option<f64> {
        Self::parse_number_with_hint(raw, None)
    }

    pub fn parse_number_with_hint(raw: &str, comma_is_thousands: Option<bool>) -> Option<f64> {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        // Turkish/European grouping: "1.234.567" always, "1.250" once the column is known to use
        // decimal commas (otherwise it stays the plain decimal 1.25).
        if (comma_is_thousands == Some(false) || s.matches('.').count() > 1)
            && Self::is_dot_thousands_shape(s)
        {
            return s.replace('.', "").parse::<f64>().ok().filter(|v| v.is_finite());
        }
        if let Ok(v) = s.parse::<f64>() {
            return if v.is_finite() { Some(v) } else { None };
        }
        let has_comma = s.contains(',');
        let has_dot = s.contains('.');
        let normalized = if has_comma && has_dot {
            let last_c = s.rfind(',').unwrap_or(0);
            let last_d = s.rfind('.').unwrap_or(0);
            if last_c < last_d {
                // US/UK thousands separator: "1,234.56"
                s.replace(',', "")
            } else {
                // European thousands + decimal comma: "1.234,56"
                s.replace('.', "").replace(',', ".")
            }
        } else if has_comma {
            if s.matches(',').count() > 1 {
                // Multiple commas: "1,234,567"
                s.replace(',', "")
            } else if comma_is_thousands == Some(true) && Self::is_single_comma_thousands_shape(s) {
                // Column-confirmed US/UK thousands grouping: "1,250" -> 1250
                s.replace(',', "")
            } else {
                // Single decimal comma: "12,5"
                s.replace(',', ".")
            }
        } else {
            return None;
        };
        normalized.parse::<f64>().ok().filter(|v| v.is_finite())
    }

    pub fn valid_numeric_at(&self, col: usize, row: usize) -> Option<f64> {
        let meta = self.variables.get(col)?;
        let column = self.columns.get(col)?;
        let raw = column.raw_string(row);
        if raw.is_empty() || meta.is_missing_code(&raw) {
            return None;
        }
        match column {
            ColumnData::Numeric(v) => v.get(row).copied().flatten().filter(|x| x.is_finite()),
            ColumnData::Text(_) => Self::parse_number(&raw),
        }
    }

    pub fn valid_text_at(&self, col: usize, row: usize) -> Option<String> {
        let meta = self.variables.get(col)?;
        let column = self.columns.get(col)?;
        let raw = column.raw_string(row);
        if raw.is_empty() || meta.is_missing_code(&raw) {
            return None;
        }
        Some(meta.format_label(&raw).unwrap_or(&raw).to_string())
    }

    /// A block pasted into an empty sheet has names on top when its first row is all words and some
    /// column below it is all numbers.
    fn looks_like_header(&self, lines: &[&str]) -> bool {
        let empty = self.columns.iter().all(|c| (0..self.n_rows).all(|r| c.raw_string(r).is_empty()));
        if !empty || lines.len() < 2 {
            return false;
        }
        let head: Vec<&str> = lines[0].split('\t').collect();
        // "NA" or "-" in a number column is a first case with a missing value, not a name
        let is_name = |h: &str| {
            Self::parse_number(h).is_none()
                && h.contains(char::is_alphabetic)
                && !MISSING_WORDS.iter().any(|w| w.eq_ignore_ascii_case(h.trim()))
        };
        head.iter().all(|h| is_name(h))
            && (0..head.len()).any(|c| {
                let mut below = lines[1..].iter().filter_map(|l| l.split('\t').nth(c)).filter(|v| !v.trim().is_empty()).peekable();
                below.peek().is_some() && below.all(|v| Self::parse_number(v).is_some())
            })
    }

    pub fn paste_tsv(&mut self, start_row: usize, start_col: usize, tsv: &str) -> Result<usize, String> {
        let trimmed = tsv.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            return Ok(0);
        }
        let mut lines: Vec<&str> = trimmed.split('\n').map(|l| l.trim_end_matches('\r')).collect();
        let has_header = start_row == 0 && start_col == 0 && self.looks_like_header(&lines);
        if start_row.saturating_add(lines.len() - usize::from(has_header)) > MAX_GRID_ROWS {
            return Err(format!("Paste exceeds maximum row limit ({MAX_GRID_ROWS})."));
        }
        if has_header {
            let names: Vec<String> = lines.remove(0).split('\t').map(|h| h.trim().to_string()).collect();
            if names.len() > MAX_GRID_COLS {
                return Err(format!("Paste exceeds maximum column limit ({MAX_GRID_COLS})."));
            }
            while self.columns.len() < names.len() {
                let next = self.next_auto_var_name();
                self.add_column(next, VarType::Numeric)?;
            }
            for (i, name) in names.iter().enumerate() {
                let taken = |s: &str| {
                    names[..i].iter().chain(names.get(i + 1..).unwrap_or(&[])).any(|n| n == s)
                        || self.variables.iter().enumerate().any(|(k, v)| k != i && (k < i || k >= names.len()) && v.name == s)
                };
                let first = !names[..i].contains(name)
                    && !self.variables.iter().skip(names.len()).any(|v| v.name == *name);
                self.variables[i].name = if first {
                    name.clone()
                } else {
                    (2..).map(|n| format!("{name}_{n}")).find(|c| !taken(c)).unwrap_or_default()
                };
            }
        }
        let mut count = 0usize;
        for (dr, line) in lines.iter().enumerate() {
            let cells: Vec<&str> = line.split('\t').collect();
            if start_col.saturating_add(cells.len()) > MAX_GRID_COLS {
                return Err(format!("Paste exceeds maximum column limit ({MAX_GRID_COLS})."));
            }
            for (dc, val) in cells.iter().enumerate() {
                let target_col = start_col + dc;
                self.set_cell(start_row + dr, target_col, val)?;
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn clear_range(&mut self, r1: usize, c1: usize, r2: usize, c2: usize) -> Result<usize, String> {
        if self.n_rows == 0 || self.columns.is_empty() {
            return Ok(0);
        }
        let r_start = r1.min(r2);
        let r_end = r1.max(r2);
        let c_start = c1.min(c2);
        let c_end = c1.max(c2);
        if r_start >= self.n_rows || c_start >= self.columns.len() {
            return Ok(0);
        }
        let r_lo = r_start;
        let r_hi = r_end.min(self.n_rows - 1);
        let c_lo = c_start;
        let c_hi = c_end.min(self.columns.len() - 1);
        let mut cleared = 0usize;
        for col in &mut self.columns[c_lo..=c_hi] {
            match col {
                ColumnData::Numeric(v) => {
                    for cell in &mut v[r_lo..=r_hi] {
                        if cell.is_some() {
                            *cell = None;
                            cleared += 1;
                        }
                    }
                }
                ColumnData::Text(v) => {
                    for cell in &mut v[r_lo..=r_hi] {
                        if cell.is_some() {
                            *cell = None;
                            cleared += 1;
                        }
                    }
                }
            }
        }
        Ok(cleared)
    }

    /// Clear as the user means it: whole cases/variables are removed so their slots go back to
    /// unused, loose cells are only emptied. Unused trailing slots left behind by emptied cells
    /// (blank last rows, auto-named blank last variables) are released as well.
    /// Returns whether anything changed.
    pub fn clear_selection(
        &mut self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
        scope: ClearScope,
    ) -> Result<bool, String> {
        let (n_rows, n_cols) = (self.n_rows, self.columns.len());
        let (r_lo, r_hi) = (r1.min(r2), r1.max(r2));
        let (c_lo, c_hi) = (c1.min(c2), c1.max(c2));
        match scope {
            ClearScope::All => {
                if n_rows == 0 && n_cols == 0 {
                    return Ok(false);
                }
                *self = Dataset::new_empty();
                Ok(true)
            }
            ClearScope::Rows => {
                if r_lo >= n_rows {
                    return Ok(false);
                }
                let end = (r_hi + 1).min(n_rows);
                for col in &mut self.columns {
                    match col {
                        ColumnData::Numeric(v) => drop(v.drain(r_lo..end)),
                        ColumnData::Text(v) => drop(v.drain(r_lo..end)),
                    }
                }
                self.n_rows -= end - r_lo;
                Ok(true)
            }
            ClearScope::Cols => {
                if c_lo >= n_cols {
                    return Ok(false);
                }
                let end = (c_hi + 1).min(n_cols);
                self.columns.drain(c_lo..end);
                self.variables.drain(c_lo..end);
                if self.columns.is_empty() {
                    self.n_rows = 0;
                }
                Ok(true)
            }
            ClearScope::Cells => {
                if r_lo >= n_rows || c_lo >= n_cols {
                    return Ok(false);
                }
                // A selection spanning every variable is a selection of whole cases.
                if n_cols > 1 && c_lo == 0 && c_hi + 1 >= n_cols {
                    return self.clear_selection(r_lo, 0, r_hi, n_cols - 1, ClearScope::Rows);
                }
                let cleared = self.clear_range(r_lo, c_lo, r_hi, c_hi)?;
                let released = self.release_blank_tail(r_hi, c_hi);
                Ok(cleared > 0 || released)
            }
        }
    }

    /// Drops the blank rows and unused auto-named variables at the end of the sheet, if the
    /// cleared cells (up to `touched_row`, `touched_col`) are part of that blank tail.
    fn release_blank_tail(&mut self, touched_row: usize, touched_col: usize) -> bool {
        let before = (self.n_rows, self.columns.len());
        let used_rows = (0..self.n_rows)
            .rev()
            .find(|&r| self.columns.iter().any(|c| !c.raw_string(r).is_empty()))
            .map_or(0, |r| r + 1);
        if used_rows <= touched_row {
            for col in &mut self.columns {
                match col {
                    ColumnData::Numeric(v) => v.truncate(used_rows),
                    ColumnData::Text(v) => v.truncate(used_rows),
                }
            }
            self.n_rows = self.n_rows.min(used_rows);
        }
        let is_unused = |var: &VariableMeta, col: &ColumnData| {
            let auto_named = var
                .name
                .strip_prefix("VAR")
                .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()));
            let default_level = matches!(
                (var.var_type, var.measure),
                (VarType::Numeric, Measure::Scale) | (VarType::Text, Measure::Nominal)
            );
            auto_named
                && default_level
                && var.decimals == VariableMeta::numeric("").decimals
                && var.label.is_empty()
                && var.value_labels.is_empty()
                && var.missing_codes.is_empty()
                && (0..col.len()).all(|r| col.raw_string(r).is_empty())
        };
        let used_cols = (0..self.columns.len())
            .rev()
            .find(|&c| !is_unused(&self.variables[c], &self.columns[c]))
            .map_or(0, |c| c + 1);
        if used_cols <= touched_col {
            self.columns.truncate(used_cols);
            self.variables.truncate(used_cols);
            if used_cols == 0 {
                self.n_rows = 0;
            }
        }
        before != (self.n_rows, self.columns.len())
    }

    pub fn copy_range_tsv(
        &self,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
        show_labels: bool,
    ) -> Result<String, String> {
        let r_lo = r1.min(r2);
        let r_hi = r1.max(r2);
        let c_lo = c1.min(c2);
        let c_hi = c1.max(c2);
        let n_cells = (r_hi - r_lo + 1).saturating_mul(c_hi - c_lo + 1);
        if n_cells > 1_000_000 {
            return Err("Selection exceeds 1,000,000 cells copy limit.".into());
        }
        let mut out_rows = Vec::with_capacity(r_hi - r_lo + 1);
        for row in r_lo..=r_hi {
            let mut cells = Vec::with_capacity(c_hi - c_lo + 1);
            for col in c_lo..=c_hi {
                if row >= self.n_rows || col >= self.columns.len() {
                    cells.push(String::new());
                    continue;
                }
                let raw = self.columns[col].raw_string(row);
                if show_labels && !raw.is_empty() {
                    if let Some(lbl) = self.variables[col].format_label(&raw) {
                        cells.push(lbl.to_string());
                        continue;
                    }
                }
                cells.push(raw);
            }
            out_rows.push(cells.join("\t"));
        }
        Ok(out_rows.join("\n"))
    }

    pub fn find_edge_cell(&self, row: usize, col: usize, dr: isize, dc: isize) -> (usize, usize) {
        if self.n_rows == 0 || self.columns.is_empty() {
            return (0, 0);
        }
        let max_r = self.n_rows - 1;
        let max_c = self.columns.len() - 1;
        let mut r = row.min(max_r);
        let mut c = col.min(max_c);
        let is_filled = |rr: usize, cc: usize| -> bool { !self.columns[cc].raw_string(rr).is_empty() };
        let step = |rr: usize, cc: usize| -> Option<(usize, usize)> {
            let nr = rr as isize + dr;
            let nc = cc as isize + dc;
            if nr < 0 || nr > max_r as isize || nc < 0 || nc > max_c as isize {
                None
            } else {
                Some((nr as usize, nc as usize))
            }
        };
        let Some((nr, nc)) = step(r, c) else {
            return (r, c);
        };
        if is_filled(r, c) && is_filled(nr, nc) {
            r = nr;
            c = nc;
            while let Some((tr, tc)) = step(r, c) {
                if is_filled(tr, tc) {
                    r = tr;
                    c = tc;
                } else {
                    break;
                }
            }
            (r, c)
        } else {
            r = nr;
            c = nc;
            while !is_filled(r, c) {
                if let Some((tr, tc)) = step(r, c) {
                    r = tr;
                    c = tc;
                } else {
                    break;
                }
            }
            (r, c)
        }
    }

    pub fn insert_row_at(&mut self, row: usize) -> Result<(), String> {
        if row >= MAX_GRID_ROWS || self.n_rows >= MAX_GRID_ROWS {
            return Err(format!("Row index exceeds maximum limit ({MAX_GRID_ROWS})."));
        }
        if self.columns.is_empty() || row >= self.n_rows {
            return Ok(());
        }
        for col in &mut self.columns {
            col.insert_empty(row);
        }
        self.n_rows += 1;
        Ok(())
    }

    pub fn insert_column_at(
        &mut self,
        col: usize,
        name: Option<String>,
        var_type: VarType,
    ) -> Result<(), String> {
        if col >= MAX_GRID_COLS || self.columns.len() >= MAX_GRID_COLS {
            return Err(format!("Column count exceeds maximum limit ({MAX_GRID_COLS})."));
        }
        while self.columns.len() < col {
            let next_name = self.next_auto_var_name();
            self.add_column(next_name, VarType::Numeric)?;
        }
        let clean = match name {
            Some(n) => {
                let trimmed = n.trim().to_string();
                if trimmed.is_empty() {
                    return Err("Variable name cannot be empty".into());
                }
                if self.col_index(&trimmed).is_some() {
                    return Err(format!("Variable '{trimmed}' already exists"));
                }
                trimmed
            }
            None => self.next_auto_var_name(),
        };
        let meta = match var_type {
            VarType::Numeric => VariableMeta::numeric(clean),
            VarType::Text => VariableMeta::text(clean),
        };
        let col_data = match var_type {
            VarType::Numeric => ColumnData::Numeric(vec![None; self.n_rows]),
            VarType::Text => ColumnData::Text(vec![None; self.n_rows]),
        };
        let idx = col.min(self.variables.len());
        self.variables.insert(idx, meta);
        self.columns.insert(idx, col_data);
        Ok(())
    }

    pub fn update_or_create_variable(&mut self, col: usize, mut meta: VariableMeta) -> Result<(), String> {
        if col >= MAX_GRID_COLS {
            return Err(format!("Column index exceeds maximum limit ({MAX_GRID_COLS})."));
        }
        if col < self.variables.len() {
            return self.update_variable(col, meta);
        }
        let clean_name = meta.name.trim().to_string();
        if clean_name.is_empty() {
            return Err("Variable name cannot be empty".into());
        }
        if self.col_index(&clean_name).is_some() {
            return Err(format!("Variable '{clean_name}' already exists"));
        }
        meta.name = clean_name;
        while self.columns.len() < col {
            let next_name = self.next_auto_var_name_excluding(Some(&meta.name));
            self.add_column(next_name, VarType::Numeric)?;
        }
        let col_data = match meta.var_type {
            VarType::Numeric => ColumnData::Numeric(vec![None; self.n_rows]),
            VarType::Text => ColumnData::Text(vec![None; self.n_rows]),
        };
        self.variables.push(meta);
        self.columns.push(col_data);
        Ok(())
    }

    pub fn delete_column(&mut self, col: usize) -> Result<(), String> {
        if col >= self.variables.len() {
            return Err("Column index out of bounds".into());
        }
        self.variables.remove(col);
        self.columns.remove(col);
        Ok(())
    }

    pub fn update_variable(&mut self, col: usize, mut meta: VariableMeta) -> Result<(), String> {
        if col >= self.variables.len() {
            return Err("Column index out of bounds".into());
        }
        let clean_name = meta.name.trim().to_string();
        if clean_name.is_empty() {
            return Err("Variable name cannot be empty".into());
        }
        if self
            .variables
            .iter()
            .enumerate()
            .any(|(i, v)| i != col && v.name == clean_name)
        {
            return Err(format!("Variable '{clean_name}' already exists"));
        }
        meta.name = clean_name;
        let prev_type = self.variables[col].var_type;
        if prev_type != meta.var_type {
            match (&self.columns[col], meta.var_type) {
                (ColumnData::Numeric(v), VarType::Text) => {
                    let converted = v
                        .iter()
                        .map(|opt| {
                            opt.map(|x| {
                                if x.fract() == 0.0 && x.abs() < 1e14 {
                                    format!("{}", x as i64)
                                } else {
                                    format!("{x}")
                                }
                            })
                        })
                        .collect();
                    self.columns[col] = ColumnData::Text(converted);
                }
                (ColumnData::Text(v), VarType::Numeric) => {
                    let hint = Self::infer_column_comma_is_thousands(
                        v.iter().filter_map(|o| o.as_deref()),
                    );
                    let converted = v
                        .iter()
                        .map(|opt| opt.as_deref().and_then(|s| Self::parse_number_with_hint(s, hint)))
                        .collect();
                    self.columns[col] = ColumnData::Numeric(converted);
                }
                _ => {}
            }
        }
        self.variables[col] = meta;
        Ok(())
    }

    pub fn numeric_values(&self, col_name: &str) -> Result<Vec<f64>, String> {
        let idx = self
            .col_index(col_name)
            .ok_or_else(|| format!("Column not found: {col_name}"))?;
        let mut out = Vec::new();
        for r in 0..self.n_rows {
            if let Some(v) = self.valid_numeric_at(idx, r) {
                out.push(v);
            }
        }
        Ok(out)
    }

    /// The column as a sequence in row order: an empty cell keeps its place, empty cells after the
    /// last value are dropped. For control charts and trends, where the position matters.
    pub fn numeric_series(&self, col_name: &str) -> Result<Vec<Option<f64>>, String> {
        let idx = self
            .col_index(col_name)
            .ok_or_else(|| format!("Column not found: {col_name}"))?;
        let mut out: Vec<Option<f64>> = (0..self.n_rows).map(|r| self.valid_numeric_at(idx, r)).collect();
        out.truncate(out.iter().rposition(|v| v.is_some()).map_or(0, |i| i + 1));
        Ok(out)
    }

    pub fn labeled_values(&self, col_name: &str) -> Result<Vec<Option<String>>, String> {
        let idx = self
            .col_index(col_name)
            .ok_or_else(|| format!("Column not found: {col_name}"))?;
        let meta = &self.variables[idx];
        let mut out = Vec::with_capacity(self.n_rows);
        for r in 0..self.n_rows {
            let raw = self.columns[idx].raw_string(r);
            if raw.is_empty() || meta.is_missing_code(&raw) {
                out.push(None);
            } else if let Some(lbl) = meta.format_label(&raw) {
                out.push(Some(lbl.to_string()));
            } else {
                out.push(Some(raw));
            }
        }
        Ok(out)
    }

    pub fn unique_groups(&self, col_name: &str) -> Result<Vec<(String, String)>, String> {
        let idx = self
            .col_index(col_name)
            .ok_or_else(|| format!("Column not found: {col_name}"))?;
        let meta = &self.variables[idx];
        let mut seen = BTreeMap::new();
        for r in 0..self.n_rows {
            let raw = self.columns[idx].raw_string(r);
            if raw.is_empty() || meta.is_missing_code(&raw) {
                continue;
            }
            let lbl = meta
                .format_label(&raw)
                .map(|s| s.to_string())
                .unwrap_or_else(|| raw.clone());
            seen.entry(raw).or_insert(lbl);
        }
        let mut groups: Vec<(String, String)> = seen.into_iter().collect();
        groups.sort_by(|a, b| compare_levels(&a.0, &b.0));
        Ok(groups)
    }

    pub fn subset_by_indices(&self, indices: &[usize]) -> Dataset {
        let mut columns = Vec::with_capacity(self.columns.len());
        for col in &self.columns {
            match col {
                ColumnData::Numeric(v) => {
                    columns.push(ColumnData::Numeric(
                        indices.iter().map(|&i| v.get(i).copied().flatten()).collect(),
                    ));
                }
                ColumnData::Text(v) => {
                    columns.push(ColumnData::Text(
                        indices.iter().map(|&i| v.get(i).and_then(|s| s.clone())).collect(),
                    ));
                }
            }
        }
        Dataset {
            variables: self.variables.clone(),
            columns,
            n_rows: indices.len(),
        }
    }

    /// Splits dataset into labeled subgroups (e.g. "Erkek", "Kadın") using 1 ⇄ A Value Labels.
    pub fn split_by_column(&self, col_name: &str) -> Result<Vec<(String, Dataset)>, String> {
        let idx = self
            .col_index(col_name)
            .ok_or_else(|| format!("Split column not found: {col_name}"))?;
        let meta = &self.variables[idx];
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for r in 0..self.n_rows {
            let raw = self.columns[idx].raw_string(r);
            if raw.is_empty() || meta.is_missing_code(&raw) {
                continue;
            }
            let lbl = meta
                .format_label(&raw)
                .map(|s| s.to_string())
                .unwrap_or(raw);
            groups.entry(lbl).or_default().push(r);
        }
        if groups.is_empty() {
            return Err(format!("No valid groups found in '{col_name}'."));
        }
        let mut groups: Vec<(String, Vec<usize>)> = groups.into_iter().collect();
        groups.sort_by(|a, b| compare_levels(&a.0, &b.0));
        Ok(groups
            .into_iter()
            .map(|(lbl, idxs)| (lbl, self.subset_by_indices(&idxs)))
            .collect())
    }
}

/// What the user selected before Clear: loose cells, whole cases, whole variables or the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClearScope {
    Cells,
    Rows,
    Cols,
    All,
}

/// Alphabetical sort key that follows the Turkish alphabet (I/ı before İ/i, Ç after C, ...).
pub(crate) fn alpha_key(s: &str) -> Vec<u32> {
    const ORDER: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyz";
    s.trim()
        .chars()
        .map(|c| if c == 'I' { 'ı' } else if c == 'İ' { 'i' } else { c.to_lowercase().next().unwrap_or(c) })
        .map(|c| ORDER.chars().position(|o| o == c).map_or(c as u32, |i| 1000 + i as u32))
        .collect()
}

/// Display order of category levels: numbers by value, then text alphabetically.
pub fn compare_levels(a: &str, b: &str) -> std::cmp::Ordering {
    let num = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    match (num(a), num(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y).then_with(|| a.cmp(b)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => alpha_key(a).cmp(&alpha_key(b)).then_with(|| a.cmp(b)),
    }
}

/// Distinct levels in display order.
pub(crate) fn sorted_levels<I: IntoIterator<Item = String>>(levels: I) -> Vec<String> {
    let mut v: Vec<String> = levels.into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    v.sort_by(|a, b| compare_levels(a, b));
    v
}

fn format_display(raw: &str, is_numeric: bool, decimals: u8) -> String {
    if raw.is_empty() || !is_numeric {
        return raw.to_string();
    }
    if let Ok(v) = raw.parse::<f64>() {
        if decimals == 0 && v.fract() == 0.0 {
            return format!("{}", v as i64);
        }
        return format!("{:.*}", decimals as usize, v);
    }
    raw.to_string()
}
