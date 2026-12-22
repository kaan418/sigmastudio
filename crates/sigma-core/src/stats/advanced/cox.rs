use crate::dataset::Dataset;
use crate::stats::{round4, sample_var, AnalysisResult, ChartSpec, StatTable};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};
use std::collections::HashSet;

#[derive(Clone)]
struct CoxObs {
    time: f64,
    event: bool,
    z: Vec<f64>,
    x_raw: Vec<f64>,
}

struct BreslowEval {
    loglik: f64,
    score: DVector<f64>,
    info: DMatrix<f64>,
}

/// Evaluate Breslow partial log-likelihood, score vector U(γ), and observed Fisher information I(γ)
/// in O(N p²) via a single backward suffix sweep grouped by distinct event times.
fn eval_breslow(obs: &[CoxObs], gamma: &DVector<f64>) -> Result<BreslowEval, String> {
    let n = obs.len();
    let p = gamma.len();

    let mut etas = Vec::with_capacity(n);
    let mut eta_max = f64::NEG_INFINITY;
    for o in obs {
        let mut e = 0.0_f64;
        for j in 0..p {
            e += o.z[j] * gamma[j];
        }
        if !e.is_finite() {
            return Err("Non-finite linear predictor encountered in Cox regression.".into());
        }
        if e > eta_max {
            eta_max = e;
        }
        etas.push(e);
    }

    let mut weights = Vec::with_capacity(n);
    for &e in &etas {
        let w = (e - eta_max).exp();
        if !w.is_finite() {
            return Err("Numerical overflow in Cox hazard weights.".into());
        }
        weights.push(w);
    }

    let mut loglik = 0.0_f64;
    let mut score = DVector::<f64>::zeros(p);
    let mut info = DMatrix::<f64>::zeros(p, p);

    let mut s0 = 0.0_f64;
    let mut s1 = vec![0.0_f64; p];
    let mut s2 = vec![0.0_f64; p * p];

    let mut end = n;
    while end > 0 {
        let t_cur = obs[end - 1].time;
        let mut start = end - 1;
        while start > 0 && obs[start - 1].time == t_cur {
            start -= 1;
        }

        // First include all observations with time == t_cur into the risk set R(t_cur) = {j : t_j >= t_cur}
        let mut d_ev = 0usize;
        let mut ev_eta_sum = 0.0_f64;
        let mut ev_z_sum = vec![0.0_f64; p];
        for i in start..end {
            let w = weights[i];
            let z = &obs[i].z;
            s0 += w;
            for a in 0..p {
                let wza = w * z[a];
                s1[a] += wza;
                for b in 0..p {
                    s2[a * p + b] += wza * z[b];
                }
            }
            if obs[i].event {
                d_ev += 1;
                ev_eta_sum += etas[i];
                for a in 0..p {
                    ev_z_sum[a] += z[a];
                }
            }
        }

        if d_ev > 0 {
            if s0 <= 0.0 || !s0.is_finite() {
                return Err("Empty or invalid risk set encountered in Cox regression.".into());
            }
            let d_f = d_ev as f64;
            loglik += ev_eta_sum - d_f * (eta_max + s0.ln());
            let mut mean_z = vec![0.0_f64; p];
            for a in 0..p {
                mean_z[a] = s1[a] / s0;
                score[a] += ev_z_sum[a] - d_f * mean_z[a];
            }
            for a in 0..p {
                for b in 0..p {
                    let cov_ab = (s2[a * p + b] / s0) - mean_z[a] * mean_z[b];
                    info[(a, b)] += d_f * cov_ab;
                }
            }
        }

        end = start;
    }

    Ok(BreslowEval {
        loglik,
        score,
        info,
    })
}

/// Cox Proportional Hazards Regression (Breslow partial likelihood + damped Newton-Raphson),
/// reporting Hazard Ratios, 95% CIs, Wald/LR/Score tests, Harrell's C-index, Forest Plot,
/// and Breslow Baseline Survival Curve S₀(t) at mean covariates.
pub fn cox_proportional_hazards(
    ds: &Dataset,
    time_col: &str,
    event_col: &str,
    event_val: &str,
    x_cols: &[String],
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    let ti = ds
        .col_index(time_col)
        .ok_or_else(|| format!("Time column not found: {time_col}"))?;
    let ei = ds
        .col_index(event_col)
        .ok_or_else(|| format!("Event column not found: {event_col}"))?;
    let target_ev = event_val.trim();
    if target_ev.is_empty() {
        return Err("Specify the Event occurred value (e.g., 1 or Yes).".into());
    }

    let mut seen_x = HashSet::new();
    let mut clean_x = Vec::with_capacity(x_cols.len());
    let mut x_indices = Vec::with_capacity(x_cols.len());
    for xc in x_cols {
        if xc == time_col || xc == event_col {
            continue;
        }
        if seen_x.insert(xc.as_str()) {
            let xi = ds
                .col_index(xc)
                .ok_or_else(|| format!("Covariate column not found: {xc}"))?;
            clean_x.push(xc.clone());
            x_indices.push(xi);
        }
    }
    if clean_x.is_empty() {
        return Err("Cox Proportional Hazards requires at least 1 numeric covariate.".into());
    }
    let p_dim = clean_x.len();

    let mut raw_obs: Vec<(f64, bool, Vec<f64>)> = Vec::new();
    for r in 0..ds.n_rows {
        let Some(t) = ds.valid_numeric_at(ti, r) else {
            continue;
        };
        if t < 0.0 {
            return Err("Survival time values must be non-negative (t ≥ 0).".into());
        }
        let raw_e = ds.columns[ei].raw_string(r);
        if raw_e.is_empty() || ds.variables[ei].is_missing_code(&raw_e) {
            continue;
        }
        let is_ev = raw_e.trim() == target_ev
            || ds.variables[ei]
                .format_label(&raw_e)
                .is_some_and(|l| l.trim() == target_ev)
            || raw_e
                .trim()
                .parse::<f64>()
                .ok()
                .zip(target_ev.parse::<f64>().ok())
                .is_some_and(|(a, b)| (a - b).abs() < 1e-9);

        let mut xv = Vec::with_capacity(p_dim);
        let mut ok = true;
        for &xi in &x_indices {
            if let Some(v) = ds.valid_numeric_at(xi, r) {
                xv.push(v);
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            raw_obs.push((t, is_ev, xv));
        }
    }

    let n_total = raw_obs.len();
    let n_events = raw_obs.iter().filter(|o| o.1).count();
    let n_censored = n_total.saturating_sub(n_events);
    if n_total < p_dim + 3 {
        if let Some(c) = clean_x.iter().find(|c| ds.numeric_values(c).map_or(true, |v| v.is_empty())) {
            return Err(format!(
                "'{c}' has no numeric values. Cox regression needs numeric covariates; recode categories to 0/1 first."
            ));
        }
        return Err(format!(
            "Cox regression requires at least {} complete observations.",
            p_dim + 3
        ));
    }
    if n_events < 2 {
        return Err("Cox regression requires at least 2 observed events.".into());
    }

    let mut mean_x = vec![0.0_f64; p_dim];
    let mut sd_x = vec![1.0_f64; p_dim];
    for j in 0..p_dim {
        let vals: Vec<f64> = raw_obs.iter().map(|(_, _, x)| x[j]).collect();
        mean_x[j] = vals.iter().sum::<f64>() / n_total as f64;
        let sd = sample_var(&vals).sqrt();
        if sd <= 1e-15 || !sd.is_finite() {
            return Err(format!("Covariate '{}' has zero variance.", clean_x[j]));
        }
        sd_x[j] = sd;
    }

    let mut obs: Vec<CoxObs> = raw_obs
        .into_iter()
        .map(|(t, ev, x_raw)| {
            let z: Vec<f64> = (0..p_dim)
                .map(|j| (x_raw[j] - mean_x[j]) / sd_x[j])
                .collect();
            CoxObs {
                time: t,
                event: ev,
                z,
                x_raw,
            }
        })
        .collect();
    obs.sort_by(|a, b| a.time.total_cmp(&b.time));

    let null_eval = eval_breslow(&obs, &DVector::<f64>::zeros(p_dim))?;
    let ll_null = null_eval.loglik;
    let score_chi2 = null_eval
        .info
        .clone()
        .try_inverse()
        .map(|inv| {
            let v = null_eval.score.dot(&(&inv * &null_eval.score));
            if v.is_finite() && v >= 0.0 {
                v
            } else {
                0.0
            }
        })
        .unwrap_or(0.0);

    // Damped Newton-Raphson with Levenberg-Marquardt ridge fallback & halving line search
    let mut gamma = DVector::<f64>::zeros(p_dim);
    let mut cur = null_eval;
    let mut converged = false;

    for _ in 0..60 {
        let grad_inf = cur.score.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
        if grad_inf < 1e-7 {
            converged = true;
            break;
        }
        let info_sym = (&cur.info + cur.info.transpose()) * 0.5;
        let step_opt = info_sym.clone().cholesky().map(|c| c.solve(&cur.score));
        let delta = match step_opt {
            Some(d) if d.iter().all(|v| v.is_finite()) => d,
            _ => {
                let mut ridged = info_sym;
                for j in 0..p_dim {
                    ridged[(j, j)] += 1e-5;
                }
                let chol = ridged.cholesky().ok_or_else(|| {
                    "Singular Cox Fisher information matrix (collinear covariates or separation)."
                        .to_string()
                })?;
                chol.solve(&cur.score)
            }
        };

        let delta_inf = delta.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
        let mut step_size = 1.0_f64;
        let mut accepted = false;
        for _ in 0..25 {
            let cand = &gamma + &delta * step_size;
            if cand.iter().any(|&v| !v.is_finite() || v.abs() > 25.0) {
                step_size *= 0.5;
                continue;
            }
            if let Ok(cand_eval) = eval_breslow(&obs, &cand) {
                if cand_eval.loglik >= cur.loglik - 1e-12 {
                    gamma = cand;
                    cur = cand_eval;
                    accepted = true;
                    break;
                }
            }
            step_size *= 0.5;
        }

        if !accepted {
            return Err(
                "Cox regression failed to converge (possible complete/quasi-complete separation in predictors)."
                    .into(),
            );
        }
        if delta_inf * step_size < 1e-9 && cur.score.iter().map(|v| v.abs()).fold(0.0, f64::max) < 1e-6 {
            converged = true;
            break;
        }
    }

    if !converged && cur.score.iter().map(|v| v.abs()).fold(0.0_f64, f64::max) > 1e-3 {
        return Err(
            "Cox regression did not reach likelihood convergence (possible monotone likelihood separation)."
                .into(),
        );
    }

    let info_inv = (&cur.info + cur.info.transpose())
        .scale(0.5)
        .try_inverse()
        .ok_or_else(|| "Cox covariance matrix is singular at MLE.".to_string())?;

    let mut beta = Vec::with_capacity(p_dim);
    let mut se_beta = Vec::with_capacity(p_dim);
    let mut cov_beta = DMatrix::<f64>::zeros(p_dim, p_dim);
    for a in 0..p_dim {
        beta.push(gamma[a] / sd_x[a]);
        for b in 0..p_dim {
            cov_beta[(a, b)] = info_inv[(a, b)] / (sd_x[a] * sd_x[b]);
        }
        se_beta.push(cov_beta[(a, a)].max(0.0).sqrt());
    }

    let norm = Normal::standard();
    let z_crit = norm.inverse_cdf(1.0 - alpha / 2.0);
    let ci_pct = crate::stats::ci_level(alpha);

    let mut coef_rows = Vec::with_capacity(p_dim);
    let mut forest_items = Vec::with_capacity(p_dim);
    let mut sig_covs = Vec::new();
    for j in 0..p_dim {
        let b_val = beta[j];
        let se = se_beta[j];
        let hr = b_val.exp();
        let z_stat = if se > 1e-15 { b_val / se } else { 0.0 };
        let p_val = (2.0 * (1.0 - norm.cdf(z_stat.abs()))).clamp(0.0, 1.0);
        let hr_lo = (b_val - z_crit * se).exp();
        let hr_hi = (b_val + z_crit * se).exp();
        if p_val < alpha {
            sig_covs.push(format!(
                "{} (HR = {:.3}, p = {:.4})",
                clean_x[j], hr, p_val
            ));
        }
        coef_rows.push(vec![
            serde_json::json!(clean_x[j]),
            serde_json::json!(round4(b_val)),
            serde_json::json!(round4(se)),
            serde_json::json!(round4(hr)),
            serde_json::json!(round4(z_stat)),
            serde_json::json!(round4(p_val)),
            serde_json::json!(round4(hr_lo)),
            serde_json::json!(round4(hr_hi)),
        ]);
        forest_items.push(serde_json::json!({
            "label": clean_x[j],
            "est": round4(hr),
            "lo": round4(hr_lo),
            "hi": round4(hr_hi),
        }));
    }

    let ll_full = cur.loglik;
    let lr_chi2 = (2.0 * (ll_full - ll_null)).max(0.0);
    let b_vec = DVector::from_column_slice(&beta);
    let wald_chi2 = cov_beta
        .clone()
        .try_inverse()
        .map(|inv| {
            let v = b_vec.dot(&(&inv * &b_vec));
            if v.is_finite() && v >= 0.0 {
                v
            } else {
                0.0
            }
        })
        .unwrap_or(0.0);

    let chi2_dist = ChiSquared::new(p_dim as f64)
        .map_err(|e| format!("Chi-square distribution error: {e}"))?;
    let lr_p = (1.0 - chi2_dist.cdf(lr_chi2)).clamp(0.0, 1.0);
    let wald_p = (1.0 - chi2_dist.cdf(wald_chi2)).clamp(0.0, 1.0);
    let score_p = (1.0 - chi2_dist.cdf(score_chi2)).clamp(0.0, 1.0);

    // Harrell's Concordance C-index
    let risk_scores: Vec<f64> = obs
        .iter()
        .map(|o| (0..p_dim).map(|j| o.z[j] * gamma[j]).sum::<f64>())
        .collect();
    let mut concordant = 0.0_f64;
    let mut total_pairs = 0.0_f64;
    for i in 0..n_total {
        if !obs[i].event {
            continue;
        }
        for j in 0..n_total {
            if i == j {
                continue;
            }
            let comparable =
                obs[j].time > obs[i].time || (obs[j].time == obs[i].time && !obs[j].event);
            if comparable {
                total_pairs += 1.0;
                if (risk_scores[i] - risk_scores[j]).abs() <= 1e-12 {
                    concordant += 0.5;
                } else if risk_scores[i] > risk_scores[j] {
                    concordant += 1.0;
                }
            }
        }
    }
    let c_index = if total_pairs > 0.0 {
        concordant / total_pairs
    } else {
        0.5
    };

    // Breslow baseline survival curve S0(t) evaluated at mean covariates x_bar
    let mut step_pts: Vec<[f64; 2]> = vec![[0.0, 1.0]];
    let mut cens_pts: Vec<[f64; 2]> = Vec::new();
    let mut cum_h0 = 0.0_f64;
    let mut suffix_w = obs
        .iter()
        .map(|o| {
            let lin: f64 = (0..p_dim)
                .map(|j| (o.x_raw[j] - mean_x[j]) * beta[j])
                .sum();
            lin.clamp(-30.0, 30.0).exp()
        })
        .sum::<f64>();

    let mut idx = 0usize;
    while idx < n_total {
        let t_cur = obs[idx].time;
        let mut block_end = idx + 1;
        while block_end < n_total && obs[block_end].time == t_cur {
            block_end += 1;
        }
        let mut d_ev = 0usize;
        let mut c_cnt = 0usize;
        let mut block_w = 0.0_f64;
        for o in &obs[idx..block_end] {
            if o.event {
                d_ev += 1;
            } else {
                c_cnt += 1;
            }
            let lin: f64 = (0..p_dim)
                .map(|j| (o.x_raw[j] - mean_x[j]) * beta[j])
                .sum();
            block_w += lin.clamp(-30.0, 30.0).exp();
        }
        if d_ev > 0 && suffix_w > 1e-15 {
            cum_h0 += d_ev as f64 / suffix_w;
            let s0_t = (-cum_h0).exp().clamp(0.0, 1.0);
            step_pts.push([round4(t_cur), round4(s0_t)]);
        } else if c_cnt > 0 {
            let s0_t = (-cum_h0).exp().clamp(0.0, 1.0);
            cens_pts.push([round4(t_cur), round4(s0_t)]);
        }
        suffix_w = (suffix_w - block_w).max(0.0);
        idx = block_end;
    }
    if step_pts.len() == 1 || step_pts.last().map(|p| p[0]).unwrap_or(0.0) < obs[n_total - 1].time {
        let last_s = (-cum_h0).exp().clamp(0.0, 1.0);
        step_pts.push([round4(obs[n_total - 1].time), round4(last_s)]);
    }

    let reject = lr_p < alpha;
    let x_joined = clean_x.join(" + ");
    let spss_covs = clean_x.join(" ");
    let tables = vec![
        StatTable {
            caption: "Cox Proportional Hazards — Model Summary".into(),
            headers: vec!["Metric", "Value"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: vec![
                vec![serde_json::json!("Observations (N)"), serde_json::json!(n_total)],
                vec![serde_json::json!("Observed Events"), serde_json::json!(n_events)],
                vec![serde_json::json!("Censored"), serde_json::json!(n_censored)],
                vec![serde_json::json!("Partial Log-Lik (Null)"), serde_json::json!(round4(ll_null))],
                vec![serde_json::json!("Partial Log-Lik (Model)"), serde_json::json!(round4(ll_full))],
                vec![serde_json::json!("Likelihood Ratio χ²"), serde_json::json!(round4(lr_chi2))],
                vec![serde_json::json!("LR Test df"), serde_json::json!(p_dim)],
                vec![serde_json::json!("LR Test p-value"), serde_json::json!(round4(lr_p))],
                vec![serde_json::json!("Global Wald χ²"), serde_json::json!(round4(wald_chi2))],
                vec![serde_json::json!("Wald Test p-value"), serde_json::json!(round4(wald_p))],
                vec![serde_json::json!("Global Score χ²"), serde_json::json!(round4(score_chi2))],
                vec![serde_json::json!("Score Test p-value"), serde_json::json!(round4(score_p))],
                vec![serde_json::json!("Concordance (C-index)"), serde_json::json!(round4(c_index))],
            ],
        },
        StatTable {
            caption: "Covariates & Hazard Ratios (Breslow Partial Likelihood)".into(),
            headers: vec![
                "Covariate".into(),
                "Coef (β)".into(),
                "SE".into(),
                "Hazard Ratio (e^β)".into(),
                "z".into(),
                "p-value".into(),
                format!("{ci_pct}% HR Lower"),
                format!("{ci_pct}% HR Upper"),
            ],
            rows: coef_rows,
        },
    ];

    Ok(AnalysisResult {
        title: format!("Cox Proportional Hazards — {time_col} ({event_col} = {target_ev})"),
        decision: format!(
            "Global LR χ²({p_dim}) = {lr_chi2:.4}, p = {lr_p:.4} (C-index = {c_index:.4}, Events = {n_events}/{n_total}) → {}. {}",
            if reject { "Reject H₀" } else { "Fail to reject H₀" },
            if sig_covs.is_empty() {
                "No individual covariate reached α significance.".to_string()
            } else {
                format!("Significant hazard predictors: {}.", sig_covs.join(", "))
            }
        ),
        apa: Some(format!(
            "A Cox proportional hazards model (N = {n_total}, events = {n_events}) predicting time-to-{event_col} from [{x_joined}] was {}, χ²({p_dim}) = {lr_chi2:.2}, {}, Harrell's C = {c_index:.3}.",
            if reject { "statistically significant" } else { "not statistically significant" },
            crate::stats::fmt_p_apa(lr_p)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts: vec![
            ChartSpec {
                title: format!("Hazard Ratios ({ci_pct}% CI Forest Plot)"),
                chart_type: "forest".into(),
                payload: serde_json::json!({
                    "items": forest_items,
                    "ref_x": 1.0,
                    "x_name": "Hazard Ratio (e^β)",
                    "ref_label": "HR = 1.0",
                }),
            },
            ChartSpec {
                title: "Baseline Survival S₀(t) at Mean Covariates".into(),
                chart_type: "km_curve".into(),
                payload: serde_json::json!({
                    "x_name": time_col,
                    "y_name": "Baseline Survival S₀(t)",
                    "series": [{
                        "name": "Baseline S₀(t)",
                        "steps": step_pts,
                        "censored": cens_pts,
                    }],
                }),
            },
        ],
        r_code: format!(
            "library(survival)\nfit <- coxph(Surv(`{time_col}`, `{event_col}` == \"{target_ev}\") ~ {}, data = data, ties = \"breslow\")\nsummary(fit, conf.int = {})",
            clean_x.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(" + "),
            crate::stats::round4(1.0 - alpha)
        ),
        spss_syntax: format!(
            "COXREG {time_col}\n  /STATUS={event_col}({target_ev})\n  /METHOD=ENTER {spss_covs}\n  /PRINT=CI({ci_pct})."
        ),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
