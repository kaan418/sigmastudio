use crate::dataset::Dataset;
use crate::stats::{mean, round2, round4, sample_var, AnalysisResult, ChartSpec, StatTable};
use statrs::distribution::{ContinuousCDF, Normal, StudentsT};

pub fn power_analysis(
    test_type: &str,
    solve_for: &str,
    effect_size: f64,
    alpha: f64,
    power_target: f64,
    sample_n: usize,
) -> Result<AnalysisResult, String> {
    if effect_size <= 0.0 {
        return Err("Effect size must be > 0.".into());
    }
    if !(0.0 < alpha && alpha < 1.0) {
        return Err("Alpha must be between 0 and 1.".into());
    }
    let norm = Normal::standard();
    let z_a = norm.inverse_cdf(1.0 - alpha / 2.0);

    // Power as a function of per-group N using noncentral t normal/t approximation
    let calc_power = |n_per: f64| -> f64 {
        let (ncp, df) = match test_type {
            "one_sample_t" => (effect_size * n_per.sqrt(), (n_per - 1.0).max(1.0)),
            _ => (effect_size * (n_per / 2.0).sqrt(), (2.0 * n_per - 2.0).max(2.0)),
        };
        let t_crit = StudentsT::new(0.0, 1.0, df)
            .map(|d| d.inverse_cdf(1.0 - alpha / 2.0))
            .unwrap_or(z_a);
        // Accurate Patnaik / normal-t tail approximation for power
        let denom = (1.0 + t_crit * t_crit / (2.0 * df)).sqrt();
        let z1 = (ncp - t_crit) / denom;
        let z2 = (-ncp - t_crit) / denom;
        (norm.cdf(z1) + norm.cdf(z2)).clamp(0.0, 1.0)
    };

    let (result_n, result_power, solved_label) = if solve_for == "n" {
        if !(0.05 < power_target && power_target < 0.999) {
            return Err("Target power must be between 0.05 and 0.999.".into());
        }
        let mut n_sol = 2usize;
        while n_sol < 100_000 && calc_power(n_sol as f64) < power_target {
            n_sol += 1;
        }
        (n_sol, calc_power(n_sol as f64), "Required Sample Size (N)")
    } else {
        let n_use = sample_n.max(2);
        (n_use, calc_power(n_use as f64), "Achieved Power (1 − β)")
    };

    // Power curve across N range
    let max_n = (result_n * 2).clamp(40, 1000);
    let step = (max_n / 40).max(1);
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let mut cur = 2usize;
    while cur <= max_n {
        xs.push(cur as f64);
        ys.push(round4(calc_power(cur as f64)));
        cur += step;
    }

    let total_n = if test_type == "one_sample_t" { result_n } else { result_n * 2 };
    let decision = if solve_for == "n" {
        if test_type == "one_sample_t" {
            format!("Required sample size: N = {result_n} (Achieved power = {:.3}).", result_power)
        } else {
            format!("Required per group: n₁ = n₂ = {result_n} (Total N = {total_n}, Achieved power = {:.3}).", result_power)
        }
    } else {
        format!("Achieved statistical power = {:.4} ({:.1}%) at n = {result_n}.", result_power, result_power * 100.0)
    };

    Ok(AnalysisResult {
        title: format!("Power & Sample Size Analysis ({test_type})"),
        decision,
        apa: Some(format!(
            "A priori power analysis (α = {alpha}, d = {effect_size}) indicated n = {result_n} per group (Total N = {total_n}) achieves power = {:.3}.",
            result_power
        )),
        reject_h0: Some(result_power >= 0.80),
        tables: vec![StatTable {
            caption: "Power Analysis Summary".into(),
            headers: vec!["Test", "Solved For", "Per-Group n", "Total N", "Power (1−β)", "α", "Effect Size (d)"].into_iter().map(String::from).collect(),
            rows: vec![vec![
                serde_json::json!(test_type),
                serde_json::json!(solved_label),
                serde_json::json!(result_n),
                serde_json::json!(total_n),
                serde_json::json!(round4(result_power)),
                serde_json::json!(alpha),
                serde_json::json!(effect_size),
            ]],
        }],
        charts: vec![ChartSpec {
            title: format!("Power Curve (d = {effect_size}, α = {alpha})"),
            chart_type: "dist_curve".into(),
            payload: serde_json::json!({ "x": xs, "y": ys, "mark": result_n as f64 }),
        }],
        r_code: format!(
            "pwr::pwr.t.test(d = {effect_size}, sig.level = {alpha}, {}, type = \"{}\")",
            if solve_for == "n" { format!("power = {power_target}") } else { format!("n = {result_n}") },
            if test_type == "one_sample_t" { "one.sample" } else { "two.sample" }
        ),
        spss_syntax: format!("POWER MEANS {} /PARAMETERS SIGNIFICANCE={alpha} POWER={power_target}.", if test_type == "one_sample_t" { "ONESAMPLE" } else { "INDEPENDENT" }),
        save_columns: None,
    })
}

pub fn imr_control_chart(ds: &Dataset, col: &str) -> Result<AnalysisResult, String> {
    let vals = ds.numeric_values(col)?;
    if vals.len() < 4 {
        return Err("I-MR Control Chart requires at least 4 numeric observations.".into());
    }
    let n = vals.len();
    let x_bar = mean(&vals);
    let mrs: Vec<f64> = vals.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let mr_bar = mean(&mrs);

    // Minitab standard constants for subgroup size n = 2: d2 = 1.128, D4 = 3.267, D3 = 0
    let sigma_est = mr_bar / 1.128;
    let ucl_i = x_bar + 3.0 * sigma_est;
    let lcl_i = x_bar - 3.0 * sigma_est;
    let ucl_mr = 3.267 * mr_bar;
    let lcl_mr = 0.0;

    let ooc_i: Vec<usize> = vals
        .iter()
        .enumerate()
        .filter(|(_, &v)| v > ucl_i || v < lcl_i)
        .map(|(i, _)| i + 1)
        .collect();
    let ooc_mr: Vec<usize> = mrs
        .iter()
        .enumerate()
        .filter(|(_, &v)| v > ucl_mr)
        .map(|(i, _)| i + 2)
        .collect();

    let has_ooc = !ooc_i.is_empty() || !ooc_mr.is_empty();
    let fmt_pts = |pts: &[usize]| -> String {
        if pts.is_empty() { "None".into() } else { format!("{pts:?}") }
    };

    let idx_i: Vec<usize> = (1..=n).collect();
    let idx_mr: Vec<usize> = (2..=n).collect();

    Ok(AnalysisResult {
        title: format!("I-MR Control Chart — {col}"),
        decision: if has_ooc {
            format!("Out-of-control signal detected — I Chart: {}, MR Chart: {}.", fmt_pts(&ooc_i), fmt_pts(&ooc_mr))
        } else {
            "Process is in statistical control (0 points outside 3σ limits on I and MR charts).".to_string()
        },
        apa: Some(format!(
            "Individuals chart CL = {x_bar:.2} (LCL = {lcl_i:.2}, UCL = {ucl_i:.2}); Moving Range CL = {mr_bar:.2} (UCL = {ucl_mr:.2})."
        )),
        reject_h0: Some(has_ooc),
        tables: vec![StatTable {
            caption: "Control Chart Limits (SPC d₂ = 1.128, D₄ = 3.267)".into(),
            headers: vec!["Chart", "Center (CL)", "Lower Limit (LCL)", "Upper Limit (UCL)", "Out-of-Control Count", "Out-of-Control Points"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!("Individuals (I)"), serde_json::json!(round4(x_bar)), serde_json::json!(round4(lcl_i)), serde_json::json!(round4(ucl_i)), serde_json::json!(ooc_i.len()), serde_json::json!(fmt_pts(&ooc_i))],
                vec![serde_json::json!("Moving Range (MR)"), serde_json::json!(round4(mr_bar)), serde_json::json!(round4(lcl_mr)), serde_json::json!(round4(ucl_mr)), serde_json::json!(ooc_mr.len()), serde_json::json!(fmt_pts(&ooc_mr))],
            ],
        }],
        charts: vec![
            ChartSpec {
                title: format!("Individuals (I) Chart — {col}"),
                chart_type: "control_chart".into(),
                payload: serde_json::json!({ "x": idx_i, "y": vals, "cl": round4(x_bar), "ucl": round4(ucl_i), "lcl": round4(lcl_i) }),
            },
            ChartSpec {
                title: format!("Moving Range (MR) Chart — {col}"),
                chart_type: "control_chart".into(),
                payload: serde_json::json!({ "x": idx_mr, "y": mrs, "cl": round4(mr_bar), "ucl": round4(ucl_mr), "lcl": 0.0 }),
            },
        ],
        r_code: format!("qcc::qcc(na.omit(data[[\"{col}\"]]), type = \"xbar.one\")"),
        spss_syntax: format!("SPCHART /IR={col}."),
        save_columns: None,
    })
}

pub fn time_series_analysis(
    ds: &Dataset,
    col: &str,
    ma_window: usize,
    forecast_steps: usize,
) -> Result<AnalysisResult, String> {
    let ys = ds.numeric_values(col)?;
    let n = ys.len();
    if n < 5 {
        return Err("Time Series analysis requires at least 5 numeric observations.".into());
    }
    let w = ma_window.max(2).min(n - 1);
    let h = forecast_steps.clamp(1, 50);

    let ts: Vec<f64> = (1..=n).map(|i| i as f64).collect();
    let t_bar = mean(&ts);
    let y_bar = mean(&ys);
    let sxx: f64 = ts.iter().map(|t| (t - t_bar).powi(2)).sum();
    let sxy: f64 = ts.iter().zip(&ys).map(|(t, y)| (t - t_bar) * (y - y_bar)).sum();
    let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    let intercept = y_bar - slope * t_bar;

    let trend: Vec<f64> = ts.iter().map(|t| intercept + slope * t).collect();
    let ss_tot: f64 = ys.iter().map(|y| (y - y_bar).powi(2)).sum();
    let ss_res: f64 = ys.iter().zip(&trend).map(|(y, yh)| (y - yh).powi(2)).sum();
    let r2 = if ss_tot > 0.0 { (1.0 - ss_res / ss_tot).max(0.0) } else { 0.0 };

    // Slope t-test p-value
    let se_slope = ((ss_res / (n - 2) as f64) / sxx).sqrt();
    let t_stat = if se_slope > 0.0 { slope / se_slope } else { 0.0 };
    let p_val = StudentsT::new(0.0, 1.0, (n - 2) as f64)
        .map(|d| 2.0 * (1.0 - d.cdf(t_stat.abs())))
        .unwrap_or(1.0);

    // Accuracy metrics (MAPE, MAD, MSD)
    let msd = ss_res / n as f64;
    let mad = ys.iter().zip(&trend).map(|(y, yh)| (y - yh).abs()).sum::<f64>() / n as f64;
    let mape_terms: Vec<f64> = ys
        .iter()
        .zip(&trend)
        .filter(|(y, _)| y.abs() > 1e-12)
        .map(|(y, yh)| ((y - yh) / y).abs() * 100.0)
        .collect();
    let mape = if mape_terms.is_empty() { 0.0 } else { mean(&mape_terms) };

    // Simple Moving Average
    let mut ma_vals: Vec<Option<f64>> = vec![None; n];
    for i in (w - 1)..n {
        let s: f64 = ys[(i + 1 - w)..=i].iter().sum();
        ma_vals[i] = Some(round4(s / w as f64));
    }

    // Lag-1..5 Autocorrelation (ACF)
    let var_y = sample_var(&ys) * (n - 1) as f64;
    let max_lag = 5.min(n / 3);
    let mut acf_rows = Vec::new();
    for lag in 1..=max_lag {
        let cov: f64 = (0..(n - lag)).map(|i| (ys[i] - y_bar) * (ys[i + lag] - y_bar)).sum();
        let acf = if var_y > 0.0 { cov / var_y } else { 0.0 };
        acf_rows.push(vec![serde_json::json!(lag), serde_json::json!(round4(acf))]);
    }

    // Forecasts
    let mut fc_rows = Vec::new();
    let mut x_all: Vec<String> = (1..=n).map(|i| i.to_string()).collect();
    let mut obs_s: Vec<Option<f64>> = ys.iter().map(|&v| Some(round4(v))).collect();
    let mut tr_s: Vec<Option<f64>> = trend.iter().map(|&v| Some(round4(v))).collect();
    let mut fc_s: Vec<Option<f64>> = vec![None; n];
    for step in 1..=h {
        let t_fut = (n + step) as f64;
        let y_fut = intercept + slope * t_fut;
        fc_rows.push(vec![serde_json::json!(n + step), serde_json::json!(round4(y_fut))]);
        x_all.push((n + step).to_string());
        obs_s.push(None);
        tr_s.push(None);
        ma_vals.push(None);
        fc_s.push(Some(round4(y_fut)));
    }

    let sign = if slope >= 0.0 { "+" } else { "-" };
    Ok(AnalysisResult {
        title: format!("Time Series Trend & Moving Average — {col}"),
        decision: format!(
            "Linear Trend: {col} = {intercept:.4} {sign} {:.4}·t (R² = {r2:.4}, p = {p_val:.4}).",
            slope.abs()
        ),
        apa: Some(format!(
            "Linear trend analysis over N = {n} periods yielded slope b = {slope:.4} (p = {p_val:.4}, R² = {r2:.3}, MAPE = {mape:.2}%)."
        )),
        reject_h0: Some(p_val < 0.05),
        tables: vec![
            StatTable {
                caption: "Trend Model & Accuracy Measures".into(),
                headers: vec!["Variable", "N", "Slope (Trend)", "R²", "p-value", "MAPE (%)", "MAD", "MSD"].into_iter().map(String::from).collect(),
                rows: vec![vec![
                    serde_json::json!(col),
                    serde_json::json!(n),
                    serde_json::json!(round4(slope)),
                    serde_json::json!(round4(r2)),
                    serde_json::json!(round4(p_val)),
                    serde_json::json!(round2(mape)),
                    serde_json::json!(round4(mad)),
                    serde_json::json!(round4(msd)),
                ]],
            },
            StatTable {
                caption: format!("Forecasts (Next {h} Periods)"),
                headers: vec!["Period (t)", "Trend Forecast (Ŷ)"].into_iter().map(String::from).collect(),
                rows: fc_rows,
            },
            StatTable {
                caption: "Sample Autocorrelation (ACF)".into(),
                headers: vec!["Lag", "ACF"].into_iter().map(String::from).collect(),
                rows: acf_rows,
            },
        ],
        charts: vec![ChartSpec {
            title: format!("Time Series: {col} (Trend, MA({w}), Forecast)"),
            chart_type: "line_multi".into(),
            payload: serde_json::json!({
                "labels": x_all,
                "series": [
                    { "name": "Observed", "data": obs_s },
                    { "name": "Linear Trend", "data": tr_s },
                    { "name": format!("MA({w})"), "data": ma_vals },
                    { "name": "Forecast", "data": fc_s }
                ],
                "x_name": "Period (t)",
                "y_name": col
            }),
        }],
        r_code: format!("y <- na.omit(data[[\"{col}\"]]); t <- seq_along(y)\nfit <- lm(y ~ t); summary(fit)\npredict(fit, newdata = data.frame(t = (length(y)+1):(length(y)+{h})))"),
        spss_syntax: format!("CURVEFIT /VARIABLES={col} /MODEL=LINEAR /PREDICT."),
        save_columns: None,
    })
}
