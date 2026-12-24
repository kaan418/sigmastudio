use crate::dataset::Dataset;
use crate::stats::{mean, round2, round4, sample_var, AnalysisResult, ChartSpec, StatTable};
use super::ols_rss;
use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};
use std::collections::{BTreeMap, BTreeSet};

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

    let a_levels: Vec<String> = crate::dataset::sorted_levels(obs.iter().map(|o| o.1.clone()));
    let b_levels: Vec<String> = crate::dataset::sorted_levels(obs.iter().map(|o| o.2.clone()));
    if a_levels.len() < 2 || b_levels.len() < 2 {
        return Err("Both factors must have at least 2 distinct levels.".into());
    }

    let filled: BTreeSet<(&str, &str)> = obs.iter().map(|o| (o.1.as_str(), o.2.as_str())).collect();
    if filled.len() < a_levels.len() * b_levels.len() {
        let empty: Vec<String> = a_levels
            .iter()
            .flat_map(|a| b_levels.iter().map(move |b| (a, b)))
            .filter(|(a, b)| !filled.contains(&(a.as_str(), b.as_str())))
            .map(|(a, b)| format!("{a} × {b}"))
            .collect();
        return Err(format!(
            "Two-Way ANOVA with interaction needs data in every factor combination. Empty cell(s): {}.",
            empty.join(", ")
        ));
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

    // Sum-to-zero (effect) coding, so dropping a term from the full model yields its Type III SS
    // (SPSS UNIANOVA default; R drop1() with contr.sum). Balanced cells give Type I = II = III.
    let effect = |level: usize, column: usize, n_levels: usize| -> f64 {
        if level == column {
            1.0
        } else if level == n_levels - 1 {
            -1.0
        } else {
            0.0
        }
    };
    let (ka, kb) = (a_levels.len(), b_levels.len());
    let build_design = |inc_a: bool, inc_b: bool, inc_ab: bool| -> Vec<Vec<f64>> {
        obs.iter()
            .map(|(_, a, b)| {
                let mut row = vec![1.0];
                let ai = a_levels.iter().position(|x| x == a).unwrap_or(0);
                let bi = b_levels.iter().position(|x| x == b).unwrap_or(0);
                if inc_a {
                    for i in 0..ka - 1 {
                        row.push(effect(ai, i, ka));
                    }
                }
                if inc_b {
                    for j in 0..kb - 1 {
                        row.push(effect(bi, j, kb));
                    }
                }
                if inc_ab {
                    for i in 0..ka - 1 {
                        for j in 0..kb - 1 {
                            row.push(effect(ai, i, ka) * effect(bi, j, kb));
                        }
                    }
                }
                row
            })
            .collect()
    };

    let rss_full = ols_rss(&build_design(true, true, true), &ys)?;
    let ss_ab = (ols_rss(&build_design(true, true, false), &ys)? - rss_full).max(0.0);
    let ss_a = (ols_rss(&build_design(false, true, true), &ys)? - rss_full).max(0.0);
    let ss_b = (ols_rss(&build_design(true, false, true), &ys)? - rss_full).max(0.0);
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
            "Two-way ANOVA: {factor1} F({df_a}, {df_err}) = {f_a:.2}, {}; {factor2} F({df_b}, {df_err}) = {f_b:.2}, {}; Interaction F({df_ab}, {df_err}) = {f_ab:.2}, {}.",
            crate::stats::fmt_p_apa(p_a),
            crate::stats::fmt_p_apa(p_b),
            crate::stats::fmt_p_apa(p_ab)
        )),
        reject_h0: Some(reject_int || p_a < alpha || p_b < alpha),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Tests of Between-Subjects Effects (Type III SS)".into(),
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
        r_code: format!("d <- droplevels(na.omit(data.frame(y = data[[\"{val_col}\"]], A = factor(data[[\"{factor1}\"]]), B = factor(data[[\"{factor2}\"]]))))\nfit <- lm(y ~ A * B, data = d, contrasts = list(A = contr.sum, B = contr.sum))\ndrop1(fit, ~ ., test = \"F\")  # Type III SS; A = {factor1}, B = {factor2}"),
        spss_syntax: format!("UNIANOVA {val_col} BY {factor1} {factor2}\n  /METHOD=SSTYPE(3)\n  /PLOT=PROFILE({factor1}*{factor2})."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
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
            "Levene's test: F(1, {}) = {lev_f:.2}, {}; F-test: F({}, {}) = {f_stat:.2}, {}.",
            x1.len() + x2.len() - 2,
            crate::stats::fmt_p_apa(lev_p),
            x1.len() - 1,
            x2.len() - 1,
            crate::stats::fmt_p_apa(f_p)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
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
        r_code: format!("{}\nvar.test(y ~ g, data = d, conf.level = {})\nanova(lm(abs(y - ave(y, g, FUN = median)) ~ g, data = d))  # Levene (median-centered)", crate::stats::r_two_groups(val_col, grp_col, g1, g2), round4(1.0 - alpha)),
        spss_syntax: format!("T-TEST GROUPS={grp_col}({g1} {g2}) /VARIABLES={val_col}."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// One-Way Repeated Measures ANOVA (Within-Subjects) with Greenhouse-Geisser ε correction,
/// Partial η², Bonferroni pairwise paired t-tests, and dynamic CI profile plot.
pub fn repeated_measures_anova(
    ds: &Dataset,
    cols: &[String],
    alpha: f64,
) -> Result<AnalysisResult, String> {
    repeated_measures_anova_with_opts(ds, cols, alpha, "bonferroni")
}

pub fn repeated_measures_anova_with_opts(
    ds: &Dataset,
    cols: &[String],
    alpha: f64,
    p_adjust: &str,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    let k = cols.len();
    if k < 2 {
        return Err("Repeated Measures ANOVA requires at least 2 repeated measurement columns.".into());
    }
    let uniq: BTreeSet<&str> = cols.iter().map(|s| s.as_str()).collect();
    if uniq.len() != k {
        return Err("Repeated Measures ANOVA columns must be distinct (duplicate column selected).".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let mut matrix: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let mut row_vals = Vec::with_capacity(k);
        let mut ok = true;
        for &ci in &idxs {
            match ds.valid_numeric_at(ci, r) {
                Some(v) => row_vals.push(v),
                None => { ok = false; break; }
            }
        }
        if ok {
            matrix.push(row_vals);
        }
    }
    let n = matrix.len();
    if n < 3 {
        return Err(format!(
            "Repeated Measures ANOVA requires at least 3 complete subjects (found {n})."
        ));
    }

    let nf = n as f64;
    let kf = k as f64;
    let ci_pct_raw = (1.0 - alpha) * 100.0;
    let ci_lbl = if (ci_pct_raw - ci_pct_raw.round()).abs() < 1e-6 {
        format!("{}%", ci_pct_raw.round() as i64)
    } else {
        format!("{ci_pct_raw:.1}%")
    };

    let mut cond_means = vec![0.0_f64; k];
    let mut cond_sds = vec![0.0_f64; k];
    let mut cond_lowers = vec![0.0_f64; k];
    let mut cond_uppers = vec![0.0_f64; k];
    let t_ci = StudentsT::new(0.0, 1.0, nf - 1.0)
        .map(|d| d.inverse_cdf(1.0 - alpha / 2.0))
        .unwrap_or(1.96);

    for j in 0..k {
        let col_v: Vec<f64> = matrix.iter().map(|row| row[j]).collect();
        let m = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        let se = sd / nf.sqrt();
        cond_means[j] = m;
        cond_sds[j] = sd;
        cond_lowers[j] = m - t_ci * se;
        cond_uppers[j] = m + t_ci * se;
    }

    let grand_mean = mean(&cond_means);
    let subj_means: Vec<f64> = matrix.iter().map(|row| mean(row)).collect();

    let ss_cond: f64 = nf * cond_means.iter().map(|&m| (m - grand_mean).powi(2)).sum::<f64>();
    let ss_subj: f64 = kf * subj_means.iter().map(|&m| (m - grand_mean).powi(2)).sum::<f64>();
    // Direct interaction residual sum of squares (cancellation-free on high-offset data)
    let mut ss_err = 0.0_f64;
    for (i, row) in matrix.iter().enumerate() {
        for (j, &x) in row.iter().enumerate() {
            let resid = (x - subj_means[i]) - (cond_means[j] - grand_mean);
            ss_err += resid * resid;
        }
    }

    let df1 = (k - 1) as f64;
    let df_subj = (n - 1) as f64;
    let df2 = df_subj * df1;

    let ms_cond = ss_cond / df1;
    let ms_subj = ss_subj / df_subj;
    let ms_err = ss_err / df2;
    // Zero means zero next to the size of the values, so data in small units still works.
    let largest = matrix.iter().flatten().fold(0.0_f64, |a, v| a.max(v.abs()));
    let tiny = largest * 1e-13;
    if ms_err.sqrt() <= tiny {
        return Err("Within-subjects error variance is zero; F statistic is undefined.".into());
    }
    let f_stat = ms_cond / ms_err;
    let p_val = FisherSnedecor::new(df1, df2)
        .map(|d| (1.0 - d.cdf(f_stat)).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let partial_eta2 = if (ss_cond + ss_err) > 0.0 {
        ss_cond / (ss_cond + ss_err)
    } else {
        0.0
    };

    // Greenhouse-Geisser epsilon from double-centered sample covariance matrix S
    let mut s_mat = vec![vec![0.0_f64; k]; k];
    for a in 0..k {
        for b in 0..k {
            let mut cov = 0.0;
            for row in &matrix {
                cov += (row[a] - cond_means[a]) * (row[b] - cond_means[b]);
            }
            s_mat[a][b] = cov / (nf - 1.0);
        }
    }
    let row_means: Vec<f64> = (0..k).map(|a| s_mat[a].iter().sum::<f64>() / kf).collect();
    let s_grand: f64 = row_means.iter().sum::<f64>() / kf;
    let mut trace_c = 0.0_f64;
    let mut sum_c2 = 0.0_f64;
    for a in 0..k {
        for b in 0..k {
            let c_ab = s_mat[a][b] - row_means[a] - row_means[b] + s_grand;
            if a == b {
                trace_c += c_ab;
            }
            sum_c2 += c_ab * c_ab;
        }
    }
    let gg_eps = if k <= 2 || sum_c2 <= 0.0 {
        1.0
    } else {
        ((trace_c * trace_c) / (df1 * sum_c2)).clamp(1.0 / df1, 1.0)
    };
    let df1_gg = df1 * gg_eps;
    let df2_gg = df2 * gg_eps;
    let ms_cond_gg = ss_cond / df1_gg.max(1e-6);
    let ms_err_gg = ss_err / df2_gg.max(1e-6);
    let p_gg = FisherSnedecor::new(df1_gg.max(1e-6), df2_gg.max(1e-6))
        .map(|d| (1.0 - d.cdf(f_stat)).clamp(0.0, 1.0))
        .unwrap_or(p_val);

    // Condition descriptive table
    let mut desc_rows = Vec::with_capacity(k);
    for j in 0..k {
        desc_rows.push(vec![
            serde_json::json!(cols[j]),
            serde_json::json!(n),
            serde_json::json!(round4(cond_means[j])),
            serde_json::json!(round4(cond_sds[j])),
            serde_json::json!(round4(cond_sds[j] / nf.sqrt())),
            serde_json::json!(format!("[{:.3}, {:.3}]", cond_lowers[j], cond_uppers[j])),
        ]);
    }

    let adj_method = match p_adjust {
        "holm" => "holm",
        "fdr" | "bh" => "fdr",
        _ => "bonferroni",
    };
    let (adj_caption, adj_col_hdr, spss_adj) = match adj_method {
        "holm" => ("Holm–Bonferroni Adjusted Paired t-Tests", "Holm p", "BONFERRONI"),
        "fdr" => ("Benjamini–Hochberg (FDR) Adjusted Paired t-Tests", "FDR p", "LSD"),
        _ => ("Bonferroni Adjusted Paired t-Tests", "Bonferroni p", "BONFERRONI"),
    };

    // Pairwise paired t-tests (handles zero-variance constant shifts cleanly)
    let n_pairs = k * (k - 1) / 2;
    let mut pair_meta: Vec<(String, f64, f64, serde_json::Value, f64)> = Vec::with_capacity(n_pairs);
    let mut raw_ps = Vec::with_capacity(n_pairs);
    let t_dist = StudentsT::new(0.0, 1.0, nf - 1.0);
    for a in 0..k {
        for b in (a + 1)..k {
            let diffs: Vec<f64> = matrix.iter().map(|r| r[a] - r[b]).collect();
            let md = mean(&diffs);
            let sd_d = sample_var(&diffs).sqrt();
            let se_d = sd_d / nf.sqrt();
            let (t_cell, p_raw) = if se_d > tiny {
                let tv = md / se_d;
                let pr = match &t_dist {
                    Ok(d) => (2.0 * (1.0 - d.cdf(tv.abs()))).clamp(0.0, 1.0),
                    Err(_) => 1.0,
                };
                (serde_json::json!(round4(tv)), pr)
            } else if md.abs() > tiny {
                (serde_json::json!(if md > 0.0 { "∞" } else { "-∞" }), 0.0)
            } else {
                (serde_json::json!(0.0), 1.0)
            };
            pair_meta.push((format!("{} − {}", cols[a], cols[b]), md, se_d, t_cell, p_raw));
            raw_ps.push(p_raw);
        }
    }
    let adj_ps = crate::stats::adjust_p_values(&raw_ps, adj_method);
    let pair_rows: Vec<Vec<serde_json::Value>> = pair_meta
        .into_iter()
        .zip(adj_ps)
        .map(|((lbl, md, se_d, t_cell, p_raw), p_adj)| {
            vec![
                serde_json::json!(lbl),
                serde_json::json!(round4(md)),
                serde_json::json!(round4(se_d)),
                t_cell,
                serde_json::json!(round4(p_raw)),
                serde_json::json!(round4(p_adj)),
                serde_json::json!(if p_adj < alpha { "Significant" } else { "Not Sig." }),
            ]
        })
        .collect();

    let reject = p_gg < alpha;
    let r_cols = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");

    Ok(AnalysisResult {
        title: format!("Repeated Measures ANOVA ({k} Conditions, N = {n})"),
        decision: if reject {
            format!(
                "Reject H₀ — Significant within-subjects effect: F({:.2}, {:.2}) = {f_stat:.3}, p = {p_val:.4} (Greenhouse-Geisser F({df1_gg:.2}, {df2_gg:.2}) = {f_stat:.3}, p = {p_gg:.4}, ε = {gg_eps:.3}, partial η² = {partial_eta2:.3}).",
                df1, df2
            )
        } else {
            format!(
                "Fail to reject H₀ — No significant difference across repeated conditions: F({:.2}, {:.2}) = {f_stat:.3}, p = {p_val:.4} (GG p = {p_gg:.4}, partial η² = {partial_eta2:.3}).",
                df1, df2
            )
        },
        apa: Some(format!(
            "A one-way repeated measures ANOVA (N = {n}) showed {} effect of condition, F({df1_gg:.2}, {df2_gg:.2}) = {f_stat:.2}, {}, partial η² = {partial_eta2:.3} (Greenhouse-Geisser ε = {gg_eps:.3}).",
            if reject { "a statistically significant" } else { "no statistically significant" },
            crate::stats::fmt_p_apa(p_gg)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Tests of Within-Subjects Effects (Sphericity Assumed & Greenhouse-Geisser)".into(),
                headers: vec!["Source", "Type III SS", "df", "Mean Square", "F", "p-value", "Partial η²"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!("Condition (Sphericity Assumed)"), serde_json::json!(round4(ss_cond)), serde_json::json!(df1), serde_json::json!(round4(ms_cond)), serde_json::json!(round4(f_stat)), serde_json::json!(round4(p_val)), serde_json::json!(round4(partial_eta2))],
                    vec![serde_json::json!(format!("Condition (Greenhouse-Geisser, ε = {gg_eps:.3})")), serde_json::json!(round4(ss_cond)), serde_json::json!(round2(df1_gg)), serde_json::json!(round4(ms_cond_gg)), serde_json::json!(round4(f_stat)), serde_json::json!(round4(p_gg)), serde_json::json!(round4(partial_eta2))],
                    vec![serde_json::json!("Error (Sphericity Assumed)"), serde_json::json!(round4(ss_err)), serde_json::json!(df2), serde_json::json!(round4(ms_err)), serde_json::json!("—"), serde_json::json!("—"), serde_json::json!("—")],
                    vec![serde_json::json!("Error (Greenhouse-Geisser)"), serde_json::json!(round4(ss_err)), serde_json::json!(round2(df2_gg)), serde_json::json!(round4(ms_err_gg)), serde_json::json!("—"), serde_json::json!("—"), serde_json::json!("—")],
                    vec![serde_json::json!("Subjects (Between)"), serde_json::json!(round4(ss_subj)), serde_json::json!(df_subj), serde_json::json!(round4(ms_subj)), serde_json::json!("—"), serde_json::json!("—"), serde_json::json!("—")],
                ],
            },
            StatTable {
                caption: format!("Within-Subjects Descriptives ({ci_lbl} Confidence Intervals)"),
                headers: vec!["Condition".into(), "N".into(), "Mean".into(), "SD".into(), "SE".into(), format!("{ci_lbl} CI")],
                rows: desc_rows,
            },
            StatTable {
                caption: format!("Pairwise Comparisons ({adj_caption})"),
                headers: vec!["Comparison", "Mean Diff", "SE", "t", "Raw p", adj_col_hdr, "Decision"].into_iter().map(String::from).collect(),
                rows: pair_rows,
            },
        ],
        charts: vec![ChartSpec {
            title: format!("Repeated Measures Profile Plot (Means & {ci_lbl} CI)"),
            chart_type: "interval_plot".into(),
            payload: serde_json::json!({
                "labels": cols,
                "means": cond_means.iter().map(|&v| round4(v)).collect::<Vec<_>>(),
                "lowers": cond_lowers.iter().map(|&v| round4(v)).collect::<Vec<_>>(),
                "uppers": cond_uppers.iter().map(|&v| round4(v)).collect::<Vec<_>>(),
            }),
        }],
        r_code: format!(
            "Y <- as.matrix(na.omit(data[, c({r_cols})]))\nanova(lm(Y ~ 1), X = ~1, test = \"Spherical\")  # F, Greenhouse-Geisser and Huynh-Feldt p\npairwise.t.test(c(Y), factor(rep(colnames(Y), each = nrow(Y)), levels = colnames(Y)), paired = TRUE, p.adjust.method = \"{}\")",
            match adj_method { "holm" => "holm", "fdr" => "BH", "none" => "none", _ => "bonferroni" }
        ),
        spss_syntax: format!("GLM {} /WSFACTOR=Condition {k} Polynomial /EMMEANS=TABLES(Condition) COMPARE ADJ({spss_adj}).", cols.join(" ")),
        save_columns: None,
        guards: {
            let cond_cols: Vec<(String, Vec<f64>)> = cols
                .iter()
                .enumerate()
                .map(|(j, c)| (c.clone(), matrix.iter().map(|row| row[j]).collect()))
                .collect();
            crate::stats::guards::check_repeated_anova(&cond_cols, gg_eps, cols, alpha)
        },
        sample_note: None,
    })
}
