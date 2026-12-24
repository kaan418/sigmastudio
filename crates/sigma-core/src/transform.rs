use crate::dataset::{alpha_key, ColumnData, Dataset, Measure, VarType, VariableMeta};
use crate::stats::{mean, median, quantile, sample_var};
use std::collections::HashMap;

/// Safe recursive-descent expression parser for SPSS-style Compute Variable.
/// Supports: + - * / ^ ( ), numbers, variable names, and functions:
/// abs(x), sqrt(x), ln(x), log(x), log10(x), exp(x), round(x).
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
}

/// Variables are written as they are (`Exam Score * 2`), or in brackets when the name holds signs
/// that also mean something in a formula (`[Pre-Test] * 2`).
fn tokenize(expr: &str, names: &[String]) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = expr.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    // Longest first, so "Exam Score 2" is not read as "Exam Score"
    let mut spaced: Vec<Vec<char>> = names
        .iter()
        .filter(|n| n.contains(' ') && n.chars().all(|c| is_word(c) || c == ' ') && !n.starts_with(|c: char| c.is_ascii_digit()))
        .map(|n| n.chars().collect())
        .collect();
    spaced.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let close = match c {
            '[' => ']',
            '`' | '"' | '\'' => c,
            _ => '\0',
        };
        if close != '\0' {
            let len = chars[i + 1..]
                .iter()
                .position(|&x| x == close)
                .ok_or_else(|| format!("Missing closing '{close}' in formula."))?;
            out.push(Tok::Ident(chars[i + 1..i + 1 + len].iter().collect()));
            i += len + 2;
            continue;
        }
        if let Some(name) = spaced
            .iter()
            .find(|n| chars[i..].starts_with(n) && !chars.get(i + n.len()).is_some_and(|&x| is_word(x)))
        {
            out.push(Tok::Ident(name.iter().collect()));
            i += name.len();
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '+' => { out.push(Tok::Plus); i += 1; }
            '-' => { out.push(Tok::Minus); i += 1; }
            '*' => { out.push(Tok::Star); i += 1; }
            '/' => { out.push(Tok::Slash); i += 1; }
            '^' => { out.push(Tok::Caret); i += 1; }
            '(' => { out.push(Tok::LParen); i += 1; }
            ')' => { out.push(Tok::RParen); i += 1; }
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                // Support scientific notation (e.g. 1e-5, 2.5E+3)
                if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                    let exp_pos = i;
                    i += 1;
                    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                        i += 1;
                    }
                    let digit_start = i;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    if i == digit_start {
                        // Roll back if 'e'/'E' was not followed by exponent digits
                        i = exp_pos;
                    }
                }
                let s: String = chars[start..i].iter().collect();
                let v = s.parse::<f64>().map_err(|_| format!("Invalid number: {s}"))?;
                out.push(Tok::Num(v));
            }
            _ if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                out.push(Tok::Ident(s));
            }
            other => return Err(format!("Unexpected character in formula: '{other}'")),
        }
    }
    Ok(out)
}

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    vars: &'a HashMap<String, Option<f64>>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn parse_expr(&mut self) -> Result<Option<f64>, String> {
        let mut left = self.parse_term()?;
        while let Some(tok) = self.peek().cloned() {
            match tok {
                Tok::Plus => {
                    self.pos += 1;
                    let right = self.parse_term()?;
                    left = match (left, right) {
                        (Some(a), Some(b)) => Some(a + b),
                        _ => None,
                    };
                }
                Tok::Minus => {
                    self.pos += 1;
                    let right = self.parse_term()?;
                    left = match (left, right) {
                        (Some(a), Some(b)) => Some(a - b),
                        _ => None,
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Option<f64>, String> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.peek().cloned() {
            match tok {
                Tok::Star => {
                    self.pos += 1;
                    let right = self.parse_unary()?;
                    left = match (left, right) {
                        (Some(a), Some(b)) => Some(a * b),
                        _ => None,
                    };
                }
                Tok::Slash => {
                    self.pos += 1;
                    let right = self.parse_unary()?;
                    left = match (left, right) {
                        (Some(a), Some(b)) if b.abs() > 1e-15 => Some(a / b),
                        _ => None,
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Option<f64>, String> {
        if let Some(Tok::Minus) = self.peek() {
            self.pos += 1;
            return Ok(self.parse_unary()?.map(|v| -v));
        }
        if let Some(Tok::Plus) = self.peek() {
            self.pos += 1;
            return self.parse_unary();
        }
        self.parse_power()
    }

    fn parse_power(&mut self) -> Result<Option<f64>, String> {
        let base = self.parse_primary()?;
        if let Some(Tok::Caret) = self.peek() {
            self.pos += 1;
            let exp = self.parse_unary()?;
            return Ok(match (base, exp) {
                (Some(a), Some(b)) => {
                    let v = a.powf(b);
                    if v.is_finite() { Some(v) } else { None }
                }
                _ => None,
            });
        }
        Ok(base)
    }

    fn parse_primary(&mut self) -> Result<Option<f64>, String> {
        match self.peek().cloned() {
            Some(Tok::Num(v)) => {
                self.pos += 1;
                Ok(Some(v))
            }
            Some(Tok::Ident(name)) => {
                self.pos += 1;
                if let Some(Tok::LParen) = self.peek() {
                    self.pos += 1;
                    let arg = self.parse_expr()?;
                    if self.peek() != Some(&Tok::RParen) {
                        return Err(format!("Missing closing ')' after {name}("));
                    }
                    self.pos += 1;
                    let lower = name.to_lowercase();
                    if !matches!(
                        lower.as_str(),
                        "abs" | "sqrt" | "ln" | "log" | "log10" | "exp" | "round"
                    ) {
                        return Err(format!(
                            "Unknown function '{name}()'. Supported functions: abs, sqrt, ln, log, log10, exp, round."
                        ));
                    }
                    let res = arg.and_then(|x| {
                        let v = match lower.as_str() {
                            "abs" => x.abs(),
                            "sqrt" => if x >= 0.0 { x.sqrt() } else { f64::NAN },
                            "ln" | "log" => if x > 0.0 { x.ln() } else { f64::NAN },
                            "log10" => if x > 0.0 { x.log10() } else { f64::NAN },
                            "exp" => x.exp(),
                            "round" => x.round(),
                            _ => f64::NAN,
                        };
                        if v.is_finite() { Some(v) } else { None }
                    });
                    Ok(res)
                } else if let Some(&opt) = self.vars.get(&name) {
                    Ok(opt)
                } else {
                    let holder = self.vars.keys().filter(|v| v.contains(&name) && *v != &name).min();
                    let hint = holder.map_or(String::new(), |v| format!(" Did you mean [{v}]?"));
                    Err(format!("Unknown variable in formula: '{name}'.{hint}"))
                }
            }
            Some(Tok::LParen) => {
                self.pos += 1;
                let v = self.parse_expr()?;
                if self.peek() != Some(&Tok::RParen) {
                    return Err("Missing closing ')'".into());
                }
                self.pos += 1;
                Ok(v)
            }
            _ => Err("Invalid expression syntax.".into()),
        }
    }
}

pub fn compute_variable(
    ds: &mut Dataset,
    target_name: &str,
    formula: &str,
) -> Result<usize, String> {
    let clean_name = target_name.trim();
    if clean_name.is_empty() {
        return Err("Target variable name cannot be empty.".into());
    }
    let names: Vec<String> = ds.variables.iter().map(|v| v.name.clone()).collect();
    let toks = tokenize(formula, &names)?;
    if toks.is_empty() {
        return Err("Formula cannot be empty.".into());
    }

    let mut out = Vec::with_capacity(ds.n_rows);
    let mut valid_cnt = 0usize;
    let mut row_vars: HashMap<String, Option<f64>> = HashMap::with_capacity(ds.variables.len());

    for r in 0..ds.n_rows {
        row_vars.clear();
        for (c, meta) in ds.variables.iter().enumerate() {
            let raw = ds.columns[c].raw_string(r);
            let val = if raw.is_empty() || meta.is_missing_code(&raw) {
                None
            } else {
                raw.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
            };
            row_vars.insert(meta.name.clone(), val);
        }
        let mut p = Parser { toks: &toks, pos: 0, vars: &row_vars };
        let val = p.parse_expr()?;
        if p.pos != toks.len() {
            return Err("Unexpected trailing tokens in formula.".into());
        }
        if val.is_some() {
            valid_cnt += 1;
        }
        out.push(val);
    }

    ds.set_numeric_column(clean_name.to_string(), out);
    Ok(valid_cnt)
}

/// Recode values using rules formatted as `old -> new` (or `min..max -> new`) per line.
/// `ELSE -> new` applies to every other value; a rule without a new value makes the cell empty.
pub fn recode_column(
    ds: &mut Dataset,
    src_col: &str,
    target_col: &str,
    rules_text: &str,
) -> Result<usize, String> {
    let si = ds.col_index(src_col).ok_or_else(|| format!("Column not found: {src_col}"))?;
    let clean_target = target_col.trim();
    if clean_target.is_empty() {
        return Err("Target column name cannot be empty.".into());
    }

    enum Rule {
        Exact(String, String),
        Range(f64, f64, String),
    }

    // `-inf..2` and `2..inf` are open-ended
    let number = |s: &str| Dataset::parse_number(s).or_else(|| s.trim().parse::<f64>().ok().filter(|v| v.is_infinite()));
    let mut rules = Vec::new();
    let mut otherwise: Option<String> = None;
    for line in rules_text.lines() {
        let t = line.trim();
        if t.is_empty() { continue; }
        let parts: Vec<&str> = if t.contains("->") {
            t.splitn(2, "->").collect()
        } else if t.contains('=') {
            t.splitn(2, '=').collect()
        } else {
            return Err(format!("Invalid recode rule '{t}'. Use 'old -> new' or 'low..high -> new'."));
        };
        let lhs = parts[0].trim();
        let rhs = parts[1].trim().to_string();
        if lhs.contains("..") {
            let rp: Vec<&str> = lhs.splitn(2, "..").collect();
            let lo = number(rp[0]).ok_or_else(|| format!("Invalid range start: {lhs}"))?;
            let hi = number(rp[1]).ok_or_else(|| format!("Invalid range end: {lhs}"))?;
            rules.push(Rule::Range(lo, hi, rhs));
        } else if lhs.eq_ignore_ascii_case("else") {
            otherwise = Some(rhs);
        } else {
            rules.push(Rule::Exact(lhs.to_string(), rhs));
        }
    }
    if rules.is_empty() && otherwise.is_none() {
        return Err("Enter at least one recode rule (e.g. '1 -> Low' or '0..30 -> Young').".into());
    }

    let mut out_strs: Vec<Option<String>> = Vec::with_capacity(ds.n_rows);
    let mut changed = 0usize;
    let mut all_numeric = true;

    let src_meta = ds.variables[si].clone();
    for r in 0..ds.n_rows {
        let raw = ds.columns[si].raw_string(r);
        if raw.is_empty() {
            out_strs.push(None);
            continue;
        }
        let is_miss = src_meta.is_missing_code(&raw);
        let num_opt = Dataset::parse_number(&raw);
        let mut mapped: Option<String> = None;
        for rule in &rules {
            match rule {
                Rule::Exact(k, v) => {
                    if raw == *k {
                        mapped = Some(v.clone());
                        break;
                    }
                    if let (Some(a), Some(b)) = (num_opt, Dataset::parse_number(k)) {
                        if (a - b).abs() < 1e-12 {
                            mapped = Some(v.clone());
                            break;
                        }
                    }
                }
                Rule::Range(lo, hi, v) => {
                    if !is_miss {
                        if let Some(a) = num_opt {
                            if a >= *lo && a <= *hi {
                                mapped = Some(v.clone());
                                break;
                            }
                        }
                    }
                }
            }
        }
        if is_miss && mapped.is_none() {
            out_strs.push(None);
            continue;
        }
        let final_val = match mapped.or_else(|| otherwise.clone()) {
            Some(m) => { changed += 1; m }
            None => raw,
        };
        if final_val.is_empty() {
            out_strs.push(None);
            continue;
        }
        if Dataset::parse_number(&final_val).is_none() {
            all_numeric = false;
        }
        out_strs.push(Some(final_val));
    }

    if all_numeric {
        let nums: Vec<Option<f64>> = out_strs
            .into_iter()
            .map(|o| o.and_then(|s| s.replace(',', ".").parse::<f64>().ok()))
            .collect();
        ds.set_numeric_column(clean_target.to_string(), nums);
    } else if let Some(idx) = ds.col_index(clean_target) {
        ds.variables[idx].var_type = VarType::Text;
        ds.variables[idx].measure = Measure::Nominal;
        ds.columns[idx] = ColumnData::Text(out_strs);
    } else {
        ds.variables.push(VariableMeta::text(clean_target));
        ds.columns.push(ColumnData::Text(out_strs));
    }

    Ok(changed)
}

/// Display order of a text value, worked out once per cell: numbers by value, then the alphabet.
struct SortKey<'a> {
    number: Option<f64>,
    letters: Vec<u32>,
    text: &'a str,
}

impl<'a> SortKey<'a> {
    fn new(text: &'a str) -> Self {
        let number = text.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        Self { number, letters: alpha_key(text), text }
    }

    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        match (self.number, other.number) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (x, y) => y.is_some().cmp(&x.is_some()).then_with(|| self.letters.cmp(&other.letters)),
        }
        .then_with(|| self.text.cmp(other.text))
    }
}

pub fn sort_rows(ds: &mut Dataset, col_name: &str, ascending: bool) -> Result<(), String> {
    let ci = ds.col_index(col_name).ok_or_else(|| format!("Column not found: {col_name}"))?;
    let mut order: Vec<usize> = (0..ds.n_rows).collect();
    // Empty cells stay at the end in both directions; text follows the alphabet, not letter codes
    let directed = |o: std::cmp::Ordering| if ascending { o } else { o.reverse() };
    match &ds.columns[ci] {
        ColumnData::Numeric(v) => order.sort_by(|&a, &b| match (v[a], v[b]) {
            (Some(x), Some(y)) => directed(x.total_cmp(&y)),
            (x, y) => x.is_none().cmp(&y.is_none()),
        }),
        ColumnData::Text(v) => {
            let keys: Vec<Option<SortKey>> =
                v.iter().map(|c| c.as_deref().filter(|s| !s.is_empty()).map(SortKey::new)).collect();
            order.sort_by(|&a, &b| match (&keys[a], &keys[b]) {
                (Some(x), Some(y)) => directed(x.compare(y)),
                (x, y) => x.is_none().cmp(&y.is_none()),
            });
        }
    }

    for col in &mut ds.columns {
        match col {
            ColumnData::Numeric(v) => {
                let reordered: Vec<Option<f64>> = order.iter().map(|&i| v[i]).collect();
                *v = reordered;
            }
            ColumnData::Text(v) => {
                let reordered: Vec<Option<String>> = order.iter().map(|&i| v[i].clone()).collect();
                *v = reordered;
            }
        }
    }
    Ok(())
}

pub fn filter_rows(
    ds: &mut Dataset,
    col_name: &str,
    operator: &str,
    value: &str,
) -> Result<(usize, usize), String> {
    let keep = filter_indices(ds, col_name, operator, value)?;
    let before = ds.n_rows;
    let after = keep.len();
    for col in &mut ds.columns {
        match col {
            ColumnData::Numeric(v) => {
                let next: Vec<Option<f64>> = keep.iter().map(|&i| v[i]).collect();
                *v = next;
            }
            ColumnData::Text(v) => {
                let next: Vec<Option<String>> = keep.iter().map(|&i| v[i].clone()).collect();
                *v = next;
            }
        }
    }
    ds.n_rows = after;
    Ok((before, after))
}

pub fn standardize_columns(ds: &mut Dataset, cols: &[String]) -> Result<Vec<String>, String> {
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable to standardize.".into());
    }
    let mut created = Vec::new();
    for col in cols {
        let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
        let vals = ds.numeric_values(col)?;
        if vals.len() < 2 {
            return Err(format!("Variable '{col}' requires at least 2 valid values."));
        }
        let m = mean(&vals);
        let sd = sample_var(&vals).sqrt();
        if sd <= 0.0 {
            return Err(format!("Variable '{col}' has zero standard deviation."));
        }
        let z_vals = (0..ds.n_rows).map(|r| ds.valid_numeric_at(ci, r).map(|v| (v - m) / sd)).collect();
        let z_name = format!("Z_{col}");
        ds.set_numeric_column(z_name.clone(), z_vals);
        created.push(z_name);
    }
    Ok(created)
}

pub fn impute_missing(
    ds: &mut Dataset,
    cols: &[String],
    strategy: &str,
    constant: Option<f64>,
) -> Result<usize, String> {
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable.".into());
    }
    let mut total_filled = 0usize;
    for col in cols {
        let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
        let vals = ds.numeric_values(col)?;
        let fill = match strategy {
            "mean" => {
                if vals.is_empty() { return Err(format!("'{col}' has no non-missing values.")); }
                mean(&vals)
            }
            "median" => {
                if vals.is_empty() { return Err(format!("'{col}' has no non-missing values.")); }
                median(&vals)
            }
            "constant" => constant.ok_or_else(|| "Provide a constant fill value.".to_string())?,
            other => return Err(format!("Unsupported imputation strategy: {other}")),
        };
        let meta = ds.variables[ci].clone();
        if let ColumnData::Numeric(ref mut vec) = ds.columns[ci] {
            for slot in vec.iter_mut().take(ds.n_rows) {
                let raw = slot.map(|x| format!("{x}")).unwrap_or_default();
                if slot.is_none() || meta.is_missing_code(&raw) {
                    *slot = Some(fill);
                    total_filled += 1;
                }
            }
        }
    }
    Ok(total_filled)
}

pub fn filter_indices(
    ds: &Dataset,
    col_name: &str,
    operator: &str,
    value: &str,
) -> Result<Vec<usize>, String> {
    let ci = ds.col_index(col_name).ok_or_else(|| format!("Column not found: {col_name}"))?;
    let meta = &ds.variables[ci];
    let target_num = Dataset::parse_number(value);
    let target_str = value.trim().to_lowercase();
    let mut keep = Vec::new();
    for r in 0..ds.n_rows {
        let raw = ds.columns[ci].raw_string(r);
        let is_miss = raw.is_empty() || meta.is_missing_code(&raw);
        let lbl = meta.format_label(&raw).unwrap_or(&raw).to_lowercase();
        let num_opt = if is_miss { None } else { Dataset::parse_number(&raw) };
        let pass = match operator {
            "not_missing" => !is_miss,
            "is_missing" => is_miss,
            "==" => {
                if is_miss {
                    false
                } else if let (Some(a), Some(b)) = (num_opt, target_num) {
                    (a - b).abs() < 1e-9
                } else {
                    raw.to_lowercase() == target_str || lbl == target_str
                }
            }
            "!=" => {
                if is_miss {
                    false
                } else if let (Some(a), Some(b)) = (num_opt, target_num) {
                    (a - b).abs() >= 1e-9
                } else {
                    raw.to_lowercase() != target_str && lbl != target_str
                }
            }
            ">" => !is_miss && matches!((num_opt, target_num), (Some(a), Some(b)) if a > b),
            ">=" => !is_miss && matches!((num_opt, target_num), (Some(a), Some(b)) if a >= b),
            "<" => !is_miss && matches!((num_opt, target_num), (Some(a), Some(b)) if a < b),
            "<=" => !is_miss && matches!((num_opt, target_num), (Some(a), Some(b)) if a <= b),
            "contains" => !is_miss && (raw.to_lowercase().contains(&target_str) || lbl.contains(&target_str)),
            other => return Err(format!("Unsupported filter operator: {other}")),
        };
        if pass {
            keep.push(r);
        }
    }
    Ok(keep)
}

pub fn find_replace(
    ds: &mut Dataset,
    col_opt: Option<&str>,
    find: &str,
    replace: &str,
) -> Result<usize, String> {
    if find.is_empty() {
        return Err("Search text cannot be empty.".into());
    }
    let col_indices: Vec<usize> = match col_opt.filter(|s| !s.is_empty()) {
        Some(name) => vec![ds.col_index(name).ok_or_else(|| format!("Column not found: {name}"))?],
        None => (0..ds.columns.len()).collect(),
    };
    let mut changed = 0usize;
    for r in 0..ds.n_rows {
        for &c in &col_indices {
            let raw = ds.columns[c].raw_string(r);
            if raw.contains(find) {
                let next = raw.replace(find, replace);
                ds.set_cell(r, c, &next)?;
                changed += 1;
            }
        }
    }
    Ok(changed)
}

pub fn remove_duplicates(ds: &mut Dataset, cols_opt: &[String]) -> Result<usize, String> {
    let check_cols: Vec<usize> = if cols_opt.is_empty() {
        (0..ds.columns.len()).collect()
    } else {
        cols_opt
            .iter()
            .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut seen = std::collections::HashSet::new();
    let mut keep = Vec::new();
    for r in 0..ds.n_rows {
        let key: Vec<String> = check_cols
            .iter()
            .map(|&c| {
                let is_miss = match ds.variables[c].var_type {
                    VarType::Numeric => ds.valid_numeric_at(c, r).is_none(),
                    VarType::Text => ds.valid_text_at(c, r).is_none(),
                };
                if is_miss {
                    String::new()
                } else {
                    ds.columns[c].raw_string(r)
                }
            })
            .collect();
        if seen.insert(key) {
            keep.push(r);
        }
    }
    let removed = ds.n_rows - keep.len();
    *ds = ds.subset_by_indices(&keep);
    Ok(removed)
}

pub fn clean_empty_rows(ds: &mut Dataset) -> usize {
    let keep: Vec<usize> = (0..ds.n_rows)
        .filter(|&r| (0..ds.columns.len()).any(|c| !ds.columns[c].raw_string(r).is_empty()))
        .collect();
    let removed = ds.n_rows - keep.len();
    *ds = ds.subset_by_indices(&keep);
    removed
}

pub fn rank_cases(ds: &mut Dataset, cols: &[String]) -> Result<Vec<String>, String> {
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable to rank.".into());
    }
    let mut created = Vec::new();
    for col in cols {
        let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
        let meta = ds.variables[ci].clone();
        let mut valid_idx = Vec::new();
        let mut valid_vals = Vec::new();
        for r in 0..ds.n_rows {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || meta.is_missing_code(&raw) { continue; }
            if let Ok(v) = raw.replace(',', ".").parse::<f64>() {
                if v.is_finite() {
                    valid_idx.push(r);
                    valid_vals.push(v);
                }
            }
        }
        let ranks = crate::stats::rank_data(&valid_vals);
        let mut out = vec![None; ds.n_rows];
        for (i, &orig_r) in valid_idx.iter().enumerate() {
            out[orig_r] = Some(ranks[i]);
        }
        let name = format!("RANK_{col}");
        ds.set_numeric_column(name.clone(), out);
        created.push(name);
    }
    Ok(created)
}

pub fn math_transform(ds: &mut Dataset, cols: &[String], op: &str) -> Result<Vec<String>, String> {
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable.".into());
    }
    let mut created = Vec::new();
    for col in cols {
        let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
        let meta = ds.variables[ci].clone();
        let mut out = Vec::with_capacity(ds.n_rows);
        for r in 0..ds.n_rows {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || meta.is_missing_code(&raw) {
                out.push(None);
                continue;
            }
            let val = raw.replace(',', ".").parse::<f64>().ok().and_then(|v| {
                let t = match op {
                    "ln" => if v > 0.0 { v.ln() } else { f64::NAN },
                    "sqrt" => if v >= 0.0 { v.sqrt() } else { f64::NAN },
                    _ => f64::NAN,
                };
                t.is_finite().then_some(t)
            });
            out.push(val);
        }
        let prefix = if op == "ln" { "LN" } else { "SQRT" };
        let name = format!("{prefix}_{col}");
        ds.set_numeric_column(name.clone(), out);
        created.push(name);
    }
    Ok(created)
}

pub fn stack_columns(
    ds: &mut Dataset,
    cols: &[String],
    val_name: &str,
    grp_name: &str,
) -> Result<usize, String> {
    if cols.len() < 2 {
        return Err("Select at least 2 columns to stack.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;
    let mut vals: Vec<Option<f64>> = Vec::new();
    let mut grps: Vec<Option<String>> = Vec::new();
    for (k, &ci) in idxs.iter().enumerate() {
        for r in 0..ds.n_rows {
            if let Some(v) = ds.valid_numeric_at(ci, r) {
                vals.push(Some(v));
                grps.push(Some(cols[k].clone()));
            }
        }
    }
    let n = vals.len();
    if n == 0 { return Err("No numeric values found in selected columns.".into()); }
    *ds = Dataset {
        variables: vec![VariableMeta::text(grp_name), VariableMeta::numeric(val_name)],
        columns: vec![ColumnData::Text(grps), ColumnData::Numeric(vals)],
        n_rows: n,
    };
    Ok(n)
}

pub fn unstack_column(ds: &mut Dataset, val_col: &str, grp_col: &str) -> Result<usize, String> {
    let groups = ds.split_by_column(grp_col)?;
    let mut col_vecs: Vec<(String, Vec<Option<f64>>)> = Vec::new();
    let mut max_len = 0usize;
    for (lbl, sub) in groups {
        // Empty cells keep their place, so rows of the new columns still belong together.
        let vi = sub.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
        let vs: Vec<Option<f64>> = (0..sub.n_rows).map(|r| sub.valid_numeric_at(vi, r)).collect();
        max_len = max_len.max(vs.len());
        col_vecs.push((format!("{val_col}_{lbl}"), vs));
    }
    if !col_vecs.iter().any(|(_, vs)| vs.iter().any(Option::is_some)) {
        return Err("No numeric values found to unstack.".into());
    }
    let mut variables = Vec::new();
    let mut columns = Vec::new();
    for (name, mut vs) in col_vecs {
        while vs.len() < max_len { vs.push(None); }
        variables.push(VariableMeta::numeric(name));
        columns.push(ColumnData::Numeric(vs));
    }
    let k = variables.len();
    *ds = Dataset { variables, columns, n_rows: max_len };
    Ok(k)
}

pub fn aggregate_by_group(
    ds: &mut Dataset,
    grp_col: &str,
    val_cols: &[String],
) -> Result<usize, String> {
    if val_cols.is_empty() {
        return Err("Select at least 1 numeric column to aggregate.".into());
    }
    let groups = ds.split_by_column(grp_col)?;
    let k = groups.len();
    // N is the number of values behind each mean, so rows without a value do not count.
    let values: Vec<Vec<Vec<f64>>> = val_cols
        .iter()
        .map(|vc| groups.iter().map(|(_, sub)| sub.numeric_values(vc).unwrap_or_default()).collect())
        .collect();
    let counts: Vec<Vec<Option<f64>>> =
        values.iter().map(|col| col.iter().map(|vs| Some(vs.len() as f64)).collect()).collect();
    let same_n = counts.iter().all(|c| *c == counts[0]);

    let mut variables = vec![VariableMeta::text(grp_col)];
    let mut columns = vec![ColumnData::Text(groups.iter().map(|(lbl, _)| Some(lbl.clone())).collect())];
    let mut add = |name: String, decimals: u8, data: Vec<Option<f64>>| {
        let mut meta = VariableMeta::numeric(name);
        meta.decimals = decimals;
        variables.push(meta);
        columns.push(ColumnData::Numeric(data));
    };
    if same_n {
        add("N".into(), 0, counts[0].clone());
    }
    for (j, vc) in val_cols.iter().enumerate() {
        if !same_n {
            add(format!("{vc}_N"), 0, counts[j].clone());
        }
        add(format!("{vc}_Mean"), 4, values[j].iter().map(|vs| (!vs.is_empty()).then(|| mean(vs))).collect());
        add(format!("{vc}_SD"), 4, values[j].iter().map(|vs| (vs.len() > 1).then(|| sample_var(vs).sqrt())).collect());
    }
    *ds = Dataset { variables, columns, n_rows: k };
    Ok(k)
}

/// Likert / Scale Reverse Coding: transforms valid numeric values via `(scale_min + scale_max) - x`.
/// Preserves empty cells and user-defined `missing_codes`. Validates all columns atomically before mutating.
pub fn reverse_code_likert(
    ds: &mut Dataset,
    cols: &[String],
    scale_min: f64,
    scale_max: f64,
    in_place: bool,
) -> Result<(Vec<String>, usize), String> {
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable to reverse code.".into());
    }
    if !scale_min.is_finite() || !scale_max.is_finite() || scale_min >= scale_max {
        return Err("Scale Min must be strictly less than Scale Max.".into());
    }
    let anchor = scale_min + scale_max;

    struct PreparedReverse {
        ci: usize,
        col: String,
        meta: VariableMeta,
        out: Vec<Option<f64>>,
        mapped_here: usize,
    }

    // Phase 1: Validate & compute every column before mutating the dataset (atomic)
    let mut prepared: Vec<PreparedReverse> = Vec::with_capacity(cols.len());

    for col in cols {
        let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
        let meta = ds.variables[ci].clone();
        let mut out = Vec::with_capacity(ds.n_rows);
        let mut mapped_here = 0usize;
        for r in 0..ds.n_rows {
            match ds.valid_numeric_at(ci, r) {
                Some(v) if v.is_finite() => {
                    if v < scale_min - 1e-9 || v > scale_max + 1e-9 {
                        return Err(format!(
                            "Value {v} in '{col}' (row {}) is outside the [{scale_min}, {scale_max}] scale. Add out-of-range codes to Missing Codes or adjust the scale bounds.",
                            r + 1
                        ));
                    }
                    // Eliminate tiny IEEE-754 decimal noise while preserving high precision
                    let rev = ((anchor - v) * 1e10).round() / 1e10;
                    out.push(Some(rev));
                    mapped_here += 1;
                }
                _ => {
                    // Preserve user-defined numeric missing_codes (e.g., 99, -1) instead of erasing them
                    let raw = ds.columns[ci].raw_string(r);
                    if !raw.is_empty() && meta.is_missing_code(&raw) {
                        out.push(raw.trim().parse::<f64>().ok().filter(|x| x.is_finite()));
                    } else {
                        out.push(None);
                    }
                }
            }
        }
        if mapped_here == 0 {
            return Err(format!("No valid numeric values found in '{col}' to reverse code."));
        }
        prepared.push(PreparedReverse { ci, col: col.clone(), meta, out, mapped_here });
    }

    // Helper: invert numeric keys in value_labels (leaving missing_codes untouched)
    let invert_value_labels =
        |meta: &VariableMeta| -> std::collections::BTreeMap<String, String> {
            let mut mapped = std::collections::BTreeMap::new();
            for (k, v) in &meta.value_labels {
                if meta.is_missing_code(k) {
                    mapped.insert(k.clone(), v.clone());
                    continue;
                }
                if let Ok(num) = k.trim().parse::<f64>() {
                    if num.is_finite() {
                        let inv = ((anchor - num) * 1e10).round() / 1e10;
                        let key_str = if (inv - inv.round()).abs() < 1e-9 {
                            format!("{}", inv.round() as i64)
                        } else {
                            format!("{inv}")
                        };
                        mapped.insert(key_str, v.clone());
                    }
                }
            }
            mapped
        };

    // Phase 2: Commit atomically
    let mut touched_cols = Vec::with_capacity(prepared.len());
    let mut total_mapped = 0usize;
    for item in prepared {
        let PreparedReverse { ci, col, meta, out, mapped_here } = item;
        total_mapped += mapped_here;
        let inverted_labels = invert_value_labels(&meta);
        if in_place {
            ds.columns[ci] = ColumnData::Numeric(out);
            ds.variables[ci].var_type = VarType::Numeric;
            ds.variables[ci].value_labels = inverted_labels;
            touched_cols.push(col);
        } else {
            let new_name = format!("REV_{col}");
            ds.set_numeric_column(new_name.clone(), out);
            if let Some(ni) = ds.col_index(&new_name) {
                ds.variables[ni].measure = meta.measure;
                ds.variables[ni].decimals = meta.decimals;
                ds.variables[ni].missing_codes = meta.missing_codes.clone();
                ds.variables[ni].value_labels = inverted_labels;
                ds.variables[ni].label = if meta.label.is_empty() {
                    format!("{col} (Reverse-coded {scale_min}–{scale_max})")
                } else {
                    format!("{} (Reversed {scale_min}–{scale_max})", meta.label)
                };
            }
            touched_cols.push(new_name);
        }
    }
    Ok((touched_cols, total_mapped))
}

fn column_to_text_vec(col: &ColumnData, n_rows: usize) -> Vec<Option<String>> {
    (0..n_rows)
        .map(|r| {
            let s = col.raw_string(r);
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        })
        .collect()
}

/// Append rows from `other` below `ds`, aligning matching columns by name and adding any new columns.
/// Returns `(added_rows, added_cols)`.
pub fn append_rows(ds: &mut Dataset, other: &Dataset) -> Result<(usize, usize), String> {
    append_rows_noted(ds, other).map(|(rows, cols, _)| (rows, cols))
}

/// Joins the labels and missing codes of an appended column to those of the column it goes into.
/// Returns what the two files disagree on.
fn merge_column_meta(mine: &mut VariableMeta, my_col: &ColumnData, theirs: &VariableMeta, added: &mut ColumnData) -> Vec<String> {
    let mut notes = Vec::new();
    if mine.label.is_empty() {
        mine.label = theirs.label.clone();
    }
    for (code, label) in &theirs.value_labels {
        match mine.value_labels.get(code) {
            Some(m) if m != label => {
                notes.push(format!("'{}': {code} means '{m}' here but '{label}' in the added file", mine.name));
            }
            Some(_) => {}
            None => {
                mine.value_labels.insert(code.clone(), label.clone());
            }
        }
    }
    let present = |col: &ColumnData, meta: &VariableMeta, code: &str| -> usize {
        let only = VariableMeta { missing_codes: vec![code.to_string()], ..meta.clone() };
        let len = match col {
            ColumnData::Numeric(v) => v.len(),
            ColumnData::Text(v) => v.len(),
        };
        (0..len)
            .map(|r| col.raw_string(r))
            .filter(|raw| !raw.is_empty() && only.is_missing_code(raw) && !meta.is_missing_code(raw))
            .count()
    };
    let before = mine.clone();
    for code in &theirs.missing_codes {
        if before.missing_codes.contains(code) {
            continue;
        }
        if present(my_col, &before, code) == 0 {
            mine.missing_codes.push(code.clone());
        } else {
            // Here the same value is an ordinary one, so the added missing cells become empty
            let only = VariableMeta { missing_codes: vec![code.clone()], ..before.clone() };
            let len = match &*added {
                ColumnData::Numeric(v) => v.len(),
                ColumnData::Text(v) => v.len(),
            };
            for r in 0..len {
                if only.is_missing_code(&added.raw_string(r)) {
                    match added {
                        ColumnData::Numeric(v) => v[r] = None,
                        ColumnData::Text(v) => v[r] = None,
                    }
                }
            }
        }
    }
    for code in &before.missing_codes {
        let n = present(added, theirs, code);
        if n > 0 {
            notes.push(format!(
                "'{}': {code} is a missing code here but an ordinary value in the added file ({n} rows)",
                mine.name
            ));
        }
    }
    notes
}

/// Like [`append_rows`], also returning what the two files disagree on.
pub fn append_rows_noted(ds: &mut Dataset, other: &Dataset) -> Result<(usize, usize, Vec<String>), String> {
    if other.n_rows == 0 || other.columns.is_empty() {
        return Err("External dataset has no rows to append.".into());
    }
    let old_rows = ds.n_rows;
    let add_rows = other.n_rows;
    let new_total = old_rows
        .checked_add(add_rows)
        .ok_or_else(|| "Combined dataset row count overflows.".to_string())?;
    if new_total > 1_000_000 {
        return Err("Combined dataset exceeds 1,000,000-row safety limit.".into());
    }

    let mut next_vars = ds.variables.clone();
    let mut next_cols = ds.columns.clone();
    let mut matched_other = vec![false; other.variables.len()];
    let mut notes = Vec::new();

    // Align existing columns
    for (li, lvar) in next_vars.iter_mut().enumerate() {
        if let Some(ri) = other.col_index(&lvar.name) {
            matched_other[ri] = true;
            let mut added = other.columns[ri].clone();
            notes.extend(merge_column_meta(lvar, &next_cols[li], &other.variables[ri], &mut added));
            match (&mut next_cols[li], &added) {
                (ColumnData::Numeric(lv), ColumnData::Numeric(rv)) => {
                    lv.extend(rv.iter().copied());
                }
                (ColumnData::Text(lv), ColumnData::Text(rv)) => {
                    lv.extend(rv.iter().cloned());
                }
                (lcol, rcol) => {
                    let mut promoted = column_to_text_vec(lcol, old_rows);
                    promoted.extend(column_to_text_vec(rcol, add_rows));
                    *lcol = ColumnData::Text(promoted);
                    lvar.var_type = VarType::Text;
                }
            }
        } else {
            for _ in 0..add_rows {
                next_cols[li].push_empty();
            }
        }
    }

    // Add unmatched columns from `other`
    let mut added_cols = 0usize;
    for (ri, rvar) in other.variables.iter().enumerate() {
        if matched_other[ri] {
            continue;
        }
        added_cols += 1;
        next_vars.push(rvar.clone());
        let col = match &other.columns[ri] {
            ColumnData::Numeric(rv) => {
                let mut v = vec![None; old_rows];
                v.extend(rv.iter().copied());
                ColumnData::Numeric(v)
            }
            ColumnData::Text(rv) => {
                let mut v = vec![None; old_rows];
                v.extend(rv.iter().cloned());
                ColumnData::Text(v)
            }
        };
        next_cols.push(col);
    }

    *ds = Dataset {
        variables: next_vars,
        columns: next_cols,
        n_rows: new_total,
    };
    Ok((add_rows, added_cols, notes))
}

fn unique_merged_name(existing: &std::collections::HashSet<String>, base: &str) -> String {
    if !existing.contains(base) {
        return base.to_string();
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}_{suffix}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Merge columns from `other` into `ds` using key columns (`left_key` in `ds`, `right_key` in `other`).
/// `join_type` must be `"left"` or `"inner"`. Missing/empty keys never match.
/// Returns `(final_rows, matched_left_rows, added_cols)`.
pub fn merge_join(
    ds: &mut Dataset,
    other: &Dataset,
    left_key: &str,
    right_key: &str,
    join_type: &str,
) -> Result<(usize, usize, usize), String> {
    if join_type != "left" && join_type != "inner" {
        return Err(format!("Unsupported join type '{join_type}'. Use 'left' or 'inner'."));
    }
    let lki = ds
        .col_index(left_key)
        .ok_or_else(|| format!("Key column not found in current dataset: {left_key}"))?;
    let rki = other
        .col_index(right_key)
        .ok_or_else(|| format!("Key column not found in external file: {right_key}"))?;

    let right_copy_cols: Vec<usize> = (0..other.variables.len()).filter(|&i| i != rki).collect();
    if right_copy_cols.is_empty() {
        return Err("External file has no additional columns beyond the join key.".into());
    }

    let mut r_index: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for r in 0..other.n_rows {
        let key = other.columns[rki].raw_string(r).trim().to_string();
        if key.is_empty() || other.variables[rki].is_missing_code(&key) {
            continue;
        }
        r_index.entry(key).or_default().push(r);
    }

    const MAX_JOIN_ROWS: usize = 500_000;
    let mut pairs: Vec<(usize, Option<usize>)> = Vec::with_capacity(ds.n_rows);
    let mut matched_left = 0usize;

    for lr in 0..ds.n_rows {
        let key = ds.columns[lki].raw_string(lr).trim().to_string();
        let is_missing = key.is_empty() || ds.variables[lki].is_missing_code(&key);
        if !is_missing {
            if let Some(matches) = r_index.get(&key) {
                matched_left += 1;
                if pairs.len() + matches.len() > MAX_JOIN_ROWS {
                    return Err("Join result exceeds 500,000-row safety limit (check for duplicate join keys).".into());
                }
                for &rr in matches {
                    pairs.push((lr, Some(rr)));
                }
                continue;
            }
        }
        if join_type == "left" {
            if pairs.len() + 1 > MAX_JOIN_ROWS {
                return Err("Join result exceeds 500,000-row safety limit.".into());
            }
            pairs.push((lr, None));
        }
    }

    if pairs.is_empty() {
        return Err(if join_type == "inner" {
            "Inner Join matched 0 rows between the selected key columns.".into()
        } else {
            "Left Join produced 0 rows because the current dataset is empty.".into()
        });
    }

    let mut used_names: std::collections::HashSet<String> =
        ds.variables.iter().map(|v| v.name.clone()).collect();
    let mut new_vars = ds.variables.clone();
    let mut new_cols: Vec<ColumnData> = Vec::with_capacity(ds.columns.len() + right_copy_cols.len());

    // Build left columns
    for col in &ds.columns {
        let built = match col {
            ColumnData::Numeric(v) => {
                ColumnData::Numeric(pairs.iter().map(|&(lr, _)| v.get(lr).copied().flatten()).collect())
            }
            ColumnData::Text(v) => {
                ColumnData::Text(pairs.iter().map(|&(lr, _)| v.get(lr).cloned().flatten()).collect())
            }
        };
        new_cols.push(built);
    }

    // Build right columns
    for &ri in &right_copy_cols {
        let mut rmeta = other.variables[ri].clone();
        let safe_name = unique_merged_name(&used_names, &rmeta.name);
        used_names.insert(safe_name.clone());
        rmeta.name = safe_name;
        new_vars.push(rmeta);

        let built = match &other.columns[ri] {
            ColumnData::Numeric(v) => ColumnData::Numeric(
                pairs
                    .iter()
                    .map(|&(_, r_opt)| r_opt.and_then(|rr| v.get(rr).copied().flatten()))
                    .collect(),
            ),
            ColumnData::Text(v) => ColumnData::Text(
                pairs
                    .iter()
                    .map(|&(_, r_opt)| r_opt.and_then(|rr| v.get(rr).cloned().flatten()))
                    .collect(),
            ),
        };
        new_cols.push(built);
    }

    let final_rows = pairs.len();
    let added_cols = right_copy_cols.len();
    *ds = Dataset {
        variables: new_vars,
        columns: new_cols,
        n_rows: final_rows,
    };
    Ok((final_rows, matched_left, added_cols))
}

/// Detect and handle univariate numeric outliers using IQR fences, Z-score, or modified Z-score (MAD).
/// Supports actions: "flag" (creates OUT_<col> 0/1 indicator), "filter_remove", "set_missing", "winsorize".
/// Validation runs atomically across all selected columns before mutating the dataset.
pub fn handle_outliers(
    ds: &mut Dataset,
    cols: &[String],
    method: &str,
    threshold: f64,
    action: &str,
) -> Result<(Vec<String>, usize, usize), String> {
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable for outlier handling.".into());
    }
    if !threshold.is_finite() || threshold <= 0.0 {
        return Err("Outlier threshold must be a finite positive number (> 0).".into());
    }
    if !matches!(method, "iqr" | "zscore" | "mad") {
        return Err(format!("Unsupported outlier method: {method}. Expected iqr, zscore, or mad."));
    }
    if !matches!(action, "flag" | "filter_remove" | "set_missing" | "winsorize") {
        return Err(format!(
            "Unsupported outlier action: {action}. Expected flag, filter_remove, set_missing, or winsorize."
        ));
    }

    let mut seen = std::collections::HashSet::new();
    let mut targets: Vec<(usize, String, f64, f64)> = Vec::with_capacity(cols.len());
    for col in cols {
        let ci = ds
            .col_index(col)
            .ok_or_else(|| format!("Column not found: {col}"))?;
        if !seen.insert(ci) {
            continue;
        }
        if ds.variables[ci].var_type != VarType::Numeric {
            return Err(format!("Outlier detection requires Numeric variable: '{col}'."));
        }
        let mut vals = Vec::new();
        for r in 0..ds.n_rows {
            if let Some(v) = ds.valid_numeric_at(ci, r) {
                vals.push(v);
            }
        }
        if vals.len() < 4 {
            return Err(format!(
                "'{col}' requires at least 4 valid numeric values for outlier detection."
            ));
        }

        let (lo, hi) = match method {
            "iqr" => {
                vals.sort_by(|a, b| a.total_cmp(b));
                let q1 = quantile(&vals, 0.25);
                let q3 = quantile(&vals, 0.75);
                let iqr = q3 - q1;
                if iqr <= 1e-15 {
                    return Err(format!("Cannot compute IQR outliers for '{col}': IQR is zero."));
                }
                (q1 - threshold * iqr, q3 + threshold * iqr)
            }
            "zscore" => {
                let m = mean(&vals);
                let sd = sample_var(&vals).sqrt();
                if !sd.is_finite() || sd <= 1e-15 {
                    return Err(format!(
                        "Cannot compute Z-score outliers for '{col}': standard deviation is zero."
                    ));
                }
                (m - threshold * sd, m + threshold * sd)
            }
            "mad" => {
                let med = median(&vals);
                let abs_devs: Vec<f64> = vals.iter().map(|&x| (x - med).abs()).collect();
                let mad = median(&abs_devs);
                if mad <= 1e-15 {
                    return Err(format!("Cannot compute MAD outliers for '{col}': MAD is zero."));
                }
                let scale = mad / 0.674_489_750_196_081_7;
                (med - threshold * scale, med + threshold * scale)
            }
            other => return Err(format!("Unsupported outlier method: {other}")),
        };
        targets.push((ci, ds.variables[ci].name.clone(), lo, hi));
    }

    let n = ds.n_rows;
    let mut row_has_outlier = vec![false; n];
    let mut per_col_flags: Vec<Vec<Option<bool>>> = Vec::with_capacity(targets.len());
    let mut outlier_cells = 0usize;

    for &(ci, _, lo, hi) in &targets {
        let mut flags = Vec::with_capacity(n);
        for (r, row_flag) in row_has_outlier.iter_mut().enumerate() {
            match ds.valid_numeric_at(ci, r) {
                Some(v) => {
                    let is_out = v < lo || v > hi;
                    if is_out {
                        outlier_cells += 1;
                        *row_flag = true;
                    }
                    flags.push(Some(is_out));
                }
                None => flags.push(None),
            }
        }
        per_col_flags.push(flags);
    }

    let rows_affected = row_has_outlier.iter().filter(|&&b| b).count();

    match action {
        "flag" => {
            let mut used_names: std::collections::HashSet<String> =
                ds.variables.iter().map(|v| v.name.clone()).collect();
            let mut created = Vec::with_capacity(targets.len());
            for (pos, (_, name, _, _)) in targets.iter().enumerate() {
                let out_name = unique_merged_name(&used_names, &format!("OUT_{name}"));
                used_names.insert(out_name.clone());
                let vals: Vec<Option<f64>> = per_col_flags[pos]
                    .iter()
                    .map(|opt| opt.map(|is_out| if is_out { 1.0 } else { 0.0 }))
                    .collect();
                let mut meta = VariableMeta::numeric(&out_name);
                meta.decimals = 0;
                meta.measure = Measure::Nominal;
                meta.label = format!("Outlier flag for {name} ({method}, k={threshold})");
                meta.value_labels.insert("0".into(), "Normal".into());
                meta.value_labels.insert("1".into(), "Outlier".into());
                ds.variables.push(meta);
                ds.columns.push(ColumnData::Numeric(vals));
                created.push(out_name);
            }
            Ok((created, outlier_cells, rows_affected))
        }
        "filter_remove" => {
            let keep: Vec<usize> = (0..n).filter(|&r| !row_has_outlier[r]).collect();
            *ds = ds.subset_by_indices(&keep);
            let names = targets.into_iter().map(|(_, name, _, _)| name).collect();
            Ok((names, outlier_cells, rows_affected))
        }
        "set_missing" => {
            for (pos, &(ci, _, _, _)) in targets.iter().enumerate() {
                if let ColumnData::Numeric(vec) = &mut ds.columns[ci] {
                    for (r, &fl) in per_col_flags[pos].iter().enumerate() {
                        if fl == Some(true) {
                            vec[r] = None;
                        }
                    }
                }
            }
            let names = targets.into_iter().map(|(_, name, _, _)| name).collect();
            Ok((names, outlier_cells, rows_affected))
        }
        "winsorize" => {
            for (pos, &(ci, _, lo, hi)) in targets.iter().enumerate() {
                if let ColumnData::Numeric(vec) = &mut ds.columns[ci] {
                    for (r, &fl) in per_col_flags[pos].iter().enumerate() {
                        if fl == Some(true) {
                            if let Some(v) = vec[r] {
                                vec[r] = Some(v.clamp(lo, hi));
                            }
                        }
                    }
                }
            }
            let names = targets.into_iter().map(|(_, name, _, _)| name).collect();
            Ok((names, outlier_cells, rows_affected))
        }
        other => Err(format!("Unsupported outlier action: {other}")),
    }
}

fn collapse_whitespace_runs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            in_space = false;
            out.push(ch);
        }
    }
    out
}

/// Changes case, with the dotted and dotless i of Turkish kept apart (İ-i, I-ı) in Turkish text.
fn with_case(s: &str, upper: bool, turkish: bool) -> String {
    let letters = s.chars().map(|c| match (c, upper) {
        ('i', true) if turkish => 'İ',
        ('ı', true) => 'I',
        ('I', false) if turkish => 'ı',
        ('İ', false) => 'i',
        _ => c,
    });
    if upper { letters.collect::<String>().to_uppercase() } else { letters.collect::<String>().to_lowercase() }
}

fn is_turkish(text: &str) -> bool {
    text.contains(['ğ', 'Ğ', 'ş', 'Ş', 'ı', 'İ'])
}

fn to_title_case(s: &str, turkish: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at_word_start = true;
    for ch in s.chars() {
        if ch.is_whitespace() {
            out.push(ch);
            at_word_start = true;
        } else if at_word_start {
            out.push_str(&with_case(ch.encode_utf8(&mut [0; 4]), true, turkish));
            at_word_start = false;
        } else {
            out.push_str(&with_case(ch.encode_utf8(&mut [0; 4]), false, turkish));
        }
    }
    out
}

/// Clean text columns in-place (trim whitespace, collapse internal whitespace runs, normalize case).
/// Skips system missing cells and user-defined missing codes; validates all columns atomically first.
pub fn clean_text_columns(
    ds: &mut Dataset,
    cols: &[String],
    trim: bool,
    collapse_spaces: bool,
    case_mode: &str,
) -> Result<usize, String> {
    if cols.is_empty() {
        return Err("Select at least 1 Text variable to clean.".into());
    }
    if !matches!(case_mode, "none" | "lower" | "upper" | "title") {
        return Err(format!(
            "Unsupported case normalization: {case_mode}. Expected none, lower, upper, or title."
        ));
    }

    let mut seen = std::collections::HashSet::new();
    let mut col_indices = Vec::with_capacity(cols.len());
    for c in cols {
        let ci = ds
            .col_index(c)
            .ok_or_else(|| format!("Column not found: {c}"))?;
        if ds.variables[ci].var_type != VarType::Text {
            return Err(format!("Text cleaning requires a Text column: '{c}' is Numeric."));
        }
        if seen.insert(ci) {
            col_indices.push(ci);
        }
    }

    let mut modified_cells = 0usize;
    for ci in col_indices {
        let missing_codes = ds.variables[ci].missing_codes.clone();
        let meta = &ds.variables[ci];
        let turkish_meta = is_turkish(&meta.name) || is_turkish(&meta.label) || meta.value_labels.values().any(|l| is_turkish(l));
        if let ColumnData::Text(vec) = &mut ds.columns[ci] {
            let turkish = turkish_meta || vec.iter().flatten().any(|t| is_turkish(t));
            for cell in vec.iter_mut() {
                let Some(orig) = cell.as_ref() else {
                    continue;
                };
                if missing_codes.iter().any(|m| m == orig) {
                    continue;
                }
                let mut next = orig.clone();
                if trim {
                    next = next.trim().to_string();
                }
                if collapse_spaces {
                    next = collapse_whitespace_runs(&next);
                    if trim {
                        next = next.trim().to_string();
                    }
                }
                next = match case_mode {
                    "lower" => with_case(&next, false, turkish),
                    "upper" => with_case(&next, true, turkish),
                    "title" => to_title_case(&next, turkish),
                    _ => next,
                };
                if next != *orig {
                    modified_cells += 1;
                    *cell = if next.is_empty() { None } else { Some(next) };
                }
            }
        }
    }
    Ok(modified_cells)
}

/// Split a column by delimiter into `max_parts` new Text columns (`<col>_Part1..PartK`).
/// Missing values remain missing across all output parts.
pub fn split_text_column(
    ds: &mut Dataset,
    col_name: &str,
    delimiter: &str,
    max_parts: usize,
    trim_parts: bool,
) -> Result<(Vec<String>, usize), String> {
    if delimiter.is_empty() {
        return Err("Delimiter cannot be empty.".into());
    }
    if !(2..=20).contains(&max_parts) {
        return Err("Maximum split parts must be between 2 and 20.".into());
    }
    let ci = ds
        .col_index(col_name)
        .ok_or_else(|| format!("Column not found: {col_name}"))?;

    let n = ds.n_rows;
    let mut part_cols: Vec<Vec<Option<String>>> = vec![Vec::with_capacity(n); max_parts];
    let mut rows_split = 0usize;

    for r in 0..n {
        let is_miss = match ds.variables[ci].var_type {
            VarType::Numeric => ds.valid_numeric_at(ci, r).is_none(),
            VarType::Text => ds.valid_text_at(ci, r).is_none(),
        };
        if is_miss {
            for col_vec in &mut part_cols {
                col_vec.push(None);
            }
            continue;
        }
        let raw = ds.columns[ci].raw_string(r);
        let pieces: Vec<&str> = raw.splitn(max_parts, delimiter).collect();
        if pieces.len() >= 2 {
            rows_split += 1;
        }
        for (p_idx, col_vec) in part_cols.iter_mut().enumerate() {
            if let Some(&piece) = pieces.get(p_idx) {
                let val = if trim_parts { piece.trim() } else { piece };
                col_vec.push(if val.is_empty() {
                    None
                } else {
                    Some(val.to_string())
                });
            } else {
                col_vec.push(None);
            }
        }
    }

    let mut used_names: std::collections::HashSet<String> =
        ds.variables.iter().map(|v| v.name.clone()).collect();
    let mut created_names = Vec::with_capacity(max_parts);
    for (i, data) in part_cols.into_iter().enumerate() {
        let cname = unique_merged_name(&used_names, &format!("{col_name}_Part{}", i + 1));
        used_names.insert(cname.clone());
        let mut meta = VariableMeta::text(&cname);
        meta.label = format!("Part {} of {col_name} (split by '{delimiter}')", i + 1);
        ds.variables.push(meta);
        ds.columns.push(ColumnData::Text(data));
        created_names.push(cname);
    }

    Ok((created_names, rows_split))
}
