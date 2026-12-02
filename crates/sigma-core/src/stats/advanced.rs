use crate::dataset::Dataset;
use crate::stats::{
    mean, round2, round4, sample_var, AnalysisResult, ChartSpec, StatTable,
};
use nalgebra::{DMatrix, DVector, SymmetricEigen};
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal};
use std::collections::{BTreeMap, BTreeSet};

fn ols_rss(x_rows: &[Vec<f64>], y: &[f64]) -> Result<f64, String> {
    let n = y.len();
    let p = x_rows[0].len();
    let mut x_flat = Vec::with_capacity(n * p);
    for r in x_rows {
        x_flat.extend_from_slice(r);
    }
    let xm = DMatrix::from_row_slice(n, p, &x_flat);
    let yv = DVector::from_column_slice(y);
    let svd = xm.clone().svd(true, true);
    let beta = svd.solve(&yv, 1e-12).map_err(|e| format!("OLS solve failed: {e}"))?;
    let resid = &yv - &xm * &beta;
    Ok(resid.iter().map(|e| e * e).sum())
}

pub fn two_way_anova(
    ds: &Dataset,
    val_col: &str,
    factor1: &str,
    factor2: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let vi = ds.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
    let f1i = ds.col_index(factor1).ok_or_else(|| format!("Column not found: {factor1}"))?;
    let f2i = ds.col_index(factor2).ok_or_else(|| format!("Column not found: {factor2}"))?;
    let vmeta = &ds.variables[vi];
    let f1meta = &ds.variables[f1i];
    let f2meta = &ds.variables[f2i];

    let mut obs: Vec<(f64, String, String)> = Vec::new();
    for r in 0..ds.n_rows {
        let vr = ds.columns[vi].raw_string(r);
        let a_raw = ds.columns[f1i].raw_string(r);
        let b_raw = ds.columns[f2i].raw_string(r);
        if vr.is_empty() || a_raw.is_empty() || b_raw.is_empty()
            || vmeta.is_missing_code(&vr)
            || f1meta.is_missing_code(&a_raw)
            || f2meta.is_missing_code(&b_raw)
        {
            continue;
        }
        if let Ok(v) = vr.replace(',', ".").parse::<f64>() {
            if v.is_finite() {
                let a_lbl = f1meta.format_label(&a_raw).unwrap_or(&a_raw).to_string();
                let b_lbl = f2meta.format_label(&b_raw).unwrap_or(&b_raw).to_string();
                obs.push((v, a_lbl, b_lbl));
            }
        }
    }

    let a_levels: Vec<String> = obs.iter().map(|o| o.1.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let b_levels: Vec<String> = obs.iter().map(|o| o.2.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    if a_levels.len() < 2 || b_levels.len() < 2 {
        return Err("Both factors must have at least 2 distinct levels.".into());
    }

    let n = obs.len();
    let df_a = a_levels.len() - 1;
    let df_b = b_levels.len() - 1;
    let df_ab = df_a * df_b;
    let df_err = n as isize - (a_levels.len() * b_levels.len()) as isize;
    if df_err < 1 {
        return Err("Insufficient observations for residual degrees of freedom.".into());
    }
    let df_err = df_err as usize;

    let ys: Vec<f64> = obs.iter().map(|o| o.0).collect();
    let grand = mean(&ys);
    let ss_tot: f64 = ys.iter().map(|y| (y - grand).powi(2)).sum();

    // Build treatment-coded design matrices for Type II SS (matches statsmodels anova_lm typ=2)
    let build_design = |inc_a: bool, inc_b: bool, inc_ab: bool| -> Vec<Vec<f64>> {
        obs.iter()
            .map(|(_, a, b)| {
                let mut row = vec![1.0];
                let ai = a_levels.iter().position(|x| x == a).unwrap_or(0);
                let bi = b_levels.iter().position(|x| x == b).unwrap_or(0);
                if inc_a {
                    for i in 1..a_levels.len() {
                        row.push(if ai == i { 1.0 } else { 0.0 });
                    }
                }
                if inc_b {
                    for j in 1..b_levels.len() {
                        row.push(if bi == j { 1.0 } else { 0.0 });
                    }
                }
                if inc_ab {
                    for i in 1..a_levels.len() {
                        for j in 1..b_levels.len() {
                            row.push(if ai == i && bi == j { 1.0 } else { 0.0 });
                        }
                    }
                }
                row
            })
            .collect()
    };

    let rss_full = ols_rss(&build_design(true, true, true), &ys)?;
    let rss_add = ols_rss(&build_design(true, true, false), &ys)?;
    let rss_a = ols_rss(&build_design(true, false, false), &ys)?;
    let rss_b = ols_rss(&build_design(false, true, false), &ys)?;

    let ss_ab = (rss_add - rss_full).max(0.0);
    let ss_a = (rss_b - rss_add).max(0.0);
    let ss_b = (rss_a - rss_add).max(0.0);
    let ss_err = rss_full.max(0.0);
    let ms_err = ss_err / df_err as f64;
    let r2 = if ss_tot > 0.0 { 1.0 - ss_err / ss_tot } else { 0.0 };

    let f_p = |ss: f64, df: usize| -> (f64, f64, f64) {
        let ms = ss / df as f64;
        let f = if ms_err > 0.0 { ms / ms_err } else { 0.0 };
        let p = FisherSnedecor::new(df as f64, df_err as f64)
            .map(|d| 1.0 - d.cdf(f))
            .unwrap_or(1.0);
        (ms, f, p)
    };

    let (ms_a, f_a, p_a) = f_p(ss_a, df_a);
    let (ms_b, f_b, p_b) = f_p(ss_b, df_b);
    let (ms_ab, f_ab, p_ab) = f_p(ss_ab, df_ab);

    let mut cell_map: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
    for (v, a, b) in &obs {
        cell_map.entry((a.clone(), b.clone())).or_default().push(*v);
    }

    let mut cell_rows = Vec::new();
    for a in &a_levels {
        for b in &b_levels {
            if let Some(vals) = cell_map.get(&(a.clone(), b.clone())) {
                let m = mean(vals);
                let sd = sample_var(vals).sqrt();
                cell_rows.push(vec![
                    serde_json::json!(a),
                    serde_json::json!(b),
                    serde_json::json!(vals.len()),
                    serde_json::json!(round4(m)),
                    serde_json::json!(round4(sd)),
                ]);
            }
        }
    }

    // Interaction plot series: x = factor1 levels, one line per factor2 level
    let series: Vec<serde_json::Value> = b_levels
        .iter()
        .map(|b| {
            let data: Vec<Option<f64>> = a_levels
                .iter()
                .map(|a| cell_map.get(&(a.clone(), b.clone())).map(|v| round4(mean(v))))
                .collect();
            serde_json::json!({ "name": b, "data": data })
        })
        .collect();

    let reject_int = p_ab < alpha;
    Ok(AnalysisResult {
        title: format!("Two-Way ANOVA — {val_col} by {factor1} × {factor2}"),
        decision: format!(
            "R² = {r2:.4}. Interaction ({factor1} × {factor2}): F({df_ab}, {df_err}) = {f_ab:.4}, p = {p_ab:.4} → {}.",
            if reject_int {
                "Significant interaction detected"
            } else {
                "No significant interaction (interpret main effects)"
            }
        ),
        apa: Some(format!(
            "Two-way ANOVA: {factor1} F({df_a}, {df_err}) = {f_a:.2}, p = {p_a:.4}; {factor2} F({df_b}, {df_err}) = {f_b:.2}, p = {p_b:.4}; Interaction F({df_ab}, {df_err}) = {f_ab:.2}, p = {p_ab:.4}."
        )),
        reject_h0: Some(reject_int || p_a < alpha || p_b < alpha),
        tables: vec![
            StatTable {
                caption: "Tests of Between-Subjects Effects (Type II SS)".into(),
                headers: vec!["Source", "SS", "df", "MS", "F", "p-value"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!(factor1), serde_json::json!(round4(ss_a)), serde_json::json!(df_a), serde_json::json!(round4(ms_a)), serde_json::json!(round4(f_a)), serde_json::json!(round4(p_a))],
                    vec![serde_json::json!(factor2), serde_json::json!(round4(ss_b)), serde_json::json!(df_b), serde_json::json!(round4(ms_b)), serde_json::json!(round4(f_b)), serde_json::json!(round4(p_b))],
                    vec![serde_json::json!(format!("{factor1} × {factor2}")), serde_json::json!(round4(ss_ab)), serde_json::json!(df_ab), serde_json::json!(round4(ms_ab)), serde_json::json!(round4(f_ab)), serde_json::json!(round4(p_ab))],
                    vec![serde_json::json!("Residual (Error)"), serde_json::json!(round4(ss_err)), serde_json::json!(df_err), serde_json::json!(round4(ms_err)), serde_json::json!(""), serde_json::json!("")],
                ],
            },
            StatTable {
                caption: "Cell Means".into(),
                headers: vec![factor1.into(), factor2.into(), "N".into(), "Mean".into(), "SD".into()],
                rows: cell_rows,
            },
        ],
        charts: vec![ChartSpec {
            title: format!("Interaction Plot: {val_col} ({factor1} × {factor2})"),
            chart_type: "line_multi".into(),
            payload: serde_json::json!({ "labels": a_levels, "series": series, "x_name": factor1, "y_name": val_col }),
        }],
        r_code: format!("fit <- aov(`{val_col}` ~ factor(`{factor1}`) * factor(`{factor2}`), data = data)\nsummary(fit)"),
        spss_syntax: format!("UNIANOVA {val_col} BY {factor1} {factor2}\n  /PLOT=PROFILE({factor1}*{factor2})."),
        save_columns: None,
    })
}

pub fn two_variances_test(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    g1: &str,
    g2: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let vi = ds.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
    let gi = ds.col_index(grp_col).ok_or_else(|| format!("Column not found: {grp_col}"))?;
    let vmeta = &ds.variables[vi];
    let gmeta = &ds.variables[gi];

    let mut x1 = Vec::new();
    let mut x2 = Vec::new();
    for r in 0..ds.n_rows {
        let vr = ds.columns[vi].raw_string(r);
        let gr = ds.columns[gi].raw_string(r);
        if vr.is_empty() || gr.is_empty() || vmeta.is_missing_code(&vr) || gmeta.is_missing_code(&gr) {
            continue;
        }
        if let Ok(v) = vr.replace(',', ".").parse::<f64>() {
            if v.is_finite() {
                if gr == g1 { x1.push(v); } else if gr == g2 { x2.push(v); }
            }
        }
    }
    if x1.len() < 2 || x2.len() < 2 {
        return Err("Both groups require at least 2 observations.".into());
    }
    let l1 = gmeta.format_label(g1).unwrap_or(g1).to_string();
    let l2 = gmeta.format_label(g2).unwrap_or(g2).to_string();

    let (v1, v2) = (sample_var(&x1), sample_var(&x2));
    let (s1, s2) = (v1.sqrt(), v2.sqrt());
    let f_stat = if v2 > 0.0 { v1 / v2 } else { 0.0 };
    let (df1, df2) = ((x1.len() - 1) as f64, (x2.len() - 1) as f64);
    let fdist = FisherSnedecor::new(df1, df2).map_err(|e| e.to_string())?;
    let f_p = (2.0 * fdist.cdf(f_stat).min(1.0 - fdist.cdf(f_stat))).min(1.0);

    // Levene (median-centered Brown-Forsythe, matches scipy.stats.levene default)
    let med1 = crate::stats::median(&x1);
    let med2 = crate::stats::median(&x2);
    let z1: Vec<f64> = x1.iter().map(|v| (v - med1).abs()).collect();
    let z2: Vec<f64> = x2.iter().map(|v| (v - med2).abs()).collect();
    let (n1, n2) = (z1.len() as f64, z2.len() as f64);
    let (zm1, zm2) = (mean(&z1), mean(&z2));
    let zbar = (z1.iter().sum::<f64>() + z2.iter().sum::<f64>()) / (n1 + n2);
    let ss_bet = n1 * (zm1 - zbar).powi(2) + n2 * (zm2 - zbar).powi(2);
    let ss_wit: f64 = z1.iter().map(|v| (v - zm1).powi(2)).sum::<f64>()
        + z2.iter().map(|v| (v - zm2).powi(2)).sum::<f64>();
    let lev_f = if ss_wit > 0.0 { ss_bet / (ss_wit / (n1 + n2 - 2.0)) } else { 0.0 };
    let lev_p = FisherSnedecor::new(1.0, n1 + n2 - 2.0)
        .map(|d| 1.0 - d.cdf(lev_f))
        .unwrap_or(1.0);

    let ratio = if s2 > 0.0 { s1 / s2 } else { 0.0 };
    let reject = lev_p < alpha;

    Ok(AnalysisResult {
        title: format!("Test for Two Variances — {val_col} by {grp_col}"),
        decision: format!(
            "Ratio s₁/s₂ = {ratio:.4}. F-test p = {f_p:.4}, Levene p = {lev_p:.4} → {}.",
            if reject { "Reject H₀; variances differ significantly" } else { "Fail to reject H₀; equal variances plausible" }
        ),
        apa: Some(format!(
            "Levene's test: F(1, {}) = {lev_f:.2}, p = {lev_p:.4}; F-test: F({}, {}) = {f_stat:.2}, p = {f_p:.4}.",
            x1.len() + x2.len() - 2, x1.len() - 1, x2.len() - 1
        )),
        reject_h0: Some(reject),
        tables: vec![
            StatTable {
                caption: "Group Standard Deviations & Variances".into(),
                headers: vec!["Group", "N", "SD", "Variance"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!(l1), serde_json::json!(x1.len()), serde_json::json!(round4(s1)), serde_json::json!(round4(v1))],
                    vec![serde_json::json!(l2), serde_json::json!(x2.len()), serde_json::json!(round4(s2)), serde_json::json!(round4(v2))],
                ],
            },
            StatTable {
                caption: "Equality of Variances Tests".into(),
                headers: vec!["Test", "Statistic", "df1 / df2", "p-value"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!("F-Test (Normal)"), serde_json::json!(round4(f_stat)), serde_json::json!(format!("{} / {}", x1.len() - 1, x2.len() - 1)), serde_json::json!(round4(f_p))],
                    vec![serde_json::json!("Levene's Test (Robust)"), serde_json::json!(round4(lev_f)), serde_json::json!(format!("1 / {}", x1.len() + x2.len() - 2)), serde_json::json!(round4(lev_p))],
                ],
            },
        ],
        charts: vec![ChartSpec {
            title: format!("Spread Comparison: {val_col}"),
            chart_type: "boxplot".into(),
            payload: serde_json::json!({ "groups": [{ "name": l1, "values": x1 }, { "name": l2, "values": x2 }] }),
        }],
        r_code: format!("var.test(`{val_col}` ~ `{grp_col}`, data = data)"),
        spss_syntax: format!("T-TEST GROUPS={grp_col}({g1} {g2}) /VARIABLES={val_col}."),
        save_columns: None,
    })
}

pub fn logistic_regression(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if x_cols.is_empty() {
        return Err("Select at least 1 numeric predictor (X).".into());
    }
    let yi = ds.col_index(y_col).ok_or_else(|| format!("Column not found: {y_col}"))?;
    let xis: Vec<usize> = x_cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let ymeta = &ds.variables[yi];
    let mut raw_y: Vec<String> = Vec::new();
    let mut x_rows: Vec<Vec<f64>> = Vec::new();

    for r in 0..ds.n_rows {
        let yr = ds.columns[yi].raw_string(r);
        if yr.is_empty() || ymeta.is_missing_code(&yr) {
            continue;
        }
        let mut xrow = Vec::with_capacity(xis.len());
        let mut ok = true;
        for &xi in &xis {
            let xr = ds.columns[xi].raw_string(r);
            if xr.is_empty() || ds.variables[xi].is_missing_code(&xr) {
                ok = false;
                break;
            }
            match xr.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => xrow.push(v),
                _ => { ok = false; break; }
            }
        }
        if ok {
            let ylbl = ymeta.format_label(&yr).unwrap_or(&yr).to_string();
            raw_y.push(ylbl);
            x_rows.push(xrow);
        }
    }

    let levels: Vec<String> = raw_y.iter().cloned().collect::<BTreeSet<_>>().into_iter().collect();
    if levels.len() != 2 {
        return Err(format!("Binary Logistic Regression requires exactly 2 distinct classes in '{y_col}' (found {}).", levels.len()));
    }
    let pos_label = &levels[1];
    let ys: Vec<f64> = raw_y.iter().map(|s| if s == pos_label { 1.0 } else { 0.0 }).collect();

    let n = ys.len();
    let k = x_cols.len();
    let p = k + 1;
    if n <= p + 2 {
        return Err("Not enough complete observations for logistic regression.".into());
    }

    // Standardize predictors internally for numerical stability, then unscale back
    let mut x_means = vec![0.0; k];
    let mut x_sds = vec![1.0; k];
    for j in 0..k {
        let col_v: Vec<f64> = x_rows.iter().map(|r| r[j]).collect();
        x_means[j] = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        x_sds[j] = if sd > 1e-12 { sd } else { 1.0 };
    }

    let mut xm_flat = Vec::with_capacity(n * p);
    for r in &x_rows {
        xm_flat.push(1.0);
        for j in 0..k {
            xm_flat.push((r[j] - x_means[j]) / x_sds[j]);
        }
    }
    let xs_mat = DMatrix::from_row_slice(n, p, &xm_flat);
    let yv = DVector::from_column_slice(&ys);

    let mut beta_s = DVector::zeros(p);
    let p_bar = mean(&ys).clamp(1e-6, 1.0 - 1e-6);
    beta_s[0] = (p_bar / (1.0 - p_bar)).ln();

    // IRLS / Newton-Raphson
    for _ in 0..50 {
        let eta = &xs_mat * &beta_s;
        let mut probs = DVector::zeros(n);
        let mut w_diag = DVector::zeros(n);
        for i in 0..n {
            let pr = (1.0 / (1.0 + (-eta[i].clamp(-30.0, 30.0)).exp())).clamp(1e-9, 1.0 - 1e-9);
            probs[i] = pr;
            w_diag[i] = (pr * (1.0 - pr)).max(1e-9);
        }
        let grad = xs_mat.transpose() * (&yv - &probs);
        let mut xtwx = DMatrix::zeros(p, p);
        for i in 0..n {
            let row = xs_mat.row(i);
            xtwx += (row.transpose() * row) * w_diag[i];
        }
        // Small ridge safeguard
        for d in 0..p {
            xtwx[(d, d)] += 1e-8;
        }
        let step = xtwx.clone().lu().solve(&grad).ok_or_else(|| "Logistic Hessian singular.".to_string())?;
        let norm = step.norm();
        beta_s += &step;
        if norm < 1e-8 {
            break;
        }
    }

    // Compute log-likelihoods, probabilities, accuracy, and unscaled covariance
    let mut x_orig_flat = Vec::with_capacity(n * p);
    for r in &x_rows {
        x_orig_flat.push(1.0);
        x_orig_flat.extend_from_slice(r);
    }
    let x_orig = DMatrix::from_row_slice(n, p, &x_orig_flat);
    let mut beta = DVector::zeros(p);
    let mut intercept = beta_s[0];
    for j in 0..k {
        let b = beta_s[j + 1] / x_sds[j];
        beta[j + 1] = b;
        intercept -= b * x_means[j];
    }
    beta[0] = intercept;

    let eta = &x_orig * &beta;
    let mut ll_model = 0.0;
    let mut xtwx_orig = DMatrix::zeros(p, p);
    let (mut tp, mut tn, mut fp, mut fn_) = (0usize, 0usize, 0usize, 0usize);
    for i in 0..n {
        let pr = (1.0 / (1.0 + (-eta[i].clamp(-30.0, 30.0)).exp())).clamp(1e-12, 1.0 - 1e-12);
        ll_model += ys[i] * pr.ln() + (1.0 - ys[i]) * (1.0 - pr).ln();
        let w = (pr * (1.0 - pr)).max(1e-12);
        let row = x_orig.row(i);
        xtwx_orig += (row.transpose() * row) * w;
        let pred = pr >= 0.5;
        let act = ys[i] > 0.5;
        match (act, pred) {
            (true, true) => tp += 1,
            (false, false) => tn += 1,
            (false, true) => fp += 1,
            (true, false) => fn_ += 1,
        }
    }
    let cov = xtwx_orig.try_inverse().ok_or_else(|| "Failed to invert information matrix.".to_string())?;
    let ll_null = n as f64 * (p_bar * p_bar.ln() + (1.0 - p_bar) * (1.0 - p_bar).ln());
    let lr_chi2 = (2.0 * (ll_model - ll_null)).max(0.0);
    let lr_p = 1.0 - ChiSquared::new(k as f64).map_err(|e| e.to_string())?.cdf(lr_chi2);
    let mcfadden = if ll_null.abs() > 1e-12 { 1.0 - ll_model / ll_null } else { 0.0 };
    let acc = (tp + tn) as f64 / n as f64 * 100.0;

    let z_crit = Normal::standard().inverse_cdf(1.0 - alpha / 2.0);
    let chi1 = ChiSquared::new(1.0).map_err(|e| e.to_string())?;
    let mut coef_rows = Vec::new();
    for j in 0..p {
        let name = if j == 0 { "(Intercept)".to_string() } else { x_cols[j - 1].clone() };
        let b = beta[j];
        let se = cov[(j, j)].max(1e-12).sqrt();
        let wald = (b / se).powi(2);
        let pv = 1.0 - chi1.cdf(wald);
        let or_val = b.clamp(-20.0, 20.0).exp();
        let or_lo = (b - z_crit * se).clamp(-20.0, 20.0).exp();
        let or_hi = (b + z_crit * se).clamp(-20.0, 20.0).exp();
        coef_rows.push(vec![
            serde_json::json!(name),
            serde_json::json!(round4(b)),
            serde_json::json!(round4(se)),
            serde_json::json!(round4(wald)),
            serde_json::json!(round4(pv)),
            serde_json::json!(round4(or_val)),
            serde_json::json!(format!("[{or_lo:.3}, {or_hi:.3}]")),
        ]);
    }

    let reject = lr_p < alpha;
    Ok(AnalysisResult {
        title: format!("Binary Logistic Regression — {y_col} (= {pos_label})"),
        decision: format!(
            "Omnibus LR χ²({k}) = {lr_chi2:.4}, p = {lr_p:.4}, McFadden R² = {mcfadden:.4}, Accuracy = {acc:.1}%."
        ),
        apa: Some(format!(
            "Logistic regression predicting {y_col} ({pos_label}) was {}, χ²({k}) = {lr_chi2:.2}, p = {lr_p:.4}, McFadden R² = {mcfadden:.3}, correctly classifying {acc:.1}% of cases.",
            if reject { "statistically significant" } else { "not statistically significant" }
        )),
        reject_h0: Some(reject),
        tables: vec![
            StatTable {
                caption: "Model Fit Summary".into(),
                headers: vec!["N", "Target Class", "Log-Lik", "LR χ²", "df", "p-value", "McFadden R²", "Accuracy (%)"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!(n), serde_json::json!(pos_label), serde_json::json!(round2(ll_model)), serde_json::json!(round4(lr_chi2)), serde_json::json!(k), serde_json::json!(round4(lr_p)), serde_json::json!(round4(mcfadden)), serde_json::json!(round2(acc))]],
            },
            StatTable {
                caption: "Variables in the Equation (Odds Ratios)".into(),
                headers: vec!["Variable", "B", "SE", "Wald χ²", "p-value", "Exp(B) [OR]", "95% OR CI"].into_iter().map(String::from).collect(),
                rows: coef_rows,
            },
            StatTable {
                caption: "Classification Table (Threshold = 0.50)".into(),
                headers: vec!["Observed".into(), format!("Pred: {}", levels[0]), format!("Pred: {}", levels[1])],
                rows: vec![
                    vec![serde_json::json!(levels[0]), serde_json::json!(tn), serde_json::json!(fp)],
                    vec![serde_json::json!(levels[1]), serde_json::json!(fn_), serde_json::json!(tp)],
                ],
            },
        ],
        charts: vec![],
        r_code: format!("fit <- glm(factor(`{y_col}`) ~ {}, data = data, family = binomial)\nsummary(fit); exp(coef(fit))", x_cols.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(" + ")),
        spss_syntax: format!("LOGISTIC REGRESSION VARIABLES {y_col}\n  /METHOD=ENTER {} /PRINT=CI(95).", x_cols.join(" ")),
        save_columns: None,
    })
}

pub fn reliability_cronbach(ds: &Dataset, cols: &[String]) -> Result<AnalysisResult, String> {
    if cols.len() < 2 {
        return Err("Reliability analysis requires at least 2 numeric items.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let k = cols.len();
    let mut rows_mat: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let mut row = Vec::with_capacity(k);
        let mut ok = true;
        for &ci in &idxs {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || ds.variables[ci].is_missing_code(&raw) {
                ok = false; break;
            }
            match raw.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => row.push(v),
                _ => { ok = false; break; }
            }
        }
        if ok { rows_mat.push(row); }
    }
    let n = rows_mat.len();
    if n < 3 {
        return Err("Requires at least 3 complete cases across selected items.".into());
    }

    let cronbach = |subset: &[usize]| -> f64 {
        let m = subset.len() as f64;
        if m < 2.0 { return 0.0; }
        let sum_item_vars: f64 = subset
            .iter()
            .map(|&j| {
                let v: Vec<f64> = rows_mat.iter().map(|r| r[j]).collect();
                sample_var(&v)
            })
            .sum();
        let totals: Vec<f64> = rows_mat.iter().map(|r| subset.iter().map(|&j| r[j]).sum()).collect();
        let tot_var = sample_var(&totals);
        if tot_var <= 0.0 { 0.0 } else { (m / (m - 1.0)) * (1.0 - sum_item_vars / tot_var) }
    };

    let all_idx: Vec<usize> = (0..k).collect();
    let alpha_val = cronbach(&all_idx);
    let interp = if alpha_val >= 0.9 {
        "Excellent (≥ 0.90)"
    } else if alpha_val >= 0.8 {
        "Good (0.80–0.89)"
    } else if alpha_val >= 0.7 {
        "Acceptable (0.70–0.79)"
    } else {
        "Low (< 0.70)"
    };

    let mut item_rows = Vec::new();
    for j in 0..k {
        let rest: Vec<usize> = (0..k).filter(|&i| i != j).collect();
        let rest_totals: Vec<f64> = rows_mat.iter().map(|r| rest.iter().map(|&i| r[i]).sum()).collect();
        let item_v: Vec<f64> = rows_mat.iter().map(|r| r[j]).collect();
        let scale_mean = mean(&rest_totals);
        let scale_var = sample_var(&rest_totals);
        // Corrected item-total Pearson r
        let mx = mean(&item_v);
        let my = scale_mean;
        let num: f64 = item_v.iter().zip(&rest_totals).map(|(x, y)| (x - mx) * (y - my)).sum();
        let dx: f64 = item_v.iter().map(|x| (x - mx).powi(2)).sum::<f64>().sqrt();
        let dy: f64 = rest_totals.iter().map(|y| (y - my).powi(2)).sum::<f64>().sqrt();
        let r_it = if dx * dy > 0.0 { num / (dx * dy) } else { 0.0 };
        let alpha_del = if rest.len() >= 2 { Some(round4(cronbach(&rest))) } else { None };
        item_rows.push(vec![
            serde_json::json!(cols[j]),
            serde_json::json!(round4(scale_mean)),
            serde_json::json!(round4(scale_var)),
            serde_json::json!(round4(r_it)),
            match alpha_del { Some(a) => serde_json::json!(a), None => serde_json::json!("—") },
        ]);
    }

    Ok(AnalysisResult {
        title: "Reliability Analysis (Cronbach's Alpha)".into(),
        decision: format!("Cronbach's α = {alpha_val:.4} ({k} items, N = {n}) → Internal consistency: {interp}."),
        apa: Some(format!("The {k}-item scale showed Cronbach's α = {alpha_val:.3} (N = {n}).")),
        reject_h0: Some(alpha_val >= 0.70),
        tables: vec![
            StatTable {
                caption: "Reliability Statistics".into(),
                headers: vec!["Cronbach's Alpha (α)", "N of Items", "Valid N", "Interpretation"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!(round4(alpha_val)), serde_json::json!(k), serde_json::json!(n), serde_json::json!(interp)]],
            },
            StatTable {
                caption: "Item-Total Statistics".into(),
                headers: vec!["Item", "Scale Mean if Deleted", "Scale Variance if Deleted", "Corrected Item-Total r", "Cronbach's α if Deleted"].into_iter().map(String::from).collect(),
                rows: item_rows,
            },
        ],
        charts: vec![],
        r_code: format!("psych::alpha(data[, c({})])", cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")),
        spss_syntax: format!("RELIABILITY /VARIABLES={} /STATISTICS=DESCRIPTIVE SCALE /SUMMARY=TOTAL.", cols.join(" ")),
        save_columns: None,
    })
}

fn varimax_rotate(loadings: &DMatrix<f64>) -> DMatrix<f64> {
    let (p, k) = (loadings.nrows(), loadings.ncols());
    if k < 2 {
        return loadings.clone();
    }
    let mut r = DMatrix::<f64>::identity(k, k);
    let mut d_prev = 0.0;
    for _ in 0..100 {
        let lam = loadings * &r;
        let mut u = DMatrix::<f64>::zeros(p, k);
        for j in 0..k {
            let col_sq_mean: f64 = (0..p).map(|i| lam[(i, j)].powi(2)).sum::<f64>() / p as f64;
            for i in 0..p {
                u[(i, j)] = lam[(i, j)].powi(3) - lam[(i, j)] * col_sq_mean;
            }
        }
        let svd = (loadings.transpose() * u).svd(true, true);
        let d_new: f64 = svd.singular_values.iter().sum();
        if let (Some(u_m), Some(vt_m)) = (svd.u, svd.v_t) {
            r = u_m * vt_m;
        }
        if (d_new - d_prev).abs() < 1e-7 {
            break;
        }
        d_prev = d_new;
    }
    loadings * r
}

pub fn factor_pca(
    ds: &Dataset,
    cols: &[String],
    n_factors: Option<usize>,
    use_varimax: bool,
) -> Result<AnalysisResult, String> {
    if cols.len() < 3 {
        return Err("Factor Analysis / PCA requires at least 3 numeric variables.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;
    let p = cols.len();

    let mut data: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let mut row = Vec::with_capacity(p);
        let mut ok = true;
        for &ci in &idxs {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || ds.variables[ci].is_missing_code(&raw) { ok = false; break; }
            match raw.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => row.push(v),
                _ => { ok = false; break; }
            }
        }
        if ok { data.push(row); }
    }
    let n = data.len();
    if n < p + 2 {
        return Err("Not enough complete observations for PCA.".into());
    }

    // Correlation matrix R
    let mut z_cols: Vec<Vec<f64>> = Vec::with_capacity(p);
    for j in 0..p {
        let col_v: Vec<f64> = data.iter().map(|r| r[j]).collect();
        let m = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        if sd <= 1e-12 {
            return Err(format!("Variable '{}' has zero variance.", cols[j]));
        }
        z_cols.push(col_v.iter().map(|x| (x - m) / sd).collect());
    }
    let mut r_mat = DMatrix::zeros(p, p);
    for i in 0..p {
        r_mat[(i, i)] = 1.0;
        for j in (i + 1)..p {
            let corr: f64 = z_cols[i].iter().zip(&z_cols[j]).map(|(a, b)| a * b).sum::<f64>() / (n - 1) as f64;
            r_mat[(i, j)] = corr;
            r_mat[(j, i)] = corr;
        }
    }

    // KMO & Bartlett
    let det_r = r_mat.determinant().max(1e-15);
    let bartlett_chi2 = -((n as f64 - 1.0) - (2.0 * p as f64 + 5.0) / 6.0) * det_r.ln();
    let bartlett_df = p * (p - 1) / 2;
    let bartlett_p = 1.0
        - ChiSquared::new(bartlett_df as f64)
            .map_err(|e| e.to_string())?
            .cdf(bartlett_chi2.max(0.0));

    let kmo = if let Some(inv_r) = r_mat.clone().try_inverse() {
        let mut sum_r2 = 0.0;
        let mut sum_p2 = 0.0;
        for i in 0..p {
            #[allow(clippy::needless_range_loop)]
        for j in 0..p {
                if i != j {
                    sum_r2 += r_mat[(i, j)].powi(2);
                    let denom = (inv_r[(i, i)] * inv_r[(j, j)]).abs().sqrt();
                    let pr = if denom > 1e-12 { -inv_r[(i, j)] / denom } else { 0.0 };
                    sum_p2 += pr * pr;
                }
            }
        }
        if sum_r2 + sum_p2 > 0.0 { sum_r2 / (sum_r2 + sum_p2) } else { 0.0 }
    } else {
        0.0
    };
    let kmo_lbl = if kmo >= 0.8 { "Great (≥0.80)" } else if kmo >= 0.7 { "Good (0.70–0.79)" } else if kmo >= 0.6 { "Acceptable (0.60–0.69)" } else { "Poor (<0.60)" };

    // Symmetric eigendecomposition sorted descending
    let eig = SymmetricEigen::new(r_mat);
    let mut pairs: Vec<(f64, Vec<f64>)> = (0..p)
        .map(|j| (eig.eigenvalues[j].max(0.0), (0..p).map(|i| eig.eigenvectors[(i, j)]).collect()))
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));

    let k_keep = n_factors
        .unwrap_or_else(|| pairs.iter().filter(|(ev, _)| *ev >= 1.0).count().max(1))
        .min(p)
        .max(1);

    let mut var_rows = Vec::new();
    let mut cum = 0.0;
    let mut eig_vals = Vec::new();
    for (idx, (ev, _)) in pairs.iter().enumerate() {
        let pct = ev / p as f64 * 100.0;
        cum += pct;
        eig_vals.push(round4(*ev));
        var_rows.push(vec![
            serde_json::json!(idx + 1),
            serde_json::json!(round4(*ev)),
            serde_json::json!(round2(pct)),
            serde_json::json!(round2(cum)),
        ]);
    }

    let mut load_mat = DMatrix::zeros(p, k_keep);
    for j in 0..k_keep {
        let s = pairs[j].0.sqrt();
        for i in 0..p {
            load_mat[(i, j)] = pairs[j].1[i] * s;
        }
    }
    let final_load = if use_varimax && k_keep >= 2 { varimax_rotate(&load_mat) } else { load_mat };

    let mut load_headers = vec!["Variable".to_string()];
    for j in 0..k_keep {
        load_headers.push(format!("Factor {}", j + 1));
    }
    load_headers.push("Communality (h²)".into());

    let mut load_rows = Vec::new();
    for i in 0..p {
        let mut r = vec![serde_json::json!(cols[i])];
        let mut h2 = 0.0;
        for j in 0..k_keep {
            let v = final_load[(i, j)];
            h2 += v * v;
            r.push(serde_json::json!(round4(v)));
        }
        r.push(serde_json::json!(round4(h2)));
        load_rows.push(r);
    }

    let explained = pairs.iter().take(k_keep).map(|(ev, _)| ev / p as f64 * 100.0).sum::<f64>();

    Ok(AnalysisResult {
        title: format!("Factor Analysis / PCA ({})", if use_varimax { "Varimax" } else { "Unrotated" }),
        decision: format!("KMO = {kmo:.3} ({kmo_lbl}), Bartlett p = {bartlett_p:.4}. {k_keep} factor(s) explain {explained:.1}% of total variance."),
        apa: Some(format!("PCA with {} rotation retained {k_keep} factors explaining {explained:.1}% of variance (KMO = {kmo:.3}, Bartlett χ²({bartlett_df}) = {bartlett_chi2:.2}, p = {bartlett_p:.4}).", if use_varimax { "Varimax" } else { "no" })),
        reject_h0: Some(bartlett_p < 0.05 && kmo >= 0.6),
        tables: vec![
            StatTable {
                caption: "KMO and Bartlett's Test".into(),
                headers: vec!["KMO Adequacy", "Rating", "Bartlett χ²", "df", "p-value"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!(round4(kmo)), serde_json::json!(kmo_lbl), serde_json::json!(round2(bartlett_chi2)), serde_json::json!(bartlett_df), serde_json::json!(round4(bartlett_p))]],
            },
            StatTable {
                caption: "Total Variance Explained".into(),
                headers: vec!["Component", "Eigenvalue", "Variance (%)", "Cumulative (%)"].into_iter().map(String::from).collect(),
                rows: var_rows,
            },
            StatTable {
                caption: format!("Component Loadings ({})", if use_varimax { "Varimax Rotated" } else { "Unrotated" }),
                headers: load_headers,
                rows: load_rows,
            },
        ],
        charts: vec![ChartSpec {
            title: "Scree Plot (Eigenvalues)".into(),
            chart_type: "scree".into(),
            payload: serde_json::json!({ "components": (1..=p).collect::<Vec<_>>(), "eigenvalues": eig_vals }),
        }],
        r_code: format!("pca <- prcomp(na.omit(data[, c({})]), scale. = TRUE)\nsummary(pca)", cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")),
        spss_syntax: format!("FACTOR /VARIABLES {} /EXTRACTION PC /ROTATION {}.", cols.join(" "), if use_varimax { "VARIMAX" } else { "NOROTATE" }),
        save_columns: None,
    })
}

pub fn kmeans_clustering(
    ds: &Dataset,
    cols: &[String],
    k: usize,
    save_cluster: bool,
) -> Result<AnalysisResult, String> {
    if cols.len() < 2 {
        return Err("K-Means requires at least 2 numeric variables.".into());
    }
    if k < 2 {
        return Err("Number of clusters K must be at least 2.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;
    let p = cols.len();

    let mut valid_rows: Vec<usize> = Vec::new();
    let mut raw_pts: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let mut pt = Vec::with_capacity(p);
        let mut ok = true;
        for &ci in &idxs {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || ds.variables[ci].is_missing_code(&raw) { ok = false; break; }
            match raw.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => pt.push(v),
                _ => { ok = false; break; }
            }
        }
        if ok {
            valid_rows.push(r);
            raw_pts.push(pt);
        }
    }
    let n = raw_pts.len();
    if n <= k {
        return Err(format!("Requires more complete rows ({n}) than clusters ({k})."));
    }

    // Standardize features
    let mut means = vec![0.0; p];
    let mut sds = vec![1.0; p];
    for j in 0..p {
        let col_v: Vec<f64> = raw_pts.iter().map(|pt| pt[j]).collect();
        means[j] = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        sds[j] = if sd > 1e-12 { sd } else { 1.0 };
    }
    let z_pts: Vec<Vec<f64>> = raw_pts
        .iter()
        .map(|pt| (0..p).map(|j| (pt[j] - means[j]) / sds[j]).collect())
        .collect();

    let dist2 = |a: &[f64], b: &[f64]| -> f64 {
        a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum()
    };

    // Deterministic farthest-first (k-means++ deterministic) initialization
    let mut centroids: Vec<Vec<f64>> = Vec::with_capacity(k);
    centroids.push(z_pts[0].clone());
    while centroids.len() < k {
        let mut best_i = 0;
        let mut best_d = -1.0;
        for (i, pt) in z_pts.iter().enumerate() {
            let d = centroids.iter().map(|c| dist2(pt, c)).fold(f64::INFINITY, f64::min);
            if d > best_d {
                best_d = d;
                best_i = i;
            }
        }
        centroids.push(z_pts[best_i].clone());
    }

    let mut labels = vec![0usize; n];
    for _ in 0..100 {
        let mut changed = false;
        for (i, pt) in z_pts.iter().enumerate() {
            let mut best_c = 0;
            let mut best_d = f64::INFINITY;
            for (c, cen) in centroids.iter().enumerate() {
                let d = dist2(pt, cen);
                if d < best_d { best_d = d; best_c = c; }
            }
            if labels[i] != best_c {
                labels[i] = best_c;
                changed = true;
            }
        }
        if !changed { break; }
        let mut sums = vec![vec![0.0; p]; k];
        let mut cnts = vec![0usize; k];
        for (i, pt) in z_pts.iter().enumerate() {
            let c = labels[i];
            cnts[c] += 1;
            #[allow(clippy::needless_range_loop)]
        for j in 0..p { sums[c][j] += pt[j]; }
        }
        for c in 0..k {
            if cnts[c] > 0 {
                #[allow(clippy::needless_range_loop)]
        for j in 0..p { centroids[c][j] = sums[c][j] / cnts[c] as f64; }
            }
        }
    }

    // Silhouette score
    let mut sil_sum = 0.0;
    for i in 0..n {
        let ci = labels[i];
        let mut a_sum = 0.0;
        let mut a_cnt = 0;
        let mut b_sums = vec![0.0; k];
        let mut b_cnts = vec![0usize; k];
        for j in 0..n {
            if i == j { continue; }
            let d = dist2(&z_pts[i], &z_pts[j]).sqrt();
            let cj = labels[j];
            if cj == ci { a_sum += d; a_cnt += 1; } else { b_sums[cj] += d; b_cnts[cj] += 1; }
        }
        let a_val = if a_cnt > 0 { a_sum / a_cnt as f64 } else { 0.0 };
        let b_val = (0..k)
            .filter(|&c| c != ci && b_cnts[c] > 0)
            .map(|c| b_sums[c] / b_cnts[c] as f64)
            .fold(f64::INFINITY, f64::min);
        let s = if b_val.is_finite() && a_val.max(b_val) > 0.0 {
            (b_val - a_val) / a_val.max(b_val)
        } else {
            0.0
        };
        sil_sum += s;
    }
    let silhouette = sil_sum / n as f64;

    let mut headers = vec!["Cluster".into(), "N".into(), "Share (%)".into()];
    headers.extend(cols.iter().cloned());

    let mut center_rows = Vec::new();
    for c in 0..k {
        let idxs_c: Vec<usize> = (0..n).filter(|&i| labels[i] == c).collect();
        let mut row = vec![
            serde_json::json!(format!("Cluster {}", c + 1)),
            serde_json::json!(idxs_c.len()),
            serde_json::json!(round2(idxs_c.len() as f64 / n as f64 * 100.0)),
        ];
        #[allow(clippy::needless_range_loop)]
        for j in 0..p {
            let m = if idxs_c.is_empty() {
                0.0
            } else {
                idxs_c.iter().map(|&i| raw_pts[i][j]).sum::<f64>() / idxs_c.len() as f64
            };
            row.push(serde_json::json!(round2(m)));
        }
        center_rows.push(row);
    }

    let save_columns = if save_cluster {
        let mut out_col = vec![None; ds.n_rows];
        for (idx_i, &orig_r) in valid_rows.iter().enumerate() {
            out_col[orig_r] = Some((labels[idx_i] + 1) as f64);
        }
        Some(vec![(format!("Cluster_K{k}"), out_col)])
    } else {
        None
    };

    // 2D cluster scatter (first 2 features)
    let x_vals: Vec<f64> = raw_pts.iter().map(|pt| pt[0]).collect();
    let y_vals: Vec<f64> = raw_pts.iter().map(|pt| pt[1]).collect();
    let c_vals: Vec<usize> = labels.iter().map(|c| c + 1).collect();

    Ok(AnalysisResult {
        title: format!("K-Means Clustering (K = {k})"),
        decision: format!("Partitioned {n} observations into {k} clusters (Silhouette = {silhouette:.3})."),
        apa: Some(format!("K-means clustering (K = {k}, N = {n}) achieved a mean Silhouette score of {silhouette:.3}.")),
        reject_h0: Some(silhouette >= 0.25),
        tables: vec![StatTable {
            caption: "Final Cluster Centers (Original Scale)".into(),
            headers,
            rows: center_rows,
        }],
        charts: vec![ChartSpec {
            title: format!("Clusters: {} vs {}", cols[0], cols[1]),
            chart_type: "cluster_scatter".into(),
            payload: serde_json::json!({ "x": x_vals, "y": y_vals, "clusters": c_vals, "x_name": cols[0], "y_name": cols[1] }),
        }],
        r_code: format!("km <- kmeans(scale(na.omit(data[, c({})])), centers = {k}, nstart = 25)", cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")),
        spss_syntax: format!("QUICK CLUSTER {} /CRITERIA=CLUSTER({k}) /SAVE=CLUSTER.", cols.join(" ")),
        save_columns,
    })
}
