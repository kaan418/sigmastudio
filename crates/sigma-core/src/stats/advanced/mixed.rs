use crate::dataset::Dataset;
use crate::stats::{round4, sample_var, AnalysisResult, ChartSpec, StatTable};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};
use std::collections::{BTreeMap, HashSet};

struct ClusterData {
    rows: Vec<(f64, Vec<f64>)>, // (y, standardized predictors [1.0, z1, ...])
}

struct ThetaEval {
    beta_std: DVector<f64>,
    xtx_std: DMatrix<f64>,
    sigma2: f64,
    tau2: f64,
    ll_reml: f64,
    ll_ml: f64,
}

fn eval_theta(
    theta: f64,
    clusters: &[ClusterData],
    n_total: usize,
    p_dim: usize,
    reml: bool,
    logdet_scale_shift: f64,
) -> Result<ThetaEval, String> {
    let th = theta.max(0.0);
    let mut xtx = DMatrix::<f64>::zeros(p_dim, p_dim);
    let mut xty = DVector::<f64>::zeros(p_dim);
    let mut yty = 0.0_f64;
    let mut logdet_v = 0.0_f64;

    for cl in clusters {
        let nj = cl.rows.len() as f64;
        let coef = if th > 0.0 {
            th / (1.0 + nj * th)
        } else {
            0.0
        };
        if th > 0.0 {
            logdet_v += (1.0 + nj * th).ln();
        }

        let mut sum_x = vec![0.0_f64; p_dim];
        let mut sum_y = 0.0_f64;
        for (y, x) in &cl.rows {
            sum_y += y;
            yty += y * y;
            for a in 0..p_dim {
                sum_x[a] += x[a];
                xty[a] += x[a] * y;
                for b in 0..p_dim {
                    xtx[(a, b)] += x[a] * x[b];
                }
            }
        }
        if coef > 0.0 {
            yty -= coef * sum_y * sum_y;
            for a in 0..p_dim {
                xty[a] -= coef * sum_x[a] * sum_y;
                for b in 0..p_dim {
                    xtx[(a, b)] -= coef * sum_x[a] * sum_x[b];
                }
            }
        }
    }

    let chol = xtx.clone().cholesky().ok_or_else(|| {
        "Design matrix X is rank-deficient or collinear inside Linear Mixed Model.".to_string()
    })?;
    let beta_std = chol.solve(&xty);
    let quad_proj = beta_std.dot(&xty);
    let q_ss = (yty - quad_proj).max(1e-18);

    let df_reml = (n_total - p_dim) as f64;
    let n_f = n_total as f64;
    let sigma2 = if reml { q_ss / df_reml } else { q_ss / n_f };
    let sigma2_reml = q_ss / df_reml;
    let sigma2_ml = q_ss / n_f;

    let mut logdet_xtx_std = 0.0_f64;
    let l_mat = chol.l();
    for a in 0..p_dim {
        let d = l_mat[(a, a)].abs();
        if d <= 0.0 || !d.is_finite() {
            return Err("Singular fixed-effects information matrix.".into());
        }
        logdet_xtx_std += 2.0 * d.ln();
    }
    let logdet_xtx_orig = logdet_xtx_std + logdet_scale_shift;

    let two_pi = 2.0 * std::f64::consts::PI;
    let ll_reml = -0.5
        * (df_reml * (two_pi * sigma2_reml).ln() + logdet_v + logdet_xtx_orig + df_reml);
    let ll_ml = -0.5 * (n_f * (two_pi * sigma2_ml).ln() + logdet_v + n_f);

    Ok(ThetaEval {
        beta_std,
        xtx_std: xtx,
        sigma2,
        tau2: th * sigma2,
        ll_reml,
        ll_ml,
    })
}

/// Two-level Linear Mixed Model (Hierarchical Linear Model / HLM) with cluster-level
/// random intercept: y_ij = β_0 + X_ij β + u_j + ε_ij, u_j ~ N(0, τ²), ε_ij ~ N(0, σ²).
/// Uses O(N p²) Sherman-Morrison GLS profiling + global scan and Brent-golden refinement.
pub fn mixed_linear_model(
    ds: &Dataset,
    y_col: &str,
    x_cols: &[String],
    grp_col: &str,
    reml: bool,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    let y_idx = ds
        .col_index(y_col)
        .ok_or_else(|| format!("Dependent variable not found: {y_col}"))?;
    let g_idx = ds
        .col_index(grp_col)
        .ok_or_else(|| format!("Grouping / cluster variable not found: {grp_col}"))?;
    if y_col == grp_col {
        return Err("Dependent variable and cluster variable must be different.".into());
    }

    let mut seen_x = HashSet::new();
    let mut clean_x = Vec::with_capacity(x_cols.len());
    let mut x_indices = Vec::with_capacity(x_cols.len());
    for xc in x_cols {
        if xc == y_col || xc == grp_col {
            continue;
        }
        if seen_x.insert(xc.as_str()) {
            let idx = ds
                .col_index(xc)
                .ok_or_else(|| format!("Predictor variable not found: {xc}"))?;
            clean_x.push(xc.clone());
            x_indices.push(idx);
        }
    }

    let q_pred = clean_x.len();
    let p_dim = 1 + q_pred;
    let g_meta = &ds.variables[g_idx];
    let mut raw_groups: BTreeMap<String, Vec<(f64, Vec<f64>)>> = BTreeMap::new();

    for r in 0..ds.n_rows {
        let Some(yv) = ds.valid_numeric_at(y_idx, r) else {
            continue;
        };
        let raw_g = ds.columns[g_idx].raw_string(r);
        if raw_g.is_empty() || g_meta.is_missing_code(&raw_g) {
            continue;
        }
        let mut xv = Vec::with_capacity(q_pred);
        let mut ok = true;
        for &xi in &x_indices {
            if let Some(val) = ds.valid_numeric_at(xi, r) {
                xv.push(val);
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            let lbl = g_meta.format_label(&raw_g).unwrap_or(&raw_g).to_string();
            raw_groups.entry(lbl).or_default().push((yv, xv));
        }
    }

    let n_groups = raw_groups.len();
    if n_groups < 2 {
        return Err("Linear Mixed Model requires at least 2 clusters/groups.".into());
    }
    let n_total: usize = raw_groups.values().map(|v| v.len()).sum();
    if n_total <= p_dim + 1 {
        return Err(format!(
            "Linear Mixed Model requires more observations ({n_total}) than fixed parameters + 1 ({}).",
            p_dim + 1
        ));
    }
    if !raw_groups.values().any(|v| v.len() >= 2) {
        return Err(
            "Every cluster has only 1 observation; random intercept variance is unidentifiable from residual variance."
                .into(),
        );
    }

    // Standardize predictors internally for conditioning, while preserving exact Jacobian to unscale cleanly
    let all_y: Vec<f64> = raw_groups
        .values()
        .flat_map(|rows| rows.iter().map(|(y, _)| *y))
        .collect();
    if sample_var(&all_y) <= 1e-18 {
        return Err(format!("Dependent variable '{y_col}' has zero variance."));
    }

    let mut mean_x = vec![0.0_f64; q_pred];
    let mut sd_x = vec![1.0_f64; q_pred];
    let mut logdet_scale_shift = 0.0_f64;
    for r in 0..q_pred {
        let col_vals: Vec<f64> = raw_groups
            .values()
            .flat_map(|rows| rows.iter().map(move |(_, x)| x[r]))
            .collect();
        let m = col_vals.iter().sum::<f64>() / n_total as f64;
        let sd = sample_var(&col_vals).sqrt();
        if sd <= 1e-15 || !sd.is_finite() {
            return Err(format!("Predictor '{}' has zero variance.", clean_x[r]));
        }
        mean_x[r] = m;
        sd_x[r] = sd;
        // det(T) for transforming standardized X to original X: T_rr = 1/sd_r?
        // X_orig = X_std * A where diag(A) = [1, sd_1, ..., sd_q], so X_orig^T V^-1 X_orig = A^T (X_std^T V^-1 X_std) A
        // => log|X_orig^T V^-1 X_orig| = log|X_std^T V^-1 X_std| + 2 * sum ln(sd_r)
        logdet_scale_shift += 2.0 * sd.ln();
    }

    let clusters: Vec<ClusterData> = raw_groups
        .values()
        .map(|rows| {
            let std_rows = rows
                .iter()
                .map(|(y, xv)| {
                    let mut z = Vec::with_capacity(p_dim);
                    z.push(1.0);
                    for r in 0..q_pred {
                        z.push((xv[r] - mean_x[r]) / sd_x[r]);
                    }
                    (*y, z)
                })
                .collect();
            ClusterData { rows: std_rows }
        })
        .collect();

    let obj = |theta: f64| -> Result<(f64, ThetaEval), String> {
        let ev = eval_theta(theta, &clusters, n_total, p_dim, reml, logdet_scale_shift)?;
        let val = if reml { ev.ll_reml } else { ev.ll_ml };
        Ok((val, ev))
    };

    // Global log-grid scan over phi in [-20, 20] + golden-section refinement + theta=0 boundary check
    let mut best_phi = 0.0_f64;
    let mut best_ll = f64::NEG_INFINITY;
    let grid_n = 121usize;
    let mut grid_phis = Vec::with_capacity(grid_n);
    let mut grid_lls = Vec::with_capacity(grid_n);

    for i in 0..grid_n {
        let phi = -20.0 + (40.0 * i as f64) / ((grid_n - 1) as f64);
        let (ll, _) = obj(phi.exp())?;
        grid_phis.push(phi);
        grid_lls.push(ll);
        if ll > best_ll {
            best_ll = ll;
            best_phi = phi;
        }
    }

    let best_idx = grid_lls
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(idx, _)| idx)
        .unwrap_or(0);
    let lo_idx = best_idx.saturating_sub(2);
    let hi_idx = (best_idx + 2).min(grid_n - 1);
    let mut a = grid_phis[lo_idx];
    let mut b = grid_phis[hi_idx];
    let phi_gr = (5.0_f64.sqrt() - 1.0) / 2.0;

    let mut x1 = b - phi_gr * (b - a);
    let mut x2 = a + phi_gr * (b - a);
    let mut f1 = obj(x1.exp())?.0;
    let mut f2 = obj(x2.exp())?.0;
    for _ in 0..64 {
        if (b - a).abs() < 1e-11 {
            break;
        }
        if f1 < f2 {
            a = x1;
            x1 = x2;
            f1 = f2;
            x2 = a + phi_gr * (b - a);
            f2 = obj(x2.exp())?.0;
        } else {
            b = x2;
            x2 = x1;
            f2 = f1;
            x1 = b - phi_gr * (b - a);
            f1 = obj(x1.exp())?.0;
        }
    }
    let refined_phi = 0.5 * (a + b);
    let (refined_ll, _) = obj(refined_phi.exp())?;
    if refined_ll >= best_ll {
        best_ll = refined_ll;
        best_phi = refined_phi;
    }

    let (ols_ll, ols_eval) = obj(0.0)?;
    let (best_theta, fit) = if ols_ll >= best_ll {
        (0.0_f64, ols_eval)
    } else {
        let th = best_phi.exp();
        let (_, ev) = obj(th)?;
        (th, ev)
    };

    // Unscale fixed effects and exact covariance via Jacobian J (beta_orig = J * beta_std)
    let xtx_std_inv = fit
        .xtx_std
        .clone()
        .try_inverse()
        .ok_or_else(|| "Failed to invert fixed-effects matrix.".to_string())?;
    let cov_std = &xtx_std_inv * fit.sigma2;

    let mut j_mat = DMatrix::<f64>::zeros(p_dim, p_dim);
    j_mat[(0, 0)] = 1.0;
    for r in 0..q_pred {
        j_mat[(0, 1 + r)] = -mean_x[r] / sd_x[r];
        j_mat[(1 + r, 1 + r)] = 1.0 / sd_x[r];
    }
    let beta_orig = &j_mat * &fit.beta_std;
    let cov_orig = &j_mat * &cov_std * j_mat.transpose();

    let norm = Normal::standard();
    let z_crit = norm.inverse_cdf(1.0 - alpha / 2.0);
    let ci_pct = crate::stats::ci_level(alpha);

    let mut fe_names = Vec::with_capacity(p_dim);
    fe_names.push("(Intercept)".to_string());
    fe_names.extend(clean_x.iter().cloned());

    let mut fe_rows: Vec<Vec<serde_json::Value>> = Vec::with_capacity(p_dim);
    let mut sig_predictors = Vec::new();
    for a_i in 0..p_dim {
        let est = beta_orig[a_i];
        let se = cov_orig[(a_i, a_i)].max(0.0).sqrt();
        let z_stat = if se > 1e-15 { est / se } else { 0.0 };
        let p_val = (2.0 * (1.0 - norm.cdf(z_stat.abs()))).clamp(0.0, 1.0);
        let lo = est - z_crit * se;
        let hi = est + z_crit * se;
        if a_i > 0 && p_val < alpha {
            sig_predictors.push(format!("{} (β = {:.3}, p = {:.4})", fe_names[a_i], est, p_val));
        }
        fe_rows.push(vec![
            serde_json::json!(fe_names[a_i]),
            serde_json::json!(round4(est)),
            serde_json::json!(round4(se)),
            serde_json::json!(round4(z_stat)),
            serde_json::json!(round4(p_val)),
            serde_json::json!(round4(lo)),
            serde_json::json!(round4(hi)),
        ]);
    }

    let total_var = (fit.tau2 + fit.sigma2).max(1e-18);
    let icc = (fit.tau2 / total_var).clamp(0.0, 1.0);
    let chosen_ll = if reml { fit.ll_reml } else { fit.ll_ml };
    let lrt_chi2 = (2.0 * (chosen_ll - ols_ll)).max(0.0);
    let chi2_dist = ChiSquared::new(1.0)
        .map_err(|e| format!("Chi-square distribution error: {e}"))?;
    let lrt_p = (1.0 - chi2_dist.cdf(lrt_chi2)).clamp(0.0, 1.0);

    // AIC / BIC from the reported (REML or ML) log-likelihood, as R's lme4 does, with p + 2 parameters (fixed + tau2 + sigma2)
    let k_params = (p_dim + 2) as f64;
    let aic = -2.0 * chosen_ll + 2.0 * k_params;
    let bic = -2.0 * chosen_ll + k_params * (n_total as f64).ln();

    // Cluster BLUP random intercepts u_j
    let mut blups: Vec<(String, usize, f64, f64, f64, f64)> = Vec::with_capacity(n_groups);
    for (lbl, raw_obs) in &raw_groups {
        let nj = raw_obs.len();
        let nj_f = nj as f64;
        let mean_resid = raw_obs
            .iter()
            .map(|(yv, xv)| {
                let mut pred = beta_orig[0];
                for r in 0..q_pred {
                    pred += beta_orig[1 + r] * xv[r];
                }
                yv - pred
            })
            .sum::<f64>()
            / nj_f;
        let shrink = if best_theta > 0.0 {
            (nj_f * best_theta) / (1.0 + nj_f * best_theta)
        } else {
            0.0
        };
        let u_hat = shrink * mean_resid;
        let post_sd = (fit.tau2 / (1.0 + nj_f * best_theta)).max(0.0).sqrt();
        let lo = u_hat - z_crit * post_sd;
        let hi = u_hat + z_crit * post_sd;
        blups.push((lbl.clone(), nj, u_hat, post_sd, lo, hi));
    }
    blups.sort_by(|a, b| a.2.total_cmp(&b.2));

    let blup_rows: Vec<Vec<serde_json::Value>> = blups
        .iter()
        .take(50)
        .map(|(lbl, nj, u, se, lo, hi)| {
            vec![
                serde_json::json!(lbl),
                serde_json::json!(nj),
                serde_json::json!(round4(*u)),
                serde_json::json!(round4(*se)),
                serde_json::json!(round4(*lo)),
                serde_json::json!(round4(*hi)),
            ]
        })
        .collect();

    let forest_items: Vec<serde_json::Value> = blups
        .iter()
        .take(35)
        .map(|(lbl, _, u, _, lo, hi)| {
            serde_json::json!({
                "label": lbl,
                "est": round4(*u),
                "lo": round4(*lo),
                "hi": round4(*hi),
            })
        })
        .collect();

    let method_str = if reml { "REML" } else { "ML" };
    let reject = lrt_p < alpha;

    let tables = vec![
        StatTable {
            caption: format!("Mixed Model Summary & Variance Components ({method_str})"),
            headers: vec!["Metric", "Value"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: vec![
                vec![serde_json::json!("Estimation Method"), serde_json::json!(method_str)],
                vec![serde_json::json!("Observations (N)"), serde_json::json!(n_total)],
                vec![serde_json::json!("Clusters / Groups (G)"), serde_json::json!(n_groups)],
                vec![serde_json::json!("Group Intercept Var (τ²)"), serde_json::json!(round4(fit.tau2))],
                vec![serde_json::json!("Residual Var (σ²)"), serde_json::json!(round4(fit.sigma2))],
                vec![serde_json::json!("Intraclass Correlation (ICC)"), serde_json::json!(round4(icc))],
                vec![serde_json::json!("Log-Likelihood"), serde_json::json!(round4(chosen_ll))],
                vec![serde_json::json!(format!("AIC ({})", if reml { "REML" } else { "ML" })), serde_json::json!(round4(aic))],
                vec![serde_json::json!(format!("BIC ({})", if reml { "REML" } else { "ML" })), serde_json::json!(round4(bic))],
                vec![serde_json::json!("LRT vs OLS (χ², df=1)"), serde_json::json!(round4(lrt_chi2))],
                vec![serde_json::json!("LRT vs OLS p-value"), serde_json::json!(round4(lrt_p))],
            ],
        },
        StatTable {
            caption: "Fixed Effects Estimates".into(),
            headers: vec![
                "Term".into(),
                "Estimate".into(),
                "SE".into(),
                "z".into(),
                "p-value".into(),
                format!("{ci_pct}% CI Lower"),
                format!("{ci_pct}% CI Upper"),
            ],
            rows: fe_rows,
        },
        StatTable {
            caption: format!("Random Intercepts (BLUPs by {grp_col}, Sorted)"),
            headers: vec![
                grp_col.to_string(),
                "N".into(),
                "BLUP (u_j)".into(),
                "Cond. SE".into(),
                format!("{ci_pct}% CI Lower"),
                format!("{ci_pct}% CI Upper"),
            ],
            rows: blup_rows,
        },
    ];

    let x_rhs = if clean_x.is_empty() {
        "1".to_string()
    } else {
        clean_x.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(" + ")
    };
    let spss_with = if clean_x.is_empty() {
        String::new()
    } else {
        format!(" WITH {}", clean_x.join(" "))
    };
    let spss_fixed = if clean_x.is_empty() {
        String::new()
    } else {
        format!(" {}", clean_x.join(" "))
    };

    Ok(AnalysisResult {
        title: format!("Linear Mixed Model (HLM) — {y_col} | (1 | {grp_col})"),
        decision: format!(
            "ICC = {icc:.4} (τ² = {:.4}, σ² = {:.4}); LRT vs OLS χ²(1) = {lrt_chi2:.3}, p = {lrt_p:.4}. {}",
            fit.tau2,
            fit.sigma2,
            if sig_predictors.is_empty() {
                if clean_x.is_empty() {
                    "Unconditional null random-intercept model.".to_string()
                } else {
                    "No fixed predictors reached α significance.".to_string()
                }
            } else {
                format!("Significant fixed predictors: {}.", sig_predictors.join(", "))
            }
        ),
        apa: Some(format!(
            "A two-level linear mixed model ({method_str}) clustering {y_col} within {n_groups} {grp_col} groups (N = {n_total}) yielded ICC = {icc:.3} (τ² = {:.3}, σ² = {:.3}), with random intercepts {} model fit over OLS, χ²(1) = {lrt_chi2:.2}, {}.",
            fit.tau2,
            fit.sigma2,
            if reject { "significantly improving" } else { "not significantly improving" },
            crate::stats::fmt_p_apa(lrt_p)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts: vec![ChartSpec {
            title: format!("Cluster Random Intercepts (BLUP ± {ci_pct}% CI)"),
            chart_type: "forest".into(),
            payload: serde_json::json!({
                "items": forest_items,
                "ref_x": 0.0,
                "x_name": "Random Intercept (u_j)",
                "ref_label": "0 (Grand Intercept)",
            }),
        }],
        r_code: format!(
            "library(lme4)\nfit <- lmer(`{y_col}` ~ {x_rhs} + (1 | `{grp_col}`), data = data, REML = {})\nsummary(fit)",
            if reml { "TRUE" } else { "FALSE" }
        ),
        spss_syntax: format!(
            "MIXED {y_col}{spss_with}\n  /FIXED={spss_fixed} | SSTYPE(3)\n  /METHOD={method_str}\n  /PRINT=SOLUTION TESTCOV\n  /RANDOM=INTERCEPT | SUBJECT({grp_col})."
        ),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
