use crate::dataset::{Dataset, Measure, VarType};
use crate::stats::{
    fmt_num4, fmt_p_apa, mean, pearson_r_ci, rank_data, round2, round4, sample_var, AnalysisResult,
    ChartSpec, StatTable,
};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use statrs::function::gamma::ln_gamma;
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
        return (f64::NAN, f64::NAN);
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

/// Σt(t−1), Σt(t−1)(t−2) and Σt(t−1)(2t+5) over groups of tied values.
fn tie_sums(v: &[f64]) -> (f64, f64, f64) {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let (mut s2, mut s3, mut sv) = (0.0, 0.0, 0.0);
    let mut i = 0;
    while i < s.len() {
        let mut j = i;
        while j + 1 < s.len() && s[j + 1] == s[i] {
            j += 1;
        }
        let t = (j - i + 1) as f64;
        s2 += t * (t - 1.0);
        s3 += t * (t - 1.0) * (t - 2.0);
        sv += t * (t - 1.0) * (2.0 * t + 5.0);
        i = j + 1;
    }
    (s2, s3, sv)
}

/// Kendall's τ-b with the tie-corrected normal approximation for S
/// (SPSS NONPAR CORR; R `cor.test(method = "kendall", exact = FALSE)`).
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
            let ax = dx == 0.0;
            let ay = dy == 0.0;
            if ax && ay {
                continue;
            } else if ax {
                tx += 1;
            } else if ay {
                ty += 1;
            } else if (dx > 0.0) == (dy > 0.0) {
                c += 1;
            } else {
                d += 1;
            }
        }
    }
    let denom = (((c + d + tx) as f64) * ((c + d + ty) as f64)).sqrt();
    if denom <= 0.0 {
        return (f64::NAN, f64::NAN);
    }
    let tau = (c - d) as f64 / denom;
    let nf = n as f64;
    let (x2, x3, xv) = tie_sums(x);
    let (y2, y3, yv) = tie_sums(y);
    let var_s = (nf * (nf - 1.0) * (2.0 * nf + 5.0) - xv - yv) / 18.0
        + x2 * y2 / (2.0 * nf * (nf - 1.0))
        + x3 * y3 / (9.0 * nf * (nf - 1.0) * (nf - 2.0));
    let z = (c - d) as f64 / var_s.sqrt();
    let p = 2.0 * (1.0 - Normal::standard().cdf(z.abs()));
    (tau, p.clamp(0.0, 1.0))
}

pub fn correlation_matrix(
    ds: &Dataset,
    cols: &[String],
    method: &str,
) -> Result<AnalysisResult, String> {
    correlation_matrix_with_opts(ds, cols, method, "none")
}

pub fn correlation_matrix_with_opts(
    ds: &Dataset,
    cols: &[String],
    method: &str,
    p_adjust: &str,
) -> Result<AnalysisResult, String> {
    if cols.len() < 2 {
        return Err("Correlation matrix requires at least 2 numeric variables.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let adj_method = match p_adjust {
        "bonferroni" => "bonferroni",
        "holm" => "holm",
        "fdr" | "bh" => "fdr",
        _ => "none",
    };
    let adj_label = match adj_method {
        "bonferroni" => "Bonferroni",
        "holm" => "Holm",
        "fdr" => "BH (FDR)",
        _ => "None",
    };

    type CorrPairMap = BTreeMap<(usize, usize), Option<(f64, f64, usize)>>;
    let k = cols.len();
    let mut pair_map: CorrPairMap = BTreeMap::new();
    let mut valid_keys: Vec<(usize, usize)> = Vec::new();
    let mut raw_ps: Vec<f64> = Vec::new();

    for i in 0..k {
        for j in (i + 1)..k {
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
                pair_map.insert((i, j), None);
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
                if r_val.is_finite() {
                    pair_map.insert((i, j), Some((r_val, p_val, xs.len())));
                    valid_keys.push((i, j));
                    raw_ps.push(p_val);
                } else {
                    pair_map.insert((i, j), None);
                }
            }
        }
    }

    let adj_ps = crate::stats::adjust_p_values(&raw_ps, adj_method);
    let mut adj_lookup: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for (key, &ap) in valid_keys.iter().zip(adj_ps.iter()) {
        adj_lookup.insert(*key, ap);
    }

    let mut headers = vec!["Variable".to_string()];
    headers.extend(cols.iter().cloned());
    let mut rows = Vec::new();
    let mut z_mat: Vec<Vec<f64>> = Vec::new();
    let mut pearson_ci_rows: Vec<Vec<serde_json::Value>> = Vec::new();
    let mut nonparam_adj_rows: Vec<Vec<serde_json::Value>> = Vec::new();

    for (i, c1) in cols.iter().enumerate() {
        let mut row = vec![serde_json::json!(c1)];
        let mut z_row = Vec::new();
        for (j, c2) in cols.iter().enumerate() {
            if i == j {
                row.push(serde_json::json!("1.000"));
                z_row.push(1.0);
                continue;
            }
            let key = if i < j { (i, j) } else { (j, i) };
            match pair_map.get(&key).and_then(|v| *v) {
                None => {
                    row.push(serde_json::json!("—"));
                    z_row.push(f64::NAN);
                }
                Some((r_val, p_raw, n_pair)) => {
                    let p_disp = if adj_method == "none" {
                        p_raw
                    } else {
                        *adj_lookup.get(&key).unwrap_or(&p_raw)
                    };
                    if i < j {
                        if method == "pearson" {
                            if let Some((ci_lo, ci_hi)) = pearson_r_ci(r_val, n_pair, 0.05) {
                                if adj_method == "none" {
                                    pearson_ci_rows.push(vec![
                                        serde_json::json!(c1),
                                        serde_json::json!(c2),
                                        serde_json::json!(round4(r_val)),
                                        serde_json::json!(round4(ci_lo)),
                                        serde_json::json!(round4(ci_hi)),
                                        serde_json::json!(round4(p_raw)),
                                        serde_json::json!(n_pair),
                                    ]);
                                } else {
                                    pearson_ci_rows.push(vec![
                                        serde_json::json!(c1),
                                        serde_json::json!(c2),
                                        serde_json::json!(round4(r_val)),
                                        serde_json::json!(round4(ci_lo)),
                                        serde_json::json!(round4(ci_hi)),
                                        serde_json::json!(round4(p_raw)),
                                        serde_json::json!(round4(p_disp)),
                                        serde_json::json!(n_pair),
                                    ]);
                                }
                            }
                        } else if adj_method != "none" {
                            nonparam_adj_rows.push(vec![
                                serde_json::json!(c1),
                                serde_json::json!(c2),
                                serde_json::json!(round4(r_val)),
                                serde_json::json!(round4(p_raw)),
                                serde_json::json!(round4(p_disp)),
                                serde_json::json!(n_pair),
                            ]);
                        }
                    }
                    let star = if p_disp < 0.01 { "**" } else if p_disp < 0.05 { "*" } else { "" };
                    let p_tag = if adj_method == "none" { "p" } else { "p_adj" };
                    row.push(serde_json::json!(format!("{r_val:.4}{star} ({p_tag}={p_disp:.4})")));
                    z_row.push(round4(r_val));
                }
            }
        }
        rows.push(row);
        z_mat.push(z_row);
    }

    let mut corr_guards = if method == "pearson" {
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

    let constant: Vec<&str> = cols
        .iter()
        .filter(|c| ds.numeric_values(c).is_ok_and(|v| v.len() > 1 && v.iter().all(|x| *x == v[0])))
        .map(|c| c.as_str())
        .collect();
    if !constant.is_empty() {
        corr_guards.push(crate::stats::AssumptionGuard {
            severity: "warning".into(),
            assumption: "Constant Variable".into(),
            message: format!(
                "Every value of '{}' is the same, so its correlations are undefined and shown as —.",
                constant.join("', '")
            ),
            action_label: None,
            action_request: None,
        });
    }

    let matrix_caption = if adj_method == "none" {
        format!("Correlations ({method})")
    } else {
        format!("Correlations ({method} · {adj_label}-adjusted p)")
    };
    let mut tables = vec![StatTable {
        caption: matrix_caption,
        headers,
        rows,
    }];
    if method == "pearson" && !pearson_ci_rows.is_empty() {
        let ci_headers = if adj_method == "none" {
            vec!["Variable 1", "Variable 2", "r", "95% CI Lower", "95% CI Upper", "p-value", "N"]
                .into_iter()
                .map(String::from)
                .collect()
        } else {
            vec![
                "Variable 1".into(),
                "Variable 2".into(),
                "r".into(),
                "95% CI Lower".into(),
                "95% CI Upper".into(),
                "p-raw".into(),
                format!("p-adj ({adj_label})"),
                "N".into(),
            ]
        };
        tables.push(StatTable {
            caption: "Pairwise Pearson Correlations with 95% CI (Fisher z)".into(),
            headers: ci_headers,
            rows: pearson_ci_rows,
        });
    } else if adj_method != "none" && !nonparam_adj_rows.is_empty() {
        let stat_hdr = if method == "spearman" { "ρ" } else { "τ-b" };
        tables.push(StatTable {
            caption: format!("Pairwise {method} Correlations ({adj_label}-Adjusted p)"),
            headers: vec![
                "Variable 1".into(),
                "Variable 2".into(),
                stat_hdr.into(),
                "p-raw".into(),
                format!("p-adj ({adj_label})"),
                "N".into(),
            ],
            rows: nonparam_adj_rows,
        });
    }

    let c_list = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    let r_exact = if method == "pearson" { "" } else { ", exact = FALSE" };
    let r_adj = match adj_method {
        "holm" => "holm",
        "fdr" => "BH",
        "bonferroni" => "bonferroni",
        _ => "none",
    };
    let r_code = format!(
        "vars <- c({c_list})\ncor(data[, vars], use = \"pairwise.complete.obs\", method = \"{method}\")\npairs <- combn(vars, 2)\np <- apply(pairs, 2, function(v) cor.test(data[[v[1]]], data[[v[2]]], method = \"{method}\"{r_exact})$p.value)\ndata.frame(var1 = pairs[1, ], var2 = pairs[2, ], p = p.adjust(p, method = \"{r_adj}\"))"
    );

    Ok(AnalysisResult {
        title: if adj_method == "none" {
            format!("Correlation Matrix ({method})")
        } else {
            format!("Correlation Matrix ({method}, {adj_label} Adjusted)")
        },
        decision: format!(
            "Computed {method} correlation matrix across {} variables{}.",
            cols.len(),
            if adj_method == "none" {
                " (* p < .05, ** p < .01)".to_string()
            } else {
                format!(" with {adj_label} p-value adjustment (* p_adj < .05, ** p_adj < .01)")
            }
        ),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables,
        charts: vec![ChartSpec {
            title: format!("Correlation Heatmap ({method})"),
            chart_type: "heatmap".into(),
            payload: serde_json::json!({ "labels": cols, "matrix": z_mat }),
        }],
        r_code,
        spss_syntax: format!("CORRELATIONS /VARIABLES={} /PRINT=TWOTAIL NOSIG.", cols.join(" ")),
        save_columns: None,
        guards: corr_guards,
        sample_note: None,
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
    for (name, vals, resid) in [(x_col, &xs, &rx), (y_col, &ys, &ry)] {
        let spread = sample_var(vals).sqrt();
        if spread <= 0.0 {
            return Err(format!("Every value of '{name}' is the same, so its partial correlation is undefined."));
        }
        if sample_var(resid).sqrt() <= spread * 1e-10 {
            return Err(format!(
                "'{name}' is completely determined by the control variables, so its partial correlation is undefined."
            ));
        }
    }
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
        r_code: format!("d <- na.omit(data[, c(\"{x_col}\", \"{y_col}\", {})])\nppcor::pcor.test(d[, 1], d[, 2], d[, -(1:2)])", control_cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")),
        spss_syntax: format!("PARTIAL CORR /VARIABLES={x_col} {y_col} BY {}.", control_cols.join(" ")),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

#[derive(Debug, Clone)]
pub struct OlsFitCore {
    pub beta: Vec<f64>,
    pub std_errors: Vec<f64>,
    pub hc3_std_errors: Vec<f64>,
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
    pub leverage: Vec<f64>,
    pub std_residuals: Vec<f64>,
    pub cooks_d: Vec<f64>,
    pub has_leverage_one: bool,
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
    let u_m = svd
        .u
        .as_ref()
        .ok_or_else(|| "SVD did not produce left singular vectors.".to_string())?;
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

    // Back-transform beta and (X^T X)^{-1} to original unscaled coordinates
    let mut beta = vec![0.0_f64; p];
    let mut intercept = y_mean;
    for j in 0..k {
        let bj = gamma[j] / x_scales[j];
        beta[j + 1] = bj;
        intercept -= bj * x_means[j];
    }
    beta[0] = intercept;

    let mut b_mat = DMatrix::zeros(k, k);
    for a in 0..k {
        for b in 0..k {
            b_mat[(a, b)] = cz[(a, b)] / (x_scales[a] * x_scales[b]);
        }
    }
    let mu_vec = DVector::from_column_slice(&x_means);
    let b0_vec = -(&b_mat * &mu_vec);
    let a00 = (1.0 / n as f64) + mu_vec.dot(&(&b_mat * &mu_vec));

    let mut xtx_inv_diag = vec![0.0_f64; p];
    xtx_inv_diag[0] = a00.max(0.0);
    for j in 0..k {
        xtx_inv_diag[j + 1] = b_mat[(j, j)].max(0.0);
    }
    let _ = b0_vec;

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
    if !ss_tot.is_finite() || ss_tot <= 1e-15 {
        return Err("Dependent variable (Y) has zero variance (constant values); regression is undefined.".into());
    }
    let ss_res: f64 = residuals.iter().map(|e| e * e).sum();
    let ss_reg = (ss_tot - ss_res).max(0.0);
    let df_reg = k as f64;
    let df_res = (n - p) as f64;
    let ms_reg = ss_reg / df_reg;
    let ms_res = ss_res / df_res;
    let residual_sd = ms_res.max(0.0).sqrt();
    let r_squared = if ss_tot > 0.0 { 1.0 - ss_res / ss_tot } else { 0.0 };
    let adj_r_squared = 1.0 - (1.0 - r_squared) * ((n - 1) as f64 / df_res);
    let f_stat = if ms_res > 1e-15 {
        ms_reg / ms_res
    } else if ms_reg > 1e-15 {
        f64::INFINITY
    } else {
        0.0
    };
    let std_errors: Vec<f64> = (0..p)
        .map(|j| (ms_res * xtx_inv_diag[j]).max(0.0).sqrt())
        .collect();

    // Leverage h_ii = 1/n + ||U_{i, :k}||^2, Standardized Residuals, Cook's Distance, and Centered/Scaled HC3 SE
    let mut leverage = Vec::with_capacity(n);
    let mut std_residuals = Vec::with_capacity(n);
    let mut cooks_d = Vec::with_capacity(n);
    let mut has_leverage_one = false;

    let mut c_z_aug = DMatrix::zeros(p, p);
    c_z_aug[(0, 0)] = 1.0 / n as f64;
    for a in 0..k {
        for b in 0..k {
            c_z_aug[(a + 1, b + 1)] = cz[(a, b)];
        }
    }

    let mut meat_z = DMatrix::zeros(p, p);
    let mut z_row = vec![0.0_f64; p];
    z_row[0] = 1.0;

    for i in 0..n {
        let mut h_i = 1.0 / n as f64;
        for r in 0..k {
            let u_ir = u_m[(i, r)];
            h_i += u_ir * u_ir;
        }
        h_i = h_i.clamp(0.0, 1.0);
        let one_minus_h = 1.0 - h_i;
        let e_i = residuals[i];
        let (sr, cd, w_i) = if one_minus_h <= 1e-10 {
            has_leverage_one = true;
            (0.0, 0.0, 0.0)
        } else {
            let sr = if residual_sd > 1e-15 {
                e_i / (residual_sd * one_minus_h.sqrt())
            } else {
                0.0
            };
            let cd = if ms_res > 1e-15 {
                (e_i * e_i / (p as f64 * ms_res)) * (h_i / (one_minus_h * one_minus_h))
            } else {
                0.0
            };
            let w_i = (e_i * e_i) / (one_minus_h * one_minus_h);
            (sr, cd, w_i)
        };
        leverage.push(h_i);
        std_residuals.push(sr);
        cooks_d.push(cd);

        if w_i > 0.0 {
            for j in 0..k {
                z_row[j + 1] = z_data[i * k + j];
            }
            for a in 0..p {
                let wa = w_i * z_row[a];
                for b in a..p {
                    let inc = wa * z_row[b];
                    meat_z[(a, b)] += inc;
                    if a != b {
                        meat_z[(b, a)] += inc;
                    }
                }
            }
        }
    }
    let v_z = &c_z_aug * &meat_z * &c_z_aug;
    let mut t_mat = DMatrix::zeros(p, p);
    t_mat[(0, 0)] = 1.0;
    for j in 0..k {
        t_mat[(0, j + 1)] = -x_means[j] / x_scales[j];
        t_mat[(j + 1, j + 1)] = 1.0 / x_scales[j];
    }
    let v_hc3 = &t_mat * &v_z * t_mat.transpose();
    let hc3_std_errors: Vec<f64> = (0..p).map(|j| v_hc3[(j, j)].max(0.0).sqrt()).collect();

    Ok(OlsFitCore {
        beta,
        std_errors,
        hc3_std_errors,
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
        leverage,
        std_residuals,
        cooks_d,
        has_leverage_one,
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

fn build_residual_qq_chart(std_resids: &[f64], title: &str) -> ChartSpec {
    let mut sorted: Vec<f64> = std_resids.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let norm = Normal::standard();
    let mut qq_x = Vec::with_capacity(n);
    for i in 0..n {
        let prob = ((i as f64) + 0.625) / ((n as f64) + 0.25);
        qq_x.push(round4(norm.inverse_cdf(prob)));
    }
    let q_line: Vec<f64> = qq_x.clone();
    ChartSpec {
        title: title.to_string(),
        chart_type: "qq".into(),
        payload: serde_json::json!({
            "x": qq_x,
            "y": sorted.iter().map(|&v| round4(v)).collect::<Vec<_>>(),
            "line": q_line,
            "x_name": "Theoretical Quantiles",
            "y_name": "Standardized Residuals",
            "line_name": "y = x"
        }),
    }
}

fn build_cooks_chart(cooks_d: &[f64], row_indices: &[usize], title: &str) -> ChartSpec {
    let n = cooks_d.len().max(1);
    let thresh = 4.0 / n as f64;
    let rows_1based: Vec<usize> = row_indices.iter().map(|&r| r + 1).collect();
    let vals: Vec<f64> = cooks_d.iter().map(|&v| round4(v)).collect();
    ChartSpec {
        title: title.to_string(),
        chart_type: "cooks_d".into(),
        payload: serde_json::json!({
            "rows": rows_1based,
            "values": vals,
            "threshold": round4(thresh),
        }),
    }
}

fn coef_t_p(b: f64, se: f64, t_dist: &StudentsT) -> (serde_json::Value, f64) {
    if se > 1e-15 {
        let t_v = b / se;
        let p_v = 2.0 * (1.0 - t_dist.cdf(t_v.abs()));
        (serde_json::json!(round4(t_v)), p_v)
    } else if b.abs() > 1e-15 {
        (serde_json::json!(if b > 0.0 { "∞" } else { "-∞" }), 0.0)
    } else {
        (serde_json::json!(0.0), 1.0)
    }
}

fn f_cell_and_p(f_stat: f64, df1: f64, df2: f64) -> Result<(serde_json::Value, String, f64), String> {
    if f_stat.is_infinite() {
        Ok((serde_json::json!("∞"), "∞".to_string(), 0.0))
    } else {
        let f_p = 1.0
            - FisherSnedecor::new(df1, df2)
                .map_err(|e| e.to_string())?
                .cdf(f_stat);
        Ok((serde_json::json!(round4(f_stat)), format!("{f_stat:.4}"), f_p))
    }
}

fn apa_f(f: f64) -> String {
    if f.is_finite() { format!("{f:.2}") } else { "∞".into() }
}

fn build_hc3_table(
    beta: &[f64],
    hc3_se: &[f64],
    x_names: &[String],
    df_res: f64,
) -> Result<StatTable, String> {
    let t_dist = StudentsT::new(0.0, 1.0, df_res).map_err(|e| e.to_string())?;
    let mut rows = Vec::with_capacity(beta.len());
    for j in 0..beta.len() {
        let b = beta[j];
        let se = hc3_se[j];
        let (t_cell, p_v) = coef_t_p(b, se, &t_dist);
        rows.push(vec![
            serde_json::json!(if j == 0 { "(Constant)".to_string() } else { x_names[j - 1].clone() }),
            serde_json::json!(round4(b)),
            serde_json::json!(round4(se)),
            t_cell,
            serde_json::json!(round4(p_v)),
        ]);
    }
    Ok(StatTable {
        caption: "Robust Coefficients (HC3 Heteroskedasticity-Consistent SE)".into(),
        headers: vec!["Variable", "B", "HC3 Std. Error", "HC3 t", "HC3 p-value"]
            .into_iter()
            .map(String::from)
            .collect(),
        rows,
    })
}

fn build_diagnostics_tables(fit: &OlsFitCore, row_indices: &[usize], p: usize) -> Vec<StatTable> {
    let n = fit.residuals.len();
    let cook_thresh = 4.0 / n.max(1) as f64;
    let lev_thresh = (2.0 * p as f64) / n.max(1) as f64;

    let max_cook = fit.cooks_d.iter().copied().fold(0.0_f64, f64::max);
    let max_lev = fit.leverage.iter().copied().fold(0.0_f64, f64::max);
    let max_sr = fit
        .std_residuals
        .iter()
        .copied()
        .map(f64::abs)
        .fold(0.0_f64, f64::max);
    let cook_flagged = fit.cooks_d.iter().filter(|&&d| d > cook_thresh).count();
    let lev_flagged = fit.leverage.iter().filter(|&&h| h > lev_thresh).count();

    let summary = StatTable {
        caption: "Regression Diagnostics & Influence Summary".into(),
        headers: vec!["Diagnostic Metric", "Observed", "Threshold / Guideline", "Flagged Cases"]
            .into_iter()
            .map(String::from)
            .collect(),
        rows: vec![
            vec![
                serde_json::json!("Max Cook's Distance (D)"),
                serde_json::json!(round4(max_cook)),
                serde_json::json!(format!("4/n = {:.4}", cook_thresh)),
                serde_json::json!(cook_flagged),
            ],
            vec![
                serde_json::json!("Max Leverage (hᵢᵢ)"),
                serde_json::json!(round4(max_lev)),
                serde_json::json!(format!("2p/n = {:.4}", lev_thresh)),
                serde_json::json!(lev_flagged),
            ],
            vec![
                serde_json::json!("Max |Standardized Residual|"),
                serde_json::json!(round4(max_sr)),
                serde_json::json!("|z| > 3.00"),
                serde_json::json!(fit.std_residuals.iter().filter(|&&r| r.abs() > 3.0).count()),
            ],
        ],
    };

    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| fit.cooks_d[b].total_cmp(&fit.cooks_d[a]));
    let top_rows = order
        .into_iter()
        .take(5)
        .map(|i| {
            let mut flags = Vec::new();
            if fit.cooks_d[i] > cook_thresh {
                flags.push("Cook's D");
            }
            if fit.leverage[i] > lev_thresh {
                flags.push("Leverage");
            }
            if fit.std_residuals[i].abs() > 3.0 {
                flags.push("Outlier");
            }
            vec![
                serde_json::json!(row_indices[i] + 1),
                serde_json::json!(round4(fit.residuals[i])),
                serde_json::json!(round4(fit.std_residuals[i])),
                serde_json::json!(round4(fit.leverage[i])),
                serde_json::json!(round4(fit.cooks_d[i])),
                serde_json::json!(if flags.is_empty() { "OK".into() } else { flags.join(", ") }),
            ]
        })
        .collect();

    let top_table = StatTable {
        caption: "Top Influential Observations (by Cook's Distance)".into(),
        headers: vec!["Row #", "Residual", "Std. Residual", "Leverage (hᵢᵢ)", "Cook's D", "Flag"]
            .into_iter()
            .map(String::from)
            .collect(),
        rows: top_rows,
    };

    vec![summary, top_table]
}

pub fn linear_regression(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
    save_cols: bool,
) -> Result<AnalysisResult, String> {
    linear_regression_full(ds, y_col, x_cols, alpha, save_cols, &BTreeMap::new(), false)
}

pub fn linear_regression_with_opts(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
    save_cols: bool,
    reference_levels: &BTreeMap<String, String>,
) -> Result<AnalysisResult, String> {
    linear_regression_full(ds, y_col, x_cols, alpha, save_cols, reference_levels, false)
}

pub fn linear_regression_full(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
    save_cols: bool,
    reference_levels: &BTreeMap<String, String>,
    robust_se: bool,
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
    let (f_cell, f_str, f_p) = f_cell_and_p(fit.f_stat, df_reg, df_res)?;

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
        let (t_cell, p_v) = coef_t_p(b, se, &t_dist);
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
            t_cell,
            serde_json::json!(round4(p_v)),
        ];
        if k >= 2 {
            row.push(serde_json::json!(if j == 0 { None } else { vifs[j - 1].map(round4) }));
        }
        coef_rows.push(row);
    }

    let mut eq = format!("{y_col} = {}", fmt_num4(beta[0]));
    for (i, name) in x_names.iter().enumerate() {
        let b = beta[i + 1];
        eq.push_str(&format!(" {} {}·{name}", if b >= 0.0 { "+" } else { "-" }, fmt_num4(b.abs())));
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

    let primary_chart = if k == 1 && !expanded.has_categorical {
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
    if fit.has_leverage_one {
        reg_guards.push(crate::stats::AssumptionGuard {
            severity: "warning".into(),
            assumption: "Exact Leverage-1 Observation (hᵢᵢ = 1.0)".into(),
            message: "One or more observations have exact leverage hᵢᵢ = 1.0 (e.g., singleton categorical level). Cook's Distance and HC3 robust SE are mathematically undefined for those points.".into(),
            action_label: None,
            action_request: None,
        });
    }

    let mut tables = vec![
        StatTable {
            caption: "Model Summary".into(),
            headers: vec!["R", "R²", "Adjusted R²", "Std. Error", "Durbin-Watson", "N"].into_iter().map(String::from).collect(),
            rows: vec![vec![serde_json::json!(round4(r2.max(0.0).sqrt())), serde_json::json!(round4(r2)), serde_json::json!(round4(adj_r2)), serde_json::json!(round4(ms_res.sqrt())), serde_json::json!(round4(dw)), serde_json::json!(n)]],
        },
        StatTable {
            caption: "ANOVA".into(),
            headers: vec!["Source", "SS", "df", "MS", "F", "p-value"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!("Regression"), serde_json::json!(round4(ss_reg)), serde_json::json!(k), serde_json::json!(round4(ms_reg)), f_cell, serde_json::json!(round4(f_p))],
                vec![serde_json::json!("Residual"), serde_json::json!(round4(ss_res)), serde_json::json!(n - p), serde_json::json!(round4(ms_res)), serde_json::json!(""), serde_json::json!("")],
                vec![serde_json::json!("Total"), serde_json::json!(round4(ss_tot)), serde_json::json!(n - 1), serde_json::json!(""), serde_json::json!(""), serde_json::json!("")],
            ],
        },
        StatTable { caption: "Coefficients".into(), headers: coef_headers, rows: coef_rows },
    ];
    if robust_se {
        tables.push(build_hc3_table(beta, &fit.hc3_std_errors, x_names, df_res)?);
    }
    tables.extend(build_diagnostics_tables(&fit, &row_indices, p));

    let charts = vec![
        primary_chart,
        build_residual_qq_chart(&fit.std_residuals, "Normal Q-Q Plot of Standardized Residuals"),
        build_cooks_chart(&fit.cooks_d, &row_indices, "Cook's Distance (Influence Diagnostics)"),
    ];

    let mut r_code = format!("model <- lm(`{y_col}` ~ {}, data = data)\nsummary(model)", expanded.r_terms.join(" + "));
    if robust_se {
        r_code.push_str("\nlmtest::coeftest(model, vcov = sandwich::vcovHC(model, type = \"HC3\"))");
    }

    Ok(AnalysisResult {
        title: format!("Linear Regression — {y_col}"),
        decision: format!(
            "Equation: {eq}. F({k}, {}) = {f_str}, p = {f_p:.4}, R² = {r2:.4} ({:.1}% explained).",
            n - p, r2 * 100.0
        ),
        apa: Some(format!(
            "A {} linear regression {} {y_col}, F({k}, {}) = {}, {}, R² = {r2:.3}, Adj. R² = {adj_r2:.3}.",
            if k == 1 { "simple" } else { "multiple" },
            if reject { "significantly predicted" } else { "did not significantly predict" },
            n - p,
            apa_f(fit.f_stat),
            fmt_p_apa(f_p)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts,
        r_code,
        spss_syntax: format!("REGRESSION /DEPENDENT {y_col} /METHOD=ENTER {}.", x_cols.join(" ")),
        save_columns,
        guards: reg_guards,
        sample_note: None,
    })
}

pub fn hierarchical_regression(
    ds: &Dataset,
    y_col: &str,
    blocks: &[Vec<String>],
    alpha: f64,
    robust_se: bool,
    reference_levels: &BTreeMap<String, String>,
) -> Result<AnalysisResult, String> {
    if !alpha.is_finite() || !(0.0 < alpha && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    if blocks.len() < 2 {
        return Err("Hierarchical Regression requires at least 2 predictor blocks.".into());
    }
    if blocks.iter().any(|b| b.is_empty()) {
        return Err("Every hierarchical regression block must contain at least 1 predictor.".into());
    }
    let yi = ds.col_index(y_col).ok_or_else(|| format!("Column not found: {y_col}"))?;

    let mut all_x = Vec::new();
    let mut seen_x = BTreeSet::new();
    for blk in blocks {
        for c in blk {
            if c == y_col {
                return Err(format!("Dependent variable '{y_col}' cannot be a predictor."));
            }
            if !seen_x.insert(c.clone()) {
                return Err(format!("Predictor '{c}' appears in more than one block."));
            }
            all_x.push(c.clone());
        }
    }
    let xis: Vec<usize> = all_x
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    // Common listwise complete cases across Y and ALL blocks
    let mut row_indices = Vec::new();
    let mut ys = Vec::new();
    for r in 0..ds.n_rows {
        let Some(y) = ds.valid_numeric_at(yi, r) else {
            continue;
        };
        let all_ok = all_x.iter().zip(xis.iter()).all(|(name, &xi)| {
            if is_categorical_predictor(ds, xi, name, reference_levels) {
                ds.valid_text_at(xi, r).is_some()
            } else {
                ds.valid_numeric_at(xi, r).is_some()
            }
        });
        if all_ok {
            row_indices.push(r);
            ys.push(y);
        }
    }
    let n = ys.len();

    let mut cum_cols = Vec::new();
    let mut summary_rows = Vec::new();
    let mut anova_rows = Vec::new();
    let mut block_labels = Vec::new();
    let mut block_r2s = Vec::new();
    let mut block_deltas = Vec::new();
    let mut prev_r2 = 0.0_f64;
    let mut prev_ss_res = 0.0_f64;
    let mut prev_k = 0usize;
    let mut final_fit: Option<OlsFitCore> = None;
    let mut final_expanded: Option<ExpandedPredictors> = None;
    let mut final_f_p = 1.0_f64;
    let mut final_f_str = "0.0000".to_string();
    let mut apa_steps = Vec::new();
    let mut r_models = Vec::new();
    let mut spss_methods = Vec::new();

    for (bi, blk) in blocks.iter().enumerate() {
        cum_cols.extend(blk.iter().cloned());
        let expanded = build_regression_predictors(ds, &cum_cols, &row_indices, reference_levels)?;
        let k_b = expanded.names.len();
        let p_b = k_b + 1;
        if n <= p_b + 1 {
            return Err(format!(
                "Not enough complete observations (N = {n}) for Block {} ({k_b} predictors).",
                bi + 1
            ));
        }
        let fit = ols_fit_core(&ys, &expanded.x_vecs)?;
        let r2 = fit.r_squared;
        let adj_r2 = fit.adj_r_squared;
        let df_res = (n - p_b) as f64;
        let (f_cell, f_str, f_p) = f_cell_and_p(fit.f_stat, k_b as f64, df_res)?;

        let (delta_r2, delta_f_cell, delta_f, df1_chg, p_chg) = if bi == 0 {
            (r2, f_cell.clone(), fit.f_stat, k_b, f_p)
        } else {
            let dk = k_b.saturating_sub(prev_k).max(1);
            let d_r2 = (r2 - prev_r2).max(0.0);
            let d_ss = (prev_ss_res - fit.ss_res).max(0.0);
            if fit.ms_res > 1e-15 {
                let df_val = (d_ss / dk as f64) / fit.ms_res;
                let dp = 1.0
                    - FisherSnedecor::new(dk as f64, df_res)
                        .map_err(|e| e.to_string())?
                        .cdf(df_val);
                (d_r2, serde_json::json!(round4(df_val)), df_val, dk, dp)
            } else if d_ss > 1e-15 {
                (d_r2, serde_json::json!("∞"), f64::INFINITY, dk, 0.0)
            } else {
                (d_r2, serde_json::json!(0.0), 0.0, dk, 1.0)
            }
        };

        block_labels.push(format!("Block {}", bi + 1));
        block_r2s.push(round4(r2));
        block_deltas.push(round4(delta_r2));

        summary_rows.push(vec![
            serde_json::json!(format!("Block {} (+{})", bi + 1, blk.join(", "))),
            serde_json::json!(round4(r2.max(0.0).sqrt())),
            serde_json::json!(round4(r2)),
            serde_json::json!(round4(adj_r2)),
            serde_json::json!(round4(fit.residual_sd)),
            serde_json::json!(round4(delta_r2)),
            delta_f_cell,
            serde_json::json!(df1_chg),
            serde_json::json!(n - p_b),
            serde_json::json!(round4(p_chg)),
        ]);

        anova_rows.push(vec![
            serde_json::json!(format!("Model {} (Regression)", bi + 1)),
            serde_json::json!(round4(fit.ss_reg)),
            serde_json::json!(k_b),
            serde_json::json!(round4(fit.ms_reg)),
            f_cell,
            serde_json::json!(round4(f_p)),
        ]);
        anova_rows.push(vec![
            serde_json::json!(format!("Model {} (Residual)", bi + 1)),
            serde_json::json!(round4(fit.ss_res)),
            serde_json::json!(n - p_b),
            serde_json::json!(round4(fit.ms_res)),
            serde_json::json!(""),
            serde_json::json!(""),
        ]);

        if bi == 0 {
            apa_steps.push(format!(
                "Block 1 explained R² = {r2:.3} (F({k_b}, {}) = {}, {})",
                n - p_b,
                apa_f(fit.f_stat),
                fmt_p_apa(f_p)
            ));
        } else {
            apa_steps.push(format!(
                "Block {} added ΔR² = {delta_r2:.3} (ΔF({df1_chg}, {}) = {}, {})",
                bi + 1,
                n - p_b,
                apa_f(delta_f),
                fmt_p_apa(p_chg)
            ));
        }

        r_models.push(format!("m{} <- lm(`{y_col}` ~ {}, data = df_cc)", bi + 1, expanded.r_terms.join(" + ")));
        spss_methods.push(format!("/METHOD=ENTER {}", blk.join(" ")));

        prev_r2 = r2;
        prev_ss_res = fit.ss_res;
        prev_k = k_b;
        final_fit = Some(fit);
        final_expanded = Some(expanded);
        final_f_p = f_p;
        final_f_str = f_str;
    }

    let fit = final_fit.ok_or_else(|| "Hierarchical regression failed.".to_string())?;
    let expanded = final_expanded.ok_or_else(|| "Hierarchical regression failed.".to_string())?;
    let k = expanded.names.len();
    let p = k + 1;
    let df_res = (n - p) as f64;
    let t_dist = StudentsT::new(0.0, 1.0, df_res).map_err(|e| e.to_string())?;
    let y_sd = sample_var(&ys).sqrt();

    let mut vifs: Vec<Option<f64>> = vec![None; k];
    if k >= 2 {
        for j in 0..k {
            let others: Vec<Vec<f64>> = (0..k).filter(|&i| i != j).map(|i| expanded.x_vecs[i].clone()).collect();
            if let Ok(e_j) = ols_residuals(&expanded.x_vecs[j], &others) {
                let ssr_j: f64 = e_j.iter().map(|v| v * v).sum();
                let mj = mean(&expanded.x_vecs[j]);
                let sst_j: f64 = expanded.x_vecs[j].iter().map(|v| (v - mj).powi(2)).sum();
                let r2_j = if sst_j > 0.0 { (1.0 - ssr_j / sst_j).clamp(0.0, 0.999999) } else { 0.0 };
                vifs[j] = Some(1.0 / (1.0 - r2_j));
            }
        }
    }

    let mut coef_rows = Vec::with_capacity(p);
    for j in 0..p {
        let b = fit.beta[j];
        let se = fit.std_errors[j];
        let (t_cell, p_v) = coef_t_p(b, se, &t_dist);
        let std_beta = if j > 0 && y_sd > 0.0 {
            Some(round4(b * sample_var(&expanded.x_vecs[j - 1]).sqrt() / y_sd))
        } else {
            None
        };
        let mut row = vec![
            serde_json::json!(if j == 0 { "(Constant)".to_string() } else { expanded.names[j - 1].clone() }),
            serde_json::json!(round4(b)),
            serde_json::json!(round4(se)),
            serde_json::json!(std_beta),
            t_cell,
            serde_json::json!(round4(p_v)),
        ];
        if k >= 2 {
            row.push(serde_json::json!(if j == 0 { None } else { vifs[j - 1].map(round4) }));
        }
        coef_rows.push(row);
    }
    let mut coef_headers = vec!["Variable", "B", "Std. Error", "Beta", "t", "p-value"].into_iter().map(String::from).collect::<Vec<_>>();
    if k >= 2 {
        coef_headers.push("VIF".into());
    }

    let dw_num: f64 = (1..n).map(|i| (fit.residuals[i] - fit.residuals[i - 1]).powi(2)).sum();
    let dw = if fit.ss_res > 0.0 { dw_num / fit.ss_res } else { 0.0 };
    let vif_pairs: Vec<(String, f64)> = expanded
        .names
        .iter()
        .zip(vifs.iter())
        .filter_map(|(name, v)| v.map(|val| (name.clone(), val)))
        .collect();
    let mut reg_guards = crate::stats::guards::check_linear_regression(&fit.residuals, &vif_pairs, dw, alpha);
    reg_guards.extend(crate::stats::guards::check_categorical_coding_info(&expanded.coded_summary));
    if fit.has_leverage_one {
        reg_guards.push(crate::stats::AssumptionGuard {
            severity: "warning".into(),
            assumption: "Exact Leverage-1 Observation (hᵢᵢ = 1.0)".into(),
            message: "One or more observations have exact leverage hᵢᵢ = 1.0 (e.g., singleton categorical level). Cook's Distance and HC3 robust SE are mathematically undefined for those points.".into(),
            action_label: None,
            action_request: None,
        });
    }

    let mut tables = vec![
        StatTable {
            caption: format!("Model Summary & Block Change (N = {n})"),
            headers: vec!["Block / Predictors Added", "R", "R²", "Adj. R²", "Std. Error", "ΔR²", "ΔF", "df1", "df2", "p (ΔF)"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: summary_rows,
        },
        StatTable {
            caption: "ANOVA (All Blocks)".into(),
            headers: vec!["Model / Source", "SS", "df", "MS", "F", "p-value"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: anova_rows,
        },
        StatTable {
            caption: format!("Final Model Coefficients (Block {})", blocks.len()),
            headers: coef_headers,
            rows: coef_rows,
        },
    ];
    if robust_se {
        tables.push(build_hc3_table(&fit.beta, &fit.hc3_std_errors, &expanded.names, df_res)?);
    }
    tables.extend(build_diagnostics_tables(&fit, &row_indices, p));

    let charts = vec![
        ChartSpec {
            title: "Variance Explained Across Blocks (R² & ΔR²)".into(),
            chart_type: "grouped_bar".into(),
            payload: serde_json::json!({
                "labels": block_labels,
                "series": [
                    { "name": "Cumulative R²", "data": block_r2s },
                    { "name": "Block ΔR²", "data": block_deltas },
                ]
            }),
        },
        ChartSpec {
            title: "Residuals vs Fitted (Final Model)".into(),
            chart_type: "scatter_reg".into(),
            payload: serde_json::json!({
                "x": fit.fitted.as_slice(),
                "y": fit.residuals.as_slice(),
                "x_name": "Predicted (Ŷ)",
                "y_name": "Residuals"
            }),
        },
        build_residual_qq_chart(&fit.std_residuals, "Normal Q-Q Plot of Standardized Residuals"),
        build_cooks_chart(&fit.cooks_d, &row_indices, "Cook's Distance (Final Model)"),
    ];

    let models = (1..=blocks.len()).map(|i| format!("m{i}")).collect::<Vec<_>>().join(", ");
    let anova_args = (2..=blocks.len()).map(|i| format!("anova(m{}, m{i})", i - 1)).collect::<Vec<_>>().join("\n");
    let mut r_code = format!(
        "df_cc <- na.omit(data[, c(\"{y_col}\", {})])\n{}\nlapply(list({models}), summary)\n{anova_args}",
        all_x.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "),
        r_models.join("\n")
    );
    // anova(m1, m2, m3) would test every step against the last model's MSE; compare step by step.
    if robust_se {
        r_code.push_str(&format!("\nlmtest::coeftest(m{}, vcov = sandwich::vcovHC(m{}, type = \"HC3\"))", blocks.len(), blocks.len()));
    }

    let reject = final_f_p < alpha;
    Ok(AnalysisResult {
        title: format!("Hierarchical Regression ({} Blocks) — {y_col}", blocks.len()),
        decision: format!(
            "Final Model (N = {n}): F({k}, {}) = {final_f_str}, p = {final_f_p:.4}, R² = {:.4} (Adj. R² = {:.4}).",
            n - p, fit.r_squared, fit.adj_r_squared
        ),
        apa: Some(format!(
            "A {}-block hierarchical multiple regression (N = {n}) was conducted to predict {y_col}. {}. Final model R² = {:.3}, Adj. R² = {:.3}.",
            blocks.len(),
            apa_steps.join("; "),
            fit.r_squared,
            fit.adj_r_squared
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts,
        r_code,
        spss_syntax: format!("REGRESSION /STATISTICS COEFF OUTS R ANOVA CHANGE /DEPENDENT {y_col}\n  {}.", spss_methods.join("\n  ")),
        save_columns: None,
        guards: reg_guards,
        sample_note: None,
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
    let r_list = crate::dataset::sorted_levels(r_cats);
    let c_list = crate::dataset::sorted_levels(c_cats);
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
            let exp = (row_totals[ri] as f64 * col_totals[ci] as f64) / n as f64;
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
        r_code: format!("chisq.test(table(data[[\"{row_col}\"]], data[[\"{col_col}\"]]), correct = FALSE)"),
        spss_syntax: format!("CROSSTABS /TABLES={row_col} BY {col_col} /STATISTICS=CHISQ PHI /CELLS=COUNT EXPECTED."),
        save_columns: None,
        guards: crate::stats::guards::check_chi_square(&exp_flat, r_list.len(), c_list.len(), row_col, col_col, alpha),
        sample_note: None,
    })
}

fn log_binom(n: usize, k: usize) -> f64 {
    if k > n {
        return f64::NEG_INFINITY;
    }
    ln_gamma((n + 1) as f64) - ln_gamma((k + 1) as f64) - ln_gamma((n - k + 1) as f64)
}

pub fn fisher_exact_2x2_counts(a: usize, b: usize, c: usize, d: usize) -> (f64, f64, f64, f64) {
    let r1 = a + b;
    let r2 = c + d;
    let c1 = a + c;
    let n = r1 + r2;
    if n == 0 {
        return (1.0, 1.0, 1.0, f64::NAN);
    }
    let min_x = c1.saturating_sub(r2);
    let max_x = r1.min(c1);
    let log_denom = log_binom(n, c1);
    let pmf = |x: usize| -> f64 {
        (log_binom(r1, x) + log_binom(r2, c1 - x) - log_denom).exp()
    };
    let p_obs = pmf(a);
    let mut p_two = 0.0;
    let mut p_less = 0.0;
    let mut p_greater = 0.0;
    for x in min_x..=max_x {
        let p = pmf(x);
        if p <= p_obs * (1.0 + 1e-12) {
            p_two += p;
        }
        if x <= a {
            p_less += p;
        }
        if x >= a {
            p_greater += p;
        }
    }
    let ad = a as f64 * d as f64;
    let bc = b as f64 * c as f64;
    let or = if bc > 0.0 {
        ad / bc
    } else if ad > 0.0 {
        f64::INFINITY
    } else {
        f64::NAN
    };
    (p_two.clamp(0.0, 1.0), p_less.clamp(0.0, 1.0), p_greater.clamp(0.0, 1.0), or)
}

pub fn fisher_exact_2x2(
    ds: &Dataset,
    row_col: &str,
    col_col: &str,
    alpha: f64,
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
    let r_list = crate::dataset::sorted_levels(r_cats);
    let c_list = crate::dataset::sorted_levels(c_cats);
    if r_list.len() != 2 || c_list.len() != 2 {
        return Err(format!(
            "Fisher's Exact Test requires an exact 2×2 contingency table (found {}×{}).",
            r_list.len(),
            c_list.len()
        ));
    }

    let a = *counts.get(&(r_list[0].clone(), c_list[0].clone())).unwrap_or(&0);
    let b = *counts.get(&(r_list[0].clone(), c_list[1].clone())).unwrap_or(&0);
    let c = *counts.get(&(r_list[1].clone(), c_list[0].clone())).unwrap_or(&0);
    let d = *counts.get(&(r_list[1].clone(), c_list[1].clone())).unwrap_or(&0);
    let n = a + b + c + d;
    if n == 0 {
        return Err("Fisher's Exact Test requires at least one valid observation.".into());
    }

    let (p_two, p_less, p_greater, or) = fisher_exact_2x2_counts(a, b, c, d);
    let reject = p_two < alpha;

    let or_str = if or.is_finite() {
        format!("{:.4}", or)
    } else if or.is_infinite() {
        "∞".into()
    } else {
        "—".into()
    };
    let ci_str = if a > 0 && b > 0 && c > 0 && d > 0 {
        let z = Normal::standard().inverse_cdf(1.0 - alpha / 2.0);
        let se_ln = (1.0 / a as f64 + 1.0 / b as f64 + 1.0 / c as f64 + 1.0 / d as f64).sqrt();
        let ln_or = or.ln();
        format!("[{:.4}, {:.4}]", (ln_or - z * se_ln).exp(), (ln_or + z * se_ln).exp())
    } else {
        "—".into()
    };
    let pct = crate::stats::ci_level(alpha);

    let obs_headers = vec![row_col.to_string(), c_list[0].clone(), c_list[1].clone(), "Total".into()];
    let obs_rows = vec![
        vec![serde_json::json!(r_list[0]), serde_json::json!(a), serde_json::json!(b), serde_json::json!(a + b)],
        vec![serde_json::json!(r_list[1]), serde_json::json!(c), serde_json::json!(d), serde_json::json!(c + d)],
    ];

    let test_rows = vec![vec![
        serde_json::json!("Fisher's Exact Test (2×2)"),
        serde_json::json!(round4(p_two)),
        serde_json::json!(round4(p_less)),
        serde_json::json!(round4(p_greater)),
        serde_json::json!(or_str),
        serde_json::json!(ci_str),
        serde_json::json!(n),
    ]];

    Ok(AnalysisResult {
        title: format!("Fisher's Exact Test (2×2) — {row_col} × {col_col}"),
        decision: format!(
            "Exact two-sided p = {p_two:.4} {} {alpha:.2} → {} (OR = {or_str}).",
            if reject { "<" } else { "≥" },
            if reject { "Reject H₀; significant association" } else { "Fail to reject H₀ (independent)" }
        ),
        apa: Some(format!(
            "Fisher's exact test revealed {} association between {row_col} and {col_col} ({}, OR = {or_str}).",
            if reject { "a statistically significant" } else { "no significant" },
            fmt_p_apa(p_two)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable { caption: "Observed 2×2 Crosstabulation".into(), headers: obs_headers, rows: obs_rows },
            StatTable {
                caption: "Fisher's Exact Test".into(),
                headers: vec![
                    "Test".into(),
                    "Two-Sided p".into(),
                    "One-Sided (<) p".into(),
                    "One-Sided (>) p".into(),
                    "Odds Ratio".into(),
                    format!("{pct}% CI (OR)"),
                    "N".into(),
                ],
                rows: test_rows,
            },
        ],
        charts: vec![],
        r_code: format!("t <- table(data[[\"{row_col}\"]], data[[\"{col_col}\"]])\nfisher.test(t)  # R prints the conditional MLE odds ratio\nor <- (t[1, 1] / t[1, 2]) * (t[2, 2] / t[2, 1])  # sample OR and Woolf CI, as shown by the app\nc(OR = or, or * exp(c(-1, 1) * qnorm(1 - {alpha} / 2) * sqrt(sum(1 / t))))"),
        spss_syntax: format!("CROSSTABS /TABLES={row_col} BY {col_col}\n  /STATISTICS=CHISQ\n  /METHOD=EXACT."),
        save_columns: None,
        guards: vec![],
        sample_note: None,
    })
}

/// Alphabetical key that ignores case and places ç, ğ, ı, ö, ş, ü as in the Turkish alphabet.
fn code_value(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Accepts `0.2, 0.3, 0.5`, `0,2; 0,3; 0,5` (decimal comma) and whitespace-separated weights.
fn parse_expected_weights(s: &str) -> Result<Vec<f64>, String> {
    // "1 ,2 ,3": a comma after a space separates values
    let tokens: Vec<&str> = if s.contains(';') {
        s.split(';').map(str::trim).filter(|t| !t.is_empty()).collect()
    } else if s.contains('.') || s.contains(", ") || s.contains(" ,") || !s.trim().contains(char::is_whitespace) {
        s.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).collect()
    } else {
        s.split_whitespace().collect()
    };
    tokens
        .into_iter()
        .map(|t| {
            code_value(t)
                .filter(|v| *v > 0.0)
                .ok_or_else(|| format!("'{t}' is not a positive number; enter proportions such as 0.2, 0.3, 0.5 (or 0,2; 0,3; 0,5)."))
        })
        .collect()
}

pub fn gof_chisquare(
    ds: &Dataset,
    col: &str,
    expected_probs: Option<&str>,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
    let meta = &ds.variables[ci];
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for r in 0..ds.n_rows {
        let raw = ds.columns[ci].raw_string(r);
        if !raw.is_empty() && !meta.is_missing_code(&raw) {
            *counts.entry(raw).or_insert(0) += 1;
        }
    }
    // Expected proportions are typed in category order: ascending codes, or alphabetical for text.
    let mut entries: Vec<(String, usize)> = counts.into_iter().collect();
    if entries.iter().all(|(c, _)| code_value(c).is_some()) {
        entries.sort_by(|a, b| {
            code_value(&a.0).unwrap_or(0.0).total_cmp(&code_value(&b.0).unwrap_or(0.0))
        });
    } else {
        entries.sort_by_cached_key(|(c, _)| crate::dataset::alpha_key(c));
    }
    // Explicit levels: R's own sort order depends on the locale and on text vs numeric codes.
    let r_levels = entries.iter().map(|(c, _)| format!("\"{}\"", c.replace('"', "\\\""))).collect::<Vec<_>>().join(", ");
    let order = entries.iter().map(|(c, _)| meta.format_label(c).unwrap_or(c)).collect::<Vec<_>>().join(", ");
    let k = entries.len();
    if k < 2 {
        return Err("Goodness-of-Fit test requires at least 2 categories.".into());
    }
    let n: f64 = entries.iter().map(|(_, c)| *c as f64).sum();

    let mut custom: Option<String> = None;
    let mut spss_weights: Option<String> = None;
    let probs: Vec<f64> = if let Some(s) = expected_probs.map(|x| x.trim()).filter(|x| !x.is_empty()) {
        let parsed = parse_expected_weights(s)?;
        if parsed.len() != k {
            return Err(format!(
                "Provide exactly {k} expected proportions, in this category order: {order} (got {}).",
                parsed.len()
            ));
        }
        let joined: Vec<String> = parsed.iter().map(|w| w.to_string()).collect();
        custom = Some(joined.join(", "));
        spss_weights = Some(joined.join(" "));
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
    for ((code, cnt), pr) in entries.iter().zip(probs.iter()) {
        let cat = meta.format_label(code).unwrap_or(code).to_string();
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
        r_code: match custom {
            Some(w) => format!("# Expected proportions in category order: {order}\nchisq.test(table(factor(data[[\"{col}\"]], levels = c({r_levels}))), p = c({w}), rescale.p = TRUE)"),
            None => format!("chisq.test(table(data[[\"{col}\"]]))"),
        },
        spss_syntax: match spss_weights {
            Some(w) => format!("NPAR TESTS /CHISQUARE={col} /EXPECTED={w}."),
            None => format!("NPAR TESTS /CHISQUARE={col}."),
        },
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
