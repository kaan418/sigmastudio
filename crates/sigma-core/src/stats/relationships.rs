use crate::dataset::{Dataset, Measure, VarType};
use crate::stats::{
    fmt_p_apa, mean, pearson_r_ci, rank_data, round2, round4, sample_var, AnalysisResult,
    ChartSpec, StatTable,
};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use std::collections::{BTreeMap, BTreeSet};

fn pearson_r_p(x: &[f64], y: &[f64]) -> (f64, f64) {
    let n = x.len();
    if n < 3 {
        return (0.0, 1.0);
    }
    let mx = mean(x);
    let my = mean(y);
    let num: f64 = x.iter().zip(y.iter()).map(|(a, b)| (a - mx) * (b - my)).sum();
    let dx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
    let dy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
    if dx <= 0.0 || dy <= 0.0 {
        return (0.0, 1.0);
    }
    let r = (num / (dx * dy).sqrt()).clamp(-1.0, 1.0);
    if (1.0 - r * r).abs() < 1e-14 {
        return (r, 0.0);
    }
    let df = (n - 2) as f64;
    let t = r * (df / (1.0 - r * r)).sqrt();
    let p = StudentsT::new(0.0, 1.0, df)
        .map(|d| 2.0 * (1.0 - d.cdf(t.abs())))
        .unwrap_or(1.0);
    (r, p)
}

fn kendall_tau_b(x: &[f64], y: &[f64]) -> (f64, f64) {
    let n = x.len();
    if n < 3 {
        return (0.0, 1.0);
    }
    let mut c = 0_i64;
    let mut d = 0_i64;
    let mut tx = 0_i64;
    let mut ty = 0_i64;
    for i in 0..n {
        for j in (i + 1)..n {
            let dx = x[i] - x[j];
            let dy = y[i] - y[j];
            let ax = dx.abs() <= 1e-15;
            let ay = dy.abs() <= 1e-15;
            if ax && ay {
                continue;
            } else if ax {
                tx += 1;
            } else if ay {
                ty += 1;
            } else if dx * dy > 0.0 {
                c += 1;
            } else {
                d += 1;
            }
        }
    }
    let denom = (((c + d + tx) as f64) * ((c + d + ty) as f64)).sqrt();
    if denom <= 0.0 {
        return (0.0, 1.0);
    }
    let tau = (c - d) as f64 / denom;
    let nf = n as f64;
    let var_s = nf * (nf - 1.0) * (2.0 * nf + 5.0) / 18.0;
    let z = (c - d) as f64 / var_s.sqrt();
    let p = 2.0 * (1.0 - Normal::standard().cdf(z.abs()));
    (tau, p.clamp(0.0, 1.0))
}

pub fn correlation_matrix(
    ds: &Dataset,
    cols: &[String],
    method: &str,
) -> Result<AnalysisResult, String> {
    if cols.len() < 2 {
        return Err("Correlation matrix requires at least 2 numeric variables.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let mut headers = vec!["Variable".to_string()];
    headers.extend(cols.iter().cloned());
    let mut rows = Vec::new();
    let mut z_mat: Vec<Vec<f64>> = Vec::new();
    let mut pearson_ci_rows: Vec<Vec<serde_json::Value>> = Vec::new();

    for (i, c1) in cols.iter().enumerate() {
        let mut row = vec![serde_json::json!(c1)];
        let mut z_row = Vec::new();
        for (j, c2) in cols.iter().enumerate() {
            if i == j {
                row.push(serde_json::json!("1.000"));
                z_row.push(1.0);
                continue;
            }
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            for r in 0..ds.n_rows {
                if let (Some(v1), Some(v2)) = (
                    ds.valid_numeric_at(idxs[i], r),
                    ds.valid_numeric_at(idxs[j], r),
                ) {
                    xs.push(v1);
                    ys.push(v2);
                }
            }
            if xs.len() < 3 {
                row.push(serde_json::json!("—"));
                z_row.push(0.0);
            } else {
                let (r_val, p_val) = match method {
                    "spearman" => {
                        let rx = rank_data(&xs);
                        let ry = rank_data(&ys);
                        pearson_r_p(&rx, &ry)
                    }
                    "kendall" => kendall_tau_b(&xs, &ys),
                    _ => pearson_r_p(&xs, &ys),
                };
                if method == "pearson" && i < j {
                    if let Some((ci_lo, ci_hi)) = pearson_r_ci(r_val, xs.len(), 0.05) {
                        pearson_ci_rows.push(vec![
                            serde_json::json!(c1),
                            serde_json::json!(c2),
                            serde_json::json!(round4(r_val)),
                            serde_json::json!(round4(ci_lo)),
                            serde_json::json!(round4(ci_hi)),
                            serde_json::json!(round4(p_val)),
                            serde_json::json!(xs.len()),
                        ]);
                    }
                }
                let star = if p_val < 0.01 { "**" } else if p_val < 0.05 { "*" } else { "" };
                row.push(serde_json::json!(format!("{r_val:.4}{star} (p={p_val:.4})")));
                z_row.push(round4(r_val));
            }
        }
        rows.push(row);
        z_mat.push(z_row);
    }

    let corr_guards = if method == "pearson" {
        let col_vals: Vec<(String, Vec<f64>)> = cols
            .iter()
            .zip(idxs.iter())
            .map(|(name, &ci)| {
                let mut vs = Vec::new();
                for r in 0..ds.n_rows {
                    if let Some(v) = ds.valid_numeric_at(ci, r) {
                        vs.push(v);
                    }
                }
                (name.clone(), vs)
            })
            .collect();
        crate::stats::guards::check_pearson_correlation(&col_vals, cols, 0.05)
    } else {
        Vec::new()
    };

    let mut tables = vec![StatTable {
        caption: format!("Correlations ({method})"),
        headers,
        rows,
    }];
    if method == "pearson" && !pearson_ci_rows.is_empty() {
        tables.push(StatTable {
            caption: "Pairwise Pearson Correlations with 95% CI (Fisher z)".into(),
            headers: vec![
                "Variable 1",
                "Variable 2",
                "r",
                "95% CI Lower",
                "95% CI Upper",
                "p-value",
                "N",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            rows: pearson_ci_rows,
        });
    }

    let c_list = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    Ok(AnalysisResult {
        title: format!("Correlation Matrix ({method})"),
        decision: format!("Computed {method} correlation matrix across {} variables (* p < .05, ** p < .01).", cols.len()),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables,
        charts: vec![ChartSpec {
            title: format!("Correlation Heatmap ({method})"),
            chart_type: "heatmap".into(),
            payload: serde_json::json!({ "labels": cols, "matrix": z_mat }),
        }],
        r_code: format!("cor(data[, c({c_list})], use = \"pairwise.complete.obs\", method = \"{method}\")"),
        spss_syntax: format!("CORRELATIONS /VARIABLES={} /PRINT=TWOTAIL NOSIG.", cols.join(" ")),
        save_columns: None,
        guards: corr_guards,
    })
}

fn ols_residuals(y: &[f64], x_cols: &[Vec<f64>]) -> Result<Vec<f64>, String> {
    let n = y.len();
    let p = x_cols.len() + 1;
    let mut x_data = Vec::with_capacity(n * p);
    for r in 0..n {
        x_data.push(1.0);
        for c in x_cols {
            x_data.push(c[r]);
        }
    }
    let xm = DMatrix::from_row_slice(n, p, &x_data);
    let yv = DVector::from_column_slice(y);
    let svd = xm.clone().svd(true, true);
    let beta = svd.solve(&yv, 1e-12).map_err(|e| format!("OLS failed: {e}"))?;
    let fitted = &xm * &beta;
    Ok((0..n).map(|i| y[i] - fitted[i]).collect())
}

pub fn partial_correlation(
    ds: &Dataset,
    x_col: &str,
    y_col: &str,
    control_cols: &[String],
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if control_cols.is_empty() {
        return Err("Select at least 1 control variable.".into());
    }
    let xi = ds.col_index(x_col).ok_or_else(|| format!("Column not found: {x_col}"))?;
    let yi = ds.col_index(y_col).ok_or_else(|| format!("Column not found: {y_col}"))?;
    let cis: Vec<usize> = control_cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let mut zs: Vec<Vec<f64>> = vec![Vec::new(); cis.len()];
    for r in 0..ds.n_rows {
        let vx = ds.valid_numeric_at(xi, r);
        let vy = ds.valid_numeric_at(yi, r);
        let vz: Option<Vec<f64>> = cis.iter().map(|&ci| ds.valid_numeric_at(ci, r)).collect();
        if let (Some(x), Some(y), Some(zrow)) = (vx, vy, vz) {
            xs.push(x);
            ys.push(y);
            for (k, val) in zrow.into_iter().enumerate() {
                zs[k].push(val);
            }
        }
    }
    let n = xs.len();
    if n <= control_cols.len() + 3 {
        return Err("Not enough complete observations for partial correlation.".into());
    }
    let (r_zero, p_zero) = pearson_r_p(&xs, &ys);
    let rx = ols_residuals(&xs, &zs)?;
    let ry = ols_residuals(&ys, &zs)?;
    let (r_part, _) = pearson_r_p(&rx, &ry);
    let df = (n - 2 - control_cols.len()) as f64;
    let t = r_part * (df / (1.0 - r_part * r_part).max(1e-12)).sqrt();
    let p_part = 2.0 * (1.0 - StudentsT::new(0.0, 1.0, df).map_err(|e| e.to_string())?.cdf(t.abs()));
    let reject = p_part < alpha;

    Ok(AnalysisResult {
        title: format!("Partial Correlation — {x_col} & {y_col}"),
        decision: format!(
            "Controlling for {}: r = {r_part:.4}, df = {}, p = {p_part:.4} → {}.",
            control_cols.join(", "), df as usize,
            if reject { "Significant partial correlation" } else { "No significant partial correlation" }
        ),
        apa: Some(format!("Partial correlation controlling for {}: r({}) = {r_part:.3}, {}.", control_cols.join(", "), df as usize, fmt_p_apa(p_part))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![StatTable {
            caption: "Zero-Order vs Partial Correlation".into(),
            headers: vec!["Type", "r", "df", "p-value", "N"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!("Zero-Order (Pearson)"), serde_json::json!(round4(r_zero)), serde_json::json!(n - 2), serde_json::json!(round4(p_zero)), serde_json::json!(n)],
                vec![serde_json::json!(format!("Partial (Control: {})", control_cols.join(", "))), serde_json::json!(round4(r_part)), serde_json::json!(df as usize), serde_json::json!(round4(p_part)), serde_json::json!(n)],
            ],
        }],
        charts: vec![],
        r_code: format!("library(ppcor); pcor.test(data[[\"{x_col}\"]], data[[\"{y_col}\"]], data[, c({})])", control_cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")),
        spss_syntax: format!("PARTIAL CORR /VARIABLES={x_col} {y_col} BY {}.", control_cols.join(" ")),
        save_columns: None,
        guards: Vec::new(),
    })
}

#[derive(Debug, Clone)]
pub struct OlsFitCore {
    pub beta: Vec<f64>,
    pub std_errors: Vec<f64>,
    pub ss_reg: f64,
    pub ss_res: f64,
    pub ss_tot: f64,
    pub ms_reg: f64,
    pub ms_res: f64,
    pub residual_sd: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub f_stat: f64,
    pub fitted: Vec<f64>,
    pub residuals: Vec<f64>,
}

/// High-precision centered & scaled SVD-based OLS regression core (avoids forming X^T X).
/// Validated against NIST StRD Linear Least Squares benchmarks (Norris, Pontius, Longley, Wampler1).
pub fn ols_fit_core(ys: &[f64], x_vecs: &[Vec<f64>]) -> Result<OlsFitCore, String> {
    let n = ys.len();
    let k = x_vecs.len();
    let p = k + 1;
    if k == 0 {
        return Err("Select at least 1 independent variable (X).".into());
    }
    if x_vecs.iter().any(|xv| xv.len() != n) {
        return Err("Predictor lengths do not match response length.".into());
    }
    if n <= p {
        return Err("Not enough complete observations for linear regression.".into());
    }

    let y_mean = mean(ys);
    let x_means: Vec<f64> = x_vecs.iter().map(|xv| mean(xv)).collect();
    let x_scales: Vec<f64> = x_vecs
        .iter()
        .map(|xv| sample_var(xv).sqrt())
        .collect();
    if x_scales.iter().any(|&s| s <= 1e-15 || !s.is_finite()) {
        return Err("Design matrix has a constant (zero-variance) predictor.".into());
    }

    let mut z_data = Vec::with_capacity(n * k);
    #[allow(clippy::needless_range_loop)]
    for r in 0..n {
        for j in 0..k {
            z_data.push((x_vecs[j][r] - x_means[j]) / x_scales[j]);
        }
    }
    let zm = DMatrix::from_row_slice(n, k, &z_data);
    let yc = DVector::from_iterator(n, ys.iter().map(|&y| y - y_mean));

    let svd = zm.clone().svd(true, true);
    let s_max = svd
        .singular_values
        .iter()
        .copied()
        .fold(0.0_f64, f64::max);
    let tol = s_max * (n.max(k) as f64) * 1e-14;
    if s_max <= 0.0 || svd.singular_values.iter().any(|&s| s <= tol) {
        return Err("Design matrix is singular or collinear (rank-deficient predictors).".into());
    }
    let gamma = svd
        .solve(&yc, tol)
        .map_err(|e| format!("Design matrix SVD solve failed: {e}"))?;
    let v_t = svd
        .v_t
        .as_ref()
        .ok_or_else(|| "SVD did not produce right singular vectors.".to_string())?;

    // Compute C_Z = (Z^T Z)^{-1} = V * Sigma^{-2} * V^T
    let mut cz = DMatrix::zeros(k, k);
    for a in 0..k {
        for b in 0..k {
            let mut sum = 0.0;
            for r in 0..k {
                let s = svd.singular_values[r];
                sum += (v_t[(r, a)] * v_t[(r, b)]) / (s * s);
            }
            cz[(a, b)] = sum;
        }
    }

    // Back-transform beta and diag((X^T X)^{-1}) to original unscaled coordinates
    let mut beta = vec![0.0_f64; p];
    let mut intercept = y_mean;
    for j in 0..k {
        let bj = gamma[j] / x_scales[j];
        beta[j + 1] = bj;
        intercept -= bj * x_means[j];
    }
    beta[0] = intercept;

    let mu_tilde = DVector::from_iterator(k, (0..k).map(|j| x_means[j] / x_scales[j]));
    let mut xtx_inv_diag = vec![0.0_f64; p];
    xtx_inv_diag[0] = (1.0 / n as f64) + mu_tilde.dot(&(&cz * &mu_tilde));
    for j in 0..k {
        xtx_inv_diag[j + 1] = cz[(j, j)] / (x_scales[j] * x_scales[j]);
    }

    let fitted: Vec<f64> = (0..n)
        .map(|r| {
            let mut yh = y_mean;
            for j in 0..k {
                yh += gamma[j] * (x_vecs[j][r] - x_means[j]) / x_scales[j];
            }
            yh
        })
        .collect();
    let residuals: Vec<f64> = (0..n).map(|r| ys[r] - fitted[r]).collect();

    let ss_tot = sample_var(ys) * (n as f64 - 1.0);
    let ss_res: f64 = residuals.iter().map(|e| e * e).sum();
    let ss_reg = (ss_tot - ss_res).max(0.0);
    let df_reg = k as f64;
    let df_res = (n - p) as f64;
    let ms_reg = ss_reg / df_reg;
    let ms_res = ss_res / df_res;
    let residual_sd = ms_res.max(0.0).sqrt();
    let r_squared = if ss_tot > 0.0 { 1.0 - ss_res / ss_tot } else { 0.0 };
    let adj_r_squared = 1.0 - (1.0 - r_squared) * ((n - 1) as f64 / df_res);
    let f_stat = if ms_res > 0.0 { ms_reg / ms_res } else { f64::INFINITY };
    let std_errors: Vec<f64> = (0..p)
        .map(|j| (ms_res * xtx_inv_diag[j]).max(0.0).sqrt())
        .collect();

    Ok(OlsFitCore {
        beta,
        std_errors,
        ss_reg,
        ss_res,
        ss_tot,
        ms_reg,
        ms_res,
        residual_sd,
        r_squared,
        adj_r_squared,
        f_stat,
        fitted,
        residuals,
    })
}

pub(crate) struct ExpandedPredictors {
    pub names: Vec<String>,
    pub x_vecs: Vec<Vec<f64>>,
    pub has_categorical: bool,
    pub coded_summary: Vec<(String, String, usize)>,
    pub r_terms: Vec<String>,
}

pub(crate) fn is_categorical_predictor(
    ds: &Dataset,
    col_idx: usize,
    col_name: &str,
    reference_levels: &BTreeMap<String, String>,
) -> bool {
    let meta = &ds.variables[col_idx];
    meta.var_type == VarType::Text
        || matches!(meta.measure, Measure::Nominal | Measure::Ordinal)
        || reference_levels.contains_key(col_name)
}

pub(crate) fn build_regression_predictors(
    ds: &Dataset,
    x_cols: &[String],
    valid_rows: &[usize],
    reference_levels: &BTreeMap<String, String>,
) -> Result<ExpandedPredictors, String> {
    let n = valid_rows.len();
    let mut names = Vec::new();
    let mut x_vecs = Vec::new();
    let mut has_categorical = false;
    let mut coded_summary = Vec::new();
    let mut r_terms = Vec::new();

    for col in x_cols {
        let xi = ds
            .col_index(col)
            .ok_or_else(|| format!("Column not found: {col}"))?;
        let meta = &ds.variables[xi];
        if is_categorical_predictor(ds, xi, col, reference_levels) {
            has_categorical = true;
            let mut row_vals = Vec::with_capacity(n);
            let mut distinct = BTreeSet::new();
            for &r in valid_rows {
                let lbl = ds
                    .valid_text_at(xi, r)
                    .ok_or_else(|| format!("Missing categorical value in '{col}' at row {r}"))?;
                distinct.insert(lbl.clone());
                row_vals.push(lbl);
            }
            let levels: Vec<String> = distinct.into_iter().collect();
            if levels.len() < 2 {
                return Err(format!(
                    "Categorical predictor '{col}' has fewer than 2 distinct levels in complete cases."
                ));
            }
            if levels.len() > 50 {
                return Err(format!(
                    "Categorical predictor '{col}' has {} distinct levels (maximum supported for dummy coding is 50).",
                    levels.len()
                ));
            }
            let ref_lvl = if let Some(req) = reference_levels.get(col) {
                let mapped = meta.format_label(req).unwrap_or(req).to_string();
                if levels.contains(&mapped) {
                    mapped
                } else {
                    levels[0].clone()
                }
            } else {
                levels[0].clone()
            };

            let mut k_dum = 0usize;
            for lvl in &levels {
                if lvl == &ref_lvl {
                    continue;
                }
                let indicator: Vec<f64> = row_vals
                    .iter()
                    .map(|v| if v == lvl { 1.0 } else { 0.0 })
                    .collect();
                names.push(format!("{col} [{lvl} vs {ref_lvl}]"));
                x_vecs.push(indicator);
                k_dum += 1;
            }
            let esc_ref = ref_lvl.replace('"', "\\\"");
            r_terms.push(format!("relevel(factor(`{col}`), ref = \"{esc_ref}\")"));
            coded_summary.push((col.clone(), ref_lvl, k_dum));
        } else {
            let mut col_v = Vec::with_capacity(n);
            for &r in valid_rows {
                let v = ds
                    .valid_numeric_at(xi, r)
                    .ok_or_else(|| format!("Missing numeric value in '{col}' at row {r}"))?;
                col_v.push(v);
            }
            names.push(col.clone());
            x_vecs.push(col_v);
            r_terms.push(format!("`{col}`"));
        }
    }

    Ok(ExpandedPredictors {
        names,
        x_vecs,
        has_categorical,
        coded_summary,
        r_terms,
    })
}

pub fn linear_regression(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
    save_cols: bool,
) -> Result<AnalysisResult, String> {
    linear_regression_with_opts(ds, y_col, x_cols, alpha, save_cols, &BTreeMap::new())
}

pub fn linear_regression_with_opts(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
    save_cols: bool,
    reference_levels: &BTreeMap<String, String>,
) -> Result<AnalysisResult, String> {
    if x_cols.is_empty() {
        return Err("Select at least 1 independent variable (X).".into());
    }
    let yi = ds.col_index(y_col).ok_or_else(|| format!("Column not found: {y_col}"))?;
    let xis: Vec<usize> = x_cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let mut row_indices = Vec::new();
    let mut ys = Vec::new();
    for r in 0..ds.n_rows {
        let Some(y) = ds.valid_numeric_at(yi, r) else {
            continue;
        };
        let all_x_ok = x_cols.iter().zip(xis.iter()).all(|(name, &xi)| {
            if is_categorical_predictor(ds, xi, name, reference_levels) {
                ds.valid_text_at(xi, r).is_some()
            } else {
                ds.valid_numeric_at(xi, r).is_some()
            }
        });
        if all_x_ok {
            row_indices.push(r);
            ys.push(y);
        }
    }
    let expanded = build_regression_predictors(ds, x_cols, &row_indices, reference_levels)?;
    let x_names = &expanded.names;
    let x_vecs = &expanded.x_vecs;
    let n = ys.len();
    let k = x_names.len();
    let p = k + 1;
    if n <= p + 1 {
        return Err("Not enough complete observations for linear regression.".into());
    }

    let fit = ols_fit_core(&ys, x_vecs)?;
    let beta = &fit.beta;
    let fitted = &fit.fitted;
    let resid = &fit.residuals;
    let ss_tot = fit.ss_tot;
    let ss_res = fit.ss_res;
    let ss_reg = fit.ss_reg;
    let df_reg = k as f64;
    let df_res = (n - p) as f64;
    let ms_reg = fit.ms_reg;
    let ms_res = fit.ms_res;
    let r2 = fit.r_squared;
    let adj_r2 = fit.adj_r_squared;
    let f_val = if fit.f_stat.is_finite() { fit.f_stat } else { 0.0 };
    let f_p = if fit.f_stat.is_finite() {
        1.0 - FisherSnedecor::new(df_reg, df_res).map_err(|e| e.to_string())?.cdf(f_val)
    } else {
        0.0
    };

    let dw_num: f64 = (1..n).map(|i| (resid[i] - resid[i - 1]).powi(2)).sum();
    let dw = if ss_res > 0.0 { dw_num / ss_res } else { 0.0 };

    // VIF for multiple predictors
    let mut vifs: Vec<Option<f64>> = vec![None; k];
    if k >= 2 {
        for j in 0..k {
            let others: Vec<Vec<f64>> = (0..k).filter(|&i| i != j).map(|i| x_vecs[i].clone()).collect();
            if let Ok(e_j) = ols_residuals(&x_vecs[j], &others) {
                let ssr_j: f64 = e_j.iter().map(|v| v * v).sum();
                let mj = mean(&x_vecs[j]);
                let sst_j: f64 = x_vecs[j].iter().map(|v| (v - mj).powi(2)).sum();
                let r2_j = if sst_j > 0.0 { (1.0 - ssr_j / sst_j).clamp(0.0, 0.999999) } else { 0.0 };
                vifs[j] = Some(1.0 / (1.0 - r2_j));
            }
        }
    }

    let t_dist = StudentsT::new(0.0, 1.0, df_res).map_err(|e| e.to_string())?;
    let y_sd = sample_var(&ys).sqrt();
    let mut coef_rows = Vec::new();
    for j in 0..p {
        let b = beta[j];
        let se = fit.std_errors[j];
        let t_v = if se > 0.0 { b / se } else { 0.0 };
        let p_v = 2.0 * (1.0 - t_dist.cdf(t_v.abs()));
        let std_beta = if j > 0 && y_sd > 0.0 {
            Some(round4(b * sample_var(&x_vecs[j - 1]).sqrt() / y_sd))
        } else {
            None
        };
        let mut row = vec![
            serde_json::json!(if j == 0 { "(Constant)".to_string() } else { x_names[j - 1].clone() }),
            serde_json::json!(round4(b)),
            serde_json::json!(round4(se)),
            serde_json::json!(std_beta),
            serde_json::json!(round4(t_v)),
            serde_json::json!(round4(p_v)),
        ];
        if k >= 2 {
            row.push(serde_json::json!(if j == 0 { None } else { vifs[j - 1].map(round4) }));
        }
        coef_rows.push(row);
    }

    let mut eq = format!("{y_col} = {:.4}", beta[0]);
    for (i, name) in x_names.iter().enumerate() {
        let b = beta[i + 1];
        eq.push_str(&format!(" {} {:.4}·{name}", if b >= 0.0 { "+" } else { "-" }, b.abs()));
    }

    let save_columns = if save_cols {
        let mut pre = vec![None; ds.n_rows];
        let mut res = vec![None; ds.n_rows];
        for (k_i, &orig_r) in row_indices.iter().enumerate() {
            pre[orig_r] = Some(round4(fitted[k_i]));
            res[orig_r] = Some(round4(resid[k_i]));
        }
        Some(vec![(format!("PRE_{y_col}"), pre), (format!("RES_{y_col}"), res)])
    } else {
        None
    };

    let reject = f_p < alpha;
    let mut coef_headers = vec!["Variable", "B", "Std. Error", "Beta", "t", "p-value"].into_iter().map(String::from).collect::<Vec<_>>();
    if k >= 2 { coef_headers.push("VIF".into()); }

    let chart = if k == 1 && !expanded.has_categorical {
        ChartSpec {
            title: format!("Regression Fit: {y_col} vs {}", x_names[0]),
            chart_type: "scatter_reg".into(),
            payload: serde_json::json!({ "x": x_vecs[0], "y": ys, "fitted": fitted.as_slice(), "x_name": x_names[0], "y_name": y_col }),
        }
    } else {
        ChartSpec {
            title: "Residuals vs Fitted (Ŷ)".into(),
            chart_type: "scatter_reg".into(),
            payload: serde_json::json!({ "x": fitted.as_slice(), "y": resid.as_slice(), "x_name": "Predicted (Ŷ)", "y_name": "Residuals" }),
        }
    };

    let vif_pairs: Vec<(String, f64)> = x_names
        .iter()
        .zip(vifs.iter())
        .filter_map(|(name, v)| v.map(|val| (name.clone(), val)))
        .collect();
    let mut reg_guards = crate::stats::guards::check_linear_regression(resid, &vif_pairs, dw, alpha);
    reg_guards.extend(crate::stats::guards::check_categorical_coding_info(&expanded.coded_summary));

    Ok(AnalysisResult {
        title: format!("Linear Regression — {y_col}"),
        decision: format!(
            "Equation: {eq}. F({k}, {}) = {f_val:.4}, p = {f_p:.4}, R² = {r2:.4} ({:.1}% explained).",
            n - p, r2 * 100.0
        ),
        apa: Some(format!(
            "A {} linear regression {} {y_col}, F({k}, {}) = {f_val:.2}, {}, R² = {r2:.3}, Adj. R² = {adj_r2:.3}.",
            if k == 1 { "simple" } else { "multiple" },
            if reject { "significantly predicted" } else { "did not significantly predict" },
            n - p,
            fmt_p_apa(f_p)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Model Summary".into(),
                headers: vec!["R", "R²", "Adjusted R²", "Std. Error", "Durbin-Watson", "N"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!(round4(r2.max(0.0).sqrt())), serde_json::json!(round4(r2)), serde_json::json!(round4(adj_r2)), serde_json::json!(round4(ms_res.sqrt())), serde_json::json!(round4(dw)), serde_json::json!(n)]],
            },
            StatTable {
                caption: "ANOVA".into(),
                headers: vec!["Source", "SS", "df", "MS", "F", "p-value"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!("Regression"), serde_json::json!(round4(ss_reg)), serde_json::json!(k), serde_json::json!(round4(ms_reg)), serde_json::json!(round4(f_val)), serde_json::json!(round4(f_p))],
                    vec![serde_json::json!("Residual"), serde_json::json!(round4(ss_res)), serde_json::json!(n - p), serde_json::json!(round4(ms_res)), serde_json::json!(""), serde_json::json!("")],
                    vec![serde_json::json!("Total"), serde_json::json!(round4(ss_tot)), serde_json::json!(n - 1), serde_json::json!(""), serde_json::json!(""), serde_json::json!("")],
                ],
            },
            StatTable { caption: "Coefficients".into(), headers: coef_headers, rows: coef_rows },
        ],
        charts: vec![chart],
        r_code: format!("model <- lm(`{y_col}` ~ {}, data = data)\nsummary(model)", expanded.r_terms.join(" + ")),
        spss_syntax: format!("REGRESSION /DEPENDENT {y_col} /METHOD=ENTER {}.", x_cols.join(" ")),
        save_columns,
        guards: reg_guards,
    })
}

pub fn chi_square_crosstab(
    ds: &Dataset,
    row_col: &str,
    col_col: &str,
    alpha: f64,
    show_expected: bool,
) -> Result<AnalysisResult, String> {
    let rv = ds.labeled_values(row_col)?;
    let cv = ds.labeled_values(col_col)?;
    let mut r_cats = BTreeSet::new();
    let mut c_cats = BTreeSet::new();
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (ro, co) in rv.into_iter().zip(cv) {
        if let (Some(r), Some(c)) = (ro, co) {
            r_cats.insert(r.clone());
            c_cats.insert(c.clone());
            *counts.entry((r, c)).or_insert(0) += 1;
        }
    }
    let r_list: Vec<String> = r_cats.into_iter().collect();
    let c_list: Vec<String> = c_cats.into_iter().collect();
    if r_list.len() < 2 || c_list.len() < 2 {
        return Err("Chi-Square requires at least 2 categories in both variables.".into());
    }

    let mut row_totals = vec![0usize; r_list.len()];
    let mut col_totals = vec![0usize; c_list.len()];
    let mut n = 0usize;
    let mut obs_rows = Vec::new();
    for (ri, r) in r_list.iter().enumerate() {
        let mut row = vec![serde_json::json!(r)];
        for (ci, c) in c_list.iter().enumerate() {
            let cnt = *counts.get(&(r.clone(), c.clone())).unwrap_or(&0);
            row_totals[ri] += cnt;
            col_totals[ci] += cnt;
            n += cnt;
            row.push(serde_json::json!(cnt));
        }
        row.push(serde_json::json!(row_totals[ri]));
        obs_rows.push(row);
    }

    let mut chi2 = 0.0;
    let mut exp_rows = Vec::new();
    let mut exp_flat = Vec::with_capacity(r_list.len() * c_list.len());
    for (ri, r) in r_list.iter().enumerate() {
        let mut erow = vec![serde_json::json!(r)];
        for (ci, c) in c_list.iter().enumerate() {
            let obs = *counts.get(&(r.clone(), c.clone())).unwrap_or(&0) as f64;
            let exp = (row_totals[ri] * col_totals[ci]) as f64 / n as f64;
            exp_flat.push(exp);
            if exp > 0.0 {
                chi2 += (obs - exp).powi(2) / exp;
            }
            erow.push(serde_json::json!(round2(exp)));
        }
        exp_rows.push(erow);
    }

    let dof = (r_list.len() - 1) * (c_list.len() - 1);
    let p_val = 1.0 - ChiSquared::new(dof as f64).map_err(|e| e.to_string())?.cdf(chi2);
    let min_dim = (r_list.len() - 1).min(c_list.len() - 1) as f64;
    let cramers_v = (chi2 / (n as f64 * min_dim)).sqrt();
    let reject = p_val < alpha;

    let mut obs_headers = vec![row_col.to_string()];
    obs_headers.extend(c_list.iter().cloned());
    obs_headers.push("Total".into());

    let mut tables = vec![StatTable { caption: "Observed Crosstabulation".into(), headers: obs_headers, rows: obs_rows }];
    if show_expected {
        let mut eh = vec![row_col.to_string()];
        eh.extend(c_list.iter().cloned());
        tables.push(StatTable { caption: "Expected Counts".into(), headers: eh, rows: exp_rows });
    }
    tables.push(StatTable {
        caption: "Chi-Square Tests".into(),
        headers: vec!["Test", "χ²", "df", "p-value", "Cramér's V", "N"].into_iter().map(String::from).collect(),
        rows: vec![vec![serde_json::json!("Pearson Chi-Square"), serde_json::json!(round4(chi2)), serde_json::json!(dof), serde_json::json!(round4(p_val)), serde_json::json!(round4(cramers_v)), serde_json::json!(n)]],
    });

    Ok(AnalysisResult {
        title: format!("Crosstabs & Chi-Square — {row_col} × {col_col}"),
        decision: format!("χ²({dof}) = {chi2:.4}, p = {p_val:.4} → {} (Cramér's V = {cramers_v:.4}).", if reject { "Reject H₀; significant association" } else { "Fail to reject H₀ (independent)" }),
        apa: Some(format!("A chi-square test of independence showed {} association between {row_col} and {col_col}, χ²({dof}, N = {n}) = {chi2:.2}, {}, V = {cramers_v:.3}.", if reject { "a significant" } else { "no significant" }, fmt_p_apa(p_val))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts: vec![],
        r_code: format!("chisq.test(table(data[[\"{row_col}\"]], data[[\"{col_col}\"]]))"),
        spss_syntax: format!("CROSSTABS /TABLES={row_col} BY {col_col} /STATISTICS=CHISQ PHI /CELLS=COUNT EXPECTED."),
        save_columns: None,
        guards: crate::stats::guards::check_chi_square(&exp_flat, r_list.len(), c_list.len()),
    })
}

pub fn gof_chisquare(
    ds: &Dataset,
    col: &str,
    expected_probs: Option<&str>,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let vals = ds.labeled_values(col)?;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for v in vals.into_iter().flatten() {
        *counts.entry(v).or_insert(0) += 1;
    }
    let mut entries: Vec<(String, usize)> = counts.into_iter().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let k = entries.len();
    if k < 2 {
        return Err("Goodness-of-Fit test requires at least 2 categories.".into());
    }
    let n: f64 = entries.iter().map(|(_, c)| *c as f64).sum();

    let probs: Vec<f64> = if let Some(s) = expected_probs.map(|x| x.trim()).filter(|x| !x.is_empty()) {
        let parsed: Vec<f64> = s.split(',').filter_map(|p| p.trim().replace(',', ".").parse::<f64>().ok()).collect();
        if parsed.len() != k {
            return Err(format!("Provide exactly {k} comma-separated probabilities/weights."));
        }
        let sum: f64 = parsed.iter().sum();
        parsed.into_iter().map(|p| p / sum).collect()
    } else {
        vec![1.0 / k as f64; k]
    };

    let mut chi2 = 0.0;
    let mut rows = Vec::new();
    let mut cats = Vec::new();
    let mut obs_v = Vec::new();
    let mut exp_v = Vec::new();
    for ((cat, cnt), pr) in entries.iter().zip(probs.iter()) {
        let o = *cnt as f64;
        let e = n * pr;
        let contrib = if e > 0.0 { (o - e).powi(2) / e } else { 0.0 };
        chi2 += contrib;
        cats.push(cat.clone());
        obs_v.push(*cnt);
        exp_v.push(round2(e));
        rows.push(vec![serde_json::json!(cat), serde_json::json!(cnt), serde_json::json!(round4(*pr)), serde_json::json!(round2(e)), serde_json::json!(round4(contrib))]);
    }
    let p_val = 1.0 - ChiSquared::new((k - 1) as f64).map_err(|e| e.to_string())?.cdf(chi2);
    let reject = p_val < alpha;

    Ok(AnalysisResult {
        title: format!("Chi-Square Goodness-of-Fit — {col}"),
        decision: format!("χ²({}) = {chi2:.4}, p = {p_val:.4} → {}.", k - 1, if reject { "Reject H₀; observed proportions differ from expected" } else { "Fail to reject H₀; fits expected proportions" }),
        apa: Some(format!("χ²({}) = {chi2:.2}, {}.", k - 1, fmt_p_apa(p_val))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable { caption: "Observed vs Expected".into(), headers: vec!["Category", "Observed", "Expected Prop.", "Expected", "χ² Contrib."].into_iter().map(String::from).collect(), rows },
            StatTable { caption: "Goodness-of-Fit Test".into(), headers: vec!["N", "df", "χ²", "p-value"].into_iter().map(String::from).collect(), rows: vec![vec![serde_json::json!(n as usize), serde_json::json!(k - 1), serde_json::json!(round4(chi2)), serde_json::json!(round4(p_val))]] },
        ],
        charts: vec![ChartSpec {
            title: format!("{col} — Observed vs Expected"),
            chart_type: "grouped_bar".into(),
            payload: serde_json::json!({ "labels": cats, "series": [{ "name": "Observed", "data": obs_v }, { "name": "Expected", "data": exp_v }] }),
        }],
        r_code: format!("chisq.test(table(data[[\"{col}\"]]))"),
        spss_syntax: format!("NPAR TESTS /CHISQUARE={col}."),
        save_columns: None,
        guards: Vec::new(),
    })
}
