use crate::dataset::Dataset;
use crate::stats::{round4, AnalysisResult, ChartSpec, StatTable};
use statrs::distribution::{ContinuousCDF, Normal};
use statrs::function::gamma::gamma;

/// 2-Parameter Weibull Reliability & Life-Data Analysis via Maximum Likelihood Estimation (MLE).
/// Supports complete failure data and right-censored observations, reporting Shape (β), Scale (η),
/// MTTF, B-life percentiles (B1–B95) with delta-method CIs, Reliability curve R(t), and Weibull Probability Plot.
pub fn weibull_reliability(
    ds: &Dataset,
    time_col: &str,
    event_col: Option<&str>,
    event_val: Option<&str>,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    let ti = ds
        .col_index(time_col)
        .ok_or_else(|| format!("Time column not found: {time_col}"))?;

    let ev_cfg = match event_col.filter(|s| !s.trim().is_empty()) {
        Some(ec) => {
            let ei = ds
                .col_index(ec)
                .ok_or_else(|| format!("Event / status column not found: {ec}"))?;
            let val = event_val
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("1")
                .to_string();
            Some((ei, ec.to_string(), val))
        }
        None => None,
    };

    let mut obs: Vec<(f64, bool)> = Vec::new();
    for r in 0..ds.n_rows {
        let Some(t) = ds.valid_numeric_at(ti, r) else {
            continue;
        };
        if t <= 0.0 {
            return Err(
                "Weibull Reliability Analysis requires strictly positive failure/censoring times (t > 0)."
                    .into(),
            );
        }
        let is_fail = if let Some((ei, _, ref target)) = ev_cfg {
            let raw_e = ds.columns[ei].raw_string(r);
            if raw_e.is_empty() || ds.variables[ei].is_missing_code(&raw_e) {
                continue;
            }
            raw_e.trim() == target
                || ds.variables[ei]
                    .format_label(&raw_e)
                    .is_some_and(|l| l.trim() == target)
                || raw_e
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .zip(target.parse::<f64>().ok())
                    .is_some_and(|(a, b)| (a - b).abs() < 1e-9)
        } else {
            true
        };
        obs.push((t, is_fail));
    }

    let n_total = obs.len();
    let fail_times: Vec<f64> = obs.iter().filter(|o| o.1).map(|o| o.0).collect();
    let d_fail = fail_times.len();
    if n_total < 3 || d_fail < 2 {
        return Err("Weibull MLE requires at least 3 observations and ≥ 2 observed failures.".into());
    }
    let min_fail = fail_times.iter().copied().fold(f64::INFINITY, f64::min);
    let max_fail = fail_times.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (max_fail - min_fail).abs() <= 1e-12 {
        return Err("All observed failure times are identical; Weibull MLE is undefined.".into());
    }

    let lnt: Vec<f64> = obs.iter().map(|(t, _)| t.ln()).collect();
    let lnt_max = lnt.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let lnt_fail_sum: f64 = obs
        .iter()
        .zip(lnt.iter())
        .filter(|(o, _)| o.1)
        .map(|(_, &lt)| lt)
        .sum();
    let lnt_fail_mean = lnt_fail_sum / d_fail as f64;

    // 1D profile score equation g(beta) = 1/beta + mean(ln t_fail) - sum(w_i ln t_i)/sum(w_i) = 0
    // where w_i = exp(beta * (ln t_i - lnt_max)) is strictly overflow-free for all beta > 0.
    let score_fn = |beta: f64| -> f64 {
        let mut sw = 0.0_f64;
        let mut swl = 0.0_f64;
        for &lt in &lnt {
            let w = (beta * (lt - lnt_max)).exp();
            sw += w;
            swl += w * lt;
        }
        (1.0 / beta) + lnt_fail_mean - (swl / sw.max(1e-300))
    };

    let mut lo = 0.01_f64;
    let mut hi = 50.0_f64;
    while score_fn(lo) < 0.0 && lo > 1e-6 {
        lo *= 0.25;
    }
    while score_fn(hi) > 0.0 && hi < 500.0 {
        hi *= 2.0;
    }
    let f_lo = score_fn(lo);
    let f_hi = score_fn(hi);
    if !(f_lo.is_finite() && f_hi.is_finite()) || f_lo * f_hi > 0.0 {
        return Err("Unable to bracket Weibull shape parameter β MLE on this dataset.".into());
    }

    // Safeguarded bisection to 1e-12 precision (strictly monotone decreasing score_fn)
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if (hi - lo) < 1e-12 * mid.max(1.0) {
            break;
        }
        let fm = score_fn(mid);
        if fm > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let beta = 0.5 * (lo + hi);

    let sum_w: f64 = lnt.iter().map(|&lt| (beta * (lt - lnt_max)).exp()).sum();
    let ln_eta = lnt_max + ((sum_w / d_fail as f64).ln() / beta);
    let eta = ln_eta.exp();
    if !(beta.is_finite() && eta.is_finite() && beta > 0.0 && eta > 0.0) {
        return Err("Weibull MLE produced non-finite parameters.".into());
    }

    // Log-likelihood & exact 2x2 observed Fisher Information in (beta, eta)
    let mut sum_u = 0.0_f64;
    let mut sum_uz = 0.0_f64;
    let mut sum_uz2 = 0.0_f64;
    for &lt in &lnt {
        let z = lt - ln_eta;
        let u = (beta * z).exp();
        sum_u += u;
        sum_uz += u * z;
        sum_uz2 += u * z * z;
    }
    let d_f = d_fail as f64;
    let loglik = d_f * (beta.ln() - beta * ln_eta) + (beta - 1.0) * lnt_fail_sum - sum_u;

    let i_bb = d_f / (beta * beta) + sum_uz2;
    let i_be = (d_f - sum_u - beta * sum_uz) / eta;
    let i_ee = (-d_f * beta + beta * (beta + 1.0) * sum_u) / (eta * eta);
    let det = i_bb * i_ee - i_be * i_be;
    let (se_beta, se_eta, cov_be) = if det > 1e-18 && i_bb > 0.0 && i_ee > 0.0 {
        let v_bb = i_ee / det;
        let v_ee = i_bb / det;
        let c_be = -i_be / det;
        (v_bb.max(0.0).sqrt(), v_ee.max(0.0).sqrt(), c_be)
    } else {
        (0.0, 0.0, 0.0)
    };

    let norm = Normal::standard();
    let z_crit = norm.inverse_cdf(1.0 - alpha / 2.0);
    let ci_pct = crate::stats::ci_level(alpha);

    let pos_ci = |est: f64, se: f64| -> (f64, f64) {
        if se <= 0.0 || est <= 0.0 {
            return (est, est);
        }
        let se_ln = se / est;
        (
            (est.ln() - z_crit * se_ln).exp(),
            (est.ln() + z_crit * se_ln).exp(),
        )
    };
    let (beta_lo, beta_hi) = pos_ci(beta, se_beta);
    let (eta_lo, eta_hi) = pos_ci(eta, se_eta);

    let mttf = eta * gamma(1.0 + 1.0 / beta);
    let aic = -2.0 * loglik + 4.0;
    let bic = -2.0 * loglik + 2.0 * (n_total as f64).ln();

    // B-Life Percentiles with delta-method CIs in log(t_p) space
    let pcts: [f64; 7] = [0.01, 0.05, 0.10, 0.25, 0.50, 0.90, 0.95];
    let mut b_rows = Vec::with_capacity(pcts.len());
    let mut b10 = 0.0;
    let mut b50 = 0.0;
    let mut b90 = 0.0;

    for &p in &pcts {
        let yp = -(1.0 - p).ln();
        let ln_tp = ln_eta + yp.ln() / beta;
        let tp = ln_tp.exp();
        let g_b = -yp.ln() / (beta * beta);
        let g_e = 1.0 / eta;
        let var_ln_tp = (g_b * g_b * se_beta * se_beta
            + 2.0 * g_b * g_e * cov_be
            + g_e * g_e * se_eta * se_eta)
            .max(0.0);
        let se_tp = tp * var_ln_tp.sqrt();
        let tp_lo = (ln_tp - z_crit * var_ln_tp.sqrt()).exp();
        let tp_hi = (ln_tp + z_crit * var_ln_tp.sqrt()).exp();
        if (p - 0.10).abs() < 1e-6 {
            b10 = tp;
        } else if (p - 0.50).abs() < 1e-6 {
            b50 = tp;
        } else if (p - 0.90).abs() < 1e-6 {
            b90 = tp;
        }
        b_rows.push(vec![
            serde_json::json!(format!("B{}", (p * 100.0).round() as i64)),
            serde_json::json!(round4(tp)),
            serde_json::json!(round4(se_tp)),
            serde_json::json!(round4(tp_lo)),
            serde_json::json!(round4(tp_hi)),
        ]);
    }

    // Empirical Kaplan-Meier survival step points & Weibull Probability Plot coordinates
    let mut sorted = obs.clone();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut emp_steps: Vec<[f64; 2]> = vec![[0.0, 1.0]];
    let mut emp_cens: Vec<[f64; 2]> = Vec::new();
    let mut prob_x: Vec<f64> = Vec::new();
    let mut prob_y: Vec<f64> = Vec::new();
    let mut prob_line: Vec<f64> = Vec::new();

    let mut surv = 1.0_f64;
    let mut n_risk = n_total;
    let mut idx = 0usize;
    while idx < n_total {
        let t_cur = sorted[idx].0;
        let mut d_ev = 0usize;
        let mut c_cnt = 0usize;
        while idx < n_total && (sorted[idx].0 - t_cur).abs() <= 1e-12 {
            if sorted[idx].1 {
                d_ev += 1;
            } else {
                c_cnt += 1;
            }
            idx += 1;
        }
        if d_ev > 0 {
            let s_prev = surv;
            surv *= 1.0 - (d_ev as f64 / n_risk as f64);
            emp_steps.push([round4(t_cur), round4(surv)]);
            // Midpoint plotting position for clean Weibull probability plot
            let f_mid = (1.0 - 0.5 * (s_prev + surv)).clamp(0.005, 0.995);
            let x_val = t_cur.ln();
            let y_val = (-(1.0 - f_mid).ln()).ln();
            prob_x.push(round4(x_val));
            prob_y.push(round4(y_val));
            prob_line.push(round4(beta * (x_val - ln_eta)));
        } else if c_cnt > 0 {
            emp_cens.push([round4(t_cur), round4(surv)]);
        }
        n_risk = n_risk.saturating_sub(d_ev + c_cnt);
    }

    // Smooth fitted Weibull Reliability curve R(t) = exp(-(t/eta)^beta)
    let t_max_plot = sorted.last().map(|o| o.0).unwrap_or(eta) * 1.08;
    let mut fit_steps: Vec<[f64; 2]> = Vec::with_capacity(61);
    for i in 0..=60 {
        let t = t_max_plot * (i as f64 / 60.0);
        let r_t = if t <= 0.0 {
            1.0
        } else {
            (-(t / eta).powf(beta)).exp().clamp(0.0, 1.0)
        };
        fit_steps.push([round4(t), round4(r_t)]);
    }

    let regime = if beta_hi < 1.0 {
        "Infant Mortality / Decreasing Hazard (β < 1)"
    } else if beta_lo > 1.0 {
        "Wear-Out / Increasing Hazard (β > 1)"
    } else {
        "Random Failures / Constant Hazard (β ≈ 1)"
    };

    let tables = vec![
        StatTable {
            caption: format!("Weibull Distribution Parameters (MLE, {ci_pct}% CI)"),
            headers: vec![
                "Parameter".into(),
                "Estimate".into(),
                "SE".into(),
                format!("{ci_pct}% CI Lower"),
                format!("{ci_pct}% CI Upper"),
            ],
            rows: vec![
                vec![
                    serde_json::json!("Shape (β)"),
                    serde_json::json!(round4(beta)),
                    serde_json::json!(round4(se_beta)),
                    serde_json::json!(round4(beta_lo)),
                    serde_json::json!(round4(beta_hi)),
                ],
                vec![
                    serde_json::json!("Scale / Characteristic Life (η)"),
                    serde_json::json!(round4(eta)),
                    serde_json::json!(round4(se_eta)),
                    serde_json::json!(round4(eta_lo)),
                    serde_json::json!(round4(eta_hi)),
                ],
            ],
        },
        StatTable {
            caption: "Reliability & Fit Summary".into(),
            headers: vec!["Metric", "Value"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: vec![
                vec![serde_json::json!("Observations (N)"), serde_json::json!(n_total)],
                vec![serde_json::json!("Observed Failures"), serde_json::json!(d_fail)],
                vec![serde_json::json!("Right-Censored"), serde_json::json!(n_total - d_fail)],
                vec![serde_json::json!("Mean Time To Failure (MTTF)"), serde_json::json!(round4(mttf))],
                vec![serde_json::json!("Hazard Regime"), serde_json::json!(regime)],
                vec![serde_json::json!("Log-Likelihood"), serde_json::json!(round4(loglik))],
                vec![serde_json::json!("AIC"), serde_json::json!(round4(aic))],
                vec![serde_json::json!("BIC"), serde_json::json!(round4(bic))],
            ],
        },
        StatTable {
            caption: format!("B-Life Percentiles (Failure Times, {ci_pct}% CI)"),
            headers: vec![
                "Percentile".into(),
                "Time (t_p)".into(),
                "SE".into(),
                format!("{ci_pct}% CI Lower"),
                format!("{ci_pct}% CI Upper"),
            ],
            rows: b_rows,
        },
    ];

    let r_code = if let Some((_, ref ec, ref val)) = ev_cfg {
        format!(
            "library(survival)\nfit <- survreg(Surv(`{time_col}`, `{ec}` == \"{val}\") ~ 1, data = data, dist = \"weibull\")\nshape <- 1 / fit$scale\nscale <- exp(coef(fit)[1])\nc(shape = shape, scale = scale)"
        )
    } else {
        format!(
            "library(MASS)\nfit <- fitdistr(na.omit(data[[\"{time_col}\"]]), \"weibull\")\nfit"
        )
    };

    Ok(AnalysisResult {
        title: format!("Weibull Reliability Analysis — {time_col}"),
        decision: format!(
            "Shape β = {beta:.4}, Scale η = {eta:.4} ({regime}); MTTF = {mttf:.4}, B10 = {b10:.4}, Median B50 = {b50:.4}, B90 = {b90:.4}."
        ),
        apa: Some(format!(
            "A two-parameter Weibull MLE model (N = {n_total}, failures = {d_fail}) yielded shape β = {beta:.3} ({ci_pct}% CI [{beta_lo:.3}, {beta_hi:.3}]) and scale η = {eta:.2} ({ci_pct}% CI [{eta_lo:.2}, {eta_hi:.2}]), with MTTF = {mttf:.2} and B10 life = {b10:.2}."
        )),
        reject_h0: None,
        decision_tone: Some("positive".into()),
        tables,
        charts: vec![
            ChartSpec {
                title: format!("Weibull Reliability Function R(t) — {time_col}"),
                chart_type: "km_curve".into(),
                payload: serde_json::json!({
                    "x_name": time_col,
                    "y_name": "Reliability R(t)",
                    "series": [
                        {
                            "name": "Weibull Fit R(t)",
                            "steps": fit_steps,
                            "censored": [],
                        },
                        {
                            "name": "Empirical Kaplan-Meier",
                            "steps": emp_steps,
                            "censored": emp_cens,
                        }
                    ],
                }),
            },
            ChartSpec {
                title: "Weibull Probability Plot (ln(-ln(1 - F)) vs ln(t))".into(),
                chart_type: "qq".into(),
                payload: serde_json::json!({
                    "x": prob_x,
                    "y": prob_y,
                    "line": prob_line,
                    "x_name": "ln(t)",
                    "y_name": "ln(-ln(1 - F))",
                    "line_name": "Weibull MLE Line",
                }),
            },
        ],
        r_code,
        spss_syntax: format!(
            "* Command equivalent (reliability):\n* Distribution ID / Parametric Distribution Analysis (Weibull MLE) on {time_col}"
        ),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
