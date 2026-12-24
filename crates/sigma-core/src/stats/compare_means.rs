use crate::dataset::Dataset;
use crate::stats::{
    ci_level, fmt_df, fmt_num4, fmt_p_apa, hedges_j, mean, median, noncentral_f_ci, noncentral_t_ci,
    norm_p_value, r_alternative, r_two_groups, round4, sample_var, studentized_range_sf, t_ci, t_p_value, AnalysisResult, ChartSpec, StatTable,
};
use statrs::distribution::{Binomial, ChiSquared, ContinuousCDF, Discrete, DiscreteCDF, FisherSnedecor, Normal, StudentsT};
use statrs::function::gamma::ln_gamma;
use std::collections::BTreeMap;

fn fmt_ci(ci: (Option<f64>, Option<f64>)) -> String {
    let lo = ci.0.map(fmt_num4).unwrap_or_else(|| "-∞".into());
    let hi = ci.1.map(fmt_num4).unwrap_or_else(|| "+∞".into());
    format!("[{lo}, {hi}]")
}

/// CI bounds as two table cells; the open end of a one-sided interval is shown as ±∞.
fn ci_cells(ci: (Option<f64>, Option<f64>)) -> (serde_json::Value, serde_json::Value) {
    (
        ci.0.map_or_else(|| serde_json::json!("-∞"), |v| serde_json::json!(round4(v))),
        ci.1.map_or_else(|| serde_json::json!("+∞"), |v| serde_json::json!(round4(v))),
    )
}

/// APA comparison wording: direction for one-tailed tests, "different" for two-tailed ones.
fn direction_word(alt: &str) -> Option<&'static str> {
    match alt {
        "greater" => Some("greater"),
        "less" => Some("lower"),
        _ => None,
    }
}

fn r_t_p(alt: &str, df: &str) -> String {
    match alt {
        "greater" => format!("pt(t, {df}, lower.tail = FALSE)"),
        "less" => format!("pt(t, {df})"),
        _ => format!("2 * pt(-abs(t), {df})"),
    }
}

/// One-tailed tests must say which direction was tested; empty for two-sided tests.
fn direction_clause(alt: &str, reject: bool, subject: &str, reference: &str) -> String {
    direction_word(alt).map_or_else(String::new, |w| {
        format!(" {subject} was {}significantly {w} than {reference} (one-tailed).", if reject { "" } else { "not " })
    })
}

fn tail_note(alt: &str) -> &'static str {
    if direction_word(alt).is_some() { " (one-tailed)" } else { "" }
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
    let pct = ci_level(alpha);

    let apa = format!(
        "A one-sample t-test indicated that {col} (M = {m:.2}, SD = {sd:.2}) was {}significantly {} μ₀ = {mu0}, t({}) = {t_stat:.2}, {}{}, d = {d:.2}.",
        if reject { "" } else { "not " },
        direction_word(alt).map_or("different from".to_string(), |w| format!("{w} than")),
        n - 1,
        fmt_p_apa(p_val),
        tail_note(alt)
    );
    let h0 = match alt {
        "greater" => format!("μ ≤ {mu0}"),
        "less" => format!("μ ≥ {mu0}"),
        _ => format!("μ = {mu0}"),
    };
    let (ci_lo, ci_hi) = ci_cells(ci);

    Ok(AnalysisResult {
        title: format!("One-Sample t-Test — {col}"),
        decision: if reject {
            format!("p = {p_val:.4} < {alpha:.2} → Reject H₀ ({h0}). Sample mean ({m:.4}) is significantly {}.", direction_word(alt).unwrap_or("different"))
        } else {
            format!("p = {p_val:.4} ≥ {alpha:.2} → Fail to reject H₀ ({h0}).")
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
                    ci_lo, ci_hi,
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
        r_code: format!("t.test(data[[\"{col}\"]], mu = {mu0}, {}, conf.level = {})", r_alternative(alt), round4(1.0 - alpha)),
        spss_syntax: format!("T-TEST\n  /TESTVAL={mu0}\n  /VARIABLES={col}\n  /CRITERIA=CI({}).", round4(1.0 - alpha)),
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

    let z1: Vec<f64> = s1.iter().map(|x| (x - m1).abs()).collect();
    let z2: Vec<f64> = s2.iter().map(|x| (x - m2).abs()).collect();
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
    let pct = ci_level(alpha);

    let test_name = if assume_equal_var { "Student's" } else { "Welch's" };
    let finding = match direction_word(alt) {
        Some(w) => format!(
            "{val_col} was {}significantly {w} in {name1} (M = {m1:.2}, SD = {sd1:.2}) than in {name2} (M = {m2:.2}, SD = {sd2:.2})",
            if reject { "" } else { "not " }
        ),
        None => format!(
            "{name1} (M = {m1:.2}, SD = {sd1:.2}) and {name2} (M = {m2:.2}, SD = {sd2:.2}) {} differ significantly in {val_col}",
            if reject { "did" } else { "did not" }
        ),
    };
    let apa = format!(
        "An independent-samples {test_name} t-test showed that {finding}, t({}) = {used_t:.2}, {}{}, d = {d:.2}.",
        fmt_df(used_df),
        fmt_p_apa(used_p),
        tail_note(alt)
    );
    let (ci_eq_lo, ci_eq_hi) = ci_cells(ci_eq);
    let (ci_w_lo, ci_w_hi) = ci_cells(ci_w);

    Ok(AnalysisResult {
        title: format!("Independent Samples t-Test — {val_col} by {grp_col}"),
        decision: format!(
            "{}: p = {used_p:.4} {} {alpha:.2} → {}. Levene p = {lev_p:.4} ({}).",
            if assume_equal_var { "Student t-test (equal variances assumed)" } else { "Welch t-test (equal variances not assumed)" },
            if reject { "<" } else { "≥" },
            match (reject, alt) {
                (false, _) => "Fail to reject H₀".to_string(),
                (true, "greater") => format!("Reject H₀ (mean of {name1} is significantly greater than {name2})"),
                (true, "less") => format!("Reject H₀ (mean of {name1} is significantly lower than {name2})"),
                (true, _) => "Reject H₀ (significant difference)".to_string(),
            },
            if lev_equal { "equal variances not rejected" } else { "unequal variances detected" }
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
                        serde_json::json!(round4(t_eq)), serde_json::json!(df_eq as usize),
                        serde_json::json!(round4(p_eq)), serde_json::json!(round4(diff)),
                        serde_json::json!(round4(se_eq)), ci_eq_lo,
                        ci_eq_hi, serde_json::json!(round4(d)),
                    ],
                    vec![
                        serde_json::json!("Equal variances not assumed (Welch)"),
                        serde_json::json!(""), serde_json::json!(""),
                        serde_json::json!(round4(t_w)), serde_json::json!(round4(df_w)),
                        serde_json::json!(round4(p_w)), serde_json::json!(round4(diff)),
                        serde_json::json!(round4(se_w)), ci_w_lo,
                        ci_w_hi, serde_json::json!(round4(d)),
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
            "{}\nt.test(y ~ g, data = d, {}, var.equal = {}, conf.level = {})",
            r_two_groups(val_col, grp_col, g1, g2),
            r_alternative(alt),
            if assume_equal_var { "TRUE" } else { "FALSE" },
            round4(1.0 - alpha)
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
    let pct = ci_level(alpha);

    Ok(AnalysisResult {
        title: format!("Paired-Samples t-Test — {col1} vs {col2}"),
        decision: if reject {
            format!("t({}) = {t_stat:.4}, p = {p_val:.4} < {alpha:.2} → Reject H₀ (mean difference = {md:.4}).", n - 1)
        } else {
            format!("t({}) = {t_stat:.4}, p = {p_val:.4} ≥ {alpha:.2} → Fail to reject H₀.", n - 1)
        },
        apa: Some(format!(
            "A paired-samples t-test showed {}, t({}) = {t_stat:.2}, {}{}, dz = {dz:.2}.",
            match direction_word(alt) {
                Some(w) => format!(
                    "that {col1} (M = {:.2}) was {}significantly {w} than {col2} (M = {:.2})",
                    mean(&s1), if reject { "" } else { "not " }, mean(&s2)
                ),
                None => format!(
                    "a {} difference between {col1} (M = {:.2}) and {col2} (M = {:.2})",
                    if reject { "statistically significant" } else { "non-significant" }, mean(&s1), mean(&s2)
                ),
            },
            n - 1,
            fmt_p_apa(p_val),
            tail_note(alt)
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
        r_code: format!("t.test(data[[\"{col1}\"]], data[[\"{col2}\"]], paired = TRUE, {}, conf.level = {})", r_alternative(alt), round4(1.0 - alpha)),
        spss_syntax: format!("T-TEST PAIRS={col1} WITH {col2} (PAIRED)\n  /CRITERIA=CI({}).", round4(1.0 - alpha)),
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
    let k = groups.len();
    let n_total: usize = groups.iter().map(|g| g.len()).sum();
    if k < 2 || groups.iter().any(|g| g.is_empty()) || n_total <= k {
        return Err("One-Way ANOVA requires at least 2 groups, and at least one of them with 2 or more observations.".into());
    }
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

#[derive(Debug, Clone, PartialEq)]
pub struct OneWayAnovaOptions {
    pub show_tukey: bool,
    pub show_bonferroni: bool,
    pub show_games_howell: bool,
    pub show_holm: bool,
    pub show_fdr: bool,
    pub show_lsd: bool,
    pub show_scheffe: bool,
    pub show_tamhane_t2: bool,
    pub show_dunnett: bool,
    pub dunnett_control: Option<String>,
    pub dunnett_side: String,
    pub show_duncan: bool,
    pub levene_method: String,
    pub show_descriptives: bool,
    pub show_homogeneity: bool,
    pub show_welch: bool,
    pub show_brown_forsythe: bool,
    pub show_means_plot: bool,
    pub missing_mode: String,
}

impl Default for OneWayAnovaOptions {
    fn default() -> Self {
        Self {
            show_tukey: true,
            show_bonferroni: true,
            show_games_howell: true,
            show_holm: false,
            show_fdr: false,
            show_lsd: false,
            show_scheffe: false,
            show_tamhane_t2: false,
            show_dunnett: false,
            dunnett_control: None,
            dunnett_side: "two-sided".into(),
            show_duncan: false,
            levene_method: "mean".into(),
            show_descriptives: true,
            show_homogeneity: true,
            show_welch: true,
            show_brown_forsythe: false,
            show_means_plot: false,
            missing_mode: "analysis".into(),
        }
    }
}

fn gl24_nodes_weights() -> &'static [(f64, f64)] {
    &[
        (-0.9951872199970213, 0.0123412297999872),
        (-0.9747285559713095, 0.0285313886289337),
        (-0.9382745520027328, 0.0442774388174198),
        (-0.886_415_527_004_401, 0.0592985849154368),
        (-0.820_001_985_973_903, 0.0733464814110803),
        (-0.7401241915785544, 0.0861901615319533),
        (-0.6480936519369755, 0.0976186521041139),
        (-0.5454214713888396, 0.1074442701159656),
        (-0.4337935076260451, 0.1155056680537256),
        (-0.3150426796961634, 0.1216704729278034),
        (-0.1911188674736163, 0.1258374563468283),
        (-0.0640568928626056, 0.1279381953467522),
        (0.0640568928626056, 0.1279381953467522),
        (0.1911188674736163, 0.1258374563468283),
        (0.3150426796961634, 0.1216704729278034),
        (0.4337935076260451, 0.1155056680537256),
        (0.5454214713888396, 0.1074442701159656),
        (0.6480936519369755, 0.0976186521041139),
        (0.7401241915785544, 0.0861901615319533),
        (0.820_001_985_973_903, 0.0733464814110803),
        (0.886_415_527_004_401, 0.0592985849154368),
        (0.9382745520027328, 0.0442774388174198),
        (0.9747285559713095, 0.0285313886289337),
        (0.9951872199970213, 0.0123412297999872),
    ]
}

fn dunnett_p_value(t_obs: f64, side: &str, lambdas: &[f64], df_w: f64) -> f64 {
    let Ok(norm) = Normal::new(0.0, 1.0) else {
        return 1.0;
    };
    let nodes = gl24_nodes_weights();
    // Composite rule: 6 panels of 24-point Gauss-Legendre over [-1, 1]
    let panels = |base: &'static [(f64, f64)]| {
        const N: usize = 6;
        (0..N).flat_map(move |i| {
            let mid = -1.0 + (2 * i + 1) as f64 / N as f64;
            base.iter().map(move |&(u, w)| (mid + u / N as f64, w / N as f64))
        })
    };
    let inv_sqrt_2pi = 1.0 / (2.0 * std::f64::consts::PI).sqrt();
    let z_lo = -7.5_f64;
    let z_hi = 7.5_f64;
    let z_mid = 0.5 * (z_lo + z_hi);
    let z_half = 0.5 * (z_hi - z_lo);

    let spread = 6.5 / (2.0 * df_w).sqrt().max(1.0);
    let s_lo = (1.0 - spread).max(1e-4);
    let s_hi = 1.0 + spread + 6.0 / df_w.max(1.0);
    let s_mid = 0.5 * (s_lo + s_hi);
    let s_half = 0.5 * (s_hi - s_lo);
    let half_df = 0.5 * df_w;
    let log_norm_const = half_df * (half_df.ln()) - ln_gamma(half_df);

    let eval_given_s = |s: f64| -> f64 {
        let mut z_sum = 0.0;
        for (uz, wz) in panels(nodes) {
            let z = z_mid + z_half * uz;
            let phi_z = inv_sqrt_2pi * (-0.5 * z * z).exp();
            let mut prod = 1.0;
            for &lam in lambdas {
                let denom = (1.0 - lam * lam).sqrt().max(1e-12);
                let prob_j = match side {
                    "greater" => {
                        let cutoff = (lam * z + t_obs * s) / denom;
                        norm.cdf(cutoff)
                    }
                    "less" => {
                        let cutoff = (lam * z + t_obs * s) / denom;
                        1.0 - norm.cdf(cutoff)
                    }
                    _ => {
                        let c_hi = (lam * z + t_obs.abs() * s) / denom;
                        let c_lo = (lam * z - t_obs.abs() * s) / denom;
                        (norm.cdf(c_hi) - norm.cdf(c_lo)).clamp(0.0, 1.0)
                    }
                };
                prod *= prob_j;
            }
            z_sum += wz * phi_z * prod;
        }
        z_half * z_sum
    };

    let mut total = 0.0;
    for &(us, ws) in nodes {
        let s = s_mid + s_half * us;
        // Density of S = sqrt(chi2_nu / nu): f_S(s) = 2 * s * (nu/2)^(nu/2) / Gamma(nu/2) * s^(nu-2) * exp(-nu * s^2 / 2)
        let log_fs = (2.0_f64).ln() + log_norm_const + (df_w - 1.0) * s.ln() - half_df * s * s;
        let fs = log_fs.exp();
        if fs > 1e-15 {
            total += ws * fs * eval_given_s(s);
        }
    }
    let cdf_val = (s_half * total).clamp(0.0, 1.0);
    (1.0 - cdf_val).clamp(0.0, 1.0)
}

fn duncan_critical_q(alpha_r: f64, r: usize, df_w: f64) -> f64 {
    let mut lo = 0.0_f64;
    let mut hi = 60.0_f64;
    for _ in 0..45 {
        let mid = 0.5 * (lo + hi);
        let sf = studentized_range_sf(mid, r, df_w);
        if sf > alpha_r {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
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
    let opts = OneWayAnovaOptions {
        show_tukey,
        show_bonferroni,
        show_games_howell,
        show_holm,
        show_fdr,
        ..Default::default()
    };
    one_way_anova_configured(ds, val_col, grp_col, alpha, &opts)
}

pub fn one_way_anova_configured(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    alpha: f64,
    opts: &OneWayAnovaOptions,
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
    let mut groups: Vec<(String, Vec<f64>)> = map.into_iter().collect();
    groups.sort_by(|a, b| crate::dataset::compare_levels(&a.0, &b.0));

    let k = groups.len();
    let without_pairs = OneWayAnovaOptions {
        show_tukey: false,
        show_bonferroni: false,
        show_games_howell: false,
        show_holm: false,
        show_fdr: false,
        show_lsd: false,
        show_scheffe: false,
        show_tamhane_t2: false,
        show_dunnett: false,
        show_duncan: false,
        ..opts.clone()
    };
    let too_many = k > crate::stats::MAX_POST_HOC_GROUPS && *opts != without_pairs;
    let opts = if too_many { &without_pairs } else { opts };
    let raw_groups: Vec<Vec<f64>> = groups.iter().map(|(_, g)| g.clone()).collect();
    let scores = crate::stats::guards::check_scores_as_groups(ds, g_idx, &groups);
    let core = one_way_anova_core(&raw_groups).map_err(|e| match &scores {
        Some(g) => g.message.clone(),
        None => e,
    })?;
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
    let pct = ci_level(alpha);

    let (lev_mean_f, lev_mean_p) = levene_anova(&raw_groups, false)?;
    let (lev_med_f, lev_med_p) = levene_anova(&raw_groups, true)?;
    let selected_lev_p = if opts.levene_method == "median" {
        lev_med_p
    } else {
        lev_mean_p
    };

    // Welch and Brown-Forsythe weigh every group by its own variance, so each group needs one.
    let lone: Vec<&str> = groups.iter().filter(|(_, g)| g.len() < 2).map(|(n, _)| n.as_str()).collect();
    let flat: Vec<&str> = groups
        .iter()
        .filter(|(_, g)| g.len() >= 2 && sample_var(g) <= 0.0)
        .map(|(n, _)| n.as_str())
        .collect();

    // Welch ANOVA
    let ws: Vec<f64> = groups.iter().map(|(_, g)| g.len() as f64 / sample_var(g)).collect();
    let w_sum: f64 = ws.iter().sum();
    let x_w: f64 = groups.iter().zip(ws.iter()).map(|((_, g), w)| w * mean(g)).sum::<f64>() / w_sum;
    let f_w_num: f64 = groups.iter().zip(ws.iter()).map(|((_, g), w)| w * (mean(g) - x_w).powi(2)).sum::<f64>() / df_b;
    let lam: f64 = groups.iter().zip(ws.iter()).map(|((_, g), w)| (1.0 - w / w_sum).powi(2) / (g.len() as f64 - 1.0)).sum();
    let kf = k as f64;
    let f_welch = f_w_num / (1.0 + (2.0 * (kf - 2.0) / (kf * kf - 1.0)) * lam);
    let df2_w = if lam > 0.0 { (kf * kf - 1.0) / (3.0 * lam) } else { df_w };
    let (f_welch, df2_w, p_welch) = if lone.is_empty() && flat.is_empty() {
        (f_welch, df2_w, 1.0 - FisherSnedecor::new(df_b, df2_w).map_err(|e| e.to_string())?.cdf(f_welch))
    } else {
        (f64::NAN, f64::NAN, f64::NAN)
    };

    // Brown-Forsythe Robust ANOVA (F*)
    let n_tot_f = n_total as f64;
    let bf_terms: Vec<f64> = groups
        .iter()
        .map(|(_, g)| (1.0 - g.len() as f64 / n_tot_f) * sample_var(g))
        .collect();
    let bf_denom: f64 = bf_terms.iter().sum();
    let f_bf = if bf_denom > 0.0 { ss_b / bf_denom } else { 0.0 };
    let bf_df2_inv: f64 = if bf_denom > 0.0 {
        groups
            .iter()
            .zip(bf_terms.iter())
            .map(|((_, g), &t)| (t / bf_denom).powi(2) / (g.len() as f64 - 1.0))
            .sum()
    } else {
        0.0
    };
    let df2_bf = if bf_df2_inv > 0.0 { 1.0 / bf_df2_inv } else { df_w };
    let (f_bf, df2_bf, p_bf) = if !lone.is_empty() {
        (f64::NAN, f64::NAN, f64::NAN)
    } else if f_bf.is_finite() && df2_bf > 0.0 {
        (f_bf, df2_bf, 1.0 - FisherSnedecor::new(df_b, df2_bf).map_err(|e| e.to_string())?.cdf(f_bf))
    } else {
        (f_bf, df2_bf, 1.0)
    };

    let mut tables = Vec::new();
    if opts.show_descriptives {
        tables.push(StatTable {
            caption: "Group Descriptives".into(),
            headers: vec!["Group", "N", "Mean", "SD", "SE Mean"].into_iter().map(String::from).collect(),
            rows: groups.iter().map(|(name, g)| {
                let sd = if g.len() > 1 { sample_var(g).sqrt() } else { f64::NAN };
                vec![serde_json::json!(name), serde_json::json!(g.len()), serde_json::json!(round4(mean(g))), serde_json::json!(round4(sd)), serde_json::json!(round4(sd / (g.len() as f64).sqrt()))]
            }).collect(),
        });
    }
    tables.push(StatTable {
        caption: format!("ANOVA (Levene p = {selected_lev_p:.4}, η² = {eta_sq:.4})"),
        headers: vec!["Source", "SS", "df", "MS", "F", "p-value"].into_iter().map(String::from).collect(),
        rows: vec![
            vec![serde_json::json!("Between Groups"), serde_json::json!(round4(ss_b)), serde_json::json!(k - 1), serde_json::json!(round4(ms_b)), serde_json::json!(round4(f_stat)), serde_json::json!(round4(p_val))],
            vec![serde_json::json!("Within Groups"), serde_json::json!(round4(ss_w)), serde_json::json!(n_total - k), serde_json::json!(round4(ms_w)), serde_json::json!(""), serde_json::json!("")],
            vec![serde_json::json!("Total"), serde_json::json!(round4(ss_t)), serde_json::json!(n_total - 1), serde_json::json!(""), serde_json::json!(""), serde_json::json!("")],
        ],
    });
    if opts.show_welch || opts.show_brown_forsythe {
        let mut robust_rows = Vec::new();
        if opts.show_welch {
            robust_rows.push(vec![
                serde_json::json!("Welch ANOVA"),
                serde_json::json!(round4(f_welch)),
                serde_json::json!(k - 1),
                serde_json::json!((df2_w * 100.0).round() / 100.0),
                serde_json::json!(round4(p_welch)),
            ]);
        }
        if opts.show_brown_forsythe {
            robust_rows.push(vec![
                serde_json::json!("Brown–Forsythe ANOVA"),
                serde_json::json!(round4(f_bf)),
                serde_json::json!(k - 1),
                serde_json::json!((df2_bf * 100.0).round() / 100.0),
                serde_json::json!(round4(p_bf)),
            ]);
        }
        tables.push(StatTable {
            caption: "Robust Tests of Equality of Means".into(),
            headers: vec!["Test", "F", "df1", "df2", "p-value"].into_iter().map(String::from).collect(),
            rows: robust_rows,
        });
    }

    let m_pairs = (k * (k - 1)) as f64 / 2.0;
    if opts.show_tukey {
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

    if opts.show_bonferroni {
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

    if opts.show_games_howell {
        let mut gh_rows = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                if g1.len() < 2 || g2.len() < 2 {
                    let none = || serde_json::json!("");
                    gh_rows.push(vec![serde_json::json!(n1), serde_json::json!(n2), serde_json::json!(round4(diff)), none(), none(), none(), serde_json::json!("—")]);
                    continue;
                }
                let v1 = sample_var(g1);
                let v2 = sample_var(g2);
                let nn1 = g1.len() as f64;
                let nn2 = g2.len() as f64;
                let var_sum = v1 / nn1 + v2 / nn2;
                let se = var_sum.sqrt();
                let denom = (v1 / nn1).powi(2) / (nn1 - 1.0) + (v2 / nn2).powi(2) / (nn2 - 1.0);
                let df_ij = if denom > 0.0 {
                    (var_sum.powi(2) / denom).max(1.0)
                } else {
                    (nn1 + nn2 - 2.0).max(1.0)
                };
                let p_adj = if var_sum > 0.0 {
                    let q_stat = diff.abs() / (0.5 * var_sum).sqrt();
                    studentized_range_sf(q_stat, k, df_ij)
                } else if diff.abs() > 0.0 {
                    0.0
                } else {
                    1.0
                };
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

    if opts.show_holm || opts.show_fdr {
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
        if opts.show_holm {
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
        if opts.show_fdr {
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

    if opts.show_lsd {
        let t_dist = StudentsT::new(0.0, 1.0, df_w).map_err(|e| e.to_string())?;
        let t_crit = t_dist.inverse_cdf(1.0 - alpha / 2.0);
        let mut rows = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                let se = (ms_w * (1.0 / g1.len() as f64 + 1.0 / g2.len() as f64)).sqrt();
                let p_val_ij = (2.0 * (1.0 - t_dist.cdf((diff / se).abs()))).clamp(0.0, 1.0);
                let half = t_crit * se;
                rows.push(vec![
                    serde_json::json!(n1),
                    serde_json::json!(n2),
                    serde_json::json!(round4(diff)),
                    serde_json::json!(round4(se)),
                    serde_json::json!(round4(p_val_ij)),
                    serde_json::json!(format!("[{:.4}, {:.4}]", diff - half, diff + half)),
                    serde_json::json!(if p_val_ij < alpha { "Yes" } else { "No" }),
                ]);
            }
        }
        tables.push(StatTable {
            caption: "Fisher's LSD Post-Hoc (Unadjusted)".into(),
            headers: vec!["Group 1", "Group 2", "Mean Diff", "SE", "p-value", &format!("{pct}% CI"), "Significant?"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows,
        });
    }

    if opts.show_scheffe {
        let f_crit = f_dist.inverse_cdf(1.0 - alpha);
        let mult = ((k - 1) as f64 * f_crit).sqrt();
        let mut rows = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                let se = (ms_w * (1.0 / g1.len() as f64 + 1.0 / g2.len() as f64)).sqrt();
                let f_s = if se > 0.0 {
                    (diff * diff) / ((k - 1) as f64 * se * se)
                } else {
                    0.0
                };
                let p_adj = (1.0 - f_dist.cdf(f_s)).clamp(0.0, 1.0);
                let half = mult * se;
                rows.push(vec![
                    serde_json::json!(n1),
                    serde_json::json!(n2),
                    serde_json::json!(round4(diff)),
                    serde_json::json!(round4(se)),
                    serde_json::json!(round4(p_adj)),
                    serde_json::json!(format!("[{:.4}, {:.4}]", diff - half, diff + half)),
                    serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                ]);
            }
        }
        tables.push(StatTable {
            caption: "Scheffé Post-Hoc".into(),
            headers: vec!["Group 1", "Group 2", "Mean Diff", "SE", "p-adj", &format!("{pct}% CI"), "Significant?"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows,
        });
    }

    if opts.show_tamhane_t2 {
        let alpha_star = 1.0 - (1.0 - alpha).powf(1.0 / m_pairs.max(1.0));
        let mut rows = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let (n1, g1) = &groups[i];
                let (n2, g2) = &groups[j];
                let diff = mean(g1) - mean(g2);
                if g1.len() < 2 || g2.len() < 2 {
                    let none = || serde_json::json!("");
                    rows.push(vec![serde_json::json!(n1), serde_json::json!(n2), serde_json::json!(round4(diff)), none(), none(), none(), none(), serde_json::json!("—")]);
                    continue;
                }
                let v1 = sample_var(g1);
                let v2 = sample_var(g2);
                let nn1 = g1.len() as f64;
                let nn2 = g2.len() as f64;
                let se = (v1 / nn1 + v2 / nn2).sqrt();
                let denom = (v1 / nn1).powi(2) / (nn1 - 1.0) + (v2 / nn2).powi(2) / (nn2 - 1.0);
                let df_ij = if denom > 0.0 {
                    ((v1 / nn1 + v2 / nn2).powi(2) / denom).max(1.0)
                } else {
                    (nn1 + nn2 - 2.0).max(1.0)
                };
                let t_ij = StudentsT::new(0.0, 1.0, df_ij).map_err(|e| e.to_string())?;
                let p_raw = if se > 0.0 {
                    (2.0 * (1.0 - t_ij.cdf((diff / se).abs()))).clamp(0.0, 1.0)
                } else if diff.abs() > 0.0 {
                    0.0
                } else {
                    1.0
                };
                let p_adj = if p_raw >= 1.0 {
                    1.0
                } else {
                    (-((-p_raw).ln_1p() * m_pairs).exp_m1()).clamp(0.0, 1.0)
                };
                let t_crit = t_ij.inverse_cdf(1.0 - alpha_star / 2.0);
                let half = t_crit * se;
                rows.push(vec![
                    serde_json::json!(n1),
                    serde_json::json!(n2),
                    serde_json::json!(round4(diff)),
                    serde_json::json!(round4(se)),
                    serde_json::json!((df_ij * 10.0).round() / 10.0),
                    serde_json::json!(round4(p_adj)),
                    serde_json::json!(format!("[{:.4}, {:.4}]", diff - half, diff + half)),
                    serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                ]);
            }
        }
        tables.push(StatTable {
            caption: "Tamhane's T2 Post-Hoc (Unequal Variances)".into(),
            headers: vec!["Group 1", "Group 2", "Mean Diff", "SE", "df", "p-adj", &format!("{pct}% CI"), "Significant?"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows,
        });
    }

    if opts.show_dunnett {
        let ctrl_idx = opts
            .dunnett_control
            .as_deref()
            .and_then(|target| groups.iter().position(|(name, _)| name == target))
            .unwrap_or(k - 1);
        let (ctrl_name, ctrl_g) = &groups[ctrl_idx];
        let nc = ctrl_g.len() as f64;
        let mc = mean(ctrl_g);
        let lambdas: Vec<f64> = groups
            .iter()
            .enumerate()
            .filter(|&(idx, _)| idx != ctrl_idx)
            .map(|(_, (_, g))| (g.len() as f64 / (g.len() as f64 + nc)).sqrt())
            .collect();
        let side = opts.dunnett_side.as_str();
        let mut rows = Vec::new();
        for (idx, (gname, g)) in groups.iter().enumerate() {
            if idx == ctrl_idx {
                continue;
            }
            let diff = mean(g) - mc;
            let se = (ms_w * (1.0 / g.len() as f64 + 1.0 / nc)).sqrt();
            let t_stat = if se > 0.0 { diff / se } else { 0.0 };
            let p_adj = dunnett_p_value(t_stat, side, &lambdas, df_w);
            rows.push(vec![
                serde_json::json!(gname),
                serde_json::json!(ctrl_name),
                serde_json::json!(round4(diff)),
                serde_json::json!(round4(se)),
                serde_json::json!(round4(t_stat)),
                serde_json::json!(round4(p_adj)),
                serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
            ]);
        }
        let side_lbl = match side {
            "greater" => "> Control",
            "less" => "< Control",
            _ => "2-sided",
        };
        tables.push(StatTable {
            caption: format!("Dunnett t Post-Hoc ({side_lbl}; Control: {ctrl_name})"),
            headers: vec!["Group (I)", "Control (J)", "Mean Diff (I-J)", "SE", "t", "p-adj", "Significant?"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows,
        });
    }

    if opts.show_duncan {
        let mut sorted: Vec<(&str, usize, f64)> = groups
            .iter()
            .map(|(name, g)| (name.as_str(), g.len(), mean(g)))
            .collect();
        sorted.sort_by(|a, b| a.2.total_cmp(&b.2));
        let inv_n_sum: f64 = sorted.iter().map(|(_, n, _)| 1.0 / *n as f64).sum();
        let n_h = (k as f64) / inv_n_sum;
        let se_h = (ms_w / n_h).sqrt();
        let mut ranges = vec![0.0_f64; k + 1];
        for (r, slot) in ranges.iter_mut().enumerate().skip(2).take(k - 1) {
            let alpha_r = 1.0 - (1.0 - alpha).powi((r - 1) as i32);
            let q_r = duncan_critical_q(alpha_r, r, df_w);
            *slot = q_r * se_h;
        }
        let mut subsets: Vec<(usize, usize)> = Vec::new();
        for i in 0..k {
            let mut end = i;
            for j in ((i + 1)..k).rev() {
                let r = j - i + 1;
                if (sorted[j].2 - sorted[i].2) <= ranges[r] {
                    end = j;
                    break;
                }
            }
            let covered = subsets.iter().any(|&(a, b)| a <= i && end <= b);
            if !covered {
                subsets.push((i, end));
            }
        }
        let n_sub = subsets.len();
        let mut headers = vec!["Group".to_string(), "N".to_string()];
        for s in 1..=n_sub {
            headers.push(format!("Subset {s}"));
        }
        let mut rows: Vec<Vec<serde_json::Value>> = sorted
            .iter()
            .enumerate()
            .map(|(gi, (name, n, m))| {
                let mut r = vec![serde_json::json!(name), serde_json::json!(n)];
                for &(a, b) in &subsets {
                    if gi >= a && gi <= b {
                        r.push(serde_json::json!(round4(*m)));
                    } else {
                        r.push(serde_json::json!(""));
                    }
                }
                r
            })
            .collect();
        let mut footer = vec![
            serde_json::json!(format!("Harmonic Mean N = {n_h:.2}")),
            serde_json::json!(""),
        ];
        for _ in 0..n_sub {
            footer.push(serde_json::json!(""));
        }
        rows.push(footer);
        tables.push(StatTable {
            caption: format!("Duncan Homogeneous Subsets (α = {alpha:.2})"),
            headers,
            rows,
        });
    }

    if opts.show_homogeneity {
        let mut lev_rows = Vec::new();
        if opts.levene_method == "mean" || opts.levene_method == "both" {
            lev_rows.push(vec![
                serde_json::json!("Based on Mean"),
                serde_json::json!(round4(lev_mean_f)),
                serde_json::json!(k - 1),
                serde_json::json!(n_total - k),
                serde_json::json!(round4(lev_mean_p)),
            ]);
        }
        if opts.levene_method == "median" || opts.levene_method == "both" {
            lev_rows.push(vec![
                serde_json::json!("Based on Median (Brown–Forsythe)"),
                serde_json::json!(round4(lev_med_f)),
                serde_json::json!(k - 1),
                serde_json::json!(n_total - k),
                serde_json::json!(round4(lev_med_p)),
            ]);
        }
        tables.push(StatTable {
            caption: "Test of Homogeneity of Variances (Levene)".into(),
            headers: vec!["Method", "Levene F", "df1", "df2", "p-value"].into_iter().map(String::from).collect(),
            rows: lev_rows,
        });
    }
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
                serde_json::json!("Omega-squared (ω², pop. CI)"),
                serde_json::json!(round4(omega_sq)),
                serde_json::json!(round4(eta_lo)),
                serde_json::json!(round4(eta_hi)),
            ],
        ],
    });

    let mut charts = vec![ChartSpec {
        title: format!("{val_col} by {grp_col}"),
        chart_type: "boxplot".into(),
        payload: serde_json::json!({
            "groups": groups.iter().map(|(n, g)| serde_json::json!({ "name": n, "values": g })).collect::<Vec<_>>()
        }),
    }];
    if opts.show_means_plot {
        charts.push(ChartSpec {
            title: format!("Means Plot — {val_col} by {grp_col}"),
            chart_type: "line_multi".into(),
            payload: serde_json::json!({
                "labels": groups.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
                "series": [{
                    "name": format!("Mean of {val_col}"),
                    "data": groups.iter().map(|(_, g)| round4(mean(g))).collect::<Vec<_>>()
                }]
            }),
        });
    }

    let reject = p_val < alpha;
    let missing_syntax = if opts.missing_mode == "listwise" { "LISTWISE" } else { "ANALYSIS" };
    let mut stats_kw = Vec::new();
    if opts.show_descriptives { stats_kw.push("DESCRIPTIVES"); }
    if opts.show_homogeneity { stats_kw.push("HOMOGENEITY"); }
    if opts.show_welch { stats_kw.push("WELCH"); }
    if opts.show_brown_forsythe { stats_kw.push("BROWNFORSYTHE"); }
    let stats_line = if stats_kw.is_empty() {
        String::new()
    } else {
        format!("\n  /STATISTICS {}", stats_kw.join(" "))
    };
    let plot_line = if opts.show_means_plot { "\n  /PLOT MEANS" } else { "" };
    let mut ph_kw = Vec::new();
    if opts.show_tukey { ph_kw.push("TUKEY"); }
    if opts.show_bonferroni { ph_kw.push("BONFERRONI"); }
    if opts.show_games_howell { ph_kw.push("GH"); }
    if opts.show_lsd { ph_kw.push("LSD"); }
    if opts.show_scheffe { ph_kw.push("SCHEFFE"); }
    if opts.show_tamhane_t2 { ph_kw.push("T2"); }
    if opts.show_dunnett { ph_kw.push("DUNNETT"); }
    if opts.show_duncan { ph_kw.push("DUNCAN"); }
    let posthoc_line = if ph_kw.is_empty() {
        String::new()
    } else {
        format!("\n  /POSTHOC={} ALPHA({alpha})", ph_kw.join(" "))
    };
    let mut r_lines = vec![
        format!("d <- droplevels(na.omit(data.frame(y = data[[\"{val_col}\"]], g = factor(data[[\"{grp_col}\"]]))))"),
        "model <- aov(y ~ g, data = d)\nsummary(model)".to_string(),
    ];
    if opts.show_homogeneity {
        if opts.levene_method != "median" {
            r_lines.push("anova(lm(abs(y - ave(y, g)) ~ g, data = d))  # Levene, based on mean".into());
        }
        if opts.levene_method != "mean" {
            r_lines.push("anova(lm(abs(y - ave(y, g, FUN = median)) ~ g, data = d))  # Levene, based on median".into());
        }
    }
    if opts.show_welch {
        r_lines.push("oneway.test(y ~ g, data = d, var.equal = FALSE)  # Welch".into());
    }
    if opts.show_tukey {
        r_lines.push(format!("TukeyHSD(model, conf.level = {})", round4(1.0 - alpha)));
    }
    for (on, adj) in [
        (opts.show_bonferroni, "bonferroni"),
        (opts.show_holm, "holm"),
        (opts.show_fdr, "BH"),
        (opts.show_lsd, "none"),
    ] {
        if on {
            r_lines.push(format!("pairwise.t.test(d$y, d$g, p.adjust.method = \"{adj}\")"));
        }
    }
    if opts.show_brown_forsythe || opts.show_games_howell || opts.show_scheffe || opts.show_tamhane_t2 {
        r_lines.push("n <- tapply(d$y, d$g, length); m <- tapply(d$y, d$g, mean); v <- tapply(d$y, d$g, var)\nk <- length(n); N <- sum(n)".into());
    }
    if opts.show_brown_forsythe {
        r_lines.push("w <- (1 - n / N) * v; Fbf <- sum(n * (m - mean(d$y))^2) / sum(w); df2 <- sum(w)^2 / sum(w^2 / (n - 1))\nc(F = Fbf, df1 = k - 1, df2 = df2, p = pf(Fbf, k - 1, df2, lower.tail = FALSE))  # Brown-Forsythe".into());
    }
    if opts.show_games_howell || opts.show_scheffe || opts.show_tamhane_t2 {
        r_lines.push("ij <- combn(k, 2); a <- ij[1, ]; b <- ij[2, ]; diff <- m[a] - m[b]\nse <- sqrt(v[a] / n[a] + v[b] / n[b]); df <- se^4 / ((v[a] / n[a])^2 / (n[a] - 1) + (v[b] / n[b])^2 / (n[b] - 1))".into());
        let mut cols = vec!["pair = paste(names(m)[a], names(m)[b], sep = \" - \")".to_string(), "diff = diff".into()];
        if opts.show_games_howell {
            cols.push("games_howell = ptukey(abs(diff / se) * sqrt(2), k, df, lower.tail = FALSE)".into());
        }
        if opts.show_scheffe {
            cols.push("scheffe = pf(diff^2 / (deviance(model) / (N - k) * (1 / n[a] + 1 / n[b])) / (k - 1), k - 1, N - k, lower.tail = FALSE)".into());
        }
        if opts.show_tamhane_t2 {
            cols.push("tamhane = 1 - (1 - 2 * pt(-abs(diff / se), df))^choose(k, 2)".into());
        }
        r_lines.push(format!("data.frame({}, row.names = NULL)", cols.join(",\n  ")));
    }
    if opts.show_dunnett {
        let ctrl = opts.dunnett_control.as_deref().map(str::trim).filter(|c| !c.is_empty());
        let relevel = ctrl.map(|c| format!("d$g <- relevel(d$g, ref = \"{c}\"); ")).unwrap_or_default();
        r_lines.push(format!(
            "{relevel}summary(multcomp::glht(aov(y ~ g, data = d), linfct = multcomp::mcp(g = \"Dunnett\"), {}))",
            r_alternative(&opts.dunnett_side)
        ));
    }
    if opts.show_duncan {
        r_lines.push(format!("agricolae::duncan.test(model, \"g\", alpha = {alpha}, console = TRUE)"));
    }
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
        charts,
        r_code: r_lines.join("\n"),
        spss_syntax: format!(
            "ONEWAY {val_col} BY {grp_col}{stats_line}{plot_line}\n  /MISSING={missing_syntax}{posthoc_line}."
        ),
        save_columns: None,
        guards: {
            let mut guards: Vec<_> = scores.into_iter().collect();
            guards.extend(crate::stats::guards::check_one_way_anova(&groups, selected_lev_p, val_col, grp_col, alpha));
            if too_many {
                guards.push(crate::stats::post_hoc_left_out(grp_col, k));
            }
            let unequal = opts.show_welch || opts.show_brown_forsythe || opts.show_games_howell || opts.show_tamhane_t2;
            if unequal && !(lone.is_empty() && flat.is_empty()) {
                let mut why = Vec::new();
                if !lone.is_empty() {
                    why.push(format!("only one value in '{}'", lone.join("', '")));
                }
                if !flat.is_empty() {
                    why.push(format!("identical values in '{}'", flat.join("', '")));
                }
                guards.push(crate::stats::AssumptionGuard {
                    severity: "info".into(),
                    assumption: "Tests for Unequal Variances".into(),
                    message: format!(
                        "Tests that need a variance from every group are left blank: {}. The main ANOVA table uses all groups.",
                        why.join("; ")
                    ),
                    action_label: None,
                    action_request: None,
                });
            }
            guards
        },
        sample_note: None,
    })
}

pub fn summarized_test(
    test_type: &str,
    p: &serde_json::Value,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let alt = p.get("alternative").and_then(|v| v.as_str()).unwrap_or("two-sided");
    let pct = ci_level(alpha);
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
            let nd = Normal::standard();
            let ci = match alt {
                "greater" => (Some(m - nd.inverse_cdf(1.0 - alpha) * se), None),
                "less" => (None, Some(m + nd.inverse_cdf(1.0 - alpha) * se)),
                _ => {
                    let half = nd.inverse_cdf(1.0 - alpha / 2.0) * se;
                    (Some(m - half), Some(m + half))
                }
            };
            let reject = pv < alpha;
            let dir = direction_clause(alt, reject, "The mean", &format!("μ₀ = {mu0}"));
            let r_p = match alt {
                "greater" => "pnorm(z, lower.tail = FALSE)",
                "less" => "pnorm(z)",
                _ => "2 * pnorm(-abs(z))",
            };
            Ok(AnalysisResult {
                title: "Summarized 1-Sample Z-Test".into(),
                decision: format!("z = {z:.4}, p = {pv:.4} → {}.{dir}", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("z = {z:.2}, {}, {pct}% CI {}.{dir}", fmt_p_apa(pv), fmt_ci(ci))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "1-Sample Z-Test".into(),
                    headers: vec!["N".into(), "Mean".into(), "Known σ".into(), "SE".into(), "z".into(), "p-value".into(), format!("{pct}% CI")],
                    rows: vec![vec![serde_json::json!(n), serde_json::json!(m), serde_json::json!(sigma), serde_json::json!(round4(se)), serde_json::json!(round4(z)), serde_json::json!(round4(pv)), serde_json::json!(fmt_ci(ci))]],
                }],
                charts: vec![], r_code: format!("z <- ({m} - {mu0}) / ({sigma} / sqrt({n}))\nc(z = z, p = {r_p})"), spss_syntax: String::new(), save_columns: None,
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
            let dir = direction_clause(alt, reject, "The mean", &format!("μ₀ = {mu0}"));
            Ok(AnalysisResult {
                title: "Summarized 1-Sample t-Test".into(),
                decision: format!("t({}) = {t:.4}, p = {pv:.4} → {}.{dir}", n - 1, if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("t({}) = {t:.2}, {}, d = {d:.2}, {pct}% Diff CI {}.{dir}", n - 1, fmt_p_apa(pv), fmt_ci(ci))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "Summarized 1-Sample t-Test".into(),
                    headers: vec!["N".into(), "Mean".into(), "SD".into(), "SE".into(), "t".into(), "df".into(), "p-value".into(), format!("{pct}% Diff CI"), "Cohen's d".into()],
                    rows: vec![vec![serde_json::json!(n), serde_json::json!(m), serde_json::json!(sd), serde_json::json!(round4(se)), serde_json::json!(round4(t)), serde_json::json!(n - 1), serde_json::json!(round4(pv)), serde_json::json!(fmt_ci(ci)), serde_json::json!(round4(d))]],
                }],
                charts: vec![], r_code: format!("t <- ({m} - {mu0}) / ({sd} / sqrt({n}))\nc(t = t, df = {n} - 1, p = {})", r_t_p(alt, &format!("{n} - 1"))), spss_syntax: String::new(), save_columns: None,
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
            let dir = direction_clause(alt, reject, "The mean of group 1", "the mean of group 2");
            Ok(AnalysisResult {
                title: "Summarized 2-Sample t-Test".into(),
                decision: format!("Welch t({df_w:.1}) = {t_w:.4}, p = {p_w:.4} → {}.{dir}", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("Welch t({df_w:.1}) = {t_w:.2}, {}, d = {d:.2}.{dir}", fmt_p_apa(p_w))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "Summarized 2-Sample t-Test (Student & Welch)".into(),
                    headers: vec!["Method", "Mean Diff", "SE", "t", "df", "p-value", "Cohen's d"].into_iter().map(String::from).collect(),
                    rows: vec![
                        vec![serde_json::json!("Equal variances (Student)"), serde_json::json!(round4(diff)), serde_json::json!(round4(se_eq)), serde_json::json!(round4(t_eq)), serde_json::json!(df_eq as usize), serde_json::json!(round4(p_eq)), serde_json::json!(round4(d))],
                        vec![serde_json::json!("Unequal variances (Welch)"), serde_json::json!(round4(diff)), serde_json::json!(round4(se_w)), serde_json::json!(round4(t_w)), serde_json::json!((df_w * 100.0).round() / 100.0), serde_json::json!(round4(p_w)), serde_json::json!(round4(d))],
                    ],
                }],
                charts: vec![], r_code: format!(
                    "n <- c({n1}, {n2}); m <- c({m1}, {m2}); s <- c({s1}, {s2})\n# Welch\nse <- sqrt(sum(s^2 / n)); df <- se^4 / sum((s^2 / n)^2 / (n - 1)); t <- (m[1] - m[2]) / se\nc(t = t, df = df, p = {rp})\n# Student (equal variances)\ndf <- sum(n) - 2; sp <- sqrt(sum((n - 1) * s^2) / df); t <- (m[1] - m[2]) / (sp * sqrt(sum(1 / n)))\nc(t = t, df = df, p = {rp})",
                    rp = r_t_p(alt, "df")
                ), spss_syntax: String::new(), save_columns: None,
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
            let dir = direction_clause(alt, reject, "The proportion", &format!("p₀ = {p0}"));
            Ok(AnalysisResult {
                title: "Summarized 1-Proportion Test".into(),
                decision: format!("p̂ = {ph:.4} ({x}/{n}), Exact p = {exact_p:.4} → {}.{dir}", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("p̂ = {ph:.3} ({x}/{n}), exact binomial {}, {pct}% Wilson CI [{:.3}, {:.3}].{dir}", fmt_p_apa(exact_p), center - half, center + half)),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "1-Proportion Exact Test".into(),
                    headers: vec!["X".into(), "N".into(), "p̂".into(), format!("{pct}% Wilson CI"), "z".into(), "Exact p-value".into()],
                    rows: vec![vec![serde_json::json!(x), serde_json::json!(n), serde_json::json!(round4(ph)), serde_json::json!(format!("[{:.4}, {:.4}]", center - half, center + half)), serde_json::json!(round4(z)), serde_json::json!(round4(exact_p))]],
                }],
                charts: vec![], r_code: format!("binom.test({x}, {n}, p = {p0}, {}, conf.level = {})  # app shows the Wilson CI: prop.test({x}, {n}, conf.level = {}, correct = FALSE)$conf.int", r_alternative(alt), round4(1.0 - alpha), round4(1.0 - alpha)), spss_syntax: String::new(), save_columns: None,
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
            let dir = direction_clause(alt, reject, "The proportion in group 1", "the proportion in group 2");
            Ok(AnalysisResult {
                title: "Summarized 2-Proportions Test".into(),
                decision: format!("p₁ − p₂ = {diff:.4}, z = {z:.4}, p = {pv:.4} → {}.{dir}", if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("Two-proportion z-test: z = {z:.2}, {}, Δp = {diff:.3}.{dir}", fmt_p_apa(pv))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "2-Proportions Pooled z-Test".into(),
                    headers: vec!["p₁", "p₂", "Diff (p₁−p₂)", "z", "p-value"].into_iter().map(String::from).collect(),
                    rows: vec![vec![serde_json::json!(round4(p1)), serde_json::json!(round4(p2)), serde_json::json!(round4(diff)), serde_json::json!(round4(z)), serde_json::json!(round4(pv))]],
                }],
                charts: vec![], r_code: format!("prop.test(c({x1}, {x2}), c({n1}, {n2}), {}, conf.level = {}, correct = FALSE)  # z = sign(p1 - p2) * sqrt(X-squared)", r_alternative(alt), round4(1.0 - alpha)), spss_syntax: String::new(), save_columns: None,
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
            let dir = direction_clause(alt, reject, "The variance", &format!("σ₀² = {}", round4(s0 * s0)));
            Ok(AnalysisResult {
                title: "Summarized 1-Variance Test".into(),
                decision: format!("χ²({}) = {chi2:.4}, p = {pv:.4} → {}.{dir}", n - 1, if reject { "Reject H₀" } else { "Fail to reject H₀" }),
                apa: Some(format!("χ²({}) = {chi2:.2}, {}.{dir}", n - 1, fmt_p_apa(pv))),
                reject_h0: Some(reject),
                decision_tone: None,
                tables: vec![StatTable {
                    caption: "1-Variance Chi-Square Test".into(),
                    headers: vec!["N", "SD (s)", "Variance", "χ²", "df", "p-value"].into_iter().map(String::from).collect(),
                    rows: vec![vec![serde_json::json!(n), serde_json::json!(round4(sd)), serde_json::json!(round4(sd * sd)), serde_json::json!(round4(chi2)), serde_json::json!(n - 1), serde_json::json!(round4(pv))]],
                }],
                charts: vec![], r_code: format!(
                    "chi2 <- ({n} - 1) * {sd}^2 / {s0}^2\nc(chi2 = chi2, p = {})",
                    match alt {
                        "greater" => format!("pchisq(chi2, {n} - 1, lower.tail = FALSE)"),
                        "less" => format!("pchisq(chi2, {n} - 1)"),
                        _ => format!("2 * min(pchisq(chi2, {n} - 1), pchisq(chi2, {n} - 1, lower.tail = FALSE))"),
                    }
                ), spss_syntax: String::new(), save_columns: None,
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
    let name_groups = |s: &str| s.replace("in group 1", &format!("in {l1}")).replace("in group 2", &format!("in {l2}"));
    res.decision = name_groups(&res.decision);
    res.apa = res.apa.map(|a| name_groups(&a));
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
