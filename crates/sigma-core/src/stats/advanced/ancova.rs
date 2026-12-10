use crate::dataset::Dataset;
use crate::stats::{mean, round4, sample_var, AnalysisResult, ChartSpec, StatTable};
use super::ols_rss;
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};
use std::collections::{BTreeMap, BTreeSet};

/// One-Way ANCOVA (Type III Sum of Squares) with Estimated Marginal Means (adjusted at covariate means),
/// Partial η², and Homogeneity of Regression Slopes (Factor × Covariate interaction) diagnostic.
pub fn ancova_one_way(
    ds: &Dataset,
    val_col: &str,
    factor_col: &str,
    cov_cols: &[String],
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    if cov_cols.is_empty() {
        return Err("ANCOVA requires at least 1 continuous covariate.".into());
    }
    let uniq_cov: BTreeSet<&str> = cov_cols.iter().map(|s| s.as_str()).collect();
    if uniq_cov.len() != cov_cols.len() {
        return Err("Covariate columns must be distinct (duplicate column selected).".into());
    }
    if cov_cols.iter().any(|c| c == val_col || c == factor_col) || val_col == factor_col {
        return Err("Dependent variable, factor, and covariates must be distinct columns.".into());
    }

    let yi = ds
        .col_index(val_col)
        .ok_or_else(|| format!("Column not found: {val_col}"))?;
    let fi = ds
        .col_index(factor_col)
        .ok_or_else(|| format!("Column not found: {factor_col}"))?;
    let c_idxs: Vec<usize> = cov_cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let mut ys: Vec<f64> = Vec::new();
    let mut facs: Vec<String> = Vec::new();
    let mut covs: Vec<Vec<f64>> = Vec::new();
    let mut level_set: BTreeSet<String> = BTreeSet::new();

    for r in 0..ds.n_rows {
        let Some(yv) = ds.valid_numeric_at(yi, r) else {
            continue;
        };
        let f_raw = ds.columns[fi].raw_string(r).trim().to_string();
        if f_raw.is_empty() || ds.variables[fi].is_missing_code(&f_raw) {
            continue;
        }
        let f_lbl = ds.variables[fi]
            .format_label(&f_raw)
            .map(String::from)
            .unwrap_or(f_raw);

        let mut c_row = Vec::with_capacity(c_idxs.len());
        let mut ok = true;
        for &ci in &c_idxs {
            match ds.valid_numeric_at(ci, r) {
                Some(v) => c_row.push(v),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            level_set.insert(f_lbl.clone());
            ys.push(yv);
            facs.push(f_lbl);
            covs.push(c_row);
        }
    }

    let levels: Vec<String> = level_set.into_iter().collect();
    let k = levels.len();
    let q = cov_cols.len();
    let n = ys.len();
    if k < 2 {
        return Err("ANCOVA requires at least 2 distinct factor groups.".into());
    }
    if n <= k + q + 1 {
        return Err(format!(
            "Insufficient complete observations (N = {n}) for {k} groups and {q} covariate(s)."
        ));
    }

    let lvl_map: BTreeMap<&str, usize> = levels
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let g_idx: Vec<usize> = facs.iter().map(|s| lvl_map[s.as_str()]).collect();

    // Check every group has at least 2 observations
    let mut grp_counts = vec![0usize; k];
    for &g in &g_idx {
        grp_counts[g] += 1;
    }
    if grp_counts.iter().any(|&c| c < 2) {
        return Err("Each factor group in ANCOVA must have at least 2 complete observations.".into());
    }

    // Center & standardize covariates for numerically stable SVD conditioning across arbitrary scales
    let mut cov_means = vec![0.0_f64; q];
    let mut cov_scales = vec![1.0_f64; q];
    for j in 0..q {
        let col_v: Vec<f64> = covs.iter().map(|r| r[j]).collect();
        cov_means[j] = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        if !sd.is_finite() || sd <= 1e-15 {
            return Err(format!(
                "Covariate '{}' has zero variance across complete observations.",
                cov_cols[j]
            ));
        }
        cov_scales[j] = sd;
    }
    let covs_s: Vec<Vec<f64>> = covs
        .iter()
        .map(|r| (0..q).map(|j| (r[j] - cov_means[j]) / cov_scales[j]).collect())
        .collect();

    // Full ANCOVA design matrix (cell-means parameterization: k group indicators + q standardized covariates)
    let p_full = k + q;
    let mut full_rows: Vec<Vec<f64>> = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = vec![0.0; p_full];
        row[g_idx[i]] = 1.0;
        row[k..(k + q)].copy_from_slice(&covs_s[i][..q]);
        full_rows.push(row);
    }

    let mut x_flat = Vec::with_capacity(n * p_full);
    for r in &full_rows {
        x_flat.extend_from_slice(r);
    }
    let xm = DMatrix::from_row_slice(n, p_full, &x_flat);
    let yv = DVector::from_column_slice(&ys);
    let svd = xm.clone().svd(true, true);
    let max_sv = svd.singular_values.iter().copied().fold(0.0_f64, f64::max);
    let min_sv = svd.singular_values.iter().copied().fold(f64::INFINITY, f64::min);
    if max_sv <= 1e-12 || min_sv / max_sv < 1e-10 {
        return Err(
            "Design matrix is rank-deficient (collinear covariate or constant predictor).".into(),
        );
    }
    let beta_s = svd
        .solve(&yv, 1e-12)
        .map_err(|e| format!("ANCOVA OLS solve failed: {e}"))?;
    let resid = &yv - &xm * &beta_s;
    let ss_err: f64 = resid.iter().map(|e| e * e).sum();
    let df_err = (n - p_full) as f64;
    let ms_err = ss_err / df_err;
    if ms_err <= 1e-15 {
        return Err("Residual error variance is zero; ANCOVA F statistics are undefined.".into());
    }

    // (X_s^T X_s)^-1 directly from SVD: V * Sigma^-2 * V^T (avoids squaring condition number)
    let v_t = svd
        .v_t
        .as_ref()
        .ok_or_else(|| "ANCOVA SVD did not produce V^T matrix.".to_string())?;
    let mut xtx_s_inv_diag = vec![0.0_f64; p_full];
    for col_j in 0..p_full {
        let mut acc = 0.0_f64;
        for r_idx in 0..p_full {
            let sv = svd.singular_values[r_idx];
            if sv > 1e-12 * max_sv {
                let v_ji = v_t[(r_idx, col_j)];
                acc += (v_ji * v_ji) / (sv * sv);
            }
        }
        xtx_s_inv_diag[col_j] = acc.max(0.0);
    }

    // Back-transform standardized slopes to original covariate units (EMMs 0..k are invariant)
    let mut beta = vec![0.0_f64; p_full];
    for g in 0..k {
        beta[g] = beta_s[g];
    }
    for j in 0..q {
        beta[k + j] = beta_s[k + j] / cov_scales[j];
    }

    let y_grand = mean(&ys);
    let ss_total: f64 = ys.iter().map(|&y| (y - y_grand).powi(2)).sum();
    let ss_model = (ss_total - ss_err).max(0.0);
    let df_model = (p_full - 1) as f64;
    let r2 = if ss_total > 0.0 {
        (ss_model / ss_total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let adj_r2 = 1.0 - (1.0 - r2) * ((n - 1) as f64 / df_err);

    // Type III SS for Factor A: RSS(1 + all standardized covariates) - RSS(full)
    let no_fac_rows: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let mut row = Vec::with_capacity(1 + q);
            row.push(1.0);
            row.extend_from_slice(&covs_s[i]);
            row
        })
        .collect();
    let rss_no_fac = ols_rss(&no_fac_rows, &ys)?;
    let ss_fac = (rss_no_fac - ss_err).max(0.0);
    let df_fac = (k - 1) as f64;
    let ms_fac = ss_fac / df_fac;
    let f_fac = ms_fac / ms_err;
    let p_fac = FisherSnedecor::new(df_fac, df_err)
        .map(|d| (1.0 - d.cdf(f_fac)).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let eta_fac = ss_fac / (ss_fac + ss_err);

    let ms_model = ss_model / df_model;
    let f_model = ms_model / ms_err;
    let p_model = FisherSnedecor::new(df_model, df_err)
        .map(|d| (1.0 - d.cdf(f_model)).clamp(0.0, 1.0))
        .unwrap_or(1.0);

    // Type III SS for each covariate
    let mut anova_rows: Vec<Vec<serde_json::Value>> = vec![vec![
        serde_json::json!("Corrected Model"),
        serde_json::json!(round4(ss_model)),
        serde_json::json!(df_model as usize),
        serde_json::json!(round4(ms_model)),
        serde_json::json!(round4(f_model)),
        serde_json::json!(round4(p_model)),
        serde_json::json!(round4(r2)),
    ]];

    for (j, cov_name) in cov_cols.iter().enumerate() {
        let drop_rows: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                let mut row = vec![0.0; k + q - 1];
                row[g_idx[i]] = 1.0;
                let mut pos = k;
                for (m, &val) in covs_s[i].iter().enumerate().take(q) {
                    if m != j {
                        row[pos] = val;
                        pos += 1;
                    }
                }
                row
            })
            .collect();
        let rss_drop = ols_rss(&drop_rows, &ys)?;
        let ss_c = (rss_drop - ss_err).max(0.0);
        let f_c = ss_c / ms_err;
        let p_c = FisherSnedecor::new(1.0, df_err)
            .map(|d| (1.0 - d.cdf(f_c)).clamp(0.0, 1.0))
            .unwrap_or(1.0);
        let eta_c = ss_c / (ss_c + ss_err);
        anova_rows.push(vec![
            serde_json::json!(format!("{cov_name} (Covariate)")),
            serde_json::json!(round4(ss_c)),
            serde_json::json!(1),
            serde_json::json!(round4(ss_c)),
            serde_json::json!(round4(f_c)),
            serde_json::json!(round4(p_c)),
            serde_json::json!(round4(eta_c)),
        ]);
    }

    anova_rows.push(vec![
        serde_json::json!(format!("{factor_col} (Factor)")),
        serde_json::json!(round4(ss_fac)),
        serde_json::json!(df_fac as usize),
        serde_json::json!(round4(ms_fac)),
        serde_json::json!(round4(f_fac)),
        serde_json::json!(round4(p_fac)),
        serde_json::json!(round4(eta_fac)),
    ]);
    anova_rows.push(vec![
        serde_json::json!("Error"),
        serde_json::json!(round4(ss_err)),
        serde_json::json!(df_err as usize),
        serde_json::json!(round4(ms_err)),
        serde_json::json!("—"),
        serde_json::json!("—"),
        serde_json::json!("—"),
    ]);
    anova_rows.push(vec![
        serde_json::json!("Corrected Total"),
        serde_json::json!(round4(ss_total)),
        serde_json::json!(n - 1),
        serde_json::json!("—"),
        serde_json::json!("—"),
        serde_json::json!("—"),
        serde_json::json!("—"),
    ]);

    // Homogeneity of Regression Slopes (Factor x Covariates interaction test with SVD effective rank)
    let p_int_cols = p_full + (k - 1) * q;
    let slopes_row = if n > p_full + 1 {
        let mut int_flat = Vec::with_capacity(n * p_int_cols);
        for i in 0..n {
            int_flat.extend_from_slice(&full_rows[i]);
            for g in 1..k {
                for &val in covs_s[i].iter().take(q) {
                    int_flat.push(if g_idx[i] == g { val } else { 0.0 });
                }
            }
        }
        let xm_int = DMatrix::from_row_slice(n, p_int_cols, &int_flat);
        let svd_int = xm_int.clone().svd(true, true);
        let max_s_int = svd_int
            .singular_values
            .iter()
            .copied()
            .fold(0.0_f64, f64::max);
        let eff_rank = svd_int
            .singular_values
            .iter()
            .filter(|&&s| s > 1e-10 * max_s_int)
            .count();
        let df_int_eff = eff_rank.saturating_sub(p_full);
        let df_e_int_eff = n.saturating_sub(eff_rank);
        if df_int_eff >= 1 && df_e_int_eff >= 1 {
            if let Ok(beta_int) = svd_int.solve(&yv, 1e-10 * max_s_int) {
                let resid_int = &yv - &xm_int * &beta_int;
                let rss_int: f64 = resid_int.iter().map(|e| e * e).sum();
                let d1 = df_int_eff as f64;
                let d2 = df_e_int_eff as f64;
                let ms_e_int = rss_int / d2;
                if ms_e_int > 1e-15 {
                    let ss_int = (ss_err - rss_int).max(0.0);
                    let f_int = (ss_int / d1) / ms_e_int;
                    let p_int = FisherSnedecor::new(d1, d2)
                        .map(|d| (1.0 - d.cdf(f_int)).clamp(0.0, 1.0))
                        .unwrap_or(1.0);
                    Some((f_int, d1, d2, p_int))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    // Estimated Marginal Means (Adjusted Means at Covariate Means)
    let t_crit = StudentsT::new(0.0, 1.0, df_err)
        .map(|d| d.inverse_cdf(1.0 - alpha / 2.0))
        .unwrap_or(1.96);
    let ci_pct_raw = (1.0 - alpha) * 100.0;
    let ci_lbl = if (ci_pct_raw - ci_pct_raw.round()).abs() < 1e-6 {
        format!("{}%", ci_pct_raw.round() as i64)
    } else {
        format!("{ci_pct_raw:.1}%")
    };
    let mut emm_rows = Vec::with_capacity(k);
    let mut emm_means = Vec::with_capacity(k);
    let mut emm_lowers = Vec::with_capacity(k);
    let mut emm_uppers = Vec::with_capacity(k);

    for g in 0..k {
        let raw_g: Vec<f64> = (0..n).filter(|&i| g_idx[i] == g).map(|i| ys[i]).collect();
        let raw_m = mean(&raw_g);
        let adj_m = beta[g];
        let se = (ms_err * xtx_s_inv_diag[g]).sqrt();
        let lo = adj_m - t_crit * se;
        let hi = adj_m + t_crit * se;
        emm_means.push(round4(adj_m));
        emm_lowers.push(round4(lo));
        emm_uppers.push(round4(hi));
        emm_rows.push(vec![
            serde_json::json!(levels[g]),
            serde_json::json!(raw_g.len()),
            serde_json::json!(round4(raw_m)),
            serde_json::json!(round4(adj_m)),
            serde_json::json!(round4(se)),
            serde_json::json!(format!("[{:.3}, {:.3}]", lo, hi)),
        ]);
    }

    // Covariate slopes table
    let mut slope_rows = Vec::with_capacity(q);
    for j in 0..q {
        let b = beta[k + j];
        let se = (ms_err * xtx_s_inv_diag[k + j]).sqrt() / cov_scales[j];
        let t_v = if se > 1e-15 { b / se } else { 0.0 };
        let p_v = StudentsT::new(0.0, 1.0, df_err)
            .map(|d| (2.0 * (1.0 - d.cdf(t_v.abs()))).clamp(0.0, 1.0))
            .unwrap_or(1.0);
        slope_rows.push(vec![
            serde_json::json!(cov_cols[j]),
            serde_json::json!(round4(cov_means[j])),
            serde_json::json!(round4(b)),
            serde_json::json!(round4(se)),
            serde_json::json!(round4(t_v)),
            serde_json::json!(round4(p_v)),
        ]);
    }

    let slope_note = match slopes_row {
        Some((fi_v, d1, d2, pi_v)) => {
            if pi_v < alpha {
                format!(
                    " Warning: Homogeneity of regression slopes violated (F({:.0}, {:.0}) = {fi_v:.3}, p = {pi_v:.4}); interpret adjusted means cautiously.",
                    d1, d2
                )
            } else {
                format!(
                    " Homogeneity of regression slopes met (F({:.0}, {:.0}) = {fi_v:.3}, p = {pi_v:.4}).",
                    d1, d2
                )
            }
        }
        None => String::new(),
    };

    let reject = p_fac < alpha;
    let decision = if reject {
        format!(
            "Reject H₀ — After controlling for {}, {} has a significant effect on {} (F({:.0}, {:.0}) = {f_fac:.3}, p = {p_fac:.4}, partial η² = {eta_fac:.3}; R² = {r2:.3}).{slope_note}",
            cov_cols.join(", "),
            factor_col,
            val_col,
            df_fac,
            df_err
        )
    } else {
        format!(
            "Fail to reject H₀ — After controlling for {}, {} shows no significant difference on {} (F({:.0}, {:.0}) = {f_fac:.3}, p = {p_fac:.4}, partial η² = {eta_fac:.3}; R² = {r2:.3}).{slope_note}",
            cov_cols.join(", "),
            factor_col,
            val_col,
            df_fac,
            df_err
        )
    };

    let apa = Some(format!(
        "A one-way ANCOVA controlling for {} showed a {} effect of {} on {}, F({:.0}, {:.0}) = {f_fac:.2}, {}, partial η² = {eta_fac:.3} (R² = {r2:.3}, Adj. R² = {adj_r2:.3}).",
        cov_cols.join(", "),
        if reject { "statistically significant" } else { "non-significant" },
        factor_col,
        val_col,
        df_fac,
        df_err,
        crate::stats::fmt_p_apa(p_fac)
    ));

    let mut tables = vec![
        StatTable {
            caption: format!("Tests of Between-Subjects Effects (Type III SS — R² = {r2:.4}, Adj. R² = {adj_r2:.4})"),
            headers: vec!["Source", "Type III SS", "df", "MS", "F", "p-value", "Partial η²"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: anova_rows,
        },
        StatTable {
            caption: format!("Estimated Marginal Means (Adjusted at Covariate Means, {ci_lbl} CI)"),
            headers: vec!["Group", "N", "Unadjusted Mean", "Adjusted Mean (EMM)", "SE", &format!("{ci_lbl} CI")]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: emm_rows,
        },
        StatTable {
            caption: "Covariate Slopes (Common Within-Group Regression)".into(),
            headers: vec!["Covariate", "Mean", "Slope (B)", "SE", "t", "p-value"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: slope_rows,
        },
    ];

    if let Some((fi_v, d1, d2, pi_v)) = slopes_row {
        tables.push(StatTable {
            caption: "Assumption Check: Homogeneity of Regression Slopes".into(),
            headers: vec!["Interaction Term", "F", "df1", "df2", "p-value", "Status"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: vec![vec![
                serde_json::json!(format!("{factor_col} × ({})", cov_cols.join(" + "))),
                serde_json::json!(round4(fi_v)),
                serde_json::json!(d1 as usize),
                serde_json::json!(d2 as usize),
                serde_json::json!(round4(pi_v)),
                serde_json::json!(if pi_v < alpha { "Violated (p < α)" } else { "Met (p ≥ α)" }),
            ]],
        });
    }

    // Build parallel-slopes ANCOVA chart against the first covariate (all other covariates held at mean)
    let x0_min = covs.iter().map(|r| r[0]).fold(f64::INFINITY, f64::min);
    let x0_max = covs.iter().map(|r| r[0]).fold(f64::NEG_INFINITY, f64::max);
    let slope0 = beta[k];
    let mut ancova_groups = Vec::with_capacity(k);
    for g in 0..k {
        let pts: Vec<[f64; 2]> = (0..n)
            .filter(|&i| g_idx[i] == g)
            .map(|i| [round4(covs[i][0]), round4(ys[i])])
            .collect();
        let y_lo = beta[g] + slope0 * (x0_min - cov_means[0]);
        let y_hi = beta[g] + slope0 * (x0_max - cov_means[0]);
        ancova_groups.push(serde_json::json!({
            "name": levels[g],
            "points": pts,
            "line": [[round4(x0_min), round4(y_lo)], [round4(x0_max), round4(y_hi)]]
        }));
    }

    let r_covs = cov_cols
        .iter()
        .map(|c| format!("`{c}`"))
        .collect::<Vec<_>>()
        .join(" + ");
    let r_code = format!(
        "fit <- lm(`{val_col}` ~ factor(`{factor_col}`) + {r_covs}, data = data)\ncar::Anova(fit, type = \"III\")\nemmeans::emmeans(fit, ~ `{factor_col}`)"
    );
    let spss_syntax = format!(
        "UNIANOVA {val_col} BY {factor_col} WITH {}\n  /METHOD=SSTYPE(3)\n  /EMMEANS=TABLES({factor_col})\n  /PRINT=ETASQ DESCRIPTIVE.",
        cov_cols.join(" ")
    );

    Ok(AnalysisResult {
        title: format!("One-Way ANCOVA — {val_col} by {factor_col} (Cov: {})", cov_cols.join(", ")),
        decision,
        apa,
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts: vec![
            ChartSpec {
                title: format!("Estimated Marginal Means ({ci_lbl} CI) — {val_col}"),
                chart_type: "interval_plot".into(),
                payload: serde_json::json!({
                    "labels": levels,
                    "means": emm_means,
                    "lowers": emm_lowers,
                    "uppers": emm_uppers
                }),
            },
            ChartSpec {
                title: format!("ANCOVA Regression Lines: {val_col} vs {} by {factor_col}", cov_cols[0]),
                chart_type: "ancova_plot".into(),
                payload: serde_json::json!({
                    "x_name": cov_cols[0],
                    "y_name": val_col,
                    "groups": ancova_groups
                }),
            },
        ],
        r_code,
        spss_syntax,
        save_columns: None,
        guards: crate::stats::guards::check_ancova_slopes(slopes_row.map(|(_, _, _, p)| p), alpha),
        sample_note: None,
    })
}
