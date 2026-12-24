use crate::dataset::{ColumnData, Dataset, Measure};
use crate::stats::descriptive::shapiro_wilk;
use crate::stats::AssumptionGuard;

fn shapiro_check(vals: &[f64]) -> Option<(f64, f64)> {
    if vals.len() < 3 || vals.len() > 5000 {
        return None;
    }
    let mut sorted = vals.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    if let (Some(&lo), Some(&hi)) = (sorted.first(), sorted.last()) {
        if !lo.is_finite() || !hi.is_finite() || (hi - lo).abs() <= 1e-15 {
            return None;
        }
    } else {
        return None;
    }
    let (w, p) = shapiro_wilk(&sorted);
    if w.is_finite() && p.is_finite() {
        Some((w, p))
    } else {
        None
    }
}

pub(crate) fn check_one_sample_t(vals: &[f64], col: &str, alpha: f64) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    if let Some((w, p)) = shapiro_check(vals) {
        if p < alpha {
            out.push(AssumptionGuard {
                severity: "warning".into(),
                assumption: "Normality (Shapiro-Wilk)".into(),
                message: format!(
                    "'{col}' shows departure from normality (W = {w:.4}, p = {p:.4} < α={alpha}). Inspect Q-Q plot or verify sample size robustness."
                ),
                action_label: Some("Run Normality & Q-Q Plot (1-Click)".into()),
                action_request: Some(serde_json::json!({
                    "kind": "Normality",
                    "column": col,
                    "alpha": alpha,
                })),
            });
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn check_two_sample_t(
    x1: &[f64],
    l1: &str,
    x2: &[f64],
    l2: &str,
    levene_p: f64,
    val_col: &str,
    grp_col: &str,
    g1: &str,
    g2: &str,
    alpha: f64,
) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    let mut violators: Vec<(&str, f64, f64)> = Vec::new();
    if let Some((w, p)) = shapiro_check(x1) {
        if p < alpha {
            violators.push((l1, w, p));
        }
    }
    if let Some((w, p)) = shapiro_check(x2) {
        if p < alpha {
            violators.push((l2, w, p));
        }
    }
    if !violators.is_empty() {
        let mut worst = violators[0];
        for &v in &violators[1..] {
            if v.2 < worst.2 {
                worst = v;
            }
        }
        let names = violators
            .iter()
            .map(|(n, _, _)| format!("'{n}'"))
            .collect::<Vec<_>>()
            .join(", ");
        out.push(AssumptionGuard {
            severity: "warning".into(),
            assumption: "Normality (Shapiro-Wilk)".into(),
            message: format!(
                "Normality violated in {names} (lowest: '{}', W = {:.4}, p = {:.4} < α={alpha}). Consider the nonparametric Mann-Whitney U test.",
                worst.0, worst.1, worst.2
            ),
            action_label: Some("Run Mann-Whitney U (1-Click)".into()),
            action_request: Some(serde_json::json!({
                "kind": "MannWhitney",
                "val_col": val_col,
                "grp_col": grp_col,
                "g1": g1,
                "g2": g2,
                "alpha": alpha,
            })),
        });
    }
    if levene_p.is_finite() && levene_p < alpha {
        out.push(AssumptionGuard {
            severity: "info".into(),
            assumption: "Homogeneity of Variances (Levene)".into(),
            message: format!(
                "Equal variances rejected (Levene p = {levene_p:.4} < α={alpha}) — Welch's t-test (default) does not assume equal variances."
            ),
            action_label: None,
            action_request: None,
        });
    }
    out
}

pub(crate) fn check_paired_t(
    diffs: &[f64],
    col1: &str,
    col2: &str,
    alpha: f64,
) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    if let Some((w, p)) = shapiro_check(diffs) {
        if p < alpha {
            out.push(AssumptionGuard {
                severity: "warning".into(),
                assumption: "Normality of Differences (Shapiro-Wilk)".into(),
                message: format!(
                    "Paired differences ({col1} − {col2}) deviate from normality (W = {w:.4}, p = {p:.4} < α={alpha}). Consider Wilcoxon Signed-Rank test."
                ),
                action_label: Some("Run Wilcoxon Signed-Rank (1-Click)".into()),
                action_request: Some(serde_json::json!({
                    "kind": "Wilcoxon",
                    "col1": col1,
                    "col2": col2,
                    "alpha": alpha,
                })),
            });
        }
    }
    out
}

/// Groups kept side by side (one column of scores per group) end up with a score column picked as
/// the grouping variable: a number without labels, whose groups hold hardly more than one row each.
pub(crate) fn check_scores_as_groups(
    ds: &Dataset,
    grp_idx: usize,
    groups: &[(String, Vec<f64>)],
) -> Option<AssumptionGuard> {
    let meta = &ds.variables[grp_idx];
    if !matches!(ds.columns[grp_idx], ColumnData::Numeric(_)) || !meta.value_labels.is_empty() {
        return None;
    }
    let n: usize = groups.iter().map(|(_, g)| g.len()).sum();
    let single = groups.iter().filter(|(_, g)| g.len() == 1).count();
    (groups.len() >= 3 && 2 * single >= groups.len() && n < 3 * groups.len()).then(|| AssumptionGuard {
        severity: "warning".into(),
        assumption: "Grouping Variable".into(),
        message: format!(
            "'{0}' splits {n} rows into {1} groups, {single} of them with a single row, so it looks like scores rather than group names. If each column holds one group, run Data > Stack Columns first and group by the new column.",
            meta.name,
            groups.len()
        ),
        action_label: None,
        action_request: None,
    })
}

pub(crate) fn check_one_way_anova(
    groups: &[(String, Vec<f64>)],
    levene_p: f64,
    val_col: &str,
    grp_col: &str,
    alpha: f64,
) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    let mut violators: Vec<(&str, f64, f64)> = Vec::new();
    for (lbl, vals) in groups {
        if let Some((w, p)) = shapiro_check(vals) {
            if p < alpha {
                violators.push((lbl.as_str(), w, p));
            }
        }
    }
    if !violators.is_empty() {
        let mut worst = violators[0];
        for &v in &violators[1..] {
            if v.2 < worst.2 {
                worst = v;
            }
        }
        out.push(AssumptionGuard {
            severity: "warning".into(),
            assumption: "Group Normality (Shapiro-Wilk)".into(),
            message: format!(
                "{}/{} group(s) violate normality (worst: '{}', W = {:.4}, p = {:.4} < α={alpha}). Consider Kruskal-Wallis H + Dunn.",
                violators.len(),
                groups.len(),
                worst.0,
                worst.1,
                worst.2
            ),
            action_label: Some("Run Kruskal-Wallis H + Dunn (1-Click)".into()),
            action_request: Some(serde_json::json!({
                "kind": "KruskalWallis",
                "val_col": val_col,
                "grp_col": grp_col,
                "alpha": alpha,
                "show_dunn": true,
            })),
        });
    }
    if levene_p.is_finite() && levene_p < alpha {
        out.push(AssumptionGuard {
            severity: "info".into(),
            assumption: "Homogeneity of Variances (Levene)".into(),
            message: format!(
                "Group variances differ (Levene p = {levene_p:.4} < α={alpha}) — rely on Welch's ANOVA & Games-Howell post-hoc above."
            ),
            action_label: None,
            action_request: None,
        });
    }
    out
}

pub(crate) fn check_repeated_anova(
    col_vals: &[(String, Vec<f64>)],
    gg_eps: f64,
    cols: &[String],
    alpha: f64,
) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    if cols.len() == 2 && col_vals.len() == 2 {
        let diffs: Vec<f64> = col_vals[0]
            .1
            .iter()
            .zip(col_vals[1].1.iter())
            .map(|(&a, &b)| a - b)
            .collect();
        if let Some((w, p)) = shapiro_check(&diffs) {
            if p < alpha {
                out.push(AssumptionGuard {
                    severity: "warning".into(),
                    assumption: "Normality of Differences (Shapiro-Wilk)".into(),
                    message: format!(
                        "Within-subject differences ({} − {}) deviate from normality (W = {w:.4}, p = {p:.4} < α={alpha}).",
                        cols[0], cols[1]
                    ),
                    action_label: Some("Run Wilcoxon Signed-Rank (1-Click)".into()),
                    action_request: Some(serde_json::json!({
                        "kind": "Wilcoxon",
                        "col1": cols[0],
                        "col2": cols[1],
                        "alpha": alpha,
                    })),
                });
            }
        }
    } else if cols.len() >= 3 {
        let mut violators: Vec<(&str, f64, f64)> = Vec::new();
        for (name, vals) in col_vals {
            if let Some((w, p)) = shapiro_check(vals) {
                if p < alpha {
                    violators.push((name.as_str(), w, p));
                }
            }
        }
        if !violators.is_empty() {
            let mut worst = violators[0];
            for &v in &violators[1..] {
                if v.2 < worst.2 {
                    worst = v;
                }
            }
            out.push(AssumptionGuard {
                severity: "warning".into(),
                assumption: "Normality Across Conditions (Shapiro-Wilk)".into(),
                message: format!(
                    "{}/{} condition(s) deviate from normality (worst: '{}', W = {:.4}, p = {:.4} < α={alpha}). Consider the nonparametric Friedman test.",
                    violators.len(),
                    col_vals.len(),
                    worst.0,
                    worst.1,
                    worst.2
                ),
                action_label: Some("Run Friedman Test (1-Click)".into()),
                action_request: Some(serde_json::json!({
                    "kind": "Friedman",
                    "columns": cols,
                    "alpha": alpha,
                })),
            });
        }
        if gg_eps.is_finite() && gg_eps < 0.75 {
            out.push(AssumptionGuard {
                severity: "info".into(),
                assumption: "Sphericity (Greenhouse-Geisser)".into(),
                message: format!(
                    "Sphericity departure detected (Greenhouse-Geisser ε = {gg_eps:.4} < 0.75) — interpret the Greenhouse-Geisser corrected p-value above."
                ),
                action_label: None,
                action_request: None,
            });
        }
    }
    out
}

pub(crate) fn check_pearson_correlation(
    col_vals: &[(String, Vec<f64>)],
    cols: &[String],
    alpha: f64,
) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    let mut violators: Vec<(&str, f64, f64)> = Vec::new();
    for (name, vals) in col_vals {
        if let Some((w, p)) = shapiro_check(vals) {
            if p < alpha {
                violators.push((name.as_str(), w, p));
            }
        }
    }
    if !violators.is_empty() {
        let mut worst = violators[0];
        for &v in &violators[1..] {
            if v.2 < worst.2 {
                worst = v;
            }
        }
        let names = violators
            .iter()
            .map(|(n, _, _)| format!("'{n}'"))
            .collect::<Vec<_>>()
            .join(", ");
        out.push(AssumptionGuard {
            severity: "warning".into(),
            assumption: "Normality (Shapiro-Wilk)".into(),
            message: format!(
                "Non-normality detected in {names} (lowest: '{}', W = {:.4}, p = {:.4} < {alpha:.2}). Consider Spearman rank correlation.",
                worst.0, worst.1, worst.2
            ),
            action_label: Some("Run Spearman Correlation (1-Click)".into()),
            action_request: Some(serde_json::json!({
                "kind": "Correlation",
                "columns": cols,
                "method": "spearman",
            })),
        });
    }
    out
}

pub(crate) fn check_linear_regression(
    residuals: &[f64],
    vifs: &[(String, f64)],
    dw: f64,
    alpha: f64,
) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    if let Some((w, p)) = shapiro_check(residuals) {
        if p < alpha {
            out.push(AssumptionGuard {
                severity: "warning".into(),
                assumption: "Residual Normality (Shapiro-Wilk)".into(),
                message: format!(
                    "OLS residuals deviate from normality (W = {w:.4}, p = {p:.4} < α={alpha}) — check Residual Plot / outliers or transform Y."
                ),
                action_label: None,
                action_request: None,
            });
        }
    }
    if let Some((worst_col, max_vif)) = vifs
        .iter()
        .filter(|(_, v)| v.is_finite())
        .max_by(|a, b| a.1.total_cmp(&b.1))
    {
        if *max_vif >= 10.0 {
            out.push(AssumptionGuard {
                severity: "warning".into(),
                assumption: "Severe Multicollinearity (VIF)".into(),
                message: format!(
                    "Predictor '{worst_col}' has VIF = {max_vif:.2} (≥ 10.0) — standard errors may be inflated; consider removing redundant predictors."
                ),
                action_label: None,
                action_request: None,
            });
        } else if *max_vif >= 5.0 {
            out.push(AssumptionGuard {
                severity: "info".into(),
                assumption: "Moderate Multicollinearity (VIF)".into(),
                message: format!(
                    "Predictor '{worst_col}' shows moderate collinearity (VIF = {max_vif:.2} ≥ 5.0)."
                ),
                action_label: None,
                action_request: None,
            });
        }
    }
    if dw.is_finite() && !(1.5..=2.5).contains(&dw) {
        out.push(AssumptionGuard {
            severity: "info".into(),
            assumption: "Residual Independence (Durbin-Watson)".into(),
            message: format!(
                "Possible residual autocorrelation detected (Durbin-Watson = {dw:.3}, outside 1.5–2.5)."
            ),
            action_label: None,
            action_request: None,
        });
    }
    out
}

pub(crate) fn check_chi_square(
    expected_flat: &[f64],
    n_rows: usize,
    n_cols: usize,
    row_col: &str,
    col_col: &str,
    alpha: f64,
) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    let total = expected_flat.len();
    if total == 0 {
        return out;
    }
    let n_lt5 = expected_flat.iter().filter(|&&e| e < 5.0).count();
    let n_lt1 = expected_flat.iter().filter(|&&e| e < 1.0).count();
    let pct_lt5 = (n_lt5 as f64 / total as f64) * 100.0;
    if pct_lt5 > 20.0 || n_lt1 > 0 {
        let is_2x2 = n_rows == 2 && n_cols == 2;
        let extra = if is_2x2 {
            " For 2×2 tables, rely on Fisher's Exact Test."
        } else {
            " Consider collapsing sparse categories or using exact permutation methods."
        };
        out.push(AssumptionGuard {
            severity: "warning".into(),
            assumption: "Expected Cell Counts (Cochran's Rule)".into(),
            message: format!(
                "{n_lt5}/{total} cells ({pct_lt5:.1}%) have expected count < 5 ({n_lt1} cell(s) < 1). Asymptotic Pearson χ² may be inaccurate.{extra}"
            ),
            action_label: if is_2x2 {
                Some("Run Fisher's Exact Test (2×2)".into())
            } else {
                None
            },
            action_request: if is_2x2 {
                Some(serde_json::json!({
                    "kind": "FisherExact",
                    "row_col": row_col,
                    "col_col": col_col,
                    "alpha": alpha
                }))
            } else {
                None
            },
        });
    }
    out
}

pub(crate) fn check_ancova_slopes(slopes_p: Option<f64>, alpha: f64) -> Vec<AssumptionGuard> {
    let mut out = Vec::new();
    if let Some(p) = slopes_p {
        if p.is_finite() && p < alpha {
            out.push(AssumptionGuard {
                severity: "warning".into(),
                assumption: "Homogeneity of Regression Slopes".into(),
                message: format!(
                    "Factor × Covariate interaction is significant (p = {p:.4} < α={alpha}) — covariate slopes differ across groups, so Adjusted Means (EMM) vary across covariate values."
                ),
                action_label: None,
                action_request: None,
            });
        }
    }
    out
}

/// Mean/rank based tests treat the dependent variable as a quantity; a Nominal one holds codes.
pub(crate) fn check_nominal_outcome(ds: &Dataset, cols: &[&str]) -> Option<AssumptionGuard> {
    let flagged: Vec<String> = cols
        .iter()
        .filter(|c| ds.col_index(c).is_some_and(|i| ds.variables[i].measure == Measure::Nominal))
        .map(|c| format!("'{c}'"))
        .collect();
    if flagged.is_empty() {
        return None;
    }
    Some(AssumptionGuard {
        severity: "warning".into(),
        assumption: "Measurement Level".into(),
        message: format!(
            "{} is set to Nominal in Variable View, but this test treats it as a numeric measurement. If the values are category codes, use a Chi-Square test; otherwise set Measure to Scale.",
            flagged.join(", ")
        ),
        action_label: None,
        action_request: None,
    })
}

#[allow(dead_code)]
pub(crate) fn check_categorical_predictors(
    ds: &Dataset,
    x_cols: &[String],
) -> Vec<AssumptionGuard> {
    let mut flagged = Vec::new();
    for col in x_cols {
        if let Some(idx) = ds.col_index(col) {
            match ds.variables[idx].measure {
                Measure::Nominal => flagged.push(format!("'{col}' (Nominal)")),
                Measure::Ordinal => flagged.push(format!("'{col}' (Ordinal)")),
                Measure::Scale => {}
            }
        }
    }
    if flagged.is_empty() {
        return Vec::new();
    }
    vec![AssumptionGuard {
        severity: "warning".into(),
        assumption: "Categorical Predictor Coding".into(),
        message: format!(
            "Predictor(s) {} are marked as Nominal/Ordinal and are currently entered as continuous numeric values.",
            flagged.join(", ")
        ),
        action_label: None,
        action_request: None,
    }]
}

pub(crate) fn check_categorical_coding_info(
    coded: &[(String, String, usize)],
) -> Vec<AssumptionGuard> {
    if coded.is_empty() {
        return Vec::new();
    }
    let summary = coded
        .iter()
        .map(|(col, ref_lvl, k_dum)| {
            format!("'{col}' (reference = '{ref_lvl}', {k_dum} dummy indicator{})", if *k_dum == 1 { "" } else { "s" })
        })
        .collect::<Vec<_>>()
        .join("; ");
    vec![AssumptionGuard {
        severity: "info".into(),
        assumption: "Categorical Predictor Coding".into(),
        message: format!("Automatically dummy-coded categorical predictor(s): {summary}."),
        action_label: None,
        action_request: None,
    }]
}
