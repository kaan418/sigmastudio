use crate::dataset::Dataset;
use crate::stats::relationships::{build_regression_predictors, is_categorical_predictor};
use crate::stats::{mean, round2, round4, sample_var, AnalysisResult, StatTable};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};
use std::collections::{BTreeMap, BTreeSet};

pub fn logistic_regression(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
) -> Result<AnalysisResult, String> {
    logistic_regression_with_opts(ds, y_col, x_cols, alpha, &BTreeMap::new())
}

pub fn logistic_regression_with_opts(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    alpha: f64,
    reference_levels: &BTreeMap<String, String>,
) -> Result<AnalysisResult, String> {
    if x_cols.is_empty() {
        return Err("Select at least 1 predictor (X).".into());
    }
    let yi = ds.col_index(y_col).ok_or_else(|| format!("Column not found: {y_col}"))?;
    let xis: Vec<usize> = x_cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let ymeta = &ds.variables[yi];
    let mut row_indices: Vec<usize> = Vec::new();
    let mut raw_y: Vec<String> = Vec::new();

    for r in 0..ds.n_rows {
        let yr = ds.columns[yi].raw_string(r);
        if yr.is_empty() || ymeta.is_missing_code(&yr) {
            continue;
        }
        let all_x_ok = x_cols.iter().zip(xis.iter()).all(|(name, &xi)| {
            if is_categorical_predictor(ds, xi, name, reference_levels) {
                ds.valid_text_at(xi, r).is_some()
            } else {
                ds.valid_numeric_at(xi, r).is_some()
            }
        });
        if all_x_ok {
            let ylbl = ymeta.format_label(&yr).unwrap_or(&yr).to_string();
            raw_y.push(ylbl);
            row_indices.push(r);
        }
    }

    let levels: Vec<String> = raw_y.iter().cloned().collect::<BTreeSet<_>>().into_iter().collect();
    if levels.len() != 2 {
        return Err(format!("Binary Logistic Regression requires exactly 2 distinct classes in '{y_col}' (found {}).", levels.len()));
    }
    let pos_label = &levels[1];
    let ys: Vec<f64> = raw_y.iter().map(|s| if s == pos_label { 1.0 } else { 0.0 }).collect();

    let expanded = build_regression_predictors(ds, x_cols, &row_indices, reference_levels)?;
    let x_names = &expanded.names;
    let x_vecs = &expanded.x_vecs;
    let n = ys.len();
    let k = x_names.len();
    let p = k + 1;
    if n <= p + 2 {
        return Err("Not enough complete observations for logistic regression.".into());
    }

    let mut x_rows: Vec<Vec<f64>> = Vec::with_capacity(n);
    for i in 0..n {
        let mut xrow = Vec::with_capacity(k);
        for col_v in x_vecs {
            xrow.push(col_v[i]);
        }
        x_rows.push(xrow);
    }

    // Standardize predictors internally for numerical stability, then unscale back
    let mut x_means = vec![0.0; k];
    let mut x_sds = vec![1.0; k];
    for j in 0..k {
        let col_v: Vec<f64> = x_rows.iter().map(|r| r[j]).collect();
        x_means[j] = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        if sd <= 0.0 {
            return Err(format!(
                "Predictor '{}' has the same value in every row used, so it cannot explain anything. Remove it and run again.",
                x_names[j]
            ));
        }
        x_sds[j] = sd;
    }

    let mut xm_flat = Vec::with_capacity(n * p);
    for r in &x_rows {
        xm_flat.push(1.0);
        for j in 0..k {
            xm_flat.push((r[j] - x_means[j]) / x_sds[j]);
        }
    }
    let xs_mat = DMatrix::from_row_slice(n, p, &xm_flat);
    let sv = xs_mat.clone().svd(false, false).singular_values;
    if sv.min() <= sv.max() * n as f64 * 1e-14 {
        return Err("Predictors are collinear: one of them can be computed from the others. Remove it and run again.".into());
    }
    let yv = DVector::from_column_slice(&ys);

    let mut beta_s = DVector::zeros(p);
    let p_bar = mean(&ys).clamp(1e-6, 1.0 - 1e-6);
    beta_s[0] = (p_bar / (1.0 - p_bar)).ln();

    // IRLS / Newton-Raphson
    let mut converged = false;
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
            converged = true;
            break;
        }
    }

    // Compute log-likelihoods, probabilities, accuracy, and unscaled covariance
    let mut beta = DVector::zeros(p);
    let mut intercept = beta_s[0];
    for j in 0..k {
        let b = beta_s[j + 1] / x_sds[j];
        beta[j + 1] = b;
        intercept -= b * x_means[j];
    }
    beta[0] = intercept;

    let eta = &xs_mat * &beta_s;
    let mut ll_model = 0.0;
    let mut xtwx = DMatrix::zeros(p, p);
    let (mut tp, mut tn, mut fp, mut fn_) = (0usize, 0usize, 0usize, 0usize);
    for i in 0..n {
        let pr = (1.0 / (1.0 + (-eta[i].clamp(-30.0, 30.0)).exp())).clamp(1e-12, 1.0 - 1e-12);
        ll_model += ys[i] * pr.ln() + (1.0 - ys[i]) * (1.0 - pr).ln();
        let w = (pr * (1.0 - pr)).max(1e-12);
        let row = xs_mat.row(i);
        xtwx += (row.transpose() * row) * w;
        let pred = pr >= 0.5;
        let act = ys[i] > 0.5;
        match (act, pred) {
            (true, true) => tp += 1,
            (false, false) => tn += 1,
            (false, true) => fp += 1,
            (true, false) => fn_ += 1,
        }
    }
    let cov = xtwx.try_inverse().ok_or_else(|| "Failed to invert information matrix.".to_string())?;
    // Standard errors back in the units of the data; row 0 undoes the centering for the intercept.
    let std_err = |j: usize| -> f64 {
        if j > 0 {
            return cov[(j, j)].max(0.0).sqrt() / x_sds[j - 1];
        }
        let undo = DVector::from_fn(p, |i, _| if i == 0 { 1.0 } else { -x_means[i - 1] / x_sds[i - 1] });
        (undo.transpose() * &cov * &undo)[(0, 0)].max(0.0).sqrt()
    };
    let ll_null = n as f64 * (p_bar * p_bar.ln() + (1.0 - p_bar) * (1.0 - p_bar).ln());
    let lr_chi2 = (2.0 * (ll_model - ll_null)).max(0.0);
    let lr_p = 1.0 - ChiSquared::new(k as f64).map_err(|e| e.to_string())?.cdf(lr_chi2);
    let mcfadden = if ll_null.abs() > 1e-12 { 1.0 - ll_model / ll_null } else { 0.0 };
    let acc = (tp + tn) as f64 / n as f64 * 100.0;

    let z_crit = Normal::standard().inverse_cdf(1.0 - alpha / 2.0);
    let chi1 = ChiSquared::new(1.0).map_err(|e| e.to_string())?;
    let mut coef_rows = Vec::new();
    for j in 0..p {
        let name = if j == 0 { "(Intercept)".to_string() } else { x_names[j - 1].clone() };
        let b = beta[j];
        let se = std_err(j);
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

    let cat_syntax = if expanded.coded_summary.is_empty() {
        String::new()
    } else {
        let cats = expanded
            .coded_summary
            .iter()
            .map(|(c, _, _)| c.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        format!(" /CATEGORICAL {cats}")
    };
    let reject = lr_p < alpha;
    Ok(AnalysisResult {
        title: format!("Binary Logistic Regression — {y_col} (= {pos_label})"),
        decision: format!(
            "Omnibus LR χ²({k}) = {lr_chi2:.4}, p = {lr_p:.4}, McFadden R² = {mcfadden:.4}, Accuracy = {acc:.1}%."
        ),
        apa: Some(format!(
            "Logistic regression predicting {y_col} ({pos_label}) was {}, χ²({k}) = {lr_chi2:.2}, {}, McFadden R² = {mcfadden:.3}, correctly classifying {acc:.1}% of cases.",
            if reject { "statistically significant" } else { "not statistically significant" },
            crate::stats::fmt_p_apa(lr_p)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Model Fit Summary".into(),
                headers: vec!["N", "Target Class", "Log-Lik", "LR χ²", "df", "p-value", "McFadden R²", "Accuracy (%)"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!(n), serde_json::json!(pos_label), serde_json::json!(round2(ll_model)), serde_json::json!(round4(lr_chi2)), serde_json::json!(k), serde_json::json!(round4(lr_p)), serde_json::json!(round4(mcfadden)), serde_json::json!(round2(acc))]],
            },
            StatTable {
                caption: "Variables in the Equation (Odds Ratios)".into(),
                headers: vec!["Variable", "B", "SE", "Wald χ²", "p-value", "Exp(B) [OR]", &format!("{}% OR CI", crate::stats::ci_level(alpha))].into_iter().map(String::from).collect(),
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
        r_code: format!("fit <- glm(factor(`{y_col}`) ~ {}, data = data, family = binomial)\nsummary(fit); exp(cbind(OR = coef(fit), confint.default(fit, level = {})))", expanded.r_terms.join(" + "), round4(1.0 - alpha)),
        spss_syntax: format!("LOGISTIC REGRESSION VARIABLES {y_col}\n  /METHOD=ENTER {}{cat_syntax} /PRINT=CI({}).", x_cols.join(" "), crate::stats::ci_level(alpha)),
        save_columns: None,
        guards: {
            let mut guards = Vec::new();
            if !converged {
                guards.push(crate::stats::AssumptionGuard {
                    severity: "warning".into(),
                    assumption: "Perfect Separation".into(),
                    message: "The predictors split the two outcomes exactly, or almost exactly, so the odds ratios have no finite estimate. Do not report B, SE, Wald, p or OR from this table. Drop or merge the predictor that separates them, or collect more cases.".into(),
                    action_label: None,
                    action_request: None,
                });
            }
            guards.extend(crate::stats::guards::check_categorical_coding_info(&expanded.coded_summary));
            guards
        },
        sample_note: None,
    })
}
