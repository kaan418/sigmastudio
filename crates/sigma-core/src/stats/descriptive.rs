use crate::dataset::{Dataset, VarType};
use crate::stats::{
    fmt_p_apa, kurtosis_unbiased, mean, quantile, round2, round4, sample_var, skewness_unbiased,
    AnalysisResult, ChartSpec, StatTable,
};
use statrs::distribution::{Binomial, DiscreteCDF, ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use std::collections::{BTreeMap, HashMap};

pub fn descriptives(ds: &Dataset, cols: &[String]) -> Result<AnalysisResult, String> {
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable.".into());
    }
    let mut rows = Vec::new();
    for col in cols {
        let xs = ds.numeric_values(col)?;
        if xs.len() < 2 {
            return Err(format!("'{col}' requires at least 2 valid numeric values."));
        }
        let mut sorted = xs.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let n = xs.len();
        let m = mean(&xs);
        let var = sample_var(&xs);
        let sd = var.sqrt();
        let se = sd / (n as f64).sqrt();
        let q1 = quantile(&sorted, 0.25);
        let med = quantile(&sorted, 0.5);
        let q3 = quantile(&sorted, 0.75);
        let skew = skewness_unbiased(&xs).map(round4);
        let kurt = kurtosis_unbiased(&xs).map(round4);

        rows.push(vec![
            serde_json::json!(col),
            serde_json::json!(n),
            serde_json::json!(ds.n_rows.saturating_sub(n)),
            serde_json::json!(round4(sorted[0])),
            serde_json::json!(round4(sorted[n - 1])),
            serde_json::json!(round4(m)),
            serde_json::json!(round4(se)),
            serde_json::json!(round4(sd)),
            serde_json::json!(round4(var)),
            serde_json::json!(round4(med)),
            serde_json::json!(round4(q1)),
            serde_json::json!(round4(q3)),
            serde_json::json!(round4(q3 - q1)),
            serde_json::json!(skew),
            serde_json::json!(kurt),
        ]);
    }

    let c_list = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    Ok(AnalysisResult {
        title: format!("Descriptives — {}", cols.join(", ")),
        decision: format!("Computed descriptive statistics for {} variable(s).", cols.len()),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables: vec![StatTable {
            caption: "Descriptive Statistics".into(),
            headers: vec![
                "Variable", "N", "Missing", "Min", "Max", "Mean", "SE Mean", "SD", "Variance",
                "Median", "Q1", "Q3", "IQR", "Skewness", "Kurtosis",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            rows,
        }],
        charts: vec![],
        r_code: format!(
            "cols <- c({c_list})\nsummary(data[, cols, drop = FALSE])\nsapply(data[, cols, drop = FALSE], sd, na.rm = TRUE)"
        ),
        spss_syntax: format!(
            "DESCRIPTIVES VARIABLES={}\n  /STATISTICS=MEAN STDDEV VARIANCE MIN MAX KURTOSIS SKEWNESS.",
            cols.join(" ")
        ),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn frequencies(ds: &Dataset, cols: &[String], chart_type: &str) -> Result<AnalysisResult, String> {
    if cols.is_empty() {
        return Err("Select at least 1 variable.".into());
    }
    let mut tables = Vec::new();
    let mut charts = Vec::new();

    for col in cols {
        let vals = ds.labeled_values(col)?;
        let total = vals.len();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut valid_n = 0usize;
        for s in vals.into_iter().flatten() {
            *counts.entry(s).or_insert(0) += 1;
            valid_n += 1;
        }
        let mut entries: Vec<(String, usize)> = counts.into_iter().collect();
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| crate::dataset::compare_levels(&a.0, &b.0)));

        let mut rows = Vec::new();
        let mut cum = 0.0;
        let mut labels_x = Vec::new();
        let mut vals_y = Vec::new();
        for (val, cnt) in &entries {
            let pct = if total > 0 { *cnt as f64 / total as f64 * 100.0 } else { 0.0 };
            let vpct = if valid_n > 0 { *cnt as f64 / valid_n as f64 * 100.0 } else { 0.0 };
            cum += vpct;
            labels_x.push(val.clone());
            vals_y.push(*cnt);
            rows.push(vec![
                serde_json::json!(val),
                serde_json::json!(cnt),
                serde_json::json!(round2(pct)),
                serde_json::json!(round2(vpct)),
                serde_json::json!(round2(cum.min(100.0))),
            ]);
        }
        rows.push(vec![
            serde_json::json!("Total (Valid)"),
            serde_json::json!(valid_n),
            serde_json::json!(if total > 0 { round2(valid_n as f64 / total as f64 * 100.0) } else { 0.0 }),
            serde_json::json!(100.0),
            serde_json::json!(""),
        ]);

        tables.push(StatTable {
            caption: format!("{col} (Valid: {valid_n}, Missing: {})", total - valid_n),
            headers: vec!["Value", "Frequency", "Percent (%)", "Valid Percent (%)", "Cumulative (%)"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows,
        });

        if chart_type == "bar" || chart_type == "pie" {
            charts.push(ChartSpec {
                title: format!("{col} — Frequencies"),
                chart_type: chart_type.to_string(),
                payload: serde_json::json!({ "labels": labels_x, "values": vals_y }),
            });
        }
    }

    Ok(AnalysisResult {
        title: format!("Frequencies — {}", cols.join(", ")),
        decision: format!("Generated frequency distributions for {} variable(s).", cols.len()),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables,
        charts,
        r_code: cols
            .iter()
            .map(|c| format!("table(data[[\"{c}\"]]); prop.table(table(data[[\"{c}\"]])) * 100"))
            .collect::<Vec<_>>()
            .join("\n"),
        spss_syntax: format!("FREQUENCIES VARIABLES={}\n  /ORDER=ANALYSIS.", cols.join(" ")),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// Anderson-Darling statistic A² and Stephens p-value for normality.
pub(crate) fn anderson_darling_norm(sorted: &[f64]) -> (f64, f64) {
    let n = sorted.len();
    let m = mean(sorted);
    let sd = sample_var(sorted).sqrt();
    if sd <= 0.0 {
        return (0.0, 1.0);
    }
    let norm = Normal::standard();
    let mut s = 0.0;
    for i in 0..n {
        let z1 = (sorted[i] - m) / sd;
        let z2 = (sorted[n - 1 - i] - m) / sd;
        let f1 = norm.cdf(z1).clamp(1e-15, 1.0 - 1e-15);
        let f2 = norm.cdf(z2).clamp(1e-15, 1.0 - 1e-15);
        s += (2 * (i + 1) - 1) as f64 * (f1.ln() + (1.0 - f2).ln());
    }
    let a2 = -(n as f64) - s / n as f64;
    let nf = n as f64;
    let a2_star = a2 * (1.0 + 0.75 / nf + 2.25 / (nf * nf));
    let p = if a2_star >= 0.6 {
        (1.2937 - 5.709 * a2_star + 0.0186 * a2_star * a2_star).exp()
    } else if a2_star >= 0.34 {
        (0.9177 - 4.279 * a2_star - 1.38 * a2_star * a2_star).exp()
    } else if a2_star > 0.2 {
        1.0 - (-8.318 + 42.796 * a2_star - 59.938 * a2_star * a2_star).exp()
    } else {
        1.0 - (-13.436 + 101.14 * a2_star - 223.73 * a2_star * a2_star).exp()
    };
    (a2, p.clamp(0.0, 1.0))
}

/// Shapiro-Wilk W and p-value (Royston AS R94 approximation, accurate for 3 <= n <= 5000).
pub(crate) fn shapiro_wilk(sorted: &[f64]) -> (f64, f64) {
    let n = sorted.len().min(5000);
    if n < 3 {
        return (1.0, 1.0);
    }
    let xs = &sorted[..n];
    let norm = Normal::standard();
    let nf = n as f64;

    let mut m_vec = Vec::with_capacity(n);
    for i in 1..=n {
        let p = (i as f64 - 0.375) / (nf + 0.25);
        m_vec.push(norm.inverse_cdf(p));
    }
    let m_sq: f64 = m_vec.iter().map(|v| v * v).sum();
    let u = 1.0 / nf.sqrt();

    let mut a = vec![0.0; n];
    let c_n = m_vec[n - 1] / m_sq.sqrt();
    let a_n = -2.706056 * u.powi(5) + 4.434685 * u.powi(4) - 2.071190 * u.powi(3)
        - 0.147981 * u.powi(2) + 0.221157 * u + c_n;
    a[n - 1] = a_n;
    a[0] = -a_n;

    if n >= 6 {
        let c_n1 = m_vec[n - 2] / m_sq.sqrt();
        let a_n1 = -3.582633 * u.powi(5) + 5.682633 * u.powi(4) - 1.752461 * u.powi(3)
            - 0.293762 * u.powi(2) + 0.042981 * u + c_n1;
        a[n - 2] = a_n1;
        a[1] = -a_n1;
        let phi = (m_sq - 2.0 * m_vec[n - 1].powi(2) - 2.0 * m_vec[n - 2].powi(2))
            / (1.0 - 2.0 * a_n * a_n - 2.0 * a_n1 * a_n1);
        let sqrt_phi = phi.max(1e-12).sqrt();
        for i in 2..(n - 2) {
            a[i] = m_vec[i] / sqrt_phi;
        }
    } else {
        let phi = (m_sq - 2.0 * m_vec[n - 1].powi(2)) / (1.0 - 2.0 * a_n * a_n);
        let sqrt_phi = phi.max(1e-12).sqrt();
        for i in 1..(n - 1) {
            a[i] = m_vec[i] / sqrt_phi;
        }
    }

    let x_bar = mean(xs);
    let ss: f64 = xs.iter().map(|x| (x - x_bar).powi(2)).sum();
    if ss <= 0.0 {
        return (1.0, 1.0);
    }
    let num: f64 = a.iter().zip(xs.iter()).map(|(ai, xi)| ai * xi).sum();
    let w = ((num * num) / ss).clamp(0.0, 1.0);

    let p = if n == 3 {
        let val = (w.sqrt().clamp(-1.0, 1.0).asin() - 1.0471975511965976) * 6.0 / std::f64::consts::PI;
        val.clamp(0.0, 1.0)
    } else if n <= 11 {
        let g = -2.273 + 0.459 * nf;
        let y = -(g - (1.0 - w).max(1e-15).ln()).max(1e-15).ln();
        let mu = 0.5440 - 0.39978 * nf + 0.025054 * nf * nf - 0.0006714 * nf.powi(3);
        let sigma = (1.3822 - 0.77857 * nf + 0.062767 * nf * nf - 0.0020322 * nf.powi(3)).exp();
        1.0 - norm.cdf((y - mu) / sigma)
    } else {
        let ln_n = nf.ln();
        let y = (1.0 - w).max(1e-15).ln();
        let mu = -1.5861 - 0.31082 * ln_n - 0.083751 * ln_n.powi(2) + 0.0038915 * ln_n.powi(3);
        let sigma = (-0.4803 - 0.082676 * ln_n + 0.0030302 * ln_n.powi(2)).exp();
        1.0 - norm.cdf((y - mu) / sigma)
    };
    (w, p.clamp(0.0, 1.0))
}

fn ks_norm(sorted: &[f64]) -> (f64, f64) {
    let n = sorted.len();
    let m = mean(sorted);
    let sd = sample_var(sorted).sqrt();
    if sd <= 0.0 {
        return (0.0, 1.0);
    }
    let norm = Normal::standard();
    let nf = n as f64;
    let mut d = 0.0_f64;
    for (i, &x) in sorted.iter().enumerate() {
        let f = norm.cdf((x - m) / sd);
        let d_plus = (i + 1) as f64 / nf - f;
        let d_minus = f - i as f64 / nf;
        d = d.max(d_plus).max(d_minus);
    }
    (d, lilliefors_p(d, nf))
}

/// Lilliefors p-value for the K-S distance when mean and SD are estimated from the sample
/// (Dallal & Wilkinson 1986; Stephens 1974 modified statistic for p > .10), as in `nortest::lillie.test`.
fn lilliefors_p(d: f64, n: f64) -> f64 {
    let (kd, nd) = if n <= 100.0 { (d, n) } else { (d * (n / 100.0).powf(0.49), 100.0) };
    let p = (-7.01256 * kd * kd * (nd + 2.78019) + 2.99587 * kd * (nd + 2.78019).sqrt() - 0.122119
        + 0.974598 / nd.sqrt()
        + 1.67997 / nd)
        .exp();
    if p <= 0.1 {
        return p;
    }
    let k = (n.sqrt() - 0.01 + 0.85 / n.sqrt()) * d;
    let poly = |c: [f64; 5]| c.iter().rev().fold(0.0, |acc, &ci| acc * k + ci);
    let p = if k <= 0.302 {
        1.0
    } else if k <= 0.5 {
        poly([2.76773, -19.828315, 80.709644, -138.55152, 81.218052])
    } else if k <= 0.9 {
        poly([-4.901232, 40.662806, -97.490286, 94.029866, -32.355711])
    } else if k <= 1.31 {
        poly([6.198765, -19.558097, 23.186922, -12.234627, 2.423045])
    } else {
        0.0
    };
    p.clamp(0.0, 1.0)
}

pub fn normality(ds: &Dataset, col: &str, alpha: f64) -> Result<AnalysisResult, String> {
    let xs = ds.numeric_values(col)?;
    if xs.len() < 3 {
        return Err("Normality tests require at least 3 valid numeric values.".into());
    }
    let mut sorted = xs.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    if sorted[0] == sorted[n - 1] {
        return Err(format!("Every value of '{col}' is the same, so normality cannot be tested."));
    }
    let (sw_w, sw_p) = shapiro_wilk(&sorted);
    let (ad_a2, ad_p) = anderson_darling_norm(&sorted);
    let (ks_d, ks_p) = ks_norm(&sorted);
    let sw_ok = sw_p >= alpha;
    let ad_ok = ad_p >= alpha;
    let ks_ok = ks_p >= alpha;

    let norm = Normal::standard();
    let m = mean(&sorted);
    let sd = sample_var(&sorted).sqrt();
    let qq_x: Vec<f64> = (1..=n)
        .map(|i| norm.inverse_cdf((i as f64 - 0.375) / (n as f64 + 0.25)))
        .collect();
    let qq_line: Vec<f64> = qq_x.iter().map(|&z| m + sd * z).collect();

    Ok(AnalysisResult {
        title: format!("Explore & Normality — {col}"),
        decision: format!(
            "Shapiro-Wilk (W = {sw_w:.4}, p = {sw_p:.4}) and Anderson-Darling (A² = {ad_a2:.4}, p = {ad_p:.4}): {}",
            if sw_ok && ad_ok {
                "Normality assumption is not violated (parametric tests appropriate)."
            } else {
                "Significant departure from normality detected (consider nonparametric tests)."
            }
        ),
        apa: Some(format!(
            "Normality of {col} was assessed via Shapiro-Wilk (W = {sw_w:.4}, {}) and Anderson-Darling (A² = {ad_a2:.4}, {}).",
            fmt_p_apa(sw_p),
            fmt_p_apa(ad_p)
        )),
        reject_h0: Some(!(sw_ok && ad_ok)),
        decision_tone: Some(if sw_ok && ad_ok { "positive" } else { "warning" }.into()),
        tables: vec![StatTable {
            caption: "Tests of Normality".into(),
            headers: vec!["Test", "Statistic", "df", "p-value", "Result"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: vec![
                vec![serde_json::json!("Shapiro-Wilk (W)"), serde_json::json!(round4(sw_w)), serde_json::json!(n), serde_json::json!(round4(sw_p)), serde_json::json!(if sw_ok { "Normal" } else { "Non-Normal" })],
                vec![serde_json::json!("Anderson-Darling (A²)"), serde_json::json!(round4(ad_a2)), serde_json::json!(n), serde_json::json!(round4(ad_p)), serde_json::json!(if ad_ok { "Normal" } else { "Non-Normal" })],
                vec![serde_json::json!("Kolmogorov-Smirnov (Lilliefors)"), serde_json::json!(round4(ks_d)), serde_json::json!(n), serde_json::json!(round4(ks_p)), serde_json::json!(if ks_ok { "Normal" } else { "Non-Normal" })],
            ],
        }],
        charts: vec![
            ChartSpec {
                title: format!("{col} — Histogram"),
                chart_type: "histogram".into(),
                payload: serde_json::json!({ "values": xs, "mean": m }),
            },
            ChartSpec {
                title: format!("{col} — Normal Q-Q Plot"),
                chart_type: "qq".into(),
                payload: serde_json::json!({ "x": qq_x, "y": sorted, "line": qq_line }),
            },
        ],
        r_code: format!("x <- na.omit(data[[\"{col}\"]])\nshapiro.test(x)\nnortest::ad.test(x); nortest::lillie.test(x)\nqqnorm(x); qqline(x, col = \"red\")"),
        spss_syntax: format!("EXAMINE VARIABLES={col}\n  /PLOT BOXPLOT HISTOGRAM NPPLOT\n  /STATISTICS DESCRIPTIVES."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn graphical_summary(ds: &Dataset, col: &str, alpha: f64) -> Result<AnalysisResult, String> {
    let xs = ds.numeric_values(col)?;
    if xs.len() < 4 {
        return Err("Graphical Summary requires at least 4 valid numeric values.".into());
    }
    let mut sorted = xs.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let m = mean(&sorted);
    let var = sample_var(&sorted);
    let sd = var.sqrt();
    let se = sd / (n as f64).sqrt();
    let q1 = quantile(&sorted, 0.25);
    let med = quantile(&sorted, 0.5);
    let q3 = quantile(&sorted, 0.75);
    if sorted[0] == sorted[n - 1] {
        return Err(format!("Every value of '{col}' is the same, so there is no distribution to summarize."));
    }
    let skew = skewness_unbiased(&sorted).unwrap_or(0.0);
    let kurt = kurtosis_unbiased(&sorted).unwrap_or(0.0);
    let (ad_a2, ad_p) = anderson_darling_norm(&sorted);

    let t_dist = StudentsT::new(0.0, 1.0, (n - 1) as f64).map_err(|e| e.to_string())?;
    let tc = t_dist.inverse_cdf(1.0 - alpha / 2.0);
    let mean_ci = (m - tc * se, m + tc * se);

    let c_lo = crate::stats::chi2_quantile(alpha / 2.0, (n - 1) as f64);
    let c_hi = crate::stats::chi2_quantile(1.0 - alpha / 2.0, (n - 1) as f64);
    let sd_ci = ((((n - 1) as f64 * var) / c_hi).sqrt(), (((n - 1) as f64 * var) / c_lo).sqrt());

    // Distribution-free median CI: the narrowest symmetric order statistics with coverage ≥ 1 − α.
    let bin = Binomial::new(0.5, n as u64).map_err(|e| e.to_string())?;
    let mut j = 0usize;
    while j + 1 < n / 2 && bin.cdf(j as u64 + 1) <= alpha / 2.0 {
        j += 1;
    }
    let med_ci = (sorted[j], sorted[n - 1 - j]);
    let pct = crate::stats::ci_level(alpha);

    Ok(AnalysisResult {
        title: format!("Graphical Summary — {col}"),
        decision: format!(
            "Anderson-Darling Normality Test: A² = {ad_a2:.4}, p = {ad_p:.4} → {}.",
            if ad_p >= alpha { "Normal distribution assumption holds" } else { "Departure from normality detected" }
        ),
        apa: Some(format!(
            "{col} (N = {n}): M = {m:.2} ({pct}% CI [{:.2}, {:.2}]), SD = {sd:.2}, Median = {med:.2}.",
            mean_ci.0, mean_ci.1
        )),
        reject_h0: Some(ad_p < alpha),
        decision_tone: Some(if ad_p >= alpha { "positive" } else { "warning" }.into()),
        tables: vec![StatTable {
            caption: format!("Graphical Summary — {col}"),
            headers: vec!["Metric".into(), "Value".into()],
            rows: vec![
                vec![serde_json::json!("Anderson-Darling (A² / p)"), serde_json::json!(format!("A² = {ad_a2:.4} (p = {ad_p:.4})"))],
                vec![serde_json::json!("N / Mean / SD"), serde_json::json!(format!("{n} / {m:.4} / {sd:.4}"))],
                vec![serde_json::json!("Variance / Skewness / Kurtosis"), serde_json::json!(format!("{var:.2} / {skew:.4} / {kurt:.4}"))],
                vec![serde_json::json!("Min / Q1 / Median / Q3 / Max"), serde_json::json!(format!("{:.2} / {q1:.2} / {med:.2} / {q3:.2} / {:.2}", sorted[0], sorted[n - 1]))],
                vec![serde_json::json!(format!("{pct}% CI for Mean")), serde_json::json!(format!("[{:.4}, {:.4}]", mean_ci.0, mean_ci.1))],
                vec![serde_json::json!(format!("{pct}% CI for Median")), serde_json::json!(format!("[{:.4}, {:.4}]", med_ci.0, med_ci.1))],
                vec![serde_json::json!(format!("{pct}% CI for SD")), serde_json::json!(format!("[{:.4}, {:.4}]", sd_ci.0, sd_ci.1))],
            ],
        }],
        charts: vec![
            ChartSpec {
                title: format!("{col} — Histogram"),
                chart_type: "histogram".into(),
                payload: serde_json::json!({ "values": xs, "mean": m }),
            },
            ChartSpec {
                title: format!("{col} — Boxplot"),
                chart_type: "boxplot".into(),
                payload: serde_json::json!({ "groups": [{ "name": col, "values": xs }] }),
            },
        ],
        r_code: format!("x <- sort(na.omit(data[[\"{col}\"]])); n <- length(x); a <- {alpha}\nsummary(x); sd(x); t.test(x, conf.level = 1 - a)$conf.int\nsqrt((n - 1) * var(x) / qchisq(c(1 - a / 2, a / 2), n - 1))  # CI for SD\nj <- max(1, sum(pbinom(0:n, n, 0.5) <= a / 2)); x[c(j, n + 1 - j)]       # CI for median\nnortest::ad.test(x)"),
        spss_syntax: format!("EXAMINE VARIABLES={col} /STATISTICS DESCRIPTIVES /PLOT HISTOGRAM BOXPLOT."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn ratio_stats(
    ds: &Dataset,
    num_col: &str,
    den_col: &str,
    grp_col: Option<&str>,
) -> Result<AnalysisResult, String> {
    let n_idx = ds.col_index(num_col).ok_or_else(|| format!("Column not found: {num_col}"))?;
    let d_idx = ds.col_index(den_col).ok_or_else(|| format!("Column not found: {den_col}"))?;
    let g_idx = grp_col.and_then(|g| ds.col_index(g));

    let mut groups: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    let mut all_pairs: Vec<(f64, f64)> = Vec::new();
    for r in 0..ds.n_rows {
        if let (Some(nv), Some(dv)) = (ds.valid_numeric_at(n_idx, r), ds.valid_numeric_at(d_idx, r)) {
            if dv != 0.0 {
                all_pairs.push((nv, dv));
                if let Some(gi) = g_idx {
                    let gr = ds.columns[gi].raw_string(r);
                    if !gr.is_empty() && !ds.variables[gi].is_missing_code(&gr) {
                        let gl = ds.variables[gi].format_label(&gr).unwrap_or(&gr).to_string();
                        groups.entry(gl).or_default().push((nv, dv));
                    }
                }
            }
        }
    }
    if all_pairs.len() < 2 {
        return Err("Ratio statistics require at least 2 valid observations with non-zero denominator.".into());
    }
    let mut groups: Vec<(String, Vec<(f64, f64)>)> = groups.into_iter().collect();
    groups.sort_by(|a, b| crate::dataset::compare_levels(&a.0, &b.0));

    let calc = |label: &str, pairs: &[(f64, f64)]| -> Vec<serde_json::Value> {
        let ratios: Vec<f64> = pairs.iter().map(|(n, d)| n / d).collect();
        let mut s = ratios.clone();
        s.sort_by(|a, b| a.total_cmp(b));
        let med = quantile(&s, 0.5);
        let mr = mean(&ratios);
        let sum_d: f64 = pairs.iter().map(|(_, d)| d).sum();
        let wm = if sum_d != 0.0 { pairs.iter().map(|(n, _)| n).sum::<f64>() / sum_d } else { f64::NAN };
        let prd = if wm.is_finite() && wm != 0.0 { mr / wm } else { f64::NAN };
        let aad = mean(&ratios.iter().map(|r| (r - med).abs()).collect::<Vec<_>>());
        let cod = if med != 0.0 { aad / med * 100.0 } else { f64::NAN };
        let cov = if med != 0.0 {
            (mean(&ratios.iter().map(|r| (r - med).powi(2)).collect::<Vec<_>>()).sqrt() / med) * 100.0
        } else {
            f64::NAN
        };
        vec![
            serde_json::json!(label),
            serde_json::json!(pairs.len()),
            serde_json::json!(round4(mr)),
            serde_json::json!(round4(wm)),
            serde_json::json!(round4(med)),
            serde_json::json!(round4(prd)),
            serde_json::json!(round2(cod)),
            serde_json::json!(round2(cov)),
        ]
    };

    let mut rows = Vec::new();
    for (g, pairs) in &groups {
        rows.push(calc(g, pairs));
    }
    rows.push(calc("Overall", &all_pairs));

    Ok(AnalysisResult {
        title: format!("Ratio Statistics — {num_col} / {den_col}"),
        decision: format!("Computed ratio dispersion statistics (PRD, COD, Median COV) across {} observations.", all_pairs.len()),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables: vec![StatTable {
            caption: format!("Ratio Statistics ({num_col} / {den_col})"),
            headers: vec!["Group", "N", "Mean", "Weighted Mean", "Median", "PRD", "COD (%)", "Median COV (%)"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows,
        }],
        charts: vec![],
        r_code: format!("r <- data[[\"{num_col}\"]] / data[[\"{den_col}\"]]\nsummary(r)"),
        spss_syntax: format!("RATIO STATISTICS {num_col} WITH {den_col} /PRINT=MEAN MEDIAN PRD COD."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn means_report(ds: &Dataset, val_col: &str, grp_col: &str) -> Result<AnalysisResult, String> {
    let v_idx = ds.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
    let g_idx = ds.col_index(grp_col).ok_or_else(|| format!("Column not found: {grp_col}"))?;

    let mut groups: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut all_vals = Vec::new();
    for r in 0..ds.n_rows {
        let gr = ds.columns[g_idx].raw_string(r);
        if gr.is_empty() || ds.variables[g_idx].is_missing_code(&gr) {
            continue;
        }
        if let Some(v) = ds.valid_numeric_at(v_idx, r) {
            let gl = ds.variables[g_idx].format_label(&gr).unwrap_or(&gr).to_string();
            groups.entry(gl).or_default().push(v);
            all_vals.push(v);
        }
    }
    if all_vals.len() < 2 || groups.is_empty() {
        return Err("Not enough valid grouped observations.".into());
    }
    let mut groups: Vec<(String, Vec<f64>)> = groups.into_iter().collect();
    groups.sort_by(|a, b| crate::dataset::compare_levels(&a.0, &b.0));

    let mut rows = Vec::new();
    let mut labels = Vec::new();
    let mut g_means = Vec::new();
    for (name, vals) in &groups {
        let m = mean(vals);
        let sd = sample_var(vals).sqrt();
        let mut s = vals.clone();
        s.sort_by(|a, b| a.total_cmp(b));
        labels.push(name.clone());
        g_means.push(round4(m));
        rows.push(vec![
            serde_json::json!(name),
            serde_json::json!(vals.len()),
            serde_json::json!(round4(m)),
            serde_json::json!((vals.len() > 1).then(|| round4(sd))),
            serde_json::json!(round4(quantile(&s, 0.5))),
        ]);
    }
    let grand = mean(&all_vals);
    rows.push(vec![
        serde_json::json!("Total"),
        serde_json::json!(all_vals.len()),
        serde_json::json!(round4(grand)),
        serde_json::json!(round4(sample_var(&all_vals).sqrt())),
        serde_json::json!(round4(crate::stats::median(&all_vals))),
    ]);

    let ss_b: f64 = groups.iter().map(|(_, g)| g.len() as f64 * (mean(g) - grand).powi(2)).sum();
    let ss_t: f64 = all_vals.iter().map(|x| (x - grand).powi(2)).sum();
    let ss_w = (ss_t - ss_b).max(0.0);
    let eta_sq = if ss_t > 0.0 { ss_b / ss_t } else { 0.0 };
    let k = groups.len();
    let mut tables = vec![StatTable {
        caption: format!("Report: {val_col} by {grp_col}"),
        headers: vec!["Group", "N", "Mean", "SD", "Median"].into_iter().map(String::from).collect(),
        rows,
    }];
    if k >= 2 && all_vals.len() > k {
        let df_b = (k - 1) as f64;
        let df_w = (all_vals.len() - k) as f64;
        let f_val = if ss_w > 0.0 { (ss_b / df_b) / (ss_w / df_w) } else { 0.0 };
        let f_dist = FisherSnedecor::new(df_b, df_w).map_err(|e| e.to_string())?;
        let p_val = 1.0 - f_dist.cdf(f_val);
        tables.push(StatTable {
            caption: "Measures of Association (ANOVA & Eta)".into(),
            headers: vec!["Relationship", "F", "p-value", "Eta (η)", "Eta-Squared (η²)"].into_iter().map(String::from).collect(),
            rows: vec![vec![
                serde_json::json!(format!("{val_col} * {grp_col}")),
                serde_json::json!(round4(f_val)),
                serde_json::json!(round4(p_val)),
                serde_json::json!(round4(eta_sq.sqrt())),
                serde_json::json!(round4(eta_sq)),
            ]],
        });
    }

    Ok(AnalysisResult {
        title: format!("Compare Means — {val_col} by {grp_col}"),
        decision: format!("Computed group means for {val_col} across {} groups (η² = {eta_sq:.4}).", k),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables,
        charts: vec![ChartSpec {
            title: format!("Group Means: {val_col} by {grp_col}"),
            chart_type: "bar".into(),
            payload: serde_json::json!({ "labels": labels, "values": g_means }),
        }],
        r_code: format!("aggregate(`{val_col}` ~ `{grp_col}`, data = data, FUN = mean)\nsummary(aov(`{val_col}` ~ factor(`{grp_col}`), data = data))"),
        spss_syntax: format!("MEANS TABLES={val_col} BY {grp_col} /STATISTICS ANOVA."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// Descriptive statistics with optional subgroup breakdown (e.g. by Cinsiyet: Erkek / Kadın).
pub fn descriptives_grouped(
    ds: &Dataset,
    cols: &[String],
    grp_col: Option<&str>,
) -> Result<AnalysisResult, String> {
    let Some(gc) = grp_col.filter(|s| !s.trim().is_empty()) else {
        return descriptives(ds, cols);
    };
    let groups = ds.split_by_column(gc)?;
    let mut all_tables = Vec::new();
    let mut all_charts = Vec::new();
    for (lbl, sub) in &groups {
        if let Ok(mut res) = descriptives(sub, cols) {
            for t in &mut res.tables {
                t.caption = format!("[{gc} = {lbl}] {}", t.caption);
                all_tables.push(t.clone());
            }
            for ch in &mut res.charts {
                ch.title = format!("[{gc} = {lbl}] {}", ch.title);
                all_charts.push(ch.clone());
            }
        }
    }
    if all_tables.is_empty() {
        return Err("No valid numeric data found in any subgroup.".into());
    }
    Ok(AnalysisResult {
        title: format!("Descriptive Statistics (Grouped by {gc})"),
        decision: format!(
            "Computed descriptive statistics for {} variable(s) broken down across {} groups of {gc}.",
            cols.len(),
            groups.len()
        ),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables: all_tables,
        charts: all_charts,
        r_code: format!(
            "split(data[, c({})], data[[\"{gc}\"]]) |> lapply(summary)",
            cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")
        ),
        spss_syntax: format!("SORT CASES BY {gc}.\nSPLIT FILE SEPARATE BY {gc}.\nDESCRIPTIVES VARIABLES={}.\nSPLIT FILE OFF.", cols.join(" ")),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

fn compute_mode(xs: &[f64]) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    let mut freq: BTreeMap<i64, (usize, f64)> = BTreeMap::new();
    for &x in xs {
        let key = (x * 10000.0).round() as i64;
        let entry = freq.entry(key).or_insert((0, x));
        entry.0 += 1;
    }
    freq.into_values()
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)))
        .map(|(_, v)| round4(v))
}

fn build_selected_stats_table(
    ds: &Dataset,
    cols: &[String],
    selected: &[String],
    caption: &str,
) -> Result<StatTable, String> {
    let has = |k: &str| selected.iter().any(|s| s == k);
    let mut headers: Vec<String> = vec!["Variable".into(), "N".into()];
    if has("missing") { headers.push("Missing".into()); }
    if has("min") { headers.push("Min".into()); }
    if has("max") { headers.push("Max".into()); }
    if has("range") { headers.push("Range".into()); }
    if has("sum") { headers.push("Sum".into()); }
    if has("mean") { headers.push("Mean".into()); }
    if has("se_mean") { headers.push("SE Mean".into()); }
    if has("std") { headers.push("SD".into()); }
    if has("var") { headers.push("Variance".into()); }
    if has("median") { headers.push("Median".into()); }
    if has("mode") { headers.push("Mode".into()); }
    if has("quartiles") {
        headers.push("Q1".into());
        headers.push("Q3".into());
    }
    if has("iqr") { headers.push("IQR".into()); }
    if has("skew") { headers.push("Skewness".into()); }
    if has("kurt") { headers.push("Kurtosis".into()); }

    let mut rows = Vec::new();
    for col in cols {
        let xs = ds.numeric_values(col)?;
        if xs.is_empty() {
            continue;
        }
        let mut sorted = xs.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let n = xs.len();
        let m = mean(&xs);
        let var = if n > 1 { sample_var(&xs) } else { 0.0 };
        let sd = var.sqrt();
        let se = sd / (n as f64).sqrt();
        let q1 = quantile(&sorted, 0.25);
        let med = quantile(&sorted, 0.5);
        let q3 = quantile(&sorted, 0.75);
        let sum_v: f64 = xs.iter().sum();

        let mut row = vec![serde_json::json!(col), serde_json::json!(n)];
        if has("missing") { row.push(serde_json::json!(ds.n_rows.saturating_sub(n))); }
        if has("min") { row.push(serde_json::json!(round4(sorted[0]))); }
        if has("max") { row.push(serde_json::json!(round4(sorted[n - 1]))); }
        if has("range") { row.push(serde_json::json!(round4(sorted[n - 1] - sorted[0]))); }
        if has("sum") { row.push(serde_json::json!(round4(sum_v))); }
        if has("mean") { row.push(serde_json::json!(round4(m))); }
        if has("se_mean") { row.push(serde_json::json!(round4(se))); }
        if has("std") { row.push(serde_json::json!(round4(sd))); }
        if has("var") { row.push(serde_json::json!(round4(var))); }
        if has("median") { row.push(serde_json::json!(round4(med))); }
        if has("mode") { row.push(serde_json::json!(compute_mode(&xs))); }
        if has("quartiles") {
            row.push(serde_json::json!(round4(q1)));
            row.push(serde_json::json!(round4(q3)));
        }
        if has("iqr") { row.push(serde_json::json!(round4(q3 - q1))); }
        if has("skew") { row.push(serde_json::json!(skewness_unbiased(&xs).map(round4))); }
        if has("kurt") { row.push(serde_json::json!(kurtosis_unbiased(&xs).map(round4))); }
        rows.push(row);
    }
    if rows.is_empty() {
        return Err("No valid numeric data found in selected variables.".into());
    }
    Ok(StatTable { caption: caption.into(), headers, rows })
}

pub fn descriptives_custom(
    ds: &Dataset,
    cols: &[String],
    grp_col: Option<&str>,
    metrics: Option<&[String]>,
) -> Result<AnalysisResult, String> {
    let Some(sel) = metrics.filter(|m| !m.is_empty()) else {
        return descriptives_grouped(ds, cols, grp_col);
    };
    if cols.is_empty() {
        return Err("Select at least 1 numeric variable.".into());
    }
    let mut tables = Vec::new();
    let title: String;
    let decision: String;
    if let Some(gc) = grp_col.filter(|s| !s.trim().is_empty()) {
        let groups = ds.split_by_column(gc)?;
        for (lbl, sub) in &groups {
            if let Ok(t) = build_selected_stats_table(sub, cols, sel, &format!("[{gc} = {lbl}] Descriptive Statistics")) {
                tables.push(t);
            }
        }
        if tables.is_empty() {
            return Err("No valid numeric data found in any subgroup.".into());
        }
        title = format!("Descriptive Statistics (Grouped by {gc})");
        decision = format!("Computed {} selected statistic(s) across {} groups of {gc}.", sel.len(), groups.len());
    } else {
        tables.push(build_selected_stats_table(ds, cols, sel, "Descriptive Statistics")?);
        title = format!("Descriptives — {}", cols.join(", "));
        decision = format!("Computed {} selected statistic(s) for {} variable(s).", sel.len(), cols.len());
    }

    let c_list = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    Ok(AnalysisResult {
        title,
        decision,
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables,
        charts: vec![],
        r_code: format!("summary(data[, c({c_list}), drop = FALSE])"),
        spss_syntax: format!("DESCRIPTIVES VARIABLES={} /STATISTICS=MEAN STDDEV MIN MAX.", cols.join(" ")),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn frequencies_custom(
    ds: &Dataset,
    cols: &[String],
    chart_type: &str,
    display_tables: bool,
    stats: Option<&[String]>,
    grp_col: Option<&str>,
) -> Result<AnalysisResult, String> {
    if cols.is_empty() {
        return Err("Select at least 1 variable.".into());
    }
    let run_one = |sub: &Dataset, prefix: &str| -> Result<(Vec<StatTable>, Vec<ChartSpec>), String> {
        let mut tables = Vec::new();
        let mut charts = Vec::new();
        if let Some(st) = stats.filter(|s| !s.is_empty()) {
            let cap = if prefix.is_empty() { "Statistics".to_string() } else { format!("{prefix} Statistics") };
            if let Ok(t) = build_selected_stats_table(sub, cols, st, &cap) {
                tables.push(t);
            }
        }
        let base = frequencies(sub, cols, if chart_type == "histogram" { "none" } else { chart_type })?;
        if display_tables {
            for mut t in base.tables {
                if !prefix.is_empty() {
                    t.caption = format!("{prefix} {}", t.caption);
                }
                tables.push(t);
            }
        }
        for mut ch in base.charts {
            if !prefix.is_empty() {
                ch.title = format!("{prefix} {}", ch.title);
            }
            charts.push(ch);
        }
        if chart_type == "histogram" {
            for col in cols {
                if let Ok(xs) = sub.numeric_values(col) {
                    if xs.len() >= 2 {
                        charts.push(ChartSpec {
                            title: if prefix.is_empty() {
                                format!("{col} — Histogram")
                            } else {
                                format!("{prefix} {col} — Histogram")
                            },
                            chart_type: "histogram".into(),
                            payload: serde_json::json!({ "values": xs }),
                        });
                    }
                }
            }
        }
        Ok((tables, charts))
    };

    let mut all_tables = Vec::new();
    let mut all_charts = Vec::new();
    let title: String;
    if let Some(gc) = grp_col.filter(|s| !s.trim().is_empty()) {
        for (lbl, sub) in ds.split_by_column(gc)? {
            let (ts, chs) = run_one(&sub, &format!("[{gc} = {lbl}]"))?;
            all_tables.extend(ts);
            all_charts.extend(chs);
        }
        title = format!("Frequencies (Grouped by {gc}) — {}", cols.join(", "));
    } else {
        let (ts, chs) = run_one(ds, "")?;
        all_tables = ts;
        all_charts = chs;
        title = format!("Frequencies — {}", cols.join(", "));
    }

    Ok(AnalysisResult {
        title,
        decision: format!("Generated frequency analysis for {} variable(s).", cols.len()),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables: all_tables,
        charts: all_charts,
        r_code: cols.iter().map(|c| format!("table(data[[\"{c}\"]])")).collect::<Vec<_>>().join("\n"),
        spss_syntax: format!("FREQUENCIES VARIABLES={} /ORDER=ANALYSIS.", cols.join(" ")),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ColumnPeek {
    pub name: String,
    pub label: String,
    pub is_numeric: bool,
    pub valid_n: usize,
    pub missing_n: usize,
    pub mean: Option<f64>,
    pub sd: Option<f64>,
    pub median: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub bins: Vec<usize>,
    pub top_cats: Vec<(String, usize)>,
}

pub fn column_quick_peek(ds: &Dataset, col: &str) -> Result<ColumnPeek, String> {
    let idx = ds.col_index(col).ok_or_else(|| format!("Column not found: {col}"))?;
    let meta = &ds.variables[idx];
    let has_val_labels = !meta.value_labels.is_empty();
    let is_num = meta.var_type == crate::dataset::VarType::Numeric && !has_val_labels;

    if is_num {
        let vals = ds.numeric_values(col)?;
        let valid_n = vals.len();
        let missing_n = ds.n_rows.saturating_sub(valid_n);
        if valid_n == 0 {
            return Ok(ColumnPeek {
                name: meta.name.clone(),
                label: meta.label.clone(),
                is_numeric: true,
                valid_n: 0,
                missing_n,
                mean: None,
                sd: None,
                median: None,
                min: None,
                max: None,
                bins: vec![],
                top_cats: vec![],
            });
        }
        let m = mean(&vals);
        let sd = if valid_n > 1 { sample_var(&vals).sqrt() } else { 0.0 };
        let med = crate::stats::median(&vals);
        let mn = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let mx = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let nb = 12usize;
        let mut bins = vec![0usize; nb];
        let step = if (mx - mn).abs() > 1e-12 { (mx - mn) / nb as f64 } else { 1.0 };
        for &v in &vals {
            let bi = (((v - mn) / step).floor() as usize).min(nb - 1);
            bins[bi] += 1;
        }
        Ok(ColumnPeek {
            name: meta.name.clone(),
            label: meta.label.clone(),
            is_numeric: true,
            valid_n,
            missing_n,
            mean: Some(round4(m)),
            sd: Some(round4(sd)),
            median: Some(round4(med)),
            min: Some(round4(mn)),
            max: Some(round4(mx)),
            bins,
            top_cats: vec![],
        })
    } else {
        let vals = ds.labeled_values(col)?;
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut valid_n = 0usize;
        for v in vals.into_iter().flatten() {
            valid_n += 1;
            *counts.entry(v).or_insert(0) += 1;
        }
        let missing_n = ds.n_rows.saturating_sub(valid_n);
        let mut top_cats: Vec<(String, usize)> = counts.into_iter().collect();
        top_cats.sort_by_key(|a| std::cmp::Reverse(a.1));
        top_cats.truncate(5);
        Ok(ColumnPeek {
            name: meta.name.clone(),
            label: meta.label.clone(),
            is_numeric: false,
            valid_n,
            missing_n,
            mean: None,
            sd: None,
            median: None,
            min: None,
            max: None,
            bins: vec![],
            top_cats,
        })
    }
}

/// Analyze missing-value rates per variable and joint missing-data patterns across rows.
/// Honors both system missing cells and user-defined missing codes.
pub fn missing_value_pattern(ds: &Dataset, cols: &[String]) -> Result<AnalysisResult, String> {
    if ds.n_rows == 0 || ds.columns.is_empty() {
        return Err("Dataset is empty — no rows or variables to inspect.".into());
    }

    let col_indices: Vec<usize> = if cols.is_empty() {
        (0..ds.columns.len()).collect()
    } else {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::with_capacity(cols.len());
        for c in cols {
            let idx = ds
                .col_index(c)
                .ok_or_else(|| format!("Column not found: {c}"))?;
            if seen.insert(idx) {
                out.push(idx);
            }
        }
        out
    };

    if col_indices.is_empty() {
        return Err("Select at least 1 variable for missing value analysis.".into());
    }

    let n = ds.n_rows;
    let k = col_indices.len();

    struct ColMissSummary {
        orig_pos: usize,
        name: String,
        type_str: &'static str,
        valid_n: usize,
        missing_n: usize,
        missing_pct: f64,
    }

    let mut is_missing_cols: Vec<Vec<bool>> = Vec::with_capacity(k);
    let mut summaries: Vec<ColMissSummary> = Vec::with_capacity(k);
    let mut total_missing: usize = 0;

    for (pos, &ci) in col_indices.iter().enumerate() {
        let meta = &ds.variables[ci];
        let mut col_flags = Vec::with_capacity(n);
        let mut miss = 0usize;
        for r in 0..n {
            let is_miss = match meta.var_type {
                VarType::Numeric => ds.valid_numeric_at(ci, r).is_none(),
                VarType::Text => ds.valid_text_at(ci, r).is_none(),
            };
            if is_miss {
                miss += 1;
            }
            col_flags.push(is_miss);
        }
        total_missing += miss;
        let valid_n = n.saturating_sub(miss);
        let missing_pct = (miss as f64 / n as f64) * 100.0;
        summaries.push(ColMissSummary {
            orig_pos: pos,
            name: meta.name.clone(),
            type_str: match meta.var_type {
                VarType::Numeric => "Numeric",
                VarType::Text => "Text",
            },
            valid_n,
            missing_n: miss,
            missing_pct,
        });
        is_missing_cols.push(col_flags);
    }

    // Tally row-level missingness patterns and count complete rows
    let mut pattern_counts: HashMap<Vec<bool>, usize> = HashMap::new();
    let mut complete_rows = 0usize;
    for r in 0..n {
        let mut pat = Vec::with_capacity(k);
        let mut any_miss = false;
        for col_flags in &is_missing_cols {
            let m = col_flags[r];
            if m {
                any_miss = true;
            }
            pat.push(m);
        }
        if !any_miss {
            complete_rows += 1;
        }
        *pattern_counts.entry(pat).or_insert(0) += 1;
    }

    // Sort Variable Missingness Summary descending by missing_n, tie-break by original order
    let mut sorted_summaries = summaries;
    sorted_summaries.sort_by(|a, b| {
        b.missing_n
            .cmp(&a.missing_n)
            .then_with(|| a.orig_pos.cmp(&b.orig_pos))
    });

    let vars_with_missing = sorted_summaries.iter().filter(|s| s.missing_n > 0).count();
    let var_rows: Vec<Vec<serde_json::Value>> = sorted_summaries
        .iter()
        .map(|s| {
            let status = if s.missing_n == 0 {
                "Complete"
            } else if s.missing_pct < 5.0 {
                "Low (<5%)"
            } else if s.missing_pct <= 20.0 {
                "Moderate (5–20%)"
            } else {
                "High (>20%)"
            };
            vec![
                serde_json::json!(s.name),
                serde_json::json!(s.type_str),
                serde_json::json!(s.valid_n),
                serde_json::json!(s.missing_n),
                serde_json::json!(round2(s.missing_pct)),
                serde_json::json!(status),
            ]
        })
        .collect();

    // Sort patterns descending by row count, tie-break by fewest missing cols, then by column order
    let mut patterns_vec: Vec<(Vec<bool>, usize)> = pattern_counts.into_iter().collect();
    patterns_vec.sort_by(|a, b| {
        let ma: usize = a.0.iter().filter(|&&m| m).count();
        let mb: usize = b.0.iter().filter(|&&m| m).count();
        b.1.cmp(&a.1).then_with(|| ma.cmp(&mb)).then_with(|| b.0.cmp(&a.0))
    });

    let col_names: Vec<String> = col_indices
        .iter()
        .map(|&ci| ds.variables[ci].name.clone())
        .collect();

    let pat_rows: Vec<Vec<serde_json::Value>> = patterns_vec
        .iter()
        .take(15)
        .enumerate()
        .map(|(idx, (pat, cnt))| {
            let miss_vars: Vec<&str> = pat
                .iter()
                .enumerate()
                .filter_map(|(ci, &m)| if m { Some(col_names[ci].as_str()) } else { None })
                .collect();
            let miss_cnt = miss_vars.len();
            let pct = (*cnt as f64 / n as f64) * 100.0;
            let miss_label = if miss_cnt == 0 {
                "None (Complete Case)".to_string()
            } else {
                miss_vars.join(", ")
            };
            vec![
                serde_json::json!(format!("P{}", idx + 1)),
                serde_json::json!(cnt),
                serde_json::json!(round2(pct)),
                serde_json::json!(miss_cnt),
                serde_json::json!(miss_label),
            ]
        })
        .collect();

    let bar_labels: Vec<String> = sorted_summaries
        .iter()
        .take(30)
        .map(|s| s.name.clone())
        .collect();
    let bar_values: Vec<f64> = sorted_summaries
        .iter()
        .take(30)
        .map(|s| round2(s.missing_pct))
        .collect();

    let matrix_col_order: Vec<usize> = sorted_summaries
        .iter()
        .take(20)
        .map(|s| s.orig_pos)
        .collect();
    let matrix_vars: Vec<String> = matrix_col_order
        .iter()
        .map(|&pos| col_names[pos].clone())
        .collect();
    let matrix_pat_labels: Vec<String> = patterns_vec
        .iter()
        .take(12)
        .enumerate()
        .map(|(i, (_, cnt))| format!("P{} (n={cnt})", i + 1))
        .collect();
    let matrix_grid: Vec<Vec<u8>> = patterns_vec
        .iter()
        .take(12)
        .map(|(pat, _)| {
            matrix_col_order
                .iter()
                .map(|&pos| if pat[pos] { 1 } else { 0 })
                .collect()
        })
        .collect();

    let total_cells = n * k;
    let overall_pct = (total_missing as f64 / total_cells as f64) * 100.0;
    let complete_pct = (complete_rows as f64 / n as f64) * 100.0;

    let (decision, decision_tone) = if total_missing == 0 {
        (
            format!("No missing values detected across {k} variable(s) ({n} complete cases — 100%)."),
            Some("positive".into()),
        )
    } else {
        (
            format!(
                "{total_missing} missing cell(s) ({overall_pct:.2}% overall) across {vars_with_missing}/{k} variable(s); {complete_rows}/{n} complete cases ({complete_pct:.1}%)."
            ),
            Some(if overall_pct >= 5.0 { "warning" } else { "neutral" }.into()),
        )
    };

    let c_list = col_names
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");

    Ok(AnalysisResult {
        title: format!("Missing Value Pattern Analysis ({k} Variables, {n} Rows)"),
        decision,
        apa: None,
        reject_h0: None,
        decision_tone,
        tables: vec![
            StatTable {
                caption: "Variable Missingness Summary".into(),
                headers: vec![
                    "Variable".into(),
                    "Type".into(),
                    "Valid N".into(),
                    "Missing N".into(),
                    "Missing %".into(),
                    "Status".into(),
                ],
                rows: var_rows,
            },
            StatTable {
                caption: format!("Missing Data Patterns (Top {}, {} total unique pattern(s))", pat_rows.len(), patterns_vec.len()),
                headers: vec![
                    "Pattern".into(),
                    "Rows (N)".into(),
                    "% of Dataset".into(),
                    "Missing Count".into(),
                    "Missing Variables".into(),
                ],
                rows: pat_rows,
            },
        ],
        charts: vec![
            ChartSpec {
                title: "Missing Values (%) by Variable".into(),
                chart_type: "bar".into(),
                payload: serde_json::json!({
                    "labels": bar_labels,
                    "values": bar_values,
                }),
            },
            ChartSpec {
                title: "Missing Data Pattern Matrix (Top 12 Patterns)".into(),
                chart_type: "missing_matrix".into(),
                payload: serde_json::json!({
                    "vars": matrix_vars,
                    "patterns": matrix_pat_labels,
                    "matrix": matrix_grid,
                }),
            },
        ],
        r_code: format!(
            "sub <- data[, c({c_list}), drop = FALSE]\ncolSums(is.na(sub))\nmice::md.pattern(sub)"
        ),
        spss_syntax: format!("MVA VARIABLES={} /PATTERNS.", col_names.join(" ")),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
