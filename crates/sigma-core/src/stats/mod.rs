pub mod advanced;
pub mod compare_means;
pub mod descriptive;
pub mod graphs;
pub mod guards;
pub mod nonparam_prob;
pub mod quality_ts;
pub mod relationships;

use serde::{Deserialize, Serialize};
use statrs::distribution::{Continuous, ContinuousCDF, Normal, StudentsT};

pub use advanced::{
    ancova_one_way, cox_proportional_hazards, doe_factorial, factor_pca, kaplan_meier_survival,
    kmeans_clustering, logistic_regression, logistic_regression_with_opts, manova_one_way,
    mixed_linear_model, reliability_cronbach, repeated_measures_anova,
    repeated_measures_anova_with_opts, two_variances_test, two_way_anova, weibull_reliability,
};
pub use compare_means::{
    one_proportion_col, one_sample_t, one_variance_col, one_way_anova, one_way_anova_configured,
    one_way_anova_core, one_way_anova_with_opts, paired_t, summarized_test, two_proportions_col,
    two_sample_t, two_sample_t_with_opts, OneWayAnovaCore, OneWayAnovaOptions,
};
pub use descriptive::{
    column_quick_peek, descriptives, descriptives_custom, descriptives_grouped, frequencies,
    frequencies_custom, graphical_summary, means_report, missing_value_pattern, normality,
    ratio_stats, ColumnPeek,
};
pub use graphs::standalone_graph;
pub use nonparam_prob::{
    friedman_test, kruskal_wallis_test, kruskal_wallis_with_opts, mann_whitney_test, mcnemar_test,
    probability_calc, wilcoxon_test,
};
pub use quality_ts::{
    gage_rr_crossed, imr_control_chart, p_chart, power_analysis, power_analysis_with_opts,
    process_capability, time_series_analysis, u_chart, xbar_r_control_chart,
};
pub use relationships::{
    chi_square_crosstab, correlation_matrix, correlation_matrix_with_opts, fisher_exact_2x2,
    fisher_exact_2x2_counts, gof_chisquare, hierarchical_regression, linear_regression,
    linear_regression_full, linear_regression_with_opts, ols_fit_core, partial_correlation,
    OlsFitCore,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatTable {
    pub caption: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChartSpec {
    pub title: String,
    pub chart_type: String,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssumptionGuard {
    pub severity: String,
    pub assumption: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_request: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisResult {
    pub title: String,
    pub decision: String,
    pub apa: Option<String>,
    pub reject_h0: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_tone: Option<String>,
    pub tables: Vec<StatTable>,
    pub charts: Vec<ChartSpec>,
    pub r_code: String,
    pub spss_syntax: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_columns: Option<Vec<(String, Vec<Option<f64>>)>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<AssumptionGuard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_note: Option<String>,
}

/// Display rounding: 4 decimals, but values below 0.01 keep 4 significant digits so that
/// small coefficients never collapse to `0`. Non-finite values stay `NaN` (JSON `null`, an
/// empty cell) instead of masquerading as a computed zero.
pub(crate) fn round4(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let a = x.abs();
    if a < 1e-12 {
        return 0.0;
    }
    if a < 0.01 {
        let scale = 10f64.powi(3 - a.log10().floor() as i32);
        return (x * scale).round() / scale;
    }
    (x * 10000.0).round() / 10000.0
}

/// Text counterpart of [`round4`]: `12.3457`, `0.00000298`.
pub(crate) fn fmt_num4(x: f64) -> String {
    let r = round4(x);
    if r != 0.0 && r.abs() < 0.01 {
        format!("{r}")
    } else {
        format!("{r:.4}")
    }
}

/// Degrees of freedom for APA text: `28` when whole, `27.4` when fractional (Welch).
pub(crate) fn fmt_df(df: f64) -> String {
    if (df - df.round()).abs() < 1e-9 {
        format!("{df:.0}")
    } else {
        format!("{df:.1}")
    }
}

/// Confidence level as a percent label without rounding it away: `95`, `97.5`, `99.9`.
pub(crate) fn ci_level(alpha: f64) -> String {
    format!("{}", ((1.0 - alpha) * 1e6).round() / 1e4)
}

/// R preamble keeping two chosen groups in the app's order (`grp` = group 1, then group 2).
pub(crate) fn r_two_groups(val_col: &str, grp_col: &str, g1: &str, g2: &str) -> String {
    format!(
        "d <- subset(data.frame(y = data[[\"{val_col}\"]], g = data[[\"{grp_col}\"]]), g %in% c(\"{g1}\", \"{g2}\") & !is.na(y))\nd$g <- factor(d$g, levels = c(\"{g1}\", \"{g2}\"))"
    )
}

/// R argument for a one-/two-sided alternative hypothesis.
pub(crate) fn r_alternative(alt: &str) -> &'static str {
    match alt {
        "greater" => "alternative = \"greater\"",
        "less" => "alternative = \"less\"",
        _ => "alternative = \"two.sided\"",
    }
}

pub(crate) fn round2(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    (x * 100.0).round() / 100.0
}

/// Format a p-value according to APA 7 (`p < .001`, `p = .042`, `p = .598`).
pub(crate) fn fmt_p_apa(p: f64) -> String {
    if !p.is_finite() {
        return "p = NaN".into();
    }
    let p = p.clamp(0.0, 1.0);
    if p < 0.001 {
        return "p < .001".into();
    }
    if p >= 0.9995 {
        return "p > .999".into();
    }
    let s = format!("{p:.3}");
    if let Some(rest) = s.strip_prefix("0.") {
        format!("p = .{rest}")
    } else {
        format!("p = {s}")
    }
}

fn is_p_label(label: &str) -> bool {
    let l = label.trim();
    l == "p"
        || l.ends_with(" p")
        || l.ends_with("p-value")
        || l.starts_with("p-adj")
        || l.starts_with("p-raw")
        || l.starts_with("p (")
}

fn display_p_cell(v: &mut serde_json::Value) {
    // Integer cells are counts under a user category that happens to be called "p".
    if v.is_i64() || v.is_u64() {
        return;
    }
    if let Some(p) = v.as_f64().filter(|p| (0.0..=1.0).contains(p)) {
        *v = if p < 0.001 {
            serde_json::json!("< .001")
        } else {
            serde_json::json!((p * 10000.0).round() / 10000.0)
        };
    }
}

/// Rewrites `p = 0.0000`…`p = 0.0009` (also `p=`, `p_adj=`) as `p < .001` in running text.
fn display_p_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find("0.000") {
        let (head, tail) = rest.split_at(pos);
        let digits = tail[2..].bytes().take_while(u8::is_ascii_digit).count();
        let lhs = head.trim_end();
        let spaced = lhs.len() != head.len();
        let is_p = digits == 4
            && lhs.strip_suffix('=').is_some_and(|l| {
                let l = l.trim_end();
                ["p", "p_adj"].iter().any(|name| {
                    l.strip_suffix(name)
                        .is_some_and(|pre| !pre.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
                })
            });
        if is_p {
            out.push_str(&lhs[..lhs.len() - 1]);
            out.push_str(if spaced { "< .001" } else { "<.001" });
        } else {
            out.push_str(head);
            out.push_str(&tail[..2 + digits]);
        }
        rest = &tail[2 + digits..];
    }
    out.push_str(rest);
    out
}

/// Final display pass shared by every analysis: a p-value is never shown as `0` / `0.0000`.
pub fn finalize_p_display(res: &mut AnalysisResult) {
    // p in [0.00095, 0.001) is printed as "0.0010" by `{:.4}`; the tables and APA text say "< .001".
    let borderline = res.tables.iter().any(|t| {
        t.rows.iter().any(|r| {
            r.iter().enumerate().any(|(i, c)| {
                t.headers.get(i).is_some_and(|h| is_p_label(h))
                    && c.as_f64().is_some_and(|p| (0.00095..0.001).contains(&p))
            })
        })
    });
    if borderline {
        let fix = |s: &str| s.replace("p = 0.0010", "p < .001");
        res.decision = fix(&res.decision);
        for t in &mut res.tables {
            t.caption = fix(&t.caption);
        }
        for g in &mut res.guards {
            g.message = fix(&g.message);
        }
    }
    res.decision = display_p_text(&res.decision);
    for g in &mut res.guards {
        g.message = display_p_text(&g.message);
    }
    for t in &mut res.tables {
        t.caption = display_p_text(&t.caption);
        // These tables have user variables or categories as headers.
        let has_p_cols = !["Expected Counts", "Loadings", "Cluster Centers"].iter().any(|k| t.caption.contains(k));
        let p_cols: Vec<bool> = t.headers.iter().map(|h| has_p_cols && is_p_label(h)).collect();
        for row in &mut t.rows {
            let row_is_p = row.len() == 2
                && row[0].as_str().is_some_and(is_p_label);
            for (ci, cell) in row.iter_mut().enumerate() {
                if p_cols.get(ci).copied().unwrap_or(false) || (row_is_p && ci == 1) {
                    display_p_cell(cell);
                } else if let Some(s) = cell.as_str() {
                    let shown = display_p_text(s);
                    if shown != s {
                        *cell = serde_json::json!(shown);
                    }
                }
            }
        }
    }
}

/// Public full-precision Welford mean (IEEE-754 f64).
pub fn mean_f64(xs: &[f64]) -> f64 {
    mean(xs)
}

/// Public full-precision sample variance (ddof = 1) via Welford + compensated two-pass.
pub fn sample_var_f64(xs: &[f64]) -> f64 {
    sample_var(xs)
}

/// Public full-precision sample standard deviation (ddof = 1).
pub fn sample_sd_f64(xs: &[f64]) -> f64 {
    sample_var(xs).sqrt()
}

/// Numerically stable mean using Welford's online recurrence.
pub(crate) fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return f64::NAN;
    }
    let mut m = 0.0_f64;
    for (i, &x) in xs.iter().enumerate() {
        m += (x - m) / (i + 1) as f64;
    }
    m
}

/// Numerically stable sample variance (ddof = 1) using Welford mean + compensated two-pass
/// (Chan-Golub-LeVeque), resilient against catastrophic cancellation on large offsets.
pub(crate) fn sample_var(xs: &[f64]) -> f64 {
    if xs.len() < 2 {
        return 0.0;
    }
    let n = xs.len() as f64;
    let m = mean(xs);
    let mut sum_sq = 0.0_f64;
    let mut sum_err = 0.0_f64;
    for &x in xs {
        let d = x - m;
        sum_sq += d * d;
        sum_err += d;
    }
    ((sum_sq - (sum_err * sum_err) / n) / (n - 1.0)).max(0.0)
}

pub(crate) fn quantile(sorted: &[f64], q: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return f64::NAN;
    }
    if n == 1 {
        return sorted[0];
    }
    let pos = q * (n - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

pub(crate) fn median(xs: &[f64]) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    quantile(&s, 0.5)
}

pub(crate) fn skewness_unbiased(xs: &[f64]) -> Option<f64> {
    let n = xs.len() as f64;
    if xs.len() < 3 {
        return None;
    }
    let m = mean(xs);
    let m2 = xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
    let m3 = xs.iter().map(|x| (x - m).powi(3)).sum::<f64>() / n;
    if m2 <= 0.0 {
        return None;
    }
    let g1 = m3 / m2.powf(1.5);
    Some((n * (n - 1.0)).sqrt() / (n - 2.0) * g1)
}

pub(crate) fn kurtosis_unbiased(xs: &[f64]) -> Option<f64> {
    let n = xs.len() as f64;
    if xs.len() < 4 {
        return None;
    }
    let m = mean(xs);
    let m2 = xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
    let m4 = xs.iter().map(|x| (x - m).powi(4)).sum::<f64>() / n;
    if m2 <= 0.0 {
        return None;
    }
    let g2 = m4 / (m2 * m2) - 3.0;
    Some(((n - 1.0) / ((n - 2.0) * (n - 3.0))) * ((n + 1.0) * g2 + 6.0))
}

/// Average ranks (1-based) matching scipy.stats.rankdata(method='average').
pub(crate) fn rank_data(xs: &[f64]) -> Vec<f64> {
    let n = xs.len();
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let mut ranks = vec![0.0; n];
    let mut i = 0;
    while i < n {
        let mut j = i;
        while j + 1 < n && (xs[idx[j + 1]] - xs[idx[i]]).abs() <= 1e-15 {
            j += 1;
        }
        let avg_rank = (i + j) as f64 / 2.0 + 1.0;
        for k in i..=j {
            ranks[idx[k]] = avg_rank;
        }
        i = j + 1;
    }
    ranks
}

pub(crate) fn t_p_value(t_stat: f64, df: f64, alt: &str) -> Result<f64, String> {
    let dist = StudentsT::new(0.0, 1.0, df).map_err(|e| e.to_string())?;
    Ok(match alt {
        "greater" => 1.0 - dist.cdf(t_stat),
        "less" => dist.cdf(t_stat),
        _ => 2.0 * (1.0 - dist.cdf(t_stat.abs())),
    })
}

pub(crate) fn t_ci(
    est: f64,
    se: f64,
    df: f64,
    alpha: f64,
    alt: &str,
) -> Result<(Option<f64>, Option<f64>), String> {
    let dist = StudentsT::new(0.0, 1.0, df).map_err(|e| e.to_string())?;
    Ok(match alt {
        "greater" => (Some(est - dist.inverse_cdf(1.0 - alpha) * se), None),
        "less" => (None, Some(est + dist.inverse_cdf(1.0 - alpha) * se)),
        _ => {
            let tc = dist.inverse_cdf(1.0 - alpha / 2.0);
            (Some(est - tc * se), Some(est + tc * se))
        }
    })
}

pub(crate) fn norm_p_value(z: f64, alt: &str) -> f64 {
    let n = Normal::standard();
    match alt {
        "greater" => 1.0 - n.cdf(z),
        "less" => n.cdf(z),
        _ => 2.0 * (1.0 - n.cdf(z.abs())),
    }
}

/// Above this many groups a pairwise table has thousands of rows that nobody can read; the grouping
/// variable is then usually an ID or a measurement.
pub(crate) const MAX_POST_HOC_GROUPS: usize = 50;

pub(crate) fn post_hoc_left_out(grp_col: &str, k: usize) -> AssumptionGuard {
    AssumptionGuard {
        severity: "warning".into(),
        assumption: "Post-Hoc Tables Left Out".into(),
        message: format!(
            "'{grp_col}' has {k} different values, which would make {} pairs. Check that it is really the grouping variable.",
            k * (k - 1) / 2
        ),
        action_label: None,
        action_request: None,
    }
}

/// Chi-square quantile by bracketing and bisection on the CDF. The library's own search stops early
/// for large degrees of freedom (341.33 instead of 341.40 at df = 300, p = .95).
pub(crate) fn chi2_quantile(p: f64, df: f64) -> f64 {
    let Ok(d) = statrs::distribution::ChiSquared::new(df) else {
        return f64::NAN;
    };
    if !(p > 0.0 && p < 1.0) {
        return if p == 0.0 { 0.0 } else if p == 1.0 { f64::INFINITY } else { f64::NAN };
    }
    let mut hi = df.max(1.0);
    while d.cdf(hi) < p {
        hi *= 2.0;
    }
    if hi.is_infinite() {
        return hi;
    }
    let mut lo = hi / 2.0;
    while lo > 0.0 && d.cdf(lo) > p {
        hi = lo;
        lo /= 2.0;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if d.cdf(mid) < p { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

/// Studentized range survival function P(Q_{k, df} > q) via numerical quadrature.
/// Matches scipy.stats.studentized_range.sf to ~1e-4 for Tukey HSD & Games-Howell.
pub(crate) fn studentized_range_sf(q: f64, k: usize, df: f64) -> f64 {
    if q <= 0.0 {
        return 1.0;
    }
    let norm = Normal::standard();
    let kf = k as f64;

    // Inner integral I(w) = k * int_{-6}^{6} phi(z) * (Phi(z + w) - Phi(z))^{k-1} dz
    let range_cdf = |w: f64| -> f64 {
        let steps = 48usize;
        let z_min = -6.0_f64;
        let z_max = 6.0_f64;
        let h = (z_max - z_min) / steps as f64;
        let mut sum = 0.0;
        for i in 0..steps {
            let z = z_min + (i as f64 + 0.5) * h;
            let diff = (norm.cdf(z + w) - norm.cdf(z)).clamp(0.0, 1.0);
            sum += norm.pdf(z) * diff.powi((k - 1) as i32);
        }
        (kf * sum * h).clamp(0.0, 1.0)
    };

    if df > 1e6 {
        return (1.0 - range_cdf(q)).clamp(0.0, 1.0);
    }

    // Outer integral over chi / sqrt(df) using substitution s = x / sqrt(df)
    // Exact PDF of S = sqrt(X/df) where X ~ Chi2(df):
    // f_S(s) = 2 * df^(df/2) / (2^(df/2) * Gamma(df/2)) * s^(df-1) * exp(-df * s^2 / 2)
    let half_df = 0.5 * df;
    let ln_gamma = statrs::function::gamma::ln_gamma(half_df);
    let ln_pref = 2.0_f64.ln() + half_df * (df / 2.0).ln() - ln_gamma;

    let s_std = (1.0 / (2.0 * df)).sqrt();
    let s_lo = (1.0 - 5.5 * s_std).max(1e-4);
    let s_hi = 1.0 + 5.5 * s_std;
    let n_s = 40usize;
    let hs = (s_hi - s_lo) / n_s as f64;
    let mut cdf = 0.0;
    for i in 0..n_s {
        let s = s_lo + (i as f64 + 0.5) * hs;
        let log_f = ln_pref + (df - 1.0) * s.ln() - 0.5 * df * s * s;
        if log_f > -60.0 {
            cdf += log_f.exp() * range_cdf(q * s) * hs;
        }
    }
    (1.0 - cdf).clamp(0.0, 1.0)
}

/// Exact Hedges' small-sample bias correction factor J(df).
pub(crate) fn hedges_j(df: f64) -> f64 {
    if !df.is_finite() || df <= 1.0 {
        return 1.0;
    }
    if df > 170.0 {
        return 1.0 - 3.0 / (4.0 * df - 1.0);
    }
    let j = (statrs::function::gamma::ln_gamma(df / 2.0)
        - 0.5 * (df / 2.0).ln()
        - statrs::function::gamma::ln_gamma((df - 1.0) / 2.0))
    .exp();
    if j.is_finite() {
        j
    } else {
        1.0 - 3.0 / (4.0 * df - 1.0)
    }
}

/// Noncentral t cumulative distribution function P(T <= t | df, ncp).
pub(crate) fn noncentral_t_cdf(t: f64, df: f64, ncp: f64) -> f64 {
    if !t.is_finite() || !df.is_finite() || !ncp.is_finite() || df <= 0.0 {
        return f64::NAN;
    }
    if ncp == 0.0 {
        return StudentsT::new(0.0, 1.0, df)
            .map(|d| d.cdf(t))
            .unwrap_or(f64::NAN);
    }
    let norm = Normal::standard();
    let (s_lo, s_hi) = if df > 400.0 {
        let s_std = 1.0 / (2.0 * df).sqrt();
        ((1.0 - 6.0 * s_std).max(1e-4), 1.0 + 6.0 * s_std)
    } else {
        let lo = (chi2_quantile(1e-12, df) / df).max(1e-12).sqrt();
        let hi = (chi2_quantile(1.0 - 1e-12, df) / df).max(lo + 1e-6).sqrt();
        (lo, hi)
    };

    let half_df = 0.5 * df;
    let ln_gamma = statrs::function::gamma::ln_gamma(half_df);
    let ln_pref = 2.0_f64.ln() + half_df * (df / 2.0).ln() - ln_gamma;
    let n_s = 96usize;
    let hs = (s_hi - s_lo) / n_s as f64;
    let mut cdf = 0.0;
    for i in 0..n_s {
        let s = s_lo + (i as f64 + 0.5) * hs;
        let df_term = if (df - 1.0).abs() < 1e-15 {
            0.0
        } else {
            (df - 1.0) * s.ln()
        };
        let log_f = ln_pref + df_term - 0.5 * df * s * s;
        if log_f > -60.0 {
            cdf += log_f.exp() * norm.cdf(t * s - ncp) * hs;
        }
    }
    cdf.clamp(0.0, 1.0)
}

/// Exact two-sided (1 - alpha) confidence interval for the noncentrality parameter of t(df).
pub(crate) fn noncentral_t_ci(t_obs: f64, df: f64, alpha: f64) -> (f64, f64) {
    let solve = |target: f64| -> f64 {
        let mut lo = t_obs - 5.0;
        let mut hi = t_obs + 5.0;
        let mut step = 5.0;
        while noncentral_t_cdf(t_obs, df, lo) < target && step < 1e6 {
            lo -= step;
            step *= 2.0;
        }
        step = 5.0;
        while noncentral_t_cdf(t_obs, df, hi) > target && step < 1e6 {
            hi += step;
            step *= 2.0;
        }
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            let val = noncentral_t_cdf(t_obs, df, mid);
            if val > target {
                lo = mid;
            } else {
                hi = mid;
            }
            if (hi - lo).abs() < 1e-9 {
                break;
            }
        }
        0.5 * (lo + hi)
    };
    (solve(1.0 - alpha / 2.0), solve(alpha / 2.0))
}

/// Noncentral F cumulative distribution function P(F <= x | df1, df2, ncp).
pub(crate) fn noncentral_f_cdf(x: f64, df1: f64, df2: f64, ncp: f64) -> f64 {
    if !x.is_finite() || !df1.is_finite() || !df2.is_finite() || !ncp.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let y = (df1 * x) / (df1 * x + df2);
    let a0 = 0.5 * df1;
    let b0 = 0.5 * df2;
    let lam = ncp.max(0.0);
    if lam == 0.0 {
        return statrs::function::beta::beta_reg(a0, b0, y).clamp(0.0, 1.0);
    }
    if lam > 10_000.0 {
        let nu_star = (df1 + lam).powi(2) / (df1 + 2.0 * lam);
        let f_star = (df1 * x) / (df1 + lam);
        let y_star = (nu_star * f_star) / (nu_star * f_star + df2);
        return statrs::function::beta::beta_reg(0.5 * nu_star, 0.5 * df2, y_star).clamp(0.0, 1.0);
    }
    let half_lam = 0.5 * lam;
    let j0 = half_lam.floor() as usize;
    let log_w0 = (j0 as f64) * half_lam.ln() - half_lam - statrs::function::gamma::ln_gamma((j0 + 1) as f64);
    let w0 = log_w0.exp();
    let mut sum = w0 * statrs::function::beta::beta_reg(a0 + j0 as f64, b0, y);

    let mut w_up = w0;
    for j in (j0 + 1)..(j0 + 5000) {
        w_up *= half_lam / (j as f64);
        if w_up < 1e-14 {
            break;
        }
        sum += w_up * statrs::function::beta::beta_reg(a0 + j as f64, b0, y);
    }

    let mut w_dn = w0;
    let j_min = j0.saturating_sub(5000).max(1);
    for j in (j_min..=j0).rev() {
        w_dn *= (j as f64) / half_lam;
        if w_dn < 1e-14 {
            break;
        }
        let jm1 = j - 1;
        sum += w_dn * statrs::function::beta::beta_reg(a0 + jm1 as f64, b0, y);
    }

    sum.clamp(0.0, 1.0)
}

/// Exact two-sided (1 - alpha) confidence interval for the noncentrality parameter of F(df1, df2).
pub(crate) fn noncentral_f_ci(f_obs: f64, df1: f64, df2: f64, alpha: f64) -> (f64, f64) {
    let p0 = noncentral_f_cdf(f_obs, df1, df2, 0.0);
    let solve = |target: f64| -> f64 {
        let mut lo = 0.0_f64;
        let mut hi = (f_obs * df1).max(10.0);
        while noncentral_f_cdf(f_obs, df1, df2, hi) > target && hi < 1e8 {
            hi *= 2.0;
        }
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            let val = noncentral_f_cdf(f_obs, df1, df2, mid);
            if val > target {
                lo = mid;
            } else {
                hi = mid;
            }
            if (hi - lo).abs() < 1e-9 {
                break;
            }
        }
        0.5 * (lo + hi)
    };
    let lam_lo = if p0 <= 1.0 - alpha / 2.0 {
        0.0
    } else {
        solve(1.0 - alpha / 2.0)
    };
    let lam_hi = if p0 <= alpha / 2.0 {
        0.0
    } else {
        solve(alpha / 2.0)
    };
    (lam_lo, lam_hi)
}

/// Fisher z confidence interval for Pearson correlation coefficient r.
pub(crate) fn pearson_r_ci(r: f64, n: usize, alpha: f64) -> Option<(f64, f64)> {
    if n < 4 || !r.is_finite() {
        return None;
    }
    if r.abs() >= 1.0 - 1e-14 {
        let s = r.signum();
        return Some((s, s));
    }
    let z = r.atanh();
    let se = 1.0 / ((n - 3) as f64).sqrt();
    let zc = Normal::standard().inverse_cdf(1.0 - alpha / 2.0);
    Some(((z - zc * se).tanh(), (z + zc * se).tanh()))
}

/// Noncentral Chi-Square cumulative distribution function P(X <= x | df, ncp).
pub(crate) fn noncentral_chi2_cdf(x: f64, df: f64, ncp: f64) -> f64 {
    if x == f64::INFINITY && df.is_finite() && df > 0.0 && ncp.is_finite() && ncp >= 0.0 {
        return 1.0;
    }
    if !x.is_finite() || !df.is_finite() || !ncp.is_finite() || df <= 0.0 || x <= 0.0 {
        return 0.0;
    }
    let lam = ncp.max(0.0);
    let half_lam = 0.5 * lam;
    if lam == 0.0 || half_lam <= 0.0 {
        return statrs::distribution::ChiSquared::new(df)
            .map(|d| d.cdf(x))
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
    }
    if lam > 10_000.0 {
        let c = (df + 2.0 * lam) / (df + lam);
        let nu_star = (df + lam) / c;
        return statrs::distribution::ChiSquared::new(nu_star)
            .map(|d| d.cdf(x / c))
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
    }
    let j0 = half_lam.floor() as usize;
    let log_w0 = (j0 as f64) * half_lam.ln()
        - half_lam
        - statrs::function::gamma::ln_gamma((j0 + 1) as f64);
    let w0 = log_w0.exp();
    let chi_cdf = |k: f64| -> f64 {
        statrs::distribution::ChiSquared::new(k)
            .map(|d| d.cdf(x))
            .unwrap_or(0.0)
    };
    let mut sum = w0 * chi_cdf(df + 2.0 * j0 as f64);

    let mut w_up = w0;
    for j in (j0 + 1)..(j0 + 5000) {
        w_up *= half_lam / (j as f64);
        if w_up < 1e-14 {
            break;
        }
        sum += w_up * chi_cdf(df + 2.0 * j as f64);
    }

    let mut w_dn = w0;
    let j_min = j0.saturating_sub(5000).max(1);
    for j in (j_min..=j0).rev() {
        w_dn *= (j as f64) / half_lam;
        if w_dn < 1e-14 {
            break;
        }
        let jm1 = j - 1;
        sum += w_dn * chi_cdf(df + 2.0 * jm1 as f64);
    }

    sum.clamp(0.0, 1.0)
}

/// Adjust a vector of raw p-values using `"none"`, `"bonferroni"`, `"holm"` (step-down),
/// or `"fdr"` / `"bh"` (Benjamini-Hochberg step-up), matching R's `p.adjust()`.
pub(crate) fn adjust_p_values(raw_p: &[f64], method: &str) -> Vec<f64> {
    if raw_p.is_empty() {
        return Vec::new();
    }
    let mut out = vec![f64::NAN; raw_p.len()];
    let mut finite_idx: Vec<usize> = raw_p
        .iter()
        .enumerate()
        .filter_map(|(i, p)| if p.is_finite() { Some(i) } else { None })
        .collect();
    let m = finite_idx.len();
    if m == 0 {
        return out;
    }
    match method {
        "none" => {
            for &i in &finite_idx {
                out[i] = raw_p[i].clamp(0.0, 1.0);
            }
        }
        "bonferroni" => {
            for &i in &finite_idx {
                out[i] = (raw_p[i] * m as f64).clamp(0.0, 1.0);
            }
        }
        "holm" => {
            finite_idx.sort_by(|&a, &b| raw_p[a].total_cmp(&raw_p[b]));
            let mut running_max = 0.0_f64;
            for (r, &i) in finite_idx.iter().enumerate() {
                let adj = ((m - r) as f64 * raw_p[i]).clamp(0.0, 1.0);
                running_max = running_max.max(adj);
                out[i] = running_max;
            }
        }
        "fdr" | "bh" => {
            finite_idx.sort_by(|&a, &b| raw_p[a].total_cmp(&raw_p[b]));
            let mut running_min = 1.0_f64;
            for r in (0..m).rev() {
                let i = finite_idx[r];
                let adj = ((m as f64 / (r + 1) as f64) * raw_p[i]).clamp(0.0, 1.0);
                running_min = running_min.min(adj);
                out[i] = running_min;
            }
        }
        _ => {
            for &i in &finite_idx {
                out[i] = raw_p[i].clamp(0.0, 1.0);
            }
        }
    }
    out
}
