use crate::dataset::Dataset;
use crate::stats::{
    fmt_p_apa, hedges_j, mean, median, noncentral_f_ci, noncentral_t_ci, norm_p_value, round4,
    sample_var, studentized_range_sf, t_ci, t_p_value, AnalysisResult, ChartSpec, StatTable,
};
use statrs::distribution::{Binomial, ChiSquared, ContinuousCDF, Discrete, DiscreteCDF, FisherSnedecor, Normal, StudentsT};
use std::collections::BTreeMap;

fn fmt_ci(ci: (Option<f64>, Option<f64>)) -> String {
    let lo = ci.0.map(|v| format!("{v:.4}")).unwrap_or_else(|| "-∞".into());
    let hi = ci.1.map(|v| format!("{v:.4}")).unwrap_or_else(|| "+∞".into());
    format!("[{lo}, {hi}]")
}

pub fn one_sample_t(
    ds: &Dataset,
    col: &str,
    mu0: f64,
    alt: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let xs = ds.numeric_values(col)?;
    if xs.len() < 2 {
        return Err("One-Sample t-Test requires at least 2 valid numeric values.".into());
    }
    let n = xs.len();
    let m = mean(&xs);
    let sd = sample_var(&xs).sqrt();
    let se = sd / (n as f64).sqrt();
    if se <= 0.0 || !se.is_finite() {
        return Err(format!(
            "Variable '{col}' has zero variance (all {n} valid values equal {m:.4}); One-Sample t-Test is undefined."
        ));
    }
    let df = (n - 1) as f64;
    let t_stat = (m - mu0) / se;
    let p_val = t_p_value(t_stat, df, alt)?;
    let diff = m - mu0;
    let ci = t_ci(diff, se, df, alpha, alt)?;
    let d = if sd > 0.0 { diff / sd } else { 0.0 };
    let j = hedges_j(df);
    let g = d * j;
    let sqrt_n = (n as f64).sqrt();
    let (ncp_lo, ncp_hi) = noncentral_t_ci(t_stat, df, alpha);
    let (d_lo, d_hi) = (ncp_lo / sqrt_n, ncp_hi / sqrt_n);
    let (g_lo, g_hi) = (d_lo * j, d_hi * j);
    let reject = p_val < alpha;
    let pct = ((1.0 - alpha) * 100.0).round() as i32;

    let apa = format!(
        "A one-sample t-test indicated that {col} (M = {m:.2}, SD = {sd:.2}) was {}significantly different from μ₀ = {mu0}, t({}) = {t_stat:.2}, {}, d = {d:.2}.",
        if reject { "" } else { "not " },
        n - 1,
        fmt_p_apa(p_val)
    );

    Ok(AnalysisResult {
        title: format!("One-Sample t-Test — {col}"),
        decision: if reject {
            format!("p = {p_val:.4} < {alpha:.2} → Reject H₀ (μ = {mu0}). Sample mean ({m:.4}) differs significantly.")
        } else {
            format!("p = {p_val:.4} ≥ {alpha:.2} → Fail to reject H₀ (μ = {mu0}).")
        },
        apa: Some(apa),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "One-Sample Statistics".into(),
                headers: vec!["Variable", "N", "Mean", "SD", "SE Mean"].into_iter().map(String::from).collect(),
                rows: vec![vec![
                    serde_json::json!(col), serde_json::json!(n), serde_json::json!(round4(m)),
                    serde_json::json!(round4(sd)), serde_json::json!(round4(se)),
                ]],
            },
            StatTable {
                caption: format!("One-Sample Test (Test Value = {mu0})"),
                headers: vec![
                    "Variable".into(), "t".into(), "df".into(), "p-value".into(), "Mean Diff".into(),
                    format!("{pct}% CI Lower"), format!("{pct}% CI Upper"), "Cohen's d".into(),
                ],
                rows: vec![vec![
                    serde_json::json!(col), serde_json::json!(round4(t_stat)), serde_json::json!(n - 1),
                    serde_json::json!(round4(p_val)), serde_json::json!(round4(diff)),
                    serde_json::json!(ci.0.map(round4)), serde_json::json!(ci.1.map(round4)),
                    serde_json::json!(round4(d)),
                ]],
            },
            StatTable {
                caption: format!("Effect Sizes ({pct}% CI)"),
                headers: vec![
                    "Effect Size".into(), "Estimate".into(),
                    format!("{pct}% CI Lower"), format!("{pct}% CI Upper"),
                ],
                rows: vec![
                    vec![serde_json::json!("Cohen's d"), serde_json::json!(round4(d)), serde_json::json!(round4(d_lo)), serde_json::json!(round4(d_hi))],
                    vec![serde_json::json!("Hedges' g"), serde_json::json!(round4(g)), serde_json::json!(round4(g_lo)), serde_json::json!(round4(g_hi))],
                ],
            },
        ],
        charts: vec![ChartSpec {
            title: format!("{col} Distribution vs μ₀ = {mu0}"),
            chart_type: "histogram".into(),
            payload: serde_json::json!({ "values": xs, "ref_line": mu0, "mean": m }),
        }],
        r_code: format!("t.test(data[[\"{col}\"]], mu = {mu0}, conf.level = {:.2})", 1.0 - alpha),
        spss_syntax: format!("T-TEST\n  /TESTVAL={mu0}\n  /VARIABLES={col}\n  /CRITERIA=CI({:.2}).", 1.0 - alpha),
        save_columns: None,
        guards: crate::stats::guards::check_one_sample_t(&xs, col, alpha),
        sample_note: None,
    })
}

pub fn two_sample_t(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    g1: &str,
    g2: &str,
    alt: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    two_sample_t_with_opts(ds, val_col, grp_col, g1, g2, alt, alpha, false)
}

#[allow(clippy::too_many_arguments)]
pub fn two_sample_t_with_opts(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    g1: &str,
    g2: &str,
    alt: &str,
    alpha: f64,
    assume_equal_var: bool,
) -> Result<AnalysisResult, String> {
    let v_idx = ds.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
    let g_idx = ds.col_index(grp_col).ok_or_else(|| format!("Column not found: {grp_col}"))?;
    let g_meta = &ds.variables[g_idx];

    let mut s1 = Vec::new();
    let mut s2 = Vec::new();
    for r in 0..ds.n_rows {
        let g_raw = ds.columns[g_idx].raw_string(r);
        if g_raw.is_empty() || g_meta.is_missing_code(&g_raw) {
            continue;
        }
        let g_lbl = g_meta.format_label(&g_raw).unwrap_or(&g_raw);
        if let Some(val) = ds.valid_numeric_at(v_idx, r) {
            if g_raw == g1 || g_lbl == g1 {
                s1.push(val);
            } else if g_raw == g2 || g_lbl == g2 {
                s2.push(val);
            }
        }
    }
    if s1.len() < 2 || s2.len() < 2 {
        return Err("Both groups require at least 2 valid numeric observations.".into());
    }

    let n1 = s1.len() as f64;
    let n2 = s2.len() as f64;
    let m1 = mean(&s1);
    let m2 = mean(&s2);
    let v1 = sample_var(&s1);
    let v2 = sample_var(&s2);
    let sd1 = v1.sqrt();
    let sd2 = v2.sqrt();
    let se1 = sd1 / n1.sqrt();
    let se2 = sd2 / n2.sqrt();
    let diff = m1 - m2;

    let med1 = median(&s1);
    let med2 = median(&s2);
    let z1: Vec<f64> = s1.iter().map(|x| (x - med1).abs()).collect();
    let z2: Vec<f64> = s2.iter().map(|x| (x - med2).abs()).collect();
    let zm1 = mean(&z1);
    let zm2 = mean(&z2);
    let z_all = (z1.iter().sum::<f64>() + z2.iter().sum::<f64>()) / (n1 + n2);
    let lev_num = (n1 + n2 - 2.0) * (n1 * (zm1 - z_all).powi(2) + n2 * (zm2 - z_all).powi(2));
    let lev_den: f64 = z1.iter().map(|z| (z - zm1).powi(2)).sum::<f64>()
        + z2.iter().map(|z| (z - zm2).powi(2)).sum::<f64>();
    let lev_f = if lev_den > 0.0 { lev_num / lev_den } else { 0.0 };
    let f_dist = FisherSnedecor::new(1.0, n1 + n2 - 2.0).map_err(|e| e.to_string())?;
    let lev_p = 1.0 - f_dist.cdf(lev_f);
    let lev_equal = lev_p >= alpha;

    let df_eq = n1 + n2 - 2.0;
    let sp2 = ((n1 - 1.0) * v1 + (n2 - 1.0) * v2) / df_eq;
    let se_eq = (sp2 * (1.0 / n1 + 1.0 / n2)).sqrt();
    let se_w = (v1 / n1 + v2 / n2).sqrt();
    if se_eq <= 0.0 || se_w <= 0.0 || !se_eq.is_finite() || !se_w.is_finite() {
        return Err("Both groups have zero variance (constant values); Independent-Samples t-Test is undefined.".into());
    }
    let t_eq = diff / se_eq;
    let p_eq = t_p_value(t_eq, df_eq, alt)?;
    let ci_eq = t_ci(diff, se_eq, df_eq, alpha, alt)?;

    let t_w = diff / se_w;
    let df_w_den = (v1 / n1).powi(2) / (n1 - 1.0) + (v2 / n2).powi(2) / (n2 - 1.0);
    let df_w = if df_w_den > 0.0 {
        (v1 / n1 + v2 / n2).powi(2) / df_w_den
    } else {
        df_eq
    };
    let p_w = t_p_value(t_w, df_w, alt)?;
    let ci_w = t_ci(diff, se_w, df_w, alpha, alt)?;

    let d = if sp2 > 0.0 { diff / sp2.sqrt() } else { 0.0 };
    let j = hedges_j(df_eq);
    let g = d * j;
    let sqrt_neff = ((n1 * n2) / (n1 + n2)).sqrt();
    let (ncp_lo, ncp_hi) = noncentral_t_ci(t_eq, df_eq, alpha);
    let (d_lo, d_hi) = (ncp_lo / sqrt_neff, ncp_hi / sqrt_neff);
    let (g_lo, g_hi) = (d_lo * j, d_hi * j);
    let used_p = if assume_equal_var { p_eq } else { p_w };
    let used_t = if assume_equal_var { t_eq } else { t_w };
    let used_df = if assume_equal_var { df_eq } else { df_w };
    let reject = used_p < alpha;
    let name1 = g_meta.format_label(g1).unwrap_or(g1).to_string();
    let name2 = g_meta.format_label(g2).unwrap_or(g2).to_string();
    let pct = ((1.0 - alpha) * 100.0).round() as i32;

    let apa = format!(
        "An independent-samples {} t-test showed that {name1} (M = {m1:.2}, SD = {sd1:.2}) and {name2} (M = {m2:.2}, SD = {sd2:.2}) {} differ significantly in {val_col}, t({used_df:.1}) = {used_t:.2}, {}, d = {d:.2}.",
        if assume_equal_var { "Student's" } else { "Welch's" },
        if reject { "did" } else { "did not" },
        fmt_p_apa(used_p)
    );

    Ok(AnalysisResult {
        title: format!("Independent Samples t-Test — {val_col} by {grp_col}"),
        decision: format!(
            "{} (default: Welch; Levene p = {lev_p:.4}, {}). p = {used_p:.4} {} {alpha:.2} → {}.",
            if assume_equal_var { "Student t-test" } else { "Welch t-test" },
            if lev_equal { "equal variances not rejected" } else { "unequal variances detected" },
            if reject { "<" } else { "≥" },
            if reject { "Reject H₀ (significant difference)" } else { "Fail to reject H₀" }
        ),
        apa: Some(apa),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Group Statistics".into(),
                headers: vec!["Group", "N", "Mean", "SD", "SE Mean"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!(name1), serde_json::json!(s1.len()), serde_json::json!(round4(m1)), serde_json::json!(round4(sd1)), serde_json::json!(round4(se1))],
                    vec![serde_json::json!(name2), serde_json::json!(s2.len()), serde_json::json!(round4(m2)), serde_json::json!(round4(sd2)), serde_json::json!(round4(se2))],
                ],
            },
            StatTable {
                caption: "Independent Samples Test (Levene + Student & Welch)".into(),
                headers: vec![
                    "Variance Assumption".into(), "Levene F".into(), "Levene p".into(),
                    "t".into(), "df".into(), "p-value".into(), "Mean Diff".into(), "SE Diff".into(),
                    format!("{pct}% CI Lower"), format!("{pct}% CI Upper"), "Cohen's d".into(),
                ],
                rows: vec![
                    vec![
                        serde_json::json!("Equal variances assumed (Student)"),
                        serde_json::json!(round4(lev_f)), serde_json::json!(round4(lev_p)),
                        serde_json::json!(round4(t_eq)), serde_json::json!(round4(df_eq)),
                        serde_json::json!(round4(p_eq)), serde_json::json!(round4(diff)),
                        serde_json::json!(round4(se_eq)), serde_json::json!(ci_eq.0.map(round4)),
                        serde_json::json!(ci_eq.1.map(round4)), serde_json::json!(round4(d)),
                    ],
                    vec![
                        serde_json::json!("Equal variances not assumed (Welch)"),
                        serde_json::json!(""), serde_json::json!(""),
                        serde_json::json!(round4(t_w)), serde_json::json!(round4(df_w)),
                        serde_json::json!(round4(p_w)), serde_json::json!(round4(diff)),
                        serde_json::json!(round4(se_w)), serde_json::json!(ci_w.0.map(round4)),
                        serde_json::json!(ci_w.1.map(round4)), serde_json::json!(round4(d)),
                    ],
                ],
            },
            StatTable {
                caption: format!("Effect Sizes ({pct}% CI)"),
                headers: vec![
                    "Effect Size".into(), "Estimate".into(),
                    format!("{pct}% CI Lower"), format!("{pct}% CI Upper"),
                ],
                rows: vec![
                    vec![serde_json::json!("Cohen's d"), serde_json::json!(round4(d)), serde_json::json!(round4(d_lo)), serde_json::json!(round4(d_hi))],
                    vec![serde_json::json!("Hedges' g"), serde_json::json!(round4(g)), serde_json::json!(round4(g_lo)), serde_json::json!(round4(g_hi))],
                ],
            },
        ],
        charts: vec![ChartSpec {
            title: format!("{val_col} by {grp_col}"),
            chart_type: "boxplot".into(),
            payload: serde_json::json!({ "groups": [{ "name": name1, "values": s1 }, { "name": name2, "values": s2 }] }),
        }],
        r_code: format!(
            "sub <- subset(data, `{grp_col}` %in% c(\"{g1}\", \"{g2}\"))\nt.test(`{val_col}` ~ `{grp_col}`, data = sub, var.equal = FALSE)"
        ),
        spss_syntax: format!("T-TEST GROUPS={grp_col}('{g1}' '{g2}')\n  /VARIABLES={val_col}."),
        save_columns: None,
        guards: crate::stats::guards::check_two_sample_t(&s1, &name1, &s2, &name2, lev_p, val_col, grp_col, g1, g2, alpha),
        sample_note: None,
    })
}

pub fn paired_t(
    ds: &Dataset,
    col1: &str,
    col2: &str,
    alt: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let i1 = ds.col_index(col1).ok_or_else(|| format!("Column not found: {col1}"))?;
    let i2 = ds.col_index(col2).ok_or_else(|| format!("Column not found: {col2}"))?;
    let mut s1 = Vec::new();
    let mut s2 = Vec::new();
    for r in 0..ds.n_rows {
        if let (Some(v1), Some(v2)) = (ds.valid_numeric_at(i1, r), ds.valid_numeric_at(i2, r)) {
            s1.push(v1);
            s2.push(v2);
        }
    }
    if s1.len() < 2 {
        return Err("Paired-Samples t-Test requires at least 2 complete pairs.".into());
    }
    let n = s1.len();
    let diffs: Vec<f64> = s1.iter().zip(s2.iter()).map(|(a, b)| a - b).collect();
    let md = mean(&diffs);
    let sd_d = sample_var(&diffs).sqrt();
    let se_d = sd_d / (n as f64).sqrt();
    if se_d <= 0.0 || !se_d.is_finite() {
        return Err(format!(
            "All paired differences between '{col1}' and '{col2}' are identical (SD = 0, diff = {md:.4}); Paired-Samples t-Test is undefined."
        ));
    }
    let df = (n - 1) as f64;
    let t_stat = md / se_d;
    let p_val = t_p_value(t_stat, df, alt)?;
    let ci = t_ci(md, se_d, df, alpha, alt)?;
    let dz = if sd_d > 0.0 { md / sd_d } else { 0.0 };
    let j = hedges_j(df);
    let gz = dz * j;
    let sqrt_n = (n as f64).sqrt();
    let (ncp_lo, ncp_hi) = noncentral_t_ci(t_stat, df, alpha);
    let (dz_lo, dz_hi) = (ncp_lo / sqrt_n, ncp_hi / sqrt_n);
    let (gz_lo, gz_hi) = (dz_lo * j, dz_hi * j);
    let reject = p_val < alpha;
    let pct = ((1.0 - alpha) * 100.0).round() as i32;

    Ok(AnalysisResult {
        title: format!("Paired-Samples t-Test — {col1} vs {col2}"),
        decision: if reject {
            format!("t({}) = {t_stat:.4}, p = {p_val:.4} < {alpha:.2} → Reject H₀ (mean difference = {md:.4}).", n - 1)
        } else {
            format!("t({}) = {t_stat:.4}, p = {p_val:.4} ≥ {alpha:.2} → Fail to reject H₀.", n - 1)
        },
        apa: Some(format!(
            "A paired-samples t-test showed a {} difference between {col1} (M = {:.2}) and {col2} (M = {:.2}), t({}) = {t_stat:.2}, {}, dz = {dz:.2}.",
            if reject { "statistically significant" } else { "non-significant" },
            mean(&s1), mean(&s2), n - 1,
            fmt_p_apa(p_val)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Paired Samples Statistics".into(),
                headers: vec!["Measurement", "N", "Mean", "SD", "SE Mean"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!(col1), serde_json::json!(n), serde_json::json!(round4(mean(&s1))), serde_json::json!(round4(sample_var(&s1).sqrt())), serde_json::json!(round4(sample_var(&s1).sqrt() / (n as f64).sqrt()))],
                    vec![serde_json::json!(col2), serde_json::json!(n), serde_json::json!(round4(mean(&s2))), serde_json::json!(round4(sample_var(&s2).sqrt())), serde_json::json!(round4(sample_var(&s2).sqrt() / (n as f64).sqrt()))],
                ],
            },
            StatTable {
                caption: "Paired Differences Test".into(),
                headers: vec!["Pair".into(), "Mean Diff".into(), "SD Diff".into(), "SE Diff".into(), format!("{pct}% CI"), "t".into(), "df".into(), "p-value".into(), "Cohen's dz".into()],
                rows: vec![vec![
                    serde_json::json!(format!("{col1} − {col2}")), serde_json::json!(round4(md)),
                    serde_json::json!(round4(sd_d)), serde_json::json!(round4(se_d)),
                    serde_json::json!(fmt_ci(ci)), serde_json::json!(round4(t_stat)),
                    serde_json::json!(n - 1), serde_json::json!(round4(p_val)), serde_json::json!(round4(dz)),
                ]],
            },
            StatTable {
                caption: format!("Effect Sizes ({pct}% CI)"),
                headers: vec![
                    "Effect Size".into(), "Estimate".into(),
                    format!("{pct}% CI Lower"), format!("{pct}% CI Upper"),
                ],
                rows: vec![
                    vec![serde_json::json!("Cohen's dz"), serde_json::json!(round4(dz)), serde_json::json!(round4(dz_lo)), serde_json::json!(round4(dz_hi))],
                    vec![serde_json::json!("Hedges' gz"), serde_json::json!(round4(gz)), serde_json::json!(round4(gz_lo)), serde_json::json!(round4(gz_hi))],
                ],
            },
        ],
        charts: vec![ChartSpec {
            title: format!("Paired Differences ({col1} − {col2})"),
            chart_type: "histogram".into(),
            payload: serde_json::json!({ "values": diffs, "ref_line": 0.0, "mean": md }),
        }],
        r_code: format!("t.test(data[[\"{col1}\"]], data[[\"{col2}\"]], paired = TRUE, conf.level = {:.2})", 1.0 - alpha),
        spss_syntax: format!("T-TEST PAIRS={col1} WITH {col2} (PAIRED)\n  /CRITERIA=CI({:.2}).", 1.0 - alpha),
        save_columns: None,
        guards: crate::stats::guards::check_paired_t(&diffs, col1, col2, alpha),
        sample_note: None,
    })
}

#[derive(Debug, Clone)]
pub struct OneWayAnovaCore {
    pub ss_between: f64,
    pub ss_within: f64,
    pub ss_total: f64,
    pub df_between: usize,
    pub df_within: usize,
    pub ms_between: f64,
    pub ms_within: f64,
    pub f_stat: f64,
    pub r_squared: f64,
    pub residual_sd: f64,
}

/// High-precision One-Way ANOVA core using compensated within-group and between-group
/// sums of squares (resilient to stiffness / many constant leading digits such as NIST AtmWtAg).
pub fn one_way_anova_core(groups: &[Vec<f64>]) -> Result<OneWayAnovaCore, String> {
    if groups.len() < 2 || groups.iter().any(|g| g.len() < 2) {
        return Err("One-Way ANOVA requires at least 2 groups with ≥ 2 observations each.".into());
    }
    let k = groups.len();
    let n_total: usize = groups.iter().map(|g| g.len()).sum();
    let all_vals: Vec<f64> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let grand = mean(&all_vals);

    let ss_between: f64 = groups
        .iter()
        .map(|g| {
            let gm = mean(g);
            let d = gm - grand;
            g.len() as f64 * d * d
        })
        .sum();
    let ss_within: f64 = groups
        .iter()
        .map(|g| sample_var(g) * (g.len() as f64 - 1.0))
        .sum();
    if ss_within <= 0.0 || !ss_within.is_finite() {
        return Err("Within-group variance is zero across all groups (constant values); One-Way ANOVA is undefined.".into());
    }
    let ss_total = ss_between + ss_within;
    let df_between = k - 1;
    let df_within = n_total - k;
    let ms_between = ss_between / df_between as f64;
    let ms_within = ss_within / df_within as f64;
    let f_stat = ms_between / ms_within;
    let r_squared = if ss_total > 0.0 { ss_between / ss_total } else { 0.0 };
    let residual_sd = ms_within.sqrt();
    Ok(OneWayAnovaCore {
        ss_between,
        ss_within,
        ss_total,
        df_between,
        df_within,
        ms_between,
        ms_within,
        f_stat,
        r_squared,
        residual_sd,
    })
}

fn levene_anova(groups: &[Vec<f64>], use_median: bool) -> Result<(f64, f64), String> {
    let k = groups.len();
    let n_total: usize = groups.iter().map(|g| g.len()).sum();
    let df_b = (k - 1) as f64;
    let df_w = (n_total - k) as f64;
    let z_groups: Vec<Vec<f64>> = groups
        .iter()
        .map(|g| {
            let center = if use_median { median(g) } else { mean(g) };
            g.iter().map(|x| (x - center).abs()).collect()
        })
        .collect();
    let z_all: Vec<f64> = z_groups.iter().flat_map(|v| v.iter().copied()).collect();
    let z_grand = mean(&z_all);
    let lev_ss_b: f64 = z_groups
        .iter()
        .map(|z| z.len() as f64 * (mean(z) - z_grand).powi(2))
        .sum();
    let lev_ss_w: f64 = z_groups
        .iter()
        .map(|z| {
            let zm = mean(z);
            z.iter().map(|v| (v - zm).powi(2)).sum::<f64>()
        })
        .sum();
    let lev_f = if lev_ss_w > 0.0 {
        (lev_ss_b / df_b) / (lev_ss_w / df_w)
    } else {
        0.0
    };
    let f_dist = FisherSnedecor::new(df_b, df_w).map_err(|e| e.to_string())?;
    let lev_p = 1.0 - f_dist.cdf(lev_f);
    Ok((lev_f, lev_p))
}

pub fn one_way_anova(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    alpha: f64,
    show_tukey: bool,
    show_bonferroni: bool,
    show_games_howell: bool,
) -> Result<AnalysisResult, String> {
    one_way_anova_with_opts(
        ds,
        val_col,
        grp_col,
        alpha,
        show_tukey,
        show_bonferroni,
        show_games_howell,
        false,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn one_way_anova_with_opts(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    alpha: f64,
    show_tukey: bool,
    show_bonferroni: bool,
    show_games_howell: bool,
    show_holm: bool,
    show_fdr: bool,
) -> Result<AnalysisResult, String> {
    let v_idx = ds.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
    let g_idx = ds.col_index(grp_col).ok_or_else(|| format!("Column not found: {grp_col}"))?;

    let mut map: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let g_meta = &ds.variables[g_idx];
    for r in 0..ds.n_rows {
        let gr = ds.columns[g_idx].raw_string(r);
        if gr.is_empty() || g_meta.is_missing_code(&gr) {
            continue;
        }
        if let Some(v) = ds.valid_numeric_at(v_idx, r) {
            let gl = g_meta.format_label(&gr).unwrap_or(&gr).to_string();
            map.entry(gl).or_default().push(v);
        }
    }
    let groups: Vec<(String, Vec<f64>)> = map.into_iter().filter(|(_, v)| v.len() >= 2).collect();
    if groups.len() < 2 {
        return Err("One-Way ANOVA requires at least 2 groups with ≥ 2 observations each.".into());
    }

    let k = groups.len();
    let raw_groups: Vec<Vec<f64>> = groups.iter().map(|(_, g)| g.clone()).collect();
    let core = one_way_anova_core(&raw_groups)?;
    let n_total = core.df_between + core.df_within + 1;
    let ss_b = core.ss_between;
    let ss_w = core.ss_within;
    let ss_t = core.ss_total;
    let df_b = core.df_between as f64;
    let df_w = core.df_within as f64;
    let ms_b = core.ms_between;
    let ms_w = core.ms_within;
    let f_stat = core.f_stat;
    let f_dist = FisherSnedecor::new(df_b, df_w).map_err(|e| e.to_string())?;
    let p_val = 1.0 - f_dist.cdf(f_stat);
    let eta_sq = core.r_squared;
    let omega_sq = ((ss_b - df_b * ms_w) / (ss_t + ms_w)).max(0.0);
    let (lam_lo, lam_hi) = noncentral_f_ci(f_stat, df_b, df_w, alpha);
    let eta_lo = lam_lo / (lam_lo + n_total as f64);
    let eta_hi = lam_hi / (lam_hi + n_total as f64);
    let pct = ((1.0 - alpha) * 100.0).round() as i32;

    let (lev_mean_f, lev_mean_p) = levene_anova(&raw_groups, false)?;
    let (lev_f, lev_p) = levene_anova(&raw_groups, true)?;

    // Welch ANOVA
    let ws: Vec<f64> = groups.iter().map(|(_, g)| g.len() as f64 / sample_var(g).max(1e-12)).collect();
    let w_sum: f64 = ws.iter().sum();
    let x_w: f64 = groups.iter().zip(ws.iter()).map(|((_, g), w)| w * mean(g)).sum::<f64>() / w_sum;
    let f_w_num: f64 = groups.iter().zip(ws.iter()).map(|((_, g), w)| w * (mean(g) - x_w).powi(2)).sum::<f64>() / df_b;
    let lam: f64 = groups.iter().zip(ws.iter()).map(|((_, g), w)| (1.0 - w / w_sum).powi(2) / (g.len() as f64 - 1.0)).sum();
    let kf = k as f64;
    let f_welch = f_w_num / (1.0 + (2.0 * (kf - 2.0) / (kf * kf - 1.0)) * lam);
    let df2_w = if lam > 0.0 { (kf * kf - 1.0) / (3.0 * lam) } else { df_w };
    let p_welch = 1.0 - FisherSnedecor::new(df_b, df2_w).map_err(|e| e.to_string())?.cdf(f_welch);

    let mut tables = vec![
        StatTable {
            caption: "Group Descriptives".into(),
            headers: vec!["Group", "N", "Mean", "SD", "SE Mean"].into_iter().map(String::from).collect(),
            rows: groups.iter().map(|(name, g)| {
                let sd = sample_var(g).sqrt();
                vec![serde_json::json!(name), serde_json::json!(g.len()), serde_json::json!(round4(mean(g))), serde_json::json!(round4(sd)), serde_json::json!(round4(sd / (g.len() as f64).sqrt()))]
            }).collect(),
        },
        StatTable {
            caption: format!("ANOVA (Levene p = {lev_p:.4}, η² = {eta_sq:.4})"),
            headers: vec!["Source", "SS", "df", "MS", "F", "p-value"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!("Between Groups"), serde_json::json!(round4(ss_b)), serde_json::json!(k - 1), serde_json::json!(round4(ms_b)), serde_json::json!(round4(f_stat)), serde_json::json!(round4(p_val))],
                vec![serde_json::json!("Within Groups"), serde_json::json!(round4(ss_w)), serde_json::json!(n_total - k), serde_json::json!(round4(ms_w)), serde_json::json!(""), serde_json::json!("")],
                vec![serde_json::json!("Total"), serde_json::json!(round4(ss_t)), serde_json::json!(n_total - 1), serde_json::json!(""), serde_json::json!(""), serde_json::json!("")],
            ],
        },
        StatTable {
            caption: "Robust Test of Equality of Means (Welch ANOVA)".into(),
            headers: vec!["Test", "F", "df1", "df2", "p-value"].into_iter().map(String::from).collect(),
            rows: vec![vec![serde_json::json!("Welch ANOVA"), serde_json::json!(round4(f_welch)), serde_json::json!(k - 1), serde_json::json!((df2_w * 100.0).round() / 100.0), serde_json::json!(round4(p_welch))]],
        },
    ];

    let m_pairs = (k * (k - 1)) as f64 / 2.0;
    if show_tukey {
        let mut t_rows = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                let se_q = (0.5 * ms_w * (1.0 / g1.len() as f64 + 1.0 / g2.len() as f64)).sqrt();
                let q_stat = diff.abs() / se_q;
                let p_adj = studentized_range_sf(q_stat, k, df_w);
                t_rows.push(vec![
                    serde_json::json!(n1), serde_json::json!(n2), serde_json::json!(round4(diff)),
                    serde_json::json!(round4(p_adj)), serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                ]);
            }
        }
        tables.push(StatTable {
            caption: "Tukey HSD Post-Hoc".into(),
            headers: vec!["Group 1", "Group 2", "Mean Diff", "p-adj", "Significant?"].into_iter().map(String::from).collect(),
            rows: t_rows,
        });
    }

    if show_bonferroni {
        let t_dist = StudentsT::new(0.0, 1.0, df_w).map_err(|e| e.to_string())?;
        let mut b_rows = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                let se = (ms_w * (1.0 / g1.len() as f64 + 1.0 / g2.len() as f64)).sqrt();
                let p_adj = (2.0 * (1.0 - t_dist.cdf((diff / se).abs())) * m_pairs).min(1.0);
                b_rows.push(vec![
                    serde_json::json!(n1), serde_json::json!(n2), serde_json::json!(round4(diff)),
                    serde_json::json!(round4(se)), serde_json::json!(round4(p_adj)),
                    serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                ]);
            }
        }
        tables.push(StatTable {
            caption: "Bonferroni Post-Hoc".into(),
            headers: vec!["Group 1", "Group 2", "Mean Diff", "SE", "p-adj", "Significant?"].into_iter().map(String::from).collect(),
            rows: b_rows,
        });
    }

    if show_games_howell {
        let mut gh_rows = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                let v1 = sample_var(g1);
                let v2 = sample_var(g2);
                let nn1 = g1.len() as f64;
                let nn2 = g2.len() as f64;
                let se = (v1 / nn1 + v2 / nn2).sqrt();
                let q_stat = diff.abs() / (0.5 * (v1 / nn1 + v2 / nn2)).sqrt();
                let df_ij = ((v1 / nn1 + v2 / nn2).powi(2)
                    / ((v1 / nn1).powi(2) / (nn1 - 1.0) + (v2 / nn2).powi(2) / (nn2 - 1.0)))
                    .max(1.0);
                let p_adj = studentized_range_sf(q_stat, k, df_ij);
                gh_rows.push(vec![
                    serde_json::json!(n1), serde_json::json!(n2), serde_json::json!(round4(diff)),
                    serde_json::json!(round4(se)), serde_json::json!((df_ij * 10.0).round() / 10.0),
                    serde_json::json!(round4(p_adj)), serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                ]);
            }
        }
        tables.push(StatTable {
            caption: "Games-Howell Post-Hoc (Unequal Variances)".into(),
            headers: vec!["Group 1", "Group 2", "Mean Diff", "SE", "df", "p-adj", "Significant?"].into_iter().map(String::from).collect(),
            rows: gh_rows,
        });
    }

    if show_holm || show_fdr {
        let t_dist = StudentsT::new(0.0, 1.0, df_w).map_err(|e| e.to_string())?;
        let mut pair_meta: Vec<(&str, &str, f64, f64, f64)> = Vec::new();
        let mut raw_ps = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                let se = (ms_w * (1.0 / g1.len() as f64 + 1.0 / g2.len() as f64)).sqrt();
                let p_raw = (2.0 * (1.0 - t_dist.cdf((diff / se).abs()))).clamp(0.0, 1.0);
                pair_meta.push((n1.as_str(), n2.as_str(), diff, se, p_raw));
                raw_ps.push(p_raw);
            }
        }
        if show_holm {
            let holm_ps = crate::stats::adjust_p_values(&raw_ps, "holm");
            let rows = pair_meta
                .iter()
                .zip(holm_ps.iter())
                .map(|(&(n1, n2, diff, se, p_raw), &p_adj)| {
                    vec![
                        serde_json::json!(n1),
                        serde_json::json!(n2),
                        serde_json::json!(round4(diff)),
                        serde_json::json!(round4(se)),
                        serde_json::json!(round4(p_raw)),
                        serde_json::json!(round4(p_adj)),
                        serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                    ]
                })
                .collect();
            tables.push(StatTable {
                caption: "Holm–Bonferroni Post-Hoc (Step-Down)".into(),
                headers: vec!["Group 1", "Group 2", "Mean Diff", "SE", "Raw p", "p-adj (Holm)", "Significant?"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                rows,
            });
        }
        if show_fdr {
            let fdr_ps = crate::stats::adjust_p_values(&raw_ps, "fdr");
            let rows = pair_meta
                .iter()
                .zip(fdr_ps.iter())
                .map(|(&(n1, n2, diff, se, p_raw), &p_adj)| {
                    vec![
                        serde_json::json!(n1),
                        serde_json::json!(n2),
                        serde_json::json!(round4(diff)),
                        serde_json::json!(round4(se)),
                        serde_json::json!(round4(p_raw)),
                        serde_json::json!(round4(p_adj)),
                        serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                    ]
                })
                .collect();
            tables.push(StatTable {
                caption: "Benjamini–Hochberg (FDR) Post-Hoc".into(),
                headers: vec!["Group 1", "Group 2", "Mean Diff", "SE", "Raw p", "p-adj (FDR)", "Significant?"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                rows,
            });
        }
    }

    tables.push(StatTable {
        caption: "Test of Homogeneity of Variances (Levene)".into(),
        headers: vec!["Method", "Levene F", "df1", "df2", "p-value"].into_iter().map(String::from).collect(),
        rows: vec![
            vec![
                serde_json::json!("Based on Mean (Classic SPSS)"),
                serde_json::json!(round4(lev_mean_f)),
                serde_json::json!(k - 1),
                serde_json::json!(n_total - k),
                serde_json::json!(round4(lev_mean_p)),
            ],
            vec![
                serde_json::json!("Based on Median (Brown–Forsythe)"),
                serde_json::json!(round4(lev_f)),
                serde_json::json!(k - 1),
                serde_json::json!(n_total - k),
                serde_json::json!(round4(lev_p)),
            ],
        ],
    });
    tables.push(StatTable {
        caption: format!("ANOVA Effect Sizes ({pct}% CI)"),
        headers: vec![
            "Effect Size".into(),
            "Estimate".into(),
            format!("{pct}% CI Lower"),
            format!("{pct}% CI Upper"),
        ],
        rows: vec![
            vec![
                serde_json::json!("Eta-squared (η²)"),
                serde_json::json!(round4(eta_sq)),
                serde_json::json!(round4(eta_lo)),
                serde_json::json!(round4(eta_hi)),
            ],
            vec![
                serde_json::json!("Omega-squared (ω²)"),
                serde_json::json!(round4(omega_sq)),
                serde_json::json!(round4(eta_lo)),
                serde_json::json!(round4(eta_hi)),
            ],
        ],
    });

    let reject = p_val < alpha;
    Ok(AnalysisResult {
        title: format!("One-Way ANOVA — {val_col} by {grp_col}"),
        decision: format!(
            "F({}, {}) = {f_stat:.4}, p = {p_val:.4} {} {alpha:.2} → {} (η² = {eta_sq:.4}).",
            k - 1, n_total - k, if reject { "<" } else { "≥" },
            if reject { "Reject H₀; significant mean difference across groups" } else { "Fail to reject H₀" }
        ),
        apa: Some(format!(
            "A one-way ANOVA revealed a {} effect of {grp_col} on {val_col}, F({}, {}) = {f_stat:.2}, {}, η² = {eta_sq:.3}.",
            if reject { "statistically significant" } else { "non-significant" },
            k - 1, n_total - k,
            fmt_p_apa(p_val)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts: vec![ChartSpec {
            title: format!("{val_col} by {grp_col}"),
            chart_type: "boxplot".into(),
            payload: serde_json::json!({
                "groups": groups.iter().map(|(n, g)| serde_json::json!({ "name": n, "values": g })).collect::<Vec<_>>()
            }),
        }],
        r_code: format!("model <- aov(`{val_col}` ~ as.factor(`{grp_col}`), data = data)\nsummary(model)\nTukeyHSD(model)"),
        spss_syntax: format!("ONEWAY {val_col} BY {grp_col}\n  /STATISTICS DESCRIPTIVES HOMOGENEITY WELCH\n  /POSTHOC=TUKEY GH ALPHA({alpha})."),
        save_columns: None,
        guards: crate::stats::guards::check_one_way_anova(&groups, lev_p, val_col, grp_col, alpha),
        sample_note: None,
    })
}

pub fn summarized_test(
    test_type: &str,
    p: &serde_json::Value,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let alt = p.get("alternative").and_then(|v| v.as_str()).unwrap_or("two-sided");
    let pct = ((1.0 - alpha) * 100.0).round() as i32;
    let getf = |k: &str| -> Result<f64, String> {
        p.get(k).and_then(|v| v.as_f64()).ok_or_else(|| format!("Missing parameter: {k}"))
    };
    let getu = |k: &str| -> Result<usize, String> {
        p.get(k).and_then(|v| v.as_u64()).map(|u| u as usize).ok_or_else(|| format!("Missing integer: {k}"))
    };

    match test_type {
        "one_sample_z" => {
            let n = getu("n")?;
            let m = getf("mean")?;
            let sigma = getf("sigma")?;
            let mu0 = getf("mu0")?;
            if n < 1 || sigma <= 0.0 { return Err("Requires N >= 1 and σ > 0.".into()); }
            let se = sigma / (n as f64).sqrt();
            let z = (m - mu0) / se;
            let pv = norm_p_value(z, alt);
            let zc = Normal::standard().inverse_cdf(1.0 - alpha / 2.0);
            let reject = pv < alpha;
            Ok(AnalysisResult {
                title: "Summarized 1-Sample Z-Test".into(),
                decision: format!("z = {z:.4}, p = {pv:.4} → {}.", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("z = {z:.2}, {}, {pct}% CI [{:.2}, {:.2}].", fmt_p_apa(pv), m - zc * se, m + zc * se)),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "1-Sample Z-Test".into(),
                    headers: vec!["N".into(), "Mean".into(), "Known σ".into(), "SE".into(), "z".into(), "p-value".into(), format!("{pct}% CI")],
                    rows: vec![vec![serde_json::json!(n), serde_json::json!(m), serde_json::json!(sigma), serde_json::json!(round4(se)), serde_json::json!(round4(z)), serde_json::json!(round4(pv)), serde_json::json!(format!("[{:.4}, {:.4}]", m - zc * se, m + zc * se))]],
                }],
                charts: vec![], r_code: "# 1-Sample Z-test".into(), spss_syntax: String::new(), save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "one_sample_t" => {
            let n = getu("n")?;
            let m = getf("mean")?;
            let sd = getf("sd")?;
            let mu0 = getf("mu0")?;
            if n < 2 || sd <= 0.0 { return Err("Requires N >= 2 and SD > 0.".into()); }
            let se = sd / (n as f64).sqrt();
            let df = (n - 1) as f64;
            let t = (m - mu0) / se;
            let pv = t_p_value(t, df, alt)?;
            let ci = t_ci(m - mu0, se, df, alpha, alt)?;
            let d = (m - mu0) / sd;
            let reject = pv < alpha;
            Ok(AnalysisResult {
                title: "Summarized 1-Sample t-Test".into(),
                decision: format!("t({}) = {t:.4}, p = {pv:.4} → {}.", n - 1, if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("t({}) = {t:.2}, {}, d = {d:.2}, {pct}% Diff CI {}.", n - 1, fmt_p_apa(pv), fmt_ci(ci))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "Summarized 1-Sample t-Test".into(),
                    headers: vec!["N".into(), "Mean".into(), "SD".into(), "SE".into(), "t".into(), "df".into(), "p-value".into(), format!("{pct}% Diff CI"), "Cohen's d".into()],
                    rows: vec![vec![serde_json::json!(n), serde_json::json!(m), serde_json::json!(sd), serde_json::json!(round4(se)), serde_json::json!(round4(t)), serde_json::json!(n - 1), serde_json::json!(round4(pv)), serde_json::json!(fmt_ci(ci)), serde_json::json!(round4(d))]],
                }],
                charts: vec![], r_code: "# Summarized 1-Sample t-test".into(), spss_syntax: String::new(), save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "two_sample_t" => {
            let (n1, m1, s1) = (getu("n1")? as f64, getf("mean1")?, getf("sd1")?);
            let (n2, m2, s2) = (getu("n2")? as f64, getf("mean2")?, getf("sd2")?);
            if n1 < 2.0 || n2 < 2.0 || s1 <= 0.0 || s2 <= 0.0 { return Err("Both groups require N >= 2 and SD > 0.".into()); }
            let diff = m1 - m2;
            let (v1, v2) = (s1 * s1, s2 * s2);
            let df_eq = n1 + n2 - 2.0;
            let sp2 = ((n1 - 1.0) * v1 + (n2 - 1.0) * v2) / df_eq;
            let se_eq = (sp2 * (1.0 / n1 + 1.0 / n2)).sqrt();
            let t_eq = diff / se_eq;
            let p_eq = t_p_value(t_eq, df_eq, alt)?;
            let se_w = (v1 / n1 + v2 / n2).sqrt();
            let df_w = (v1 / n1 + v2 / n2).powi(2) / ((v1 / n1).powi(2) / (n1 - 1.0) + (v2 / n2).powi(2) / (n2 - 1.0));
            let t_w = diff / se_w;
            let p_w = t_p_value(t_w, df_w, alt)?;
            let d = diff / sp2.sqrt();
            let reject = p_w < alpha;
            Ok(AnalysisResult {
                title: "Summarized 2-Sample t-Test".into(),
                decision: format!("Welch t({df_w:.1}) = {t_w:.4}, p = {p_w:.4} → {}.", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("Welch t({df_w:.1}) = {t_w:.2}, {}, d = {d:.2}.", fmt_p_apa(p_w))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "Summarized 2-Sample t-Test (Student & Welch)".into(),
                    headers: vec!["Method", "Mean Diff", "SE", "t", "df", "p-value", "Cohen's d"].into_iter().map(String::from).collect(),
                    rows: vec![
                        vec![serde_json::json!("Equal variances (Student)"), serde_json::json!(round4(diff)), serde_json::json!(round4(se_eq)), serde_json::json!(round4(t_eq)), serde_json::json!(round4(df_eq)), serde_json::json!(round4(p_eq)), serde_json::json!(round4(d))],
                        vec![serde_json::json!("Unequal variances (Welch)"), serde_json::json!(round4(diff)), serde_json::json!(round4(se_w)), serde_json::json!(round4(t_w)), serde_json::json!((df_w * 100.0).round() / 100.0), serde_json::json!(round4(p_w)), serde_json::json!(round4(d))],
                    ],
                }],
                charts: vec![], r_code: "# Summarized 2-Sample t-test".into(), spss_syntax: String::new(), save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "one_proportion" => {
            let x = getu("x")?;
            let n = getu("n")?;
            let p0 = getf("p0")?;
            if n < 1 || x > n || !(0.0 < p0 && p0 < 1.0) { return Err("Invalid X, N, or p₀.".into()); }
            let ph = x as f64 / n as f64;
            let z = (ph - p0) / (p0 * (1.0 - p0) / n as f64).sqrt();
            let bin = Binomial::new(p0, n as u64).map_err(|e| e.to_string())?;
            let exact_p = match alt {
                "greater" => if x == 0 { 1.0 } else { 1.0 - bin.cdf((x - 1) as u64) },
                "less" => bin.cdf(x as u64),
                _ => {
                    let px = bin.pmf(x as u64);
                    (0..=n).map(|k| bin.pmf(k as u64)).filter(|&pk| pk <= px + 1e-12).sum::<f64>().min(1.0)
                }
            };
            let zc = Normal::standard().inverse_cdf(1.0 - alpha / 2.0);
            let denom = 1.0 + zc * zc / n as f64;
            let center = (ph + zc * zc / (2.0 * n as f64)) / denom;
            let half = zc * ((ph * (1.0 - ph) / n as f64 + zc * zc / (4.0 * (n as f64).powi(2))).sqrt()) / denom;
            let reject = exact_p < alpha;
            Ok(AnalysisResult {
                title: "Summarized 1-Proportion Test".into(),
                decision: format!("p̂ = {ph:.4} ({x}/{n}), Exact p = {exact_p:.4} → {}.", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("p̂ = {ph:.3} ({x}/{n}), exact binomial {}, {pct}% Wilson CI [{:.3}, {:.3}].", fmt_p_apa(exact_p), center - half, center + half)),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "1-Proportion Exact Test".into(),
                    headers: vec!["X".into(), "N".into(), "p̂".into(), format!("{pct}% Wilson CI"), "z".into(), "Exact p-value".into()],
                    rows: vec![vec![serde_json::json!(x), serde_json::json!(n), serde_json::json!(round4(ph)), serde_json::json!(format!("[{:.4}, {:.4}]", center - half, center + half)), serde_json::json!(round4(z)), serde_json::json!(round4(exact_p))]],
                }],
                charts: vec![], r_code: format!("binom.test({x}, {n}, p = {p0})"), spss_syntax: String::new(), save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "two_proportions" => {
            let (x1, n1, x2, n2) = (getu("x1")?, getu("n1")?, getu("x2")?, getu("n2")?);
            if n1 < 1 || n2 < 1 || x1 > n1 || x2 > n2 { return Err("Invalid X/N counts.".into()); }
            let (p1, p2) = (x1 as f64 / n1 as f64, x2 as f64 / n2 as f64);
            let diff = p1 - p2;
            let pp = (x1 + x2) as f64 / (n1 + n2) as f64;
            let se = (pp * (1.0 - pp) * (1.0 / n1 as f64 + 1.0 / n2 as f64)).max(1e-12).sqrt();
            let z = diff / se;
            let pv = norm_p_value(z, alt);
            let reject = pv < alpha;
            Ok(AnalysisResult {
                title: "Summarized 2-Proportions Test".into(),
                decision: format!("p₁ − p₂ = {diff:.4}, z = {z:.4}, p = {pv:.4} → {}.", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("Two-proportion z-test: z = {z:.2}, {}, Δp = {diff:.3}.", fmt_p_apa(pv))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "2-Proportions Pooled z-Test".into(),
                    headers: vec!["p₁", "p₂", "Diff (p₁−p₂)", "z", "p-value"].into_iter().map(String::from).collect(),
                    rows: vec![vec![serde_json::json!(round4(p1)), serde_json::json!(round4(p2)), serde_json::json!(round4(diff)), serde_json::json!(round4(z)), serde_json::json!(round4(pv))]],
                }],
                charts: vec![], r_code: format!("prop.test(c({x1}, {x2}), c({n1}, {n2}), correct = FALSE)"), spss_syntax: String::new(), save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        "one_variance" => {
            let n = getu("n")?;
            let sd = getf("sd")?;
            let s0 = getf("sigma0")?;
            if n < 2 || sd <= 0.0 || s0 <= 0.0 { return Err("Requires N >= 2, s > 0, σ₀ > 0.".into()); }
            let df = (n - 1) as f64;
            let chi2 = df * sd * sd / (s0 * s0);
            let dist = ChiSquared::new(df).map_err(|e| e.to_string())?;
            let pv = match alt {
                "greater" => 1.0 - dist.cdf(chi2),
                "less" => dist.cdf(chi2),
                _ => 2.0 * dist.cdf(chi2).min(1.0 - dist.cdf(chi2)),
            };
            let reject = pv < alpha;
            Ok(AnalysisResult {
                title: "Summarized 1-Variance Test".into(),
                decision: format!("χ²({}) = {chi2:.4}, p = {pv:.4} → {}.", n - 1, if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("χ²({}) = {chi2:.2}, {}.", n - 1, fmt_p_apa(pv))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "1-Variance Chi-Square Test".into(),
                    headers: vec!["N", "SD (s)", "Variance", "χ²", "df", "p-value"].into_iter().map(String::from).collect(),
                    rows: vec![vec![serde_json::json!(n), serde_json::json!(sd), serde_json::json!(round4(sd * sd)), serde_json::json!(round4(chi2)), serde_json::json!(n - 1), serde_json::json!(round4(pv))]],
                }],
                charts: vec![], r_code: "# 1-Variance Chi-Square Test".into(), spss_syntax: String::new(), save_columns: None,
                guards: Vec::new(), sample_note: None })
        }
        other => Err(format!("Unsupported summarized test type: {other}")),
    }
}

pub fn one_proportion_col(
    ds: &Dataset,
    col: &str,
    success_val: &str,
    p0: f64,
    alt: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
    let meta = &ds.variables[ci];
    let mut x = 0usize;
    let mut n = 0usize;
    for r in 0..ds.n_rows {
        let raw = ds.columns[ci].raw_string(r);
        if raw.is_empty() || meta.is_missing_code(&raw) {
            continue;
        }
        let lbl = meta.format_label(&raw).unwrap_or(&raw);
        n += 1;
        if raw == success_val || lbl.eq_ignore_ascii_case(success_val) {
            x += 1;
        }
    }
    if n < 1 {
        return Err("No valid observations found.".into());
    }
    let lbl = meta.format_label(success_val).unwrap_or(success_val);
    let mut res = summarized_test(
        "one_proportion",
        &serde_json::json!({ "x": x, "n": n, "p0": p0, "alternative": alt }),
        alpha,
    )?;
    res.title = format!("1-Proportion Test — {col} (= {lbl})");
    res.spss_syntax = format!("NPAR TESTS /BINOMIAL ({p0})={col}.");
    Ok(res)
}

#[allow(clippy::too_many_arguments)]
pub fn two_proportions_col(
    ds: &Dataset,
    col: &str,
    success_val: &str,
    grp_col: &str,
    g1: &str,
    g2: &str,
    alt: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let ci = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
    let gi = ds.col_index(grp_col).ok_or_else(|| format!("Column not found: {grp_col}"))?;
    let cmeta = &ds.variables[ci];
    let gmeta = &ds.variables[gi];
    let (mut x1, mut n1, mut x2, mut n2) = (0usize, 0usize, 0usize, 0usize);
    for r in 0..ds.n_rows {
        let raw = ds.columns[ci].raw_string(r);
        let gr = ds.columns[gi].raw_string(r);
        if raw.is_empty() || gr.is_empty() || cmeta.is_missing_code(&raw) || gmeta.is_missing_code(&gr) {
            continue;
        }
        let lbl = cmeta.format_label(&raw).unwrap_or(&raw);
        let is_succ = raw == success_val || lbl.eq_ignore_ascii_case(success_val);
        if gr == g1 {
            n1 += 1;
            if is_succ { x1 += 1; }
        } else if gr == g2 {
            n2 += 1;
            if is_succ { x2 += 1; }
        }
    }
    if n1 < 1 || n2 < 1 {
        return Err("Both groups require at least 1 valid observation.".into());
    }
    let l1 = gmeta.format_label(g1).unwrap_or(g1);
    let l2 = gmeta.format_label(g2).unwrap_or(g2);
    let slbl = cmeta.format_label(success_val).unwrap_or(success_val);
    let mut res = summarized_test(
        "two_proportions",
        &serde_json::json!({ "x1": x1, "n1": n1, "x2": x2, "n2": n2, "alternative": alt }),
        alpha,
    )?;
    res.title = format!("2-Proportions Test — {col} (= {slbl}) by {grp_col}");
    res.tables.insert(
        0,
        StatTable {
            caption: "Group Proportions".into(),
            headers: vec!["Group", "Success (X)", "Total (N)", "Proportion (p̂)"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!(l1), serde_json::json!(x1), serde_json::json!(n1), serde_json::json!(round4(x1 as f64 / n1 as f64))],
                vec![serde_json::json!(l2), serde_json::json!(x2), serde_json::json!(n2), serde_json::json!(round4(x2 as f64 / n2 as f64))],
            ],
        },
    );
    Ok(res)
}

pub fn one_variance_col(
    ds: &Dataset,
    col: &str,
    sigma0: f64,
    alt: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let vals = ds.numeric_values(col)?;
    if vals.len() < 2 {
        return Err("1-Variance test requires at least 2 numeric values.".into());
    }
    let sd = sample_var(&vals).sqrt();
    let mut res = summarized_test(
        "one_variance",
        &serde_json::json!({ "n": vals.len(), "sd": sd, "sigma0": sigma0, "alternative": alt }),
        alpha,
    )?;
    res.title = format!("1-Variance Chi-Square Test — {col} (σ₀ = {sigma0})");
    Ok(res)
}
