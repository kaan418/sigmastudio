use crate::dataset::Dataset;
use crate::stats::{
    fmt_p_apa, mean, noncentral_chi2_cdf, noncentral_f_cdf, noncentral_t_cdf, round2, round4,
    sample_var, AnalysisResult, ChartSpec, StatTable,
};
use statrs::distribution::{
    Continuous, ContinuousCDF, FisherSnedecor, Normal, StudentsT,
};
use std::collections::BTreeMap;

pub fn power_analysis(
    test_type: &str,
    solve_for: &str,
    effect_size: f64,
    alpha: f64,
    power_target: f64,
    sample_n: usize,
) -> Result<AnalysisResult, String> {
    power_analysis_with_opts(
        test_type,
        solve_for,
        effect_size,
        alpha,
        power_target,
        sample_n,
        "two-sided",
        3,
        1,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn power_analysis_with_opts(
    test_type: &str,
    solve_for: &str,
    effect_size: f64,
    alpha: f64,
    power_target: f64,
    sample_n: usize,
    tail: &str,
    groups: usize,
    df: usize,
) -> Result<AnalysisResult, String> {
    if !alpha.is_finite() || !(0.0 < alpha && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    if !matches!(solve_for, "n" | "power" | "effect") {
        return Err(format!("Unsupported solve_for mode: {solve_for}. Expected 'n', 'power', or 'effect'."));
    }
    if test_type == "one_way_anova" && !(2..=1_000).contains(&groups) {
        return Err("Number of groups k for One-Way ANOVA must be between 2 and 1,000.".into());
    }
    if test_type == "chi_square" && !(1..=100_000).contains(&df) {
        return Err("Degrees of freedom (df) for Chi-Square must be between 1 and 100,000.".into());
    }
    let is_one_sided = tail == "one-sided";
    let k_groups = groups.max(2);
    let chi_df = df.max(1);

    let (test_label, eff_symbol, eff_name, is_per_group) = match test_type {
        "two_sample_t" => ("2-Sample Independent t-Test", "d", "Cohen's d", true),
        "one_sample_t" => ("1-Sample t-Test", "d", "Cohen's d", false),
        "paired_t" => ("Paired-Samples t-Test", "dz", "Cohen's dz", false),
        "one_way_anova" => ("One-Way ANOVA (Omnibus F)", "f", "Cohen's f", true),
        "correlation" => ("Pearson Correlation (r)", "r", "Correlation r", false),
        "chi_square" => ("Chi-Square Test (χ²)", "w", "Cohen's w", false),
        "two_proportions" => ("2-Proportions z-Test", "h", "Cohen's h", true),
        other => return Err(format!("Unsupported power analysis test type: {other}")),
    };

    let min_n: usize = if test_type == "correlation" { 4 } else { 2 };
    if solve_for != "n" && (sample_n < min_n || sample_n > 1_000_000) {
        return Err(format!(
            "Sample size must be between {min_n} and 1,000,000 for {test_label}."
        ));
    }

    if solve_for != "effect" {
        if !effect_size.is_finite() || effect_size <= 0.0 {
            return Err("Effect size must be a finite number > 0.".into());
        }
        if test_type == "correlation" && effect_size >= 1.0 {
            return Err("Correlation effect size |r| must be strictly < 1.0.".into());
        }
        if test_type == "two_proportions" && effect_size >= std::f64::consts::PI {
            return Err("Cohen's h for two proportions must be < π (~3.1416).".into());
        }
    }
    if solve_for == "n" || solve_for == "effect" {
        if !power_target.is_finite() || !(0.05 < power_target && power_target < 0.9999) {
            return Err("Target power (1 − β) must be between 0.05 and 0.9999.".into());
        }
        if power_target <= alpha {
            return Err("Target power must be greater than α.".into());
        }
    }

    let norm = Normal::standard();

    let calc_power = |n_unit: f64, eff: f64| -> f64 {
        if !n_unit.is_finite() || !eff.is_finite() || eff <= 0.0 || n_unit < min_n as f64 {
            return 0.0;
        }
        match test_type {
            "two_sample_t" => {
                let df_t = (2.0 * n_unit - 2.0).max(1.0);
                let ncp = eff * (n_unit / 2.0).sqrt();
                let Ok(td) = StudentsT::new(0.0, 1.0, df_t) else {
                    return 0.0;
                };
                if is_one_sided {
                    let t_crit = td.inverse_cdf(1.0 - alpha);
                    (1.0 - noncentral_t_cdf(t_crit, df_t, ncp)).clamp(0.0, 1.0)
                } else {
                    let t_crit = td.inverse_cdf(1.0 - alpha / 2.0);
                    ((1.0 - noncentral_t_cdf(t_crit, df_t, ncp))
                        + noncentral_t_cdf(-t_crit, df_t, ncp))
                    .clamp(0.0, 1.0)
                }
            }
            "one_sample_t" | "paired_t" => {
                let df_t = (n_unit - 1.0).max(1.0);
                let ncp = eff * n_unit.sqrt();
                let Ok(td) = StudentsT::new(0.0, 1.0, df_t) else {
                    return 0.0;
                };
                if is_one_sided {
                    let t_crit = td.inverse_cdf(1.0 - alpha);
                    (1.0 - noncentral_t_cdf(t_crit, df_t, ncp)).clamp(0.0, 1.0)
                } else {
                    let t_crit = td.inverse_cdf(1.0 - alpha / 2.0);
                    ((1.0 - noncentral_t_cdf(t_crit, df_t, ncp))
                        + noncentral_t_cdf(-t_crit, df_t, ncp))
                    .clamp(0.0, 1.0)
                }
            }
            "one_way_anova" => {
                let total_n = k_groups as f64 * n_unit;
                let df1 = (k_groups - 1) as f64;
                let df2 = (total_n - k_groups as f64).max(1.0);
                let ncp = total_n * eff * eff;
                let Ok(fd) = FisherSnedecor::new(df1, df2) else {
                    return 0.0;
                };
                let f_crit = fd.inverse_cdf(1.0 - alpha);
                (1.0 - noncentral_f_cdf(f_crit, df1, df2, ncp)).clamp(0.0, 1.0)
            }
            "correlation" => {
                if n_unit <= 3.0 {
                    return 0.0;
                }
                let df_r = n_unit - 2.0;
                let Ok(td) = StudentsT::new(0.0, 1.0, df_r) else {
                    return 0.0;
                };
                let t_crit = td.inverse_cdf(if is_one_sided { 1.0 - alpha } else { 1.0 - alpha / 2.0 });
                let r_crit = t_crit / (t_crit * t_crit + df_r).sqrt();
                let z_crit = r_crit.atanh();
                let r = eff.clamp(1e-9, 0.999999);
                let z_r = r.atanh() + r / (2.0 * (n_unit - 1.0));
                let se = 1.0 / (n_unit - 3.0).sqrt();
                if is_one_sided {
                    (1.0 - norm.cdf((z_crit - z_r) / se)).clamp(0.0, 1.0)
                } else {
                    ((1.0 - norm.cdf((z_crit - z_r) / se)) + norm.cdf((-z_crit - z_r) / se))
                        .clamp(0.0, 1.0)
                }
            }
            "chi_square" => {
                let df_f = chi_df as f64;
                let ncp = n_unit * eff * eff;
                let chi_crit = crate::stats::chi2_quantile(1.0 - alpha, df_f);
                if !chi_crit.is_finite() {
                    return 0.0;
                }
                (1.0 - noncentral_chi2_cdf(chi_crit, df_f, ncp)).clamp(0.0, 1.0)
            }
            "two_proportions" => {
                let delta = eff * (n_unit / 2.0).sqrt();
                let z_crit = norm.inverse_cdf(if is_one_sided { 1.0 - alpha } else { 1.0 - alpha / 2.0 });
                if is_one_sided {
                    (1.0 - norm.cdf(z_crit - delta)).clamp(0.0, 1.0)
                } else {
                    ((1.0 - norm.cdf(z_crit - delta)) + norm.cdf(-z_crit - delta)).clamp(0.0, 1.0)
                }
            }
            _ => 0.0,
        }
    };

    let (result_n, result_eff, result_power, solved_label) = match solve_for {
        "n" => {
            let mut hi = min_n;
            while hi < 200_000 && calc_power(hi as f64, effect_size) < power_target {
                hi = (hi * 2).min(200_000);
            }
            if calc_power(hi as f64, effect_size) < power_target {
                return Err(format!(
                    "Required sample size exceeds 200,000 for {test_label} at {eff_symbol} = {effect_size}, target power = {power_target}."
                ));
            }
            let mut lo = (hi / 2).max(min_n);
            if calc_power(lo as f64, effect_size) >= power_target {
                lo = min_n;
            }
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                if calc_power(mid as f64, effect_size) >= power_target {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            (
                lo,
                effect_size,
                calc_power(lo as f64, effect_size),
                "Required Sample Size (A Priori N)",
            )
        }
        "effect" => {
            let n_use = sample_n;
            let mut lo = 1e-6_f64;
            let mut hi = match test_type {
                "correlation" => 0.9995,
                "two_proportions" => std::f64::consts::PI - 1e-4,
                _ => {
                    let mut h = 10.0;
                    while h < 100.0 && calc_power(n_use as f64, h) < power_target {
                        h *= 2.0;
                    }
                    h
                }
            };
            if calc_power(n_use as f64, hi) < power_target {
                return Err(format!(
                    "Target power ({power_target}) cannot be reached at n = {n_use} within valid effect size bounds."
                ));
            }
            for _ in 0..64 {
                let mid = 0.5 * (lo + hi);
                if calc_power(n_use as f64, mid) >= power_target {
                    hi = mid;
                } else {
                    lo = mid;
                }
                if (hi - lo).abs() < 1e-7 {
                    break;
                }
            }
            let eff_sol = 0.5 * (lo + hi);
            (
                n_use,
                eff_sol,
                calc_power(n_use as f64, eff_sol),
                "Minimum Detectable Effect (Sensitivity)",
            )
        }
        _ => {
            let n_use = sample_n;
            (
                n_use,
                effect_size,
                calc_power(n_use as f64, effect_size),
                "Achieved Power (Post-Hoc 1 − β)",
            )
        }
    };

    let total_n = match test_type {
        "two_sample_t" | "two_proportions" => result_n.saturating_mul(2),
        "one_way_anova" => result_n.saturating_mul(k_groups),
        _ => result_n,
    };

    let (chart_title, chart_payload) = if solve_for == "effect" {
        let max_e = match test_type {
            "correlation" => 0.95,
            "two_proportions" => (result_eff * 2.0).clamp(0.8, 3.0),
            _ => (result_eff * 2.0).clamp(0.8, 4.0),
        };
        let steps = 45usize;
        let mut xs = Vec::with_capacity(steps);
        let mut ys = Vec::with_capacity(steps);
        for i in 0..steps {
            let e = 0.02 + (max_e - 0.02) * (i as f64 / (steps - 1) as f64);
            xs.push(round4(e));
            ys.push(round4(calc_power(result_n as f64, e)));
        }
        (
            format!("Sensitivity Curve ({test_label}: N_unit = {result_n}, α = {alpha})"),
            serde_json::json!({
                "x": xs,
                "y": ys,
                "mark": round4(result_eff),
                "mark_y": round4(power_target),
                "x_name": eff_name,
                "y_name": "Statistical Power (1 − β)"
            }),
        )
    } else {
        let max_n = result_n.saturating_mul(2).max(40);
        let steps = 45usize;
        let mut xs = Vec::with_capacity(steps + 1);
        let mut ys = Vec::with_capacity(steps + 1);
        for i in 0..steps {
            let cur = min_n + ((max_n - min_n) as f64 * (i as f64 / (steps - 1) as f64)).round() as usize;
            if xs.last().copied() != Some(cur as f64) {
                xs.push(cur as f64);
                ys.push(round4(calc_power(cur as f64, result_eff)));
            }
        }
        if !xs.iter().any(|&v| (v - result_n as f64).abs() < 0.5) {
            xs.push(result_n as f64);
            ys.push(round4(result_power));
            let mut pairs: Vec<(f64, f64)> = xs.into_iter().zip(ys).collect();
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
            xs = pairs.iter().map(|p| p.0).collect();
            ys = pairs.iter().map(|p| p.1).collect();
        }
        (
            format!("Power Curve ({test_label}: {eff_symbol} = {result_eff:.3}, α = {alpha})"),
            serde_json::json!({
                "x": xs,
                "y": ys,
                "mark": result_n as f64,
                "mark_y": round4(if solve_for == "n" { power_target } else { result_power }),
                "x_name": if is_per_group { "Per-Group Sample Size (n)" } else { "Total Sample Size (N)" },
                "y_name": "Statistical Power (1 − β)"
            }),
        )
    };

    let tail_lbl = if test_type == "one_way_anova" || test_type == "chi_square" {
        "omnibus"
    } else if is_one_sided {
        "one-sided"
    } else {
        "two-sided"
    };

    let decision = match solve_for {
        "n" => {
            if is_per_group {
                format!(
                    "Required per-group sample size: n = {result_n} (Total N = {total_n}, Exact power = {:.4}).",
                    result_power
                )
            } else {
                format!(
                    "Required total sample size: N = {result_n} (Exact power = {:.4}).",
                    result_power
                )
            }
        }
        "effect" => format!(
            "Minimum detectable effect size ({eff_name}): {eff_symbol} = {:.4} at N = {total_n} (Power = {:.4}).",
            result_eff, result_power
        ),
        _ => format!(
            "Achieved exact statistical power = {:.4} ({:.1}%) at n = {result_n} (Total N = {total_n}).",
            result_power,
            result_power * 100.0
        ),
    };

    let apa = match solve_for {
        "n" => format!(
            "An exact a priori power analysis for a {tail_lbl} {test_label} (α = {alpha}, {eff_symbol} = {:.3}, target 1 − β = {power_target:.2}) indicated {} (Total N = {total_n}) achieves exact power = {:.3}.",
            result_eff,
            if is_per_group { format!("n = {result_n} per group") } else { format!("N = {result_n}") },
            result_power
        ),
        "effect" => format!(
            "A sensitivity power analysis for a {tail_lbl} {test_label} (Total N = {total_n}, α = {alpha}, 1 − β = {power_target:.2}) showed a minimum detectable effect size of {eff_symbol} = {:.3}.",
            result_eff
        ),
        _ => format!(
            "A post-hoc exact power analysis for a {tail_lbl} {test_label} (Total N = {total_n}, α = {alpha}, {eff_symbol} = {:.3}) yielded achieved power 1 − β = {:.3}.",
            result_eff, result_power
        ),
    };

    let n_r_key = if test_type == "chi_square" { "N" } else { "n" };
    let r_arg = match solve_for {
        "n" => format!("power = {power_target}"),
        "effect" => format!("{n_r_key} = {result_n}, power = {power_target}"),
        _ => format!("{n_r_key} = {result_n}"),
    };
    let r_eff = if solve_for == "effect" {
        String::new()
    } else {
        match test_type {
            "correlation" => format!("r = {result_eff:.4}, "),
            "chi_square" => format!("w = {result_eff:.4}, "),
            "two_proportions" => format!("h = {result_eff:.4}, "),
            "one_way_anova" => format!("f = {result_eff:.4}, "),
            _ => format!("d = {result_eff:.4}, "),
        }
    };
    let r_alt = if is_one_sided { "greater" } else { "two.sided" };
    let r_code = match test_type {
        "two_sample_t" => format!("pwr::pwr.t.test({r_eff}sig.level = {alpha}, {r_arg}, type = \"two.sample\", alternative = \"{r_alt}\")"),
        "one_sample_t" => format!("pwr::pwr.t.test({r_eff}sig.level = {alpha}, {r_arg}, type = \"one.sample\", alternative = \"{r_alt}\")"),
        "paired_t" => format!("pwr::pwr.t.test({r_eff}sig.level = {alpha}, {r_arg}, type = \"paired\", alternative = \"{r_alt}\")"),
        "one_way_anova" => format!("pwr::pwr.anova.test(k = {k_groups}, {r_eff}sig.level = {alpha}, {r_arg})"),
        "correlation" => format!("pwr::pwr.r.test({r_eff}sig.level = {alpha}, {r_arg}, alternative = \"{r_alt}\")"),
        "chi_square" => format!("pwr::pwr.chisq.test({r_eff}df = {chi_df}, sig.level = {alpha}, {r_arg})"),
        "two_proportions" => format!("pwr::pwr.2p.test({r_eff}sig.level = {alpha}, {r_arg}, alternative = \"{r_alt}\")"),
        _ => String::new(),
    };
    let spss_pwr = if solve_for == "power" {
        format!("N={result_n}")
    } else {
        format!("POWER={power_target}")
    };
    let spss_dir = if is_one_sided && test_type != "one_way_anova" && test_type != "chi_square" {
        " TEST=DIRECTIONAL"
    } else {
        ""
    };
    let spss_syntax = match test_type {
        "one_sample_t" => format!("POWER MEANS ONESAMPLE /PARAMETERS SIGNIFICANCE={alpha} {spss_pwr} ESD={result_eff:.3}{spss_dir}."),
        "paired_t" => format!("POWER MEANS RELATED /PARAMETERS SIGNIFICANCE={alpha} {spss_pwr} ESD={result_eff:.3}{spss_dir}."),
        "one_way_anova" => format!("POWER ONEWAY ANOVA /PARAMETERS SIGNIFICANCE={alpha} {spss_pwr}."),
        "correlation" => format!("POWER PEARSON ONESAMPLE /PARAMETERS SIGNIFICANCE={alpha} {spss_pwr} CORRELATION={result_eff:.3}{spss_dir}."),
        "two_proportions" => format!("POWER PROPORTIONS INDEPENDENT /PARAMETERS SIGNIFICANCE={alpha} {spss_pwr}{spss_dir}."),
        "chi_square" => format!("* Chi-Square noncentral power (df = {chi_df}, w = {result_eff:.3}, alpha = {alpha}, Total N = {total_n}, power = {result_power:.3})."),
        _ => format!("POWER MEANS INDEPENDENT /PARAMETERS SIGNIFICANCE={alpha} {spss_pwr} ESD={result_eff:.3}{spss_dir}."),
    };

    let extra_param = match test_type {
        "one_way_anova" => format!("Groups k = {k_groups}"),
        "chi_square" => format!("df = {chi_df}"),
        _ => tail_lbl.to_string(),
    };

    Ok(AnalysisResult {
        title: format!("Exact Power & Sample Size Analysis — {test_label}"),
        decision,
        apa: Some(apa),
        reject_h0: Some(result_power >= 0.80),
        decision_tone: None,
        tables: vec![StatTable {
            caption: "Exact Power Analysis Summary".into(),
            headers: vec![
                "Test".into(),
                "Solved For".into(),
                if is_per_group { "Per-Group n" } else { "Sample Size (N)" }.into(),
                "Total N".into(),
                "Power (1 − β)".into(),
                "α".into(),
                format!("Effect Size ({eff_symbol})"),
                "Design / Tail".into(),
            ],
            rows: vec![vec![
                serde_json::json!(test_label),
                serde_json::json!(solved_label),
                serde_json::json!(result_n),
                serde_json::json!(total_n),
                serde_json::json!(round4(result_power)),
                serde_json::json!(alpha),
                serde_json::json!(round4(result_eff)),
                serde_json::json!(extra_param),
            ]],
        }],
        charts: vec![ChartSpec {
            title: chart_title,
            chart_type: "dist_curve".into(),
            payload: chart_payload,
        }],
        r_code,
        spss_syntax,
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// Moving ranges between neighbours in time. An empty cell in between breaks the pair.
fn moving_ranges(series: &[Option<f64>]) -> Vec<Option<f64>> {
    series.windows(2).map(|w| Some((w[1]? - w[0]?).abs())).collect()
}

/// Full subgroups of `size` consecutive rows; one with an empty cell is `None`.
/// Also returns how many values are left over after the last full subgroup.
fn subgroups(series: &[Option<f64>], size: usize) -> (Vec<Option<Vec<f64>>>, usize) {
    let chunks = series.chunks_exact(size);
    let rest = chunks.remainder().iter().flatten().count();
    (chunks.map(|c| c.iter().copied().collect()).collect(), rest)
}

fn left_out_note(incomplete: usize, rest: usize) -> String {
    let mut note = String::new();
    if incomplete > 0 {
        note += &format!("; {incomplete} subgroup{} with an empty cell left out", if incomplete == 1 { "" } else { "s" });
    }
    if rest > 0 {
        note += &format!("; {rest} trailing obs omitted");
    }
    note
}

pub fn imr_control_chart(ds: &Dataset, col: &str) -> Result<AnalysisResult, String> {
    let series = ds.numeric_series(col)?;
    let vals: Vec<f64> = series.iter().copied().flatten().collect();
    let mrs = moving_ranges(&series);
    let mr_vals: Vec<f64> = mrs.iter().copied().flatten().collect();
    if vals.len() < 4 || mr_vals.is_empty() {
        return Err("I-MR Control Chart requires at least 4 numeric observations, some of them in consecutive rows.".into());
    }
    let n = series.len();
    let has_gap = vals.len() < n;
    let x_bar = mean(&vals);
    let mr_bar = mean(&mr_vals);

    // Minitab standard constants for subgroup size n = 2: d2 = 1.128, D4 = 3.267, D3 = 0
    let sigma_est = mr_bar / 1.128;
    let ucl_i = x_bar + 3.0 * sigma_est;
    let lcl_i = x_bar - 3.0 * sigma_est;
    let ucl_mr = 3.267 * mr_bar;
    let lcl_mr = 0.0;

    let ooc_i: Vec<usize> = series
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_some_and(|v| v > ucl_i + 1e-12 || v < lcl_i - 1e-12))
        .map(|(i, _)| i + 1)
        .collect();
    let ooc_mr: Vec<usize> = mrs
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_some_and(|v| v > ucl_mr + 1e-12))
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
        decision_tone: Some(if has_ooc { "danger" } else { "positive" }.into()),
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
                payload: serde_json::json!({
                    "x": idx_i,
                    "y": series.iter().map(|v| v.map(round4)).collect::<Vec<_>>(),
                    "cl": round4(x_bar),
                    "ucl": round4(ucl_i),
                    "lcl": round4(lcl_i),
                    "ooc": ooc_i
                }),
            },
            ChartSpec {
                title: format!("Moving Range (MR) Chart — {col}"),
                chart_type: "control_chart".into(),
                payload: serde_json::json!({
                    "x": idx_mr,
                    "y": mrs.iter().map(|v| v.map(round4)).collect::<Vec<_>>(),
                    "cl": round4(mr_bar),
                    "ucl": round4(ucl_mr),
                    "lcl": 0.0,
                    "ooc": ooc_mr
                }),
            },
        ],
        r_code: if has_gap {
            format!("x <- data[[\"{col}\"]]; m <- mean(x, na.rm = TRUE)\nmr <- abs(diff(x)); s <- mean(mr, na.rm = TRUE) / 1.128  # empty cells keep their place\nc(LCL = m - 3 * s, CL = m, UCL = m + 3 * s); c(CL = mean(mr, na.rm = TRUE), UCL = 3.267 * mean(mr, na.rm = TRUE))")
        } else {
            format!("qcc::qcc(na.omit(data[[\"{col}\"]]), type = \"xbar.one\")")
        },
        spss_syntax: format!("SPCHART /IR={col}."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn time_series_analysis(
    ds: &Dataset,
    col: &str,
    ma_window: usize,
    forecast_steps: usize,
) -> Result<AnalysisResult, String> {
    let series = ds.numeric_series(col)?;
    let periods = series.len();
    // Period t is the row in the sequence, so an empty cell does not pull later values forward.
    let (ts, ys): (Vec<f64>, Vec<f64>) =
        series.iter().enumerate().filter_map(|(i, v)| v.map(|v| ((i + 1) as f64, v))).unzip();
    let n = ys.len();
    if n < 5 {
        return Err("Time Series analysis requires at least 5 numeric observations.".into());
    }
    let w = ma_window.max(2).min(n - 1);
    let h = forecast_steps.clamp(1, 50);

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
    // Every point exactly on a rising or falling line: the slope is certain.
    let t_stat = if se_slope > 0.0 { slope / se_slope } else if slope != 0.0 { f64::INFINITY } else { 0.0 };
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
    let mut ma_vals: Vec<Option<f64>> = vec![None; periods];
    for i in (w - 1)..periods {
        let s: Option<f64> = series[(i + 1 - w)..=i].iter().copied().sum();
        ma_vals[i] = s.map(|s| round4(s / w as f64));
    }

    // Lag-1..5 Autocorrelation (ACF)
    // With empty cells: pairs that are both present, weighted as R's acf(na.action = na.pass).
    let var_y = sample_var(&ys) * (n - 1) as f64 / n as f64;
    let max_lag = 5.min(n / 3);
    let mut acf_rows = Vec::new();
    for lag in 1..=max_lag {
        let pairs: Vec<f64> = (0..(periods - lag))
            .filter_map(|i| Some((series[i]? - y_bar) * (series[i + lag]? - y_bar)))
            .collect();
        let cov = pairs.iter().sum::<f64>() / (pairs.len() + lag) as f64;
        let acf = if var_y > 0.0 { cov / var_y } else { 0.0 };
        acf_rows.push(vec![serde_json::json!(lag), serde_json::json!(round4(acf))]);
    }

    // Forecasts
    let mut fc_rows = Vec::new();
    let mut x_all: Vec<String> = (1..=periods).map(|i| i.to_string()).collect();
    let mut obs_s: Vec<Option<f64>> = series.iter().map(|v| v.map(round4)).collect();
    let mut tr_s: Vec<Option<f64>> = (1..=periods).map(|t| Some(round4(intercept + slope * t as f64))).collect();
    let mut fc_s: Vec<Option<f64>> = vec![None; periods];
    for step in 1..=h {
        let t_fut = (periods + step) as f64;
        let y_fut = intercept + slope * t_fut;
        fc_rows.push(vec![serde_json::json!(periods + step), serde_json::json!(round4(y_fut))]);
        x_all.push((periods + step).to_string());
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
            "Linear trend analysis over N = {n} periods yielded slope b = {slope:.4} ({}, R² = {r2:.3}, MAPE = {mape:.2}%).",
            fmt_p_apa(p_val)
        )),
        reject_h0: Some(p_val < 0.05),
        decision_tone: None,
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
        r_code: format!("y <- data[[\"{col}\"]]; y <- y[seq_len(max(which(!is.na(y))))]; t <- seq_along(y)\nfit <- lm(y ~ t); summary(fit)\npredict(fit, newdata = data.frame(t = (length(y)+1):(length(y)+{h})))"),
        spss_syntax: format!("CURVEFIT /VARIABLES={col} /MODEL=LINEAR /PREDICT."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// ASTM E2587 / Minitab SPC control chart constants for subgroup sizes n = 2..=10.
/// Returns (A2, D3, D4, d2). For n = 2, d2 = 2 / sqrt(pi) = FRAC_2_SQRT_PI.
fn spc_constants(n: usize) -> Option<(f64, f64, f64, f64)> {
    match n {
        2 => Some((1.880, 0.000, 3.267, std::f64::consts::FRAC_2_SQRT_PI)),
        3 => Some((1.023, 0.000, 2.574, 1.6925687506)),
        4 => Some((0.729, 0.000, 2.282, 2.0587507460)),
        5 => Some((0.577, 0.000, 2.114, 2.3259289473)),
        6 => Some((0.483, 0.000, 2.004, 2.5344127212)),
        7 => Some((0.419, 0.076, 1.924, 2.7043567512)),
        8 => Some((0.373, 0.136, 1.864, 2.8472006121)),
        9 => Some((0.337, 0.184, 1.816, 2.9700263244)),
        10 => Some((0.308, 0.223, 1.777, 3.0775054617)),
        _ => None,
    }
}

/// Minitab-style Process Capability Analysis (Normal): Cp, Cpk, CPL, CPU, Pp, Ppk, PPL, PPU, Cpm,
/// Within/Overall SD, Observed & Expected PPM, true AIAG Z.bench, and Capability Histogram.
pub fn process_capability(
    ds: &Dataset,
    col: &str,
    lsl: Option<f64>,
    usl: Option<f64>,
    target: Option<f64>,
    subgroup_size: usize,
) -> Result<AnalysisResult, String> {
    let series = ds.numeric_series(col)?;
    let vals: Vec<f64> = series.iter().copied().flatten().collect();
    if vals.len() < 4 {
        return Err("Process Capability requires at least 4 numeric observations.".into());
    }
    let lsl = lsl.filter(|v| v.is_finite());
    let usl = usl.filter(|v| v.is_finite());
    let target = target.filter(|v| v.is_finite());
    if lsl.is_none() && usl.is_none() {
        return Err("Provide at least one specification limit (LSL and/or USL).".into());
    }
    if let (Some(lo), Some(hi)) = (lsl, usl) {
        if lo >= hi {
            return Err("Lower Spec Limit (LSL) must be strictly less than Upper Spec Limit (USL).".into());
        }
    }

    let n = vals.len();
    let x_bar = mean(&vals);
    let sd_overall = sample_var(&vals).sqrt();
    if sd_overall <= 1e-15 {
        return Err("Process has zero variance (constant column); capability indices are undefined.".into());
    }

    // Within-subgroup SD estimate (Minitab Rbar / d2 for n=2..=10, or Individuals MRbar / d2 for n<=1)
    let (sd_within, within_method) = if subgroup_size >= 2 {
        let (_, _, _, d2) = spc_constants(subgroup_size)
            .ok_or_else(|| "Subgroup size must be between 1 (Individuals) and 10.".to_string())?;
        let (blocks, rem) = subgroups(&series, subgroup_size);
        let full: Vec<&Vec<f64>> = blocks.iter().flatten().collect();
        let n_groups = full.len();
        if n_groups < 2 {
            return Err(format!(
                "Need at least {} observations for subgroup size {subgroup_size} (at least 2 full subgroups).",
                subgroup_size * 2
            ));
        }
        let mut ranges = Vec::with_capacity(n_groups);
        for chunk in &full {
            let mut mn = f64::INFINITY;
            let mut mx = f64::NEG_INFINITY;
            for &v in chunk.iter() {
                if v < mn { mn = v; }
                if v > mx { mx = v; }
            }
            ranges.push(mx - mn);
        }
        let r_bar = mean(&ranges);
        let sw = r_bar / d2;
        if sw <= 1e-15 {
            return Err("Within-subgroup range is zero; cannot compute within-subgroup capability.".into());
        }
        let rem_note = left_out_note(blocks.len() - n_groups, rem);
        (sw, format!("R̄/d₂ (Subgroup n = {subgroup_size}, k = {n_groups}{rem_note})"))
    } else {
        let mrs: Vec<f64> = moving_ranges(&series).into_iter().flatten().collect();
        if mrs.is_empty() {
            return Err("Process Capability needs at least two values in consecutive rows.".into());
        }
        let mr_bar = mean(&mrs);
        let sw = mr_bar / std::f64::consts::FRAC_2_SQRT_PI;
        if sw <= 1e-15 {
            return Err("Average moving range is zero; cannot compute within-subgroup capability.".into());
        }
        (sw, "MR̄/d₂ (Individuals, d₂ = 1.1284)".to_string())
    };

    let cp = match (lsl, usl) {
        (Some(lo), Some(hi)) => Some((hi - lo) / (6.0 * sd_within)),
        _ => None,
    };
    let cpl = lsl.map(|lo| (x_bar - lo) / (3.0 * sd_within));
    let cpu = usl.map(|hi| (hi - x_bar) / (3.0 * sd_within));
    let cpk = match (cpl, cpu) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    let pp = match (lsl, usl) {
        (Some(lo), Some(hi)) => Some((hi - lo) / (6.0 * sd_overall)),
        _ => None,
    };
    let ppl = lsl.map(|lo| (x_bar - lo) / (3.0 * sd_overall));
    let ppu = usl.map(|hi| (hi - x_bar) / (3.0 * sd_overall));
    let ppk = match (ppl, ppu) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    let cpm = match (lsl, usl, target) {
        (Some(lo), Some(hi), Some(t)) => {
            let denom = 6.0 * (sd_overall * sd_overall + (x_bar - t).powi(2)).sqrt();
            if denom > 1e-15 { Some((hi - lo) / denom) } else { None }
        }
        _ => None,
    };

    // Observed & Expected PPM out of specification
    let obs_below = lsl.map(|lo| vals.iter().filter(|&&v| v < lo).count()).unwrap_or(0);
    let obs_above = usl.map(|hi| vals.iter().filter(|&&v| v > hi).count()).unwrap_or(0);
    let obs_total = obs_below + obs_above;
    let obs_ppm_below = obs_below as f64 / n as f64 * 1_000_000.0;
    let obs_ppm_above = obs_above as f64 / n as f64 * 1_000_000.0;
    let obs_ppm_total = obs_total as f64 / n as f64 * 1_000_000.0;

    let norm_w = Normal::new(x_bar, sd_within)
        .map_err(|e| format!("Within Normal model error: {e}"))?;
    let norm_o = Normal::new(x_bar, sd_overall)
        .map_err(|e| format!("Overall Normal model error: {e}"))?;

    let p_w_below = lsl.map(|lo| norm_w.cdf(lo)).unwrap_or(0.0);
    let p_w_above = usl.map(|hi| norm_w.sf(hi)).unwrap_or(0.0);
    let p_w_total = (p_w_below + p_w_above).clamp(1e-300, 1.0 - 1e-15);
    let exp_w_below = p_w_below * 1_000_000.0;
    let exp_w_above = p_w_above * 1_000_000.0;
    let exp_w_total = (p_w_below + p_w_above) * 1_000_000.0;

    let p_o_below = lsl.map(|lo| norm_o.cdf(lo)).unwrap_or(0.0);
    let p_o_above = usl.map(|hi| norm_o.sf(hi)).unwrap_or(0.0);
    let p_o_total = (p_o_below + p_o_above).clamp(1e-300, 1.0 - 1e-15);
    let exp_o_below = p_o_below * 1_000_000.0;
    let exp_o_above = p_o_above * 1_000_000.0;
    let exp_o_total = (p_o_below + p_o_above) * 1_000_000.0;

    let cpk_val = cpk.unwrap_or(0.0);
    let ppk_val = ppk.unwrap_or(0.0);
    // True AIAG / Minitab Z.bench = -Phi^-1(P_total) (avoids upper-tail cancellation beyond 7σ)
    let std_norm = Normal::standard();
    let z_bench_within = -std_norm.inverse_cdf(p_w_total);
    let z_bench_overall = -std_norm.inverse_cdf(p_o_total);
    let rating = if cpk_val >= 1.67 {
        "Highly Capable (Cpk ≥ 1.67)"
    } else if cpk_val >= 1.33 {
        "Capable (Cpk ≥ 1.33)"
    } else if cpk_val >= 1.00 {
        "Marginally Capable (1.00 ≤ Cpk < 1.33)"
    } else {
        "Not Capable (Cpk < 1.00)"
    };

    // Build Capability Histogram + Overall & Within Normal Curves
    let mut data_min = f64::INFINITY;
    let mut data_max = f64::NEG_INFINITY;
    for &v in &vals {
        if v < data_min { data_min = v; }
        if v > data_max { data_max = v; }
    }
    let mut plot_min = data_min.min(x_bar - 3.5 * sd_overall);
    let mut plot_max = data_max.max(x_bar + 3.5 * sd_overall);
    if let Some(lo) = lsl { plot_min = plot_min.min(lo - 0.5 * sd_overall); }
    if let Some(hi) = usl { plot_max = plot_max.max(hi + 0.5 * sd_overall); }

    let n_bins = (n as f64).sqrt().ceil().clamp(8.0, 18.0) as usize;
    let hist_span = (data_max - data_min).max(1e-9);
    let bin_w = hist_span / n_bins as f64;
    let mut bin_counts = vec![0usize; n_bins];
    for &v in &vals {
        let bi = (((v - data_min) / bin_w).floor() as isize).clamp(0, (n_bins - 1) as isize) as usize;
        bin_counts[bi] += 1;
    }
    let bars: Vec<[f64; 2]> = bin_counts
        .iter()
        .enumerate()
        .map(|(i, &c)| [round4(data_min + (i as f64 + 0.5) * bin_w), c as f64])
        .collect();

    // Combine dense peak sampling around x_bar ± 4σ with full-range grid so distant spec limits never flatten the bell curve
    let mut grid_x: Vec<f64> = Vec::with_capacity(140);
    for i in 0..60 {
        grid_x.push(plot_min + (plot_max - plot_min) * (i as f64 / 59.0));
    }
    let peak_lo = (x_bar - 4.0 * sd_overall).max(plot_min);
    let peak_hi = (x_bar + 4.0 * sd_overall).min(plot_max);
    for i in 0..80 {
        grid_x.push(peak_lo + (peak_hi - peak_lo) * (i as f64 / 79.0));
    }
    grid_x.sort_by(|a, b| a.total_cmp(b));
    grid_x.dedup_by(|a, b| (*a - *b).abs() < (plot_max - plot_min) * 1e-6);

    let scale_factor = n as f64 * bin_w;
    let mut overall_curve = Vec::with_capacity(grid_x.len());
    let mut within_curve = Vec::with_capacity(grid_x.len());
    for x in grid_x {
        overall_curve.push([round4(x), round4(norm_o.pdf(x) * scale_factor)]);
        within_curve.push([round4(x), round4(norm_w.pdf(x) * scale_factor)]);
    }

    let opt_json = |v: Option<f64>| match v {
        Some(x) => serde_json::json!(round4(x)),
        None => serde_json::json!("—"),
    };

    let lsl_r = lsl.map(|v| format!("{v}")).unwrap_or_else(|| "NA".into());
    let usl_r = usl.map(|v| format!("{v}")).unwrap_or_else(|| "NA".into());
    let r_target = target.map(|t| format!(", target = {t}")).unwrap_or_default();
    let r_code = if subgroup_size >= 2 {
        format!(
            "x <- data[[\"{col}\"]]; m <- na.omit(matrix(x[1:(floor(length(x)/{subgroup_size})*{subgroup_size})], ncol = {subgroup_size}, byrow = TRUE))\nq <- qcc::qcc(m, type = \"xbar\", plot = FALSE)\nqcc::process.capability(q, spec.limits = c({lsl_r}, {usl_r}){r_target})"
        )
    } else {
        format!(
            "q <- qcc::qcc(na.omit(data[[\"{col}\"]]), type = \"xbar.one\", plot = FALSE)\nqcc::process.capability(q, spec.limits = c({lsl_r}, {usl_r}){r_target})"
        )
    };
    let mut minitab_parts = vec![format!("* Command equivalent: CAPA '{col}' {}", subgroup_size.max(1))];
    if let Some(lo) = lsl { minitab_parts.push(format!("LSPEC {lo}")); }
    if let Some(hi) = usl { minitab_parts.push(format!("USPEC {hi}")); }
    if let Some(t) = target { minitab_parts.push(format!("TARGET {t}")); }
    let spss_syntax = format!("{}.", minitab_parts.join("; "));

    Ok(AnalysisResult {
        title: format!("Process Capability Analysis — {col}"),
        decision: format!(
            "{rating} — Cpk = {cpk_val:.3}, Ppk = {ppk_val:.3} (Z.bench within = {z_bench_within:.2}, overall = {z_bench_overall:.2}; Expected Overall PPM = {exp_o_total:.1})."
        ),
        apa: Some(format!(
            "Process capability for {col} (N = {n}, M = {x_bar:.4}, SD_overall = {sd_overall:.4}, SD_within = {sd_within:.4}) yielded Cpk = {cpk_val:.3} and Ppk = {ppk_val:.3} ({rating}; Z.bench within = {z_bench_within:.2}), with expected overall out-of-specification rate of {exp_o_total:.1} PPM."
        )),
        reject_h0: Some(cpk_val >= 1.33),
        decision_tone: Some(
            if cpk_val >= 1.33 {
                "positive"
            } else if cpk_val >= 1.0 {
                "warning"
            } else {
                "danger"
            }
            .into(),
        ),
        tables: vec![
            StatTable {
                caption: "Process Data & Specification Summary".into(),
                headers: vec!["Metric", "Value"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!("Sample Size (N)"), serde_json::json!(n)],
                    vec![serde_json::json!("Sample Mean (x̄)"), serde_json::json!(round4(x_bar))],
                    vec![serde_json::json!("StDev (Overall)"), serde_json::json!(round4(sd_overall))],
                    vec![serde_json::json!("StDev (Within)"), serde_json::json!(round4(sd_within))],
                    vec![serde_json::json!("Within Estimation"), serde_json::json!(within_method)],
                    vec![serde_json::json!("Lower Spec (LSL)"), opt_json(lsl)],
                    vec![serde_json::json!("Target (T)"), opt_json(target)],
                    vec![serde_json::json!("Upper Spec (USL)"), opt_json(usl)],
                ],
            },
            StatTable {
                caption: "Capability Indices (Potential Within vs. Overall Performance)".into(),
                headers: vec!["Potential (Within)", "Value", "Overall (Performance)", "Value"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!("Cp"), opt_json(cp), serde_json::json!("Pp"), opt_json(pp)],
                    vec![serde_json::json!("CPL"), opt_json(cpl), serde_json::json!("PPL"), opt_json(ppl)],
                    vec![serde_json::json!("CPU"), opt_json(cpu), serde_json::json!("PPU"), opt_json(ppu)],
                    vec![serde_json::json!("Cpk"), opt_json(cpk), serde_json::json!("Ppk"), opt_json(ppk)],
                    vec![serde_json::json!("Z.bench (Within)"), serde_json::json!(round2(z_bench_within)), serde_json::json!("Z.bench (Overall)"), serde_json::json!(round2(z_bench_overall))],
                    vec![serde_json::json!("3·Cpk Approximation"), serde_json::json!(round2(3.0 * cpk_val)), serde_json::json!("Cpm (Target)"), opt_json(cpm)],
                ],
            },
            StatTable {
                caption: "Out-of-Specification Performance (PPM & %)".into(),
                headers: vec!["Category", "Observed PPM", "Expected Within PPM", "Expected Overall PPM"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!("Below LSL (< LSL)"), serde_json::json!(round2(obs_ppm_below)), serde_json::json!(round2(exp_w_below)), serde_json::json!(round2(exp_o_below))],
                    vec![serde_json::json!("Above USL (> USL)"), serde_json::json!(round2(obs_ppm_above)), serde_json::json!(round2(exp_w_above)), serde_json::json!(round2(exp_o_above))],
                    vec![serde_json::json!("Total Out of Spec"), serde_json::json!(round2(obs_ppm_total)), serde_json::json!(round2(exp_w_total)), serde_json::json!(round2(exp_o_total))],
                    vec![serde_json::json!("Total Out of Spec (%)"), serde_json::json!(round4(obs_ppm_total / 10000.0)), serde_json::json!(round4(exp_w_total / 10000.0)), serde_json::json!(round4(exp_o_total / 10000.0))],
                ],
            },
        ],
        charts: vec![ChartSpec {
            title: format!("Process Capability Report — {col} (Cpk = {cpk_val:.2}, Ppk = {ppk_val:.2})"),
            chart_type: "capability".into(),
            payload: serde_json::json!({
                "bars": bars,
                "overall": overall_curve,
                "within": within_curve,
                "lsl": lsl,
                "usl": usl,
                "target": target,
                "mean": round4(x_bar),
                "x_name": col
            }),
        }],
        r_code,
        spss_syntax,
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// Minitab-style Xbar-R Subgroup Control Chart (ASTM E2587 constants A2, D3, D4, d2 for n = 2..=10).
pub fn xbar_r_control_chart(
    ds: &Dataset,
    col: &str,
    subgroup_size: usize,
) -> Result<AnalysisResult, String> {
    let (a2, d3, d4, d2) = spc_constants(subgroup_size)
        .ok_or_else(|| "Xbar-R Control Chart requires subgroup size n between 2 and 10.".to_string())?;
    let (blocks, rem) = subgroups(&ds.numeric_series(col)?, subgroup_size);
    let n_groups = blocks.iter().flatten().count();
    if n_groups < 2 {
        return Err(format!(
            "Xbar-R requires at least {} observations (2 full subgroups of size {subgroup_size}).",
            subgroup_size * 2
        ));
    }

    let xbars: Vec<Option<f64>> = blocks.iter().map(|b| b.as_ref().map(|c| mean(c))).collect();
    let ranges: Vec<Option<f64>> = blocks
        .iter()
        .map(|b| {
            b.as_ref().map(|c| {
                let mn = c.iter().copied().fold(f64::INFINITY, f64::min);
                let mx = c.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                mx - mn
            })
        })
        .collect();

    let x_dbar = mean(&xbars.iter().copied().flatten().collect::<Vec<_>>());
    let r_bar = mean(&ranges.iter().copied().flatten().collect::<Vec<_>>());
    let sigma_w = r_bar / d2;

    let ucl_x = x_dbar + a2 * r_bar;
    let lcl_x = x_dbar - a2 * r_bar;
    let ucl_r = d4 * r_bar;
    let lcl_r = d3 * r_bar;

    let ooc_x: Vec<usize> = xbars
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_some_and(|v| v > ucl_x + 1e-12 || v < lcl_x - 1e-12))
        .map(|(i, _)| i + 1)
        .collect();
    let ooc_r: Vec<usize> = ranges
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_some_and(|v| v > ucl_r + 1e-12 || v < lcl_r - 1e-12))
        .map(|(i, _)| i + 1)
        .collect();

    let has_ooc = !ooc_x.is_empty() || !ooc_r.is_empty();
    let fmt_pts = |pts: &[usize]| -> String {
        if pts.is_empty() { "None".into() } else { format!("{pts:?}") }
    };
    let idx: Vec<usize> = (1..=blocks.len()).collect();
    let xbars_r: Vec<Option<f64>> = xbars.iter().map(|v| v.map(round4)).collect();
    let ranges_r: Vec<Option<f64>> = ranges.iter().map(|v| v.map(round4)).collect();
    let rem_note = left_out_note(blocks.len() - n_groups, rem);

    Ok(AnalysisResult {
        title: format!("Xbar-R Control Chart — {col} (n = {subgroup_size})"),
        decision: if has_ooc {
            format!(
                "Out-of-control signal detected across {n_groups} subgroups (n = {subgroup_size}{rem_note}) — Xbar: {}, R: {}.",
                fmt_pts(&ooc_x),
                fmt_pts(&ooc_r)
            )
        } else {
            format!(
                "Process is in statistical control across {n_groups} subgroups (n = {subgroup_size}{rem_note}; 0 points outside 3σ limits)."
            )
        },
        apa: Some(format!(
            "Xbar-R chart ({n_groups} subgroups of size n = {subgroup_size}) showed X̄̄ = {x_dbar:.4} (LCL = {lcl_x:.4}, UCL = {ucl_x:.4}), R̄ = {r_bar:.4} (LCL = {lcl_r:.4}, UCL = {ucl_r:.4}), and σ̂_within = {sigma_w:.4}."
        )),
        reject_h0: Some(has_ooc),
        decision_tone: Some(if has_ooc { "danger" } else { "positive" }.into()),
        tables: vec![StatTable {
            caption: format!("Xbar-R Limits (n = {subgroup_size}: A₂ = {a2:.3}, D₃ = {d3:.3}, D₄ = {d4:.3}, d₂ = {d2:.4}{rem_note})"),
            headers: vec!["Chart", "Subgroups (k)", "Center (CL)", "Lower Limit (LCL)", "Upper Limit (UCL)", "OOC Count", "OOC Subgroups"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!("X-bar (Mean)"), serde_json::json!(n_groups), serde_json::json!(round4(x_dbar)), serde_json::json!(round4(lcl_x)), serde_json::json!(round4(ucl_x)), serde_json::json!(ooc_x.len()), serde_json::json!(fmt_pts(&ooc_x))],
                vec![serde_json::json!("Range (R)"), serde_json::json!(n_groups), serde_json::json!(round4(r_bar)), serde_json::json!(round4(lcl_r)), serde_json::json!(round4(ucl_r)), serde_json::json!(ooc_r.len()), serde_json::json!(fmt_pts(&ooc_r))],
            ],
        }],
        charts: vec![
            ChartSpec {
                title: format!("X-bar Chart — {col} (n = {subgroup_size})"),
                chart_type: "control_chart".into(),
                payload: serde_json::json!({ "x": idx, "y": xbars_r, "cl": round4(x_dbar), "ucl": round4(ucl_x), "lcl": round4(lcl_x), "ooc": ooc_x }),
            },
            ChartSpec {
                title: format!("Range (R) Chart — {col} (n = {subgroup_size})"),
                chart_type: "control_chart".into(),
                payload: serde_json::json!({ "x": idx, "y": ranges_r, "cl": round4(r_bar), "ucl": round4(ucl_r), "lcl": round4(lcl_r), "ooc": ooc_r }),
            },
        ],
        r_code: format!("x <- data[[\"{col}\"]]; m <- na.omit(matrix(x[1:(floor(length(x)/{subgroup_size})*{subgroup_size})], ncol = {subgroup_size}, byrow = TRUE))\nqcc::qcc(m, type = \"xbar\"); qcc::qcc(m, type = \"R\")"),
        spss_syntax: format!("* Command equivalent: XBARCHART '{col}' {subgroup_size}; RCHART '{col}' {subgroup_size}.\n* Alternative (requires subgroup index variable): SPCHART /XR={col} BY Subgroup."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

fn collect_attribute_pairs(
    ds: &Dataset,
    count_col: &str,
    size_col: Option<&str>,
    const_size: Option<f64>,
    require_le_size: bool,
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let ci = ds
        .col_index(count_col)
        .ok_or_else(|| format!("Column not found: {count_col}"))?;
    let si = match size_col.filter(|s| !s.trim().is_empty()) {
        Some(sc) => Some(ds.col_index(sc).ok_or_else(|| format!("Size column not found: {sc}"))?),
        None => None,
    };
    let fixed_n = match (si, const_size) {
        (Some(_), _) => None,
        (None, Some(n)) if n.is_finite() && n > 0.0 => Some(n),
        (None, _) => {
            return Err("Specify either a Subgroup Size column or a positive constant size (> 0).".into());
        }
    };

    let mut counts = Vec::new();
    let mut sizes = Vec::new();
    for r in 0..ds.n_rows {
        let Some(c) = ds.valid_numeric_at(ci, r) else {
            continue;
        };
        let n = match (si, fixed_n) {
            (Some(s_idx), _) => match ds.valid_numeric_at(s_idx, r) {
                Some(v) => v,
                None => continue,
            },
            (None, Some(v)) => v,
            _ => continue,
        };
        if c < 0.0 {
            return Err(format!("Defect/defective count cannot be negative (row {} = {c}).", r + 1));
        }
        if n <= 0.0 {
            return Err(format!("Subgroup size must be > 0 (row {} = {n}).", r + 1));
        }
        if require_le_size && c > n + 1e-9 {
            return Err(format!(
                "Defective count ({c}) cannot exceed subgroup size ({n}) at row {}.",
                r + 1
            ));
        }
        counts.push(c);
        sizes.push(n);
    }
    if counts.len() < 2 {
        return Err("Attribute control chart requires at least 2 valid subgroups.".into());
    }
    Ok((counts, sizes))
}

fn detect_run9(vals: &[f64], cl: f64) -> Vec<usize> {
    let mut signals = Vec::new();
    let mut above = 0usize;
    let mut below = 0usize;
    for (i, &v) in vals.iter().enumerate() {
        if v > cl + 1e-12 {
            above += 1;
            below = 0;
        } else if v < cl - 1e-12 {
            below += 1;
            above = 0;
        } else {
            above = 0;
            below = 0;
        }
        if above >= 9 || below >= 9 {
            signals.push(i + 1);
        }
    }
    signals
}

/// Minitab/AIAG p-Chart (Proportion Defective) supporting constant or variable subgroup sizes.
pub fn p_chart(
    ds: &Dataset,
    defectives_col: &str,
    size_col: Option<&str>,
    const_size: Option<f64>,
) -> Result<AnalysisResult, String> {
    let (d_vals, n_vals) = collect_attribute_pairs(ds, defectives_col, size_col, const_size, true)?;
    let k = d_vals.len();
    let total_d: f64 = d_vals.iter().sum();
    let total_n: f64 = n_vals.iter().sum();
    let p_bar = (total_d / total_n).clamp(0.0, 1.0);

    let mut raw_props = Vec::with_capacity(k);
    let mut props = Vec::with_capacity(k);
    let mut ucls = Vec::with_capacity(k);
    let mut lcls = Vec::with_capacity(k);
    let mut ooc_pts = Vec::new();

    for i in 0..k {
        let pi = d_vals[i] / n_vals[i];
        let se = (p_bar * (1.0 - p_bar) / n_vals[i]).max(0.0).sqrt();
        let ucl = (p_bar + 3.0 * se).min(1.0);
        let lcl = (p_bar - 3.0 * se).max(0.0);
        if pi > ucl + 1e-12 || pi < lcl - 1e-12 {
            ooc_pts.push(i + 1);
        }
        raw_props.push(pi);
        props.push(round4(pi));
        ucls.push(round4(ucl));
        lcls.push(round4(lcl));
    }

    let run9 = detect_run9(&raw_props, p_bar);
    let has_ooc = !ooc_pts.is_empty();
    let has_signal = has_ooc || !run9.is_empty();
    let variable_n = n_vals.iter().any(|&v| (v - n_vals[0]).abs() > 1e-9);
    let n_min = n_vals.iter().copied().fold(f64::INFINITY, f64::min);
    let n_max = n_vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let ucl_min = ucls.iter().copied().fold(f64::INFINITY, f64::min);
    let ucl_max = ucls.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let lcl_min = lcls.iter().copied().fold(f64::INFINITY, f64::min);
    let lcl_max = lcls.iter().copied().fold(f64::NEG_INFINITY, f64::max);

    let fmt_range = |lo: f64, hi: f64| -> String {
        if (hi - lo).abs() < 1e-6 {
            format!("{lo:.4}")
        } else {
            format!("{lo:.4} – {hi:.4} (variable)")
        }
    };
    let ooc_str = if ooc_pts.is_empty() {
        "None".to_string()
    } else {
        format!("{ooc_pts:?}")
    };
    let run_note = if run9.is_empty() {
        String::new()
    } else {
        format!(" Nelson Rule 2 (9+ points on one side of p̄) at subgroup(s) {run9:?}.")
    };

    let idx: Vec<usize> = (1..=k).collect();
    let r_code = match size_col.filter(|s| !s.trim().is_empty()) {
        Some(sc) => format!(
            "cc <- complete.cases(data[[\"{defectives_col}\"]], data[[\"{sc}\"]])\nqcc::qcc(data[[\"{defectives_col}\"]][cc], sizes = data[[\"{sc}\"]][cc], type = \"p\")"
        ),
        None => format!(
            "d <- na.omit(data[[\"{defectives_col}\"]])\nqcc::qcc(d, sizes = rep({}, length(d)), type = \"p\")",
            const_size.unwrap_or(100.0)
        ),
    };
    let minitab_size = match size_col.filter(|s| !s.trim().is_empty()) {
        Some(sc) => format!("'{sc}'"),
        None => format!("{}", const_size.unwrap_or(100.0)),
    };

    Ok(AnalysisResult {
        title: format!("p-Chart (Proportion Defective) — {defectives_col}"),
        decision: if has_ooc {
            format!(
                "Out-of-control signal: {} subgroup(s) outside 3σ limits ({ooc_str}; p̄ = {p_bar:.4}).{run_note}",
                ooc_pts.len()
            )
        } else if !run9.is_empty() {
            format!(
                "Special-cause run detected (0 points outside 3σ limits, p̄ = {p_bar:.4}).{run_note}"
            )
        } else {
            format!(
                "Proportion defective is in statistical control across {k} subgroups (p̄ = {p_bar:.4}, 0 points outside 3σ limits)."
            )
        },
        apa: Some(format!(
            "A p-chart across {k} subgroups (total inspected N = {total_n:.0}, total defectives = {total_d:.0}) showed an average proportion defective of p̄ = {p_bar:.4} ({:.2}%), with {} out-of-control subgroup(s).",
            p_bar * 100.0,
            ooc_pts.len()
        )),
        reject_h0: Some(has_signal),
        decision_tone: Some(
            if has_ooc {
                "danger"
            } else if !run9.is_empty() {
                "warning"
            } else {
                "positive"
            }
            .into(),
        ),
        tables: vec![StatTable {
            caption: "p-Chart Summary".into(),
            headers: vec!["Metric", "Value"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!("Subgroups (k)"), serde_json::json!(k)],
                vec![serde_json::json!("Subgroup Size (n)"), serde_json::json!(if variable_n { format!("{n_min:.0} – {n_max:.0} (variable)") } else { format!("{n_min:.0} (constant)") })],
                vec![serde_json::json!("Total Defectives (ΣD)"), serde_json::json!(round2(total_d))],
                vec![serde_json::json!("Total Inspected (Σn)"), serde_json::json!(round2(total_n))],
                vec![serde_json::json!("Center Line (p̄)"), serde_json::json!(round4(p_bar))],
                vec![serde_json::json!("Lower Control Limit (LCL)"), serde_json::json!(fmt_range(lcl_min, lcl_max))],
                vec![serde_json::json!("Upper Control Limit (UCL)"), serde_json::json!(fmt_range(ucl_min, ucl_max))],
                vec![serde_json::json!("Out-of-Control Points (Test 1)"), serde_json::json!(format!("{} ({ooc_str})", ooc_pts.len()))],
            ],
        }],
        charts: vec![ChartSpec {
            title: format!("p-Chart — {defectives_col} (p̄ = {p_bar:.4})"),
            chart_type: "var_control_chart".into(),
            payload: serde_json::json!({
                "x": idx,
                "y": props,
                "cl": round4(p_bar),
                "ucls": ucls,
                "lcls": lcls,
                "y_name": "Proportion (p)"
            }),
        }],
        r_code,
        spss_syntax: format!("* Command equivalent: PCHART '{defectives_col}' {minitab_size}."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// Minitab/AIAG u-Chart (Defects per Unit) supporting constant or variable inspection unit sizes.
pub fn u_chart(
    ds: &Dataset,
    defects_col: &str,
    size_col: Option<&str>,
    const_size: Option<f64>,
) -> Result<AnalysisResult, String> {
    let (c_vals, n_vals) = collect_attribute_pairs(ds, defects_col, size_col, const_size, false)?;
    let k = c_vals.len();
    let total_c: f64 = c_vals.iter().sum();
    let total_n: f64 = n_vals.iter().sum();
    let u_bar = (total_c / total_n).max(0.0);

    let mut raw_us = Vec::with_capacity(k);
    let mut us = Vec::with_capacity(k);
    let mut ucls = Vec::with_capacity(k);
    let mut lcls = Vec::with_capacity(k);
    let mut ooc_pts = Vec::new();

    for i in 0..k {
        let ui = c_vals[i] / n_vals[i];
        let se = (u_bar / n_vals[i]).max(0.0).sqrt();
        let ucl = u_bar + 3.0 * se;
        let lcl = (u_bar - 3.0 * se).max(0.0);
        if ui > ucl + 1e-12 || ui < lcl - 1e-12 {
            ooc_pts.push(i + 1);
        }
        raw_us.push(ui);
        us.push(round4(ui));
        ucls.push(round4(ucl));
        lcls.push(round4(lcl));
    }

    let run9 = detect_run9(&raw_us, u_bar);
    let has_ooc = !ooc_pts.is_empty();
    let has_signal = has_ooc || !run9.is_empty();
    let variable_n = n_vals.iter().any(|&v| (v - n_vals[0]).abs() > 1e-9);
    let n_min = n_vals.iter().copied().fold(f64::INFINITY, f64::min);
    let n_max = n_vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let ucl_min = ucls.iter().copied().fold(f64::INFINITY, f64::min);
    let ucl_max = ucls.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let lcl_min = lcls.iter().copied().fold(f64::INFINITY, f64::min);
    let lcl_max = lcls.iter().copied().fold(f64::NEG_INFINITY, f64::max);

    let fmt_range = |lo: f64, hi: f64| -> String {
        if (hi - lo).abs() < 1e-6 {
            format!("{lo:.4}")
        } else {
            format!("{lo:.4} – {hi:.4} (variable)")
        }
    };
    let ooc_str = if ooc_pts.is_empty() {
        "None".to_string()
    } else {
        format!("{ooc_pts:?}")
    };
    let run_note = if run9.is_empty() {
        String::new()
    } else {
        format!(" Nelson Rule 2 (9+ points on one side of ū) at subgroup(s) {run9:?}.")
    };

    let idx: Vec<usize> = (1..=k).collect();
    let r_code = match size_col.filter(|s| !s.trim().is_empty()) {
        Some(sc) => format!(
            "cc <- complete.cases(data[[\"{defects_col}\"]], data[[\"{sc}\"]])\nqcc::qcc(data[[\"{defects_col}\"]][cc], sizes = data[[\"{sc}\"]][cc], type = \"u\")"
        ),
        None => format!(
            "c_def <- na.omit(data[[\"{defects_col}\"]])\nqcc::qcc(c_def, sizes = rep({}, length(c_def)), type = \"u\")",
            const_size.unwrap_or(1.0)
        ),
    };
    let minitab_size = match size_col.filter(|s| !s.trim().is_empty()) {
        Some(sc) => format!("'{sc}'"),
        None => format!("{}", const_size.unwrap_or(1.0)),
    };

    Ok(AnalysisResult {
        title: format!("u-Chart (Defects per Unit) — {defects_col}"),
        decision: if has_ooc {
            format!(
                "Out-of-control signal: {} subgroup(s) outside 3σ limits ({ooc_str}; ū = {u_bar:.4} defects/unit).{run_note}",
                ooc_pts.len()
            )
        } else if !run9.is_empty() {
            format!(
                "Special-cause run detected (0 points outside 3σ limits, ū = {u_bar:.4} defects/unit).{run_note}"
            )
        } else {
            format!(
                "Defect rate is in statistical control across {k} subgroups (ū = {u_bar:.4} defects/unit, 0 points outside 3σ limits)."
            )
        },
        apa: Some(format!(
            "A u-chart across {k} subgroups (total units = {total_n:.2}, total defects = {total_c:.0}) showed an average defect rate of ū = {u_bar:.4} defects per unit, with {} out-of-control subgroup(s).",
            ooc_pts.len()
        )),
        reject_h0: Some(has_signal),
        decision_tone: Some(
            if has_ooc {
                "danger"
            } else if !run9.is_empty() {
                "warning"
            } else {
                "positive"
            }
            .into(),
        ),
        tables: vec![StatTable {
            caption: "u-Chart Summary".into(),
            headers: vec!["Metric", "Value"].into_iter().map(String::from).collect(),
            rows: vec![
                vec![serde_json::json!("Subgroups (k)"), serde_json::json!(k)],
                vec![serde_json::json!("Sample Units (n)"), serde_json::json!(if variable_n { format!("{n_min:.2} – {n_max:.2} (variable)") } else { format!("{n_min:.2} (constant)") })],
                vec![serde_json::json!("Total Defects (ΣC)"), serde_json::json!(round2(total_c))],
                vec![serde_json::json!("Total Units (Σn)"), serde_json::json!(round2(total_n))],
                vec![serde_json::json!("Center Line (ū)"), serde_json::json!(round4(u_bar))],
                vec![serde_json::json!("Lower Control Limit (LCL)"), serde_json::json!(fmt_range(lcl_min, lcl_max))],
                vec![serde_json::json!("Upper Control Limit (UCL)"), serde_json::json!(fmt_range(ucl_min, ucl_max))],
                vec![serde_json::json!("Out-of-Control Points (Test 1)"), serde_json::json!(format!("{} ({ooc_str})", ooc_pts.len()))],
            ],
        }],
        charts: vec![ChartSpec {
            title: format!("u-Chart — {defects_col} (ū = {u_bar:.4})"),
            chart_type: "var_control_chart".into(),
            payload: serde_json::json!({
                "x": idx,
                "y": us,
                "cl": round4(u_bar),
                "ucls": ucls,
                "lcls": lcls,
                "y_name": "Defects per Unit (u)"
            }),
        }],
        r_code,
        spss_syntax: format!("* Command equivalent: UCHART '{defects_col}' {minitab_size}."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// AIAG MSA 4th Edition / Minitab Crossed Gage R&R Study (Two-Way Random-Effects ANOVA Method).
/// Automatically pools Part × Operator interaction into Repeatability when p > 0.25 (AIAG standard).
pub fn gage_rr_crossed(
    ds: &Dataset,
    part_col: &str,
    operator_col: &str,
    meas_col: &str,
    tolerance: Option<f64>,
) -> Result<AnalysisResult, String> {
    if part_col == operator_col || part_col == meas_col || operator_col == meas_col {
        return Err("Part, Operator, and Measurement must be three distinct columns.".into());
    }
    if let Some(tol) = tolerance {
        if !(tol.is_finite() && tol > 0.0) {
            return Err("Process tolerance (USL - LSL) must be a positive number.".into());
        }
    }

    let pi = ds
        .col_index(part_col)
        .ok_or_else(|| format!("Part column not found: {part_col}"))?;
    let oi = ds
        .col_index(operator_col)
        .ok_or_else(|| format!("Operator column not found: {operator_col}"))?;
    let mi = ds
        .col_index(meas_col)
        .ok_or_else(|| format!("Measurement column not found: {meas_col}"))?;

    let mut cells: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
    let mut parts_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut ops_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for r in 0..ds.n_rows {
        let Some(mv) = ds.valid_numeric_at(mi, r) else {
            continue;
        };
        let p_raw = ds.columns[pi].raw_string(r).trim().to_string();
        let o_raw = ds.columns[oi].raw_string(r).trim().to_string();
        if p_raw.is_empty()
            || o_raw.is_empty()
            || ds.variables[pi].is_missing_code(&p_raw)
            || ds.variables[oi].is_missing_code(&o_raw)
        {
            continue;
        }
        let p_lbl = ds.variables[pi]
            .format_label(&p_raw)
            .map(String::from)
            .unwrap_or(p_raw);
        let o_lbl = ds.variables[oi]
            .format_label(&o_raw)
            .map(String::from)
            .unwrap_or(o_raw);
        parts_set.insert(p_lbl.clone());
        ops_set.insert(o_lbl.clone());
        cells.entry((p_lbl, o_lbl)).or_default().push(mv);
    }

    let parts: Vec<String> = parts_set.into_iter().collect();
    let ops: Vec<String> = ops_set.into_iter().collect();
    let a = parts.len();
    let b = ops.len();
    if a < 2 || b < 2 {
        return Err(format!(
            "Crossed Gage R&R requires at least 2 Parts and 2 Operators (found {a} part(s), {b} operator(s))."
        ));
    }

    // Verify balanced crossed design (every Part x Operator has equal replicate count n >= 2)
    let mut rep_opt: Option<usize> = None;
    for p in &parts {
        for o in &ops {
            let cnt = cells.get(&(p.clone(), o.clone())).map(|v| v.len()).unwrap_or(0);
            if cnt < 2 {
                return Err(format!(
                    "Crossed Gage R&R (ANOVA) requires at least 2 replicates per Part × Operator cell (Part '{p}' × Operator '{o}' has {cnt})."
                ));
            }
            match rep_opt {
                None => rep_opt = Some(cnt),
                Some(expected) if expected != cnt => {
                    return Err(format!(
                        "Crossed Gage R&R (ANOVA) requires a balanced design (expected {expected} replicates per cell, found {cnt} in Part '{p}' × Operator '{o}')."
                    ));
                }
                _ => {}
            }
        }
    }
    let n_rep = rep_opt.unwrap_or(2);
    let af = a as f64;
    let bf = b as f64;
    let nf = n_rep as f64;
    let total_n = a * b * n_rep;

    // Means (computed in matrix form)
    let mut cell_means = vec![vec![0.0_f64; b]; a];
    let mut part_means = vec![0.0_f64; a];
    let mut op_means = vec![0.0_f64; b];
    let mut all_vals = Vec::with_capacity(total_n);

    for (i, p) in parts.iter().enumerate() {
        for (j, o) in ops.iter().enumerate() {
            if let Some(vs) = cells.get(&(p.clone(), o.clone())) {
                let cm = mean(vs);
                cell_means[i][j] = cm;
                all_vals.extend_from_slice(vs);
            }
        }
    }
    let grand = mean(&all_vals);
    for i in 0..a {
        part_means[i] = mean(&cell_means[i]);
    }
    for j in 0..b {
        let col_j: Vec<f64> = (0..a).map(|i| cell_means[i][j]).collect();
        op_means[j] = mean(&col_j);
    }

    // Two-Way ANOVA Sums of Squares
    let ss_part = bf * nf * part_means.iter().map(|&m| (m - grand).powi(2)).sum::<f64>();
    let ss_op = af * nf * op_means.iter().map(|&m| (m - grand).powi(2)).sum::<f64>();
    let mut ss_int = 0.0_f64;
    for i in 0..a {
        for j in 0..b {
            let d = cell_means[i][j] - part_means[i] - op_means[j] + grand;
            ss_int += nf * d * d;
        }
    }
    let mut ss_equip = 0.0_f64;
    for (i, p) in parts.iter().enumerate() {
        for (j, o) in ops.iter().enumerate() {
            if let Some(vs) = cells.get(&(p.clone(), o.clone())) {
                let cm = cell_means[i][j];
                for &y in vs {
                    ss_equip += (y - cm).powi(2);
                }
            }
        }
    }
    let ss_total = ss_part + ss_op + ss_int + ss_equip;

    let df_part = (a - 1) as f64;
    let df_op = (b - 1) as f64;
    let df_int = df_part * df_op;
    let df_equip = (a * b * (n_rep - 1)) as f64;

    let ms_part = ss_part / df_part;
    let ms_op = ss_op / df_op;
    let ms_int = ss_int / df_int;
    let ms_equip = ss_equip / df_equip;

    let f_ratio_p = |ms_num: f64, ms_den: f64, d1: f64, d2: f64| -> (f64, f64) {
        if ms_den > 1e-15 {
            let fv = ms_num / ms_den;
            let pv = FisherSnedecor::new(d1, d2)
                .map(|d| (1.0 - d.cdf(fv)).clamp(0.0, 1.0))
                .unwrap_or(1.0);
            (fv, pv)
        } else if ms_num > 1e-15 {
            (f64::INFINITY, 0.0)
        } else {
            (0.0, 1.0)
        }
    };
    let fmt_f_cell = |fv: f64| -> serde_json::Value {
        if fv.is_infinite() {
            serde_json::json!("∞")
        } else {
            serde_json::json!(round4(fv))
        }
    };

    let (f_int, p_int) = f_ratio_p(ms_int, ms_equip, df_int, df_equip);

    // AIAG MSA 4th Ed. / Minitab pooling threshold (alpha_pool = 0.25)
    let pooled = p_int > 0.25;
    let (var_repeat, var_op, var_int, var_part, f_part, p_part, f_op, p_op, df_err_used, ms_err_used) =
        if pooled {
            let df_pool = df_equip + df_int;
            let ms_pool = (ss_equip + ss_int) / df_pool;
            let (fp, pp) = f_ratio_p(ms_part, ms_pool, df_part, df_pool);
            let (fo, po) = f_ratio_p(ms_op, ms_pool, df_op, df_pool);
            (
                ms_pool.max(0.0),
                ((ms_op - ms_pool) / (af * nf)).max(0.0),
                0.0,
                ((ms_part - ms_pool) / (bf * nf)).max(0.0),
                fp,
                pp,
                fo,
                po,
                df_pool,
                ms_pool,
            )
        } else {
            let (fp, pp) = f_ratio_p(ms_part, ms_int, df_part, df_int);
            let (fo, po) = f_ratio_p(ms_op, ms_int, df_op, df_int);
            (
                ms_equip.max(0.0),
                ((ms_op - ms_int) / (af * nf)).max(0.0),
                ((ms_int - ms_equip) / nf).max(0.0),
                ((ms_part - ms_int) / (bf * nf)).max(0.0),
                fp,
                pp,
                fo,
                po,
                df_equip,
                ms_equip,
            )
        };

    let var_reprod = var_op + var_int;
    let var_grr = var_repeat + var_reprod;
    let var_total = var_grr + var_part;
    if var_total <= 1e-18 {
        return Err("Total variation is zero; all measurements are identical.".into());
    }

    let sd_repeat = var_repeat.sqrt();
    let sd_op = var_op.sqrt();
    let sd_int = var_int.sqrt();
    let sd_reprod = var_reprod.sqrt();
    let sd_grr = var_grr.sqrt();
    let sd_part = var_part.sqrt();
    let sd_total = var_total.sqrt();

    let pct_contrib = |v: f64| -> f64 { (v / var_total) * 100.0 };
    let pct_sv = |sd: f64| -> f64 { (sd / sd_total) * 100.0 };
    let grr_pct_sv = pct_sv(sd_grr);
    let grr_pct_tol = tolerance.map(|t| (6.0 * sd_grr / t) * 100.0);

    // AIAG 4th Ed. Number of Distinct Categories: floor(1.41 * SD_part / SD_grr), minimum 1
    let ndc = if sd_grr > 1e-15 {
        ((std::f64::consts::SQRT_2 * (sd_part / sd_grr)).floor() as usize).max(1)
    } else {
        999
    };

    let primary_metric = grr_pct_tol.unwrap_or(grr_pct_sv);
    let rating = if primary_metric < 10.0 && ndc >= 5 {
        "Acceptable measurement system (AIAG < 10% & ndc ≥ 5)"
    } else if primary_metric < 10.0 {
        "Marginal measurement system (< 10% Gage R&R, but ndc < 5 — insufficient part-to-part resolution)"
    } else if primary_metric <= 30.0 {
        "Marginal measurement system (10%–30% — may be acceptable depending on cost/risk)"
    } else {
        "Unacceptable measurement system (> 30% — measurement system improvement required)"
    };

    // ANOVA table
    let mut anova_rows = vec![
        vec![
            serde_json::json!(part_col),
            serde_json::json!(df_part as usize),
            serde_json::json!(round4(ss_part)),
            serde_json::json!(round4(ms_part)),
            fmt_f_cell(f_part),
            serde_json::json!(round4(p_part)),
        ],
        vec![
            serde_json::json!(operator_col),
            serde_json::json!(df_op as usize),
            serde_json::json!(round4(ss_op)),
            serde_json::json!(round4(ms_op)),
            fmt_f_cell(f_op),
            serde_json::json!(round4(p_op)),
        ],
    ];
    if !pooled {
        anova_rows.push(vec![
            serde_json::json!(format!("{part_col} × {operator_col}")),
            serde_json::json!(df_int as usize),
            serde_json::json!(round4(ss_int)),
            serde_json::json!(round4(ms_int)),
            fmt_f_cell(f_int),
            serde_json::json!(round4(p_int)),
        ]);
    }
    anova_rows.push(vec![
        serde_json::json!(if pooled { "Repeatability (Pooled)" } else { "Repeatability" }),
        serde_json::json!(df_err_used as usize),
        serde_json::json!(round4(if pooled { ss_equip + ss_int } else { ss_equip })),
        serde_json::json!(round4(ms_err_used)),
        serde_json::json!("—"),
        serde_json::json!("—"),
    ]);
    anova_rows.push(vec![
        serde_json::json!("Total"),
        serde_json::json!(total_n - 1),
        serde_json::json!(round4(ss_total)),
        serde_json::json!("—"),
        serde_json::json!("—"),
        serde_json::json!("—"),
    ]);

    // Variance Components & Gage Evaluation table
    let mut eval_headers = vec![
        "Source".to_string(),
        "VarComp".to_string(),
        "%Contribution".to_string(),
        "StdDev (SD)".to_string(),
        "Study Var (6×SD)".to_string(),
        "%Study Var".to_string(),
    ];
    if tolerance.is_some() {
        eval_headers.push("%Tolerance".to_string());
    }

    let make_row = |label: &str, vc: f64, sd: f64| -> Vec<serde_json::Value> {
        let mut r = vec![
            serde_json::json!(label),
            serde_json::json!(round4(vc)),
            serde_json::json!(round2(pct_contrib(vc))),
            serde_json::json!(round4(sd)),
            serde_json::json!(round4(6.0 * sd)),
            serde_json::json!(round2(pct_sv(sd))),
        ];
        if let Some(tol) = tolerance {
            r.push(serde_json::json!(round2((6.0 * sd / tol) * 100.0)));
        }
        r
    };

    let mut eval_rows = vec![
        make_row("Total Gage R&R", var_grr, sd_grr),
        make_row("  Repeatability", var_repeat, sd_repeat),
        make_row("  Reproducibility", var_reprod, sd_reprod),
        make_row(&format!("    {operator_col}"), var_op, sd_op),
    ];
    if !pooled {
        eval_rows.push(make_row(&format!("    {part_col} × {operator_col}"), var_int, sd_int));
    }
    eval_rows.push(make_row("Part-to-Part", var_part, sd_part));
    eval_rows.push(make_row("Total Variation", var_total, sd_total));

    // Chart 1: Components of Variation grouped bar
    let mut comp_series = vec![
        serde_json::json!({
            "name": "%Contribution (VarComp)",
            "data": [
                round2(pct_contrib(var_grr)),
                round2(pct_contrib(var_repeat)),
                round2(pct_contrib(var_reprod)),
                round2(pct_contrib(var_part))
            ]
        }),
        serde_json::json!({
            "name": "%Study Var (6×SD)",
            "data": [
                round2(pct_sv(sd_grr)),
                round2(pct_sv(sd_repeat)),
                round2(pct_sv(sd_reprod)),
                round2(pct_sv(sd_part))
            ]
        }),
    ];
    if let Some(tol) = tolerance {
        comp_series.push(serde_json::json!({
            "name": "%Tolerance",
            "data": [
                round2((6.0 * sd_grr / tol) * 100.0),
                round2((6.0 * sd_repeat / tol) * 100.0),
                round2((6.0 * sd_reprod / tol) * 100.0),
                round2((6.0 * sd_part / tol) * 100.0)
            ]
        }));
    }

    // Chart 2: Operator x Part Interaction Plot
    let interaction_series: Vec<serde_json::Value> = ops
        .iter()
        .enumerate()
        .map(|(j, o)| {
            let vals: Vec<f64> = (0..a).map(|i| round4(cell_means[i][j])).collect();
            serde_json::json!({ "name": o, "data": vals })
        })
        .collect();

    let tol_summary = grr_pct_tol
        .map(|pt| format!(", %Tolerance = {pt:.2}%"))
        .unwrap_or_default();
    let pool_note = if pooled {
        format!(" Interaction pooled into Repeatability (p_int = {p_int:.4} > 0.25).")
    } else {
        format!(" Interaction retained in model (p_int = {p_int:.4} ≤ 0.25).")
    };

    let r_tol = tolerance.map(|t| format!(", tolerance = {t}")).unwrap_or_default();

    Ok(AnalysisResult {
        title: format!("Gage R&R Study (Crossed ANOVA) — {meas_col}"),
        decision: format!(
            "{rating} — Total Gage R&R = {grr_pct_sv:.2}% Study Var{tol_summary}, %Contribution = {:.2}%, ndc = {ndc}.{pool_note}",
            pct_contrib(var_grr)
        ),
        apa: Some(format!(
            "A crossed Gage R&R ANOVA study ({a} parts × {b} operators × {n_rep} replicates, N = {total_n}) yielded Total Gage R&R = {grr_pct_sv:.2}% of Study Variation ({:.2}% of Variance{tol_summary}) with ndc = {ndc} ({rating}).",
            pct_contrib(var_grr)
        )),
        reject_h0: Some(primary_metric >= 10.0 || ndc < 5),
        decision_tone: Some(
            if primary_metric < 10.0 && ndc >= 5 {
                "positive"
            } else if primary_metric <= 30.0 {
                "warning"
            } else {
                "danger"
            }
            .into(),
        ),
        tables: vec![
            StatTable {
                caption: format!("Gage R&R Variance Components & Study Variation (ndc = {ndc})"),
                headers: eval_headers,
                rows: eval_rows,
            },
            StatTable {
                caption: format!(
                    "Two-Way ANOVA Table ({})",
                    if pooled { "Without Interaction — Pooled p > 0.25" } else { "With Interaction" }
                ),
                headers: vec!["Source", "df", "SS", "MS", "F", "p-value"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                rows: anova_rows,
            },
        ],
        charts: vec![
            ChartSpec {
                title: format!("Components of Variation — {meas_col}"),
                chart_type: "grouped_bar".into(),
                payload: serde_json::json!({
                    "labels": ["Gage R&R", "Repeatability", "Reproducibility", "Part-to-Part"],
                    "series": comp_series
                }),
            },
            ChartSpec {
                title: format!("{part_col} × {operator_col} Interaction Plot — {meas_col}"),
                chart_type: "line_multi".into(),
                payload: serde_json::json!({
                    "labels": parts,
                    "series": interaction_series
                }),
            },
        ],
        r_code: format!(
            "SixSigma::ss.rr(var = `{meas_col}`, part = `{part_col}`, appr = `{operator_col}`, data = data{r_tol})"
        ),
        spss_syntax: format!(
            "* Command equivalent: GAGE '{meas_col}' '{part_col}' '{operator_col}'; ANOVA."
        ),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
