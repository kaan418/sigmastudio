use crate::dataset::Dataset;
use crate::stats::{mean, round4, AnalysisResult, ChartSpec, StatTable};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ContinuousCDF, StudentsT};
use std::collections::HashSet;

fn gen_combinations(k: usize, r: usize, start: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    if cur.len() == r {
        out.push(cur.clone());
        return;
    }
    for i in start..k {
        cur.push(i);
        gen_combinations(k, r, i + 1, cur, out);
        cur.pop();
    }
}

fn median_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

/// Design of Experiments (DoE) 2^k Factorial Analysis supporting both replicated
/// designs (exact OLS t-tests) and unreplicated/saturated designs (Lenth's PSE & Margin of Error),
/// plus Standardized Effects Pareto Chart and Main Effects Profile Plot.
pub fn doe_factorial(
    ds: &Dataset,
    response_col: &str,
    factor_cols: &[String],
    max_order: usize,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    let y_idx = ds
        .col_index(response_col)
        .ok_or_else(|| format!("Response variable not found: {response_col}"))?;

    let mut seen_f = HashSet::new();
    let mut clean_factors = Vec::new();
    let mut f_indices = Vec::new();
    for fc in factor_cols {
        if fc == response_col {
            return Err("Response variable cannot also be selected as a DoE factor.".into());
        }
        if seen_f.insert(fc.as_str()) {
            let idx = ds
                .col_index(fc)
                .ok_or_else(|| format!("Factor column not found: {fc}"))?;
            clean_factors.push(fc.clone());
            f_indices.push(idx);
        }
    }
    let k = clean_factors.len();
    if !(2..=5).contains(&k) {
        return Err("DoE 2^k Factorial Analysis supports 2 to 5 factors.".into());
    }

    // Collect complete-case observations
    let mut raw_y = Vec::new();
    let mut raw_f: Vec<Vec<String>> = Vec::new();
    for r in 0..ds.n_rows {
        let Some(yv) = ds.valid_numeric_at(y_idx, r) else {
            continue;
        };
        let mut f_row = Vec::with_capacity(k);
        let mut ok = true;
        for &fi in &f_indices {
            let s = ds.columns[fi].raw_string(r);
            if s.is_empty() || ds.variables[fi].is_missing_code(&s) {
                ok = false;
                break;
            }
            f_row.push(s);
        }
        if ok {
            raw_y.push(yv);
            raw_f.push(f_row);
        }
    }
    let n = raw_y.len();
    if n < 4 {
        return Err("DoE Factorial Analysis requires at least 4 complete runs.".into());
    }

    // Verify each factor has exactly 2 distinct levels and map low -> -1, high -> +1
    let mut level_pairs: Vec<(String, String)> = Vec::with_capacity(k);
    let mut coded_f: Vec<Vec<f64>> = vec![vec![0.0; k]; n];

    for j in 0..k {
        let mut uniq: Vec<String> = Vec::new();
        let mut seen_lv = HashSet::new();
        for row in &raw_f {
            let lv = row[j].trim().to_string();
            if seen_lv.insert(lv.clone()) {
                uniq.push(lv);
            }
        }
        if uniq.len() != 2 {
            return Err(format!(
                "Factor '{}' has {} distinct levels; 2^k Factorial DoE requires exactly 2 levels (e.g. -1/+1 or Low/High).",
                clean_factors[j],
                uniq.len()
            ));
        }
        let n0 = Dataset::parse_number(&uniq[0]);
        let n1 = Dataset::parse_number(&uniq[1]);
        let (low_raw, high_raw) = match (n0, n1) {
            (Some(a), Some(b)) => {
                if a <= b {
                    (uniq[0].clone(), uniq[1].clone())
                } else {
                    (uniq[1].clone(), uniq[0].clone())
                }
            }
            _ => {
                if uniq[0] <= uniq[1] {
                    (uniq[0].clone(), uniq[1].clone())
                } else {
                    (uniq[1].clone(), uniq[0].clone())
                }
            }
        };
        for r in 0..n {
            coded_f[r][j] = if raw_f[r][j].trim() == high_raw {
                1.0
            } else {
                -1.0
            };
        }
        let low_lbl = ds.variables[f_indices[j]]
            .format_label(&low_raw)
            .unwrap_or(&low_raw)
            .to_string();
        let high_lbl = ds.variables[f_indices[j]]
            .format_label(&high_raw)
            .unwrap_or(&high_raw)
            .to_string();
        level_pairs.push((low_lbl, high_lbl));
    }

    let order = max_order.clamp(1, k);
    let mut term_subsets: Vec<Vec<usize>> = Vec::new();
    for ord in 1..=order {
        let mut cur = Vec::new();
        gen_combinations(k, ord, 0, &mut cur, &mut term_subsets);
    }
    let m_effects = term_subsets.len();
    let p_dim = 1 + m_effects;
    if n < p_dim {
        return Err(format!(
            "DoE model of order {order} has {p_dim} terms, exceeding {n} available runs. Lower Max Interaction Order."
        ));
    }

    let term_names: Vec<String> = term_subsets
        .iter()
        .map(|sub| {
            sub.iter()
                .map(|&idx| clean_factors[idx].as_str())
                .collect::<Vec<_>>()
                .join(" * ")
        })
        .collect();

    // Build coded design matrix X (n x p_dim)
    let mut x_flat = Vec::with_capacity(n * p_dim);
    for row in &coded_f {
        x_flat.push(1.0);
        for sub in &term_subsets {
            let mut prod = 1.0_f64;
            for &idx in sub {
                prod *= row[idx];
            }
            x_flat.push(prod);
        }
    }
    let x_mat = DMatrix::from_row_slice(n, p_dim, &x_flat);
    let y_vec = DVector::from_column_slice(&raw_y);

    let svd = x_mat.clone().svd(true, true);
    let beta = svd
        .solve(&y_vec, 1e-12)
        .map_err(|e| format!("DoE OLS design solve failed (confounded aliases): {e}"))?;
    let resid = &y_vec - &x_mat * &beta;
    let rss: f64 = resid.iter().map(|e| e * e).sum();
    let y_mean = mean(&raw_y);
    let tss: f64 = raw_y.iter().map(|&y| (y - y_mean) * (y - y_mean)).sum();
    let r2 = if tss > 1e-18 {
        (1.0 - rss / tss).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let df_err = n - p_dim;
    let adj_r2 = if df_err > 0 && tss > 1e-18 {
        1.0 - (1.0 - r2) * ((n - 1) as f64 / df_err as f64)
    } else {
        f64::NAN // saturated model: no error df, adjusted R² is undefined
    };
    let adj_r2_txt = |digits: usize| {
        if adj_r2.is_finite() { format!("{adj_r2:.digits$}") } else { "n/a".into() }
    };

    let mut eff_rows: Vec<Vec<serde_json::Value>> = Vec::with_capacity(p_dim);
    let mut pareto_pairs: Vec<(String, f64)> = Vec::with_capacity(m_effects);
    let mut sig_terms: Vec<String> = Vec::new();
    let design_mode: &str;
    let spread_lbl: &str;
    let spread_val: f64;
    let crit_threshold: f64;
    let crit_label: String;
    let x_pareto_name: &str;

    if df_err > 0 {
        design_mode = "Replicated / Unsaturated (OLS t-Test)";
        let ms_err = rss / df_err as f64;
        let res_sd = ms_err.sqrt();
        let xtx = x_mat.transpose() * &x_mat;
        let xtx_inv = xtx.try_inverse().ok_or_else(|| {
            "DoE design matrix is singular / aliased (incomplete factorial corners).".to_string()
        })?;
        let t_dist = StudentsT::new(0.0, 1.0, df_err as f64)
            .map_err(|e| format!("t-distribution error: {e}"))?;
        let t_crit = t_dist.inverse_cdf(1.0 - alpha / 2.0);
        crit_threshold = t_crit;
        crit_label = format!("α={alpha:.2} (t={t_crit:.2})");
        spread_lbl = "Residual SD (s)";
        spread_val = res_sd;
        x_pareto_name = "Standardized Effect |t|";

        for i in 0..p_dim {
            let coef = beta[i];
            let se = (ms_err * xtx_inv[(i, i)].max(0.0)).sqrt();
            let t_stat = if se > 1e-15 { coef / se } else { 0.0 };
            let p_val = (2.0 * (1.0 - t_dist.cdf(t_stat.abs()))).clamp(0.0, 1.0);
            let is_sig = p_val < alpha;
            let name = if i == 0 {
                "Constant".to_string()
            } else {
                term_names[i - 1].clone()
            };
            let eff_cell = if i == 0 {
                serde_json::json!(null)
            } else {
                let eff = 2.0 * coef;
                pareto_pairs.push((name.clone(), t_stat.abs()));
                if is_sig {
                    sig_terms.push(format!("{name} (Eff = {eff:.3}, p = {p_val:.4})"));
                }
                serde_json::json!(round4(eff))
            };
            eff_rows.push(vec![
                serde_json::json!(name),
                eff_cell,
                serde_json::json!(round4(coef)),
                serde_json::json!(round4(se)),
                serde_json::json!(round4(t_stat.abs())),
                serde_json::json!(round4(p_val)),
                serde_json::json!(if i == 0 { "—" } else if is_sig { "Yes *" } else { "No" }),
            ]);
        }
    } else {
        design_mode = "Unreplicated / Saturated (Lenth's PSE)";
        let abs_effs: Vec<f64> = (1..p_dim).map(|i| (2.0 * beta[i]).abs()).collect();
        let mut sorted_abs = abs_effs.clone();
        sorted_abs.sort_by(|a, b| a.total_cmp(b));
        let s0 = 1.5 * median_sorted(&sorted_abs);
        let mut kept: Vec<f64> = abs_effs.iter().copied().filter(|&e| e < 2.5 * s0).collect();
        if kept.is_empty() {
            kept = abs_effs.clone();
        }
        kept.sort_by(|a, b| a.total_cmp(b));
        let pse = (1.5 * median_sorted(&kept)).max(1e-15);
        let lenth_df = (m_effects as f64 / 3.0).max(1.0);
        let t_dist = StudentsT::new(0.0, 1.0, lenth_df)
            .map_err(|e| format!("t-distribution error: {e}"))?;
        let t_crit = t_dist.inverse_cdf(1.0 - alpha / 2.0);
        let me = t_crit * pse;
        crit_threshold = t_crit;
        crit_label = format!("Lenth α={alpha:.2} (t={t_crit:.2}, ME={me:.3})");
        spread_lbl = "Lenth PSE";
        spread_val = pse;
        x_pareto_name = "Standardized Effect |Effect| / PSE";

        eff_rows.push(vec![
            serde_json::json!("Constant"),
            serde_json::json!(null),
            serde_json::json!(round4(beta[0])),
            serde_json::json!(null),
            serde_json::json!(null),
            serde_json::json!(null),
            serde_json::json!("—"),
        ]);
        for i in 1..p_dim {
            let coef = beta[i];
            let eff = 2.0 * coef;
            let std_eff = eff.abs() / pse;
            let p_val = (2.0 * (1.0 - t_dist.cdf(std_eff))).clamp(0.0, 1.0);
            let is_sig = std_eff > t_crit;
            let name = term_names[i - 1].clone();
            pareto_pairs.push((name.clone(), std_eff));
            if is_sig {
                sig_terms.push(format!("{name} (Eff = {eff:.3}, p = {p_val:.4})"));
            }
            eff_rows.push(vec![
                serde_json::json!(name),
                serde_json::json!(round4(eff)),
                serde_json::json!(round4(coef)),
                serde_json::json!(round4(pse)),
                serde_json::json!(round4(std_eff)),
                serde_json::json!(round4(p_val)),
                serde_json::json!(if is_sig { "Yes *" } else { "No" }),
            ]);
        }
    }

    // Sort Pareto effects descending
    pareto_pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let pareto_labels: Vec<String> = pareto_pairs.iter().map(|(l, _)| l.clone()).collect();
    let pareto_vals: Vec<f64> = pareto_pairs.iter().map(|(_, v)| round4(*v)).collect();

    // Main effects table & profile series
    let mut main_rows = Vec::with_capacity(k);
    let mut main_series = Vec::with_capacity(k);
    for j in 0..k {
        let mut lo_vals = Vec::new();
        let mut hi_vals = Vec::new();
        for r in 0..n {
            if coded_f[r][j] > 0.0 {
                hi_vals.push(raw_y[r]);
            } else {
                lo_vals.push(raw_y[r]);
            }
        }
        let lo_m = mean(&lo_vals);
        let hi_m = mean(&hi_vals);
        main_rows.push(vec![
            serde_json::json!(clean_factors[j]),
            serde_json::json!(level_pairs[j].0),
            serde_json::json!(round4(lo_m)),
            serde_json::json!(level_pairs[j].1),
            serde_json::json!(round4(hi_m)),
            serde_json::json!(round4(hi_m - lo_m)),
        ]);
        main_series.push(serde_json::json!({
            "name": clean_factors[j],
            "data": [round4(lo_m), round4(hi_m)],
        }));
    }

    let tables = vec![
        StatTable {
            caption: format!("2^{k} Factorial Design Summary — Response: {response_col}"),
            headers: vec!["Metric", "Value"]
                .into_iter()
                .map(String::from)
                .collect(),
            rows: vec![
                vec![serde_json::json!("Runs (N)"), serde_json::json!(n)],
                vec![serde_json::json!("Factors (k)"), serde_json::json!(k)],
                vec![serde_json::json!("Max Interaction Order"), serde_json::json!(order)],
                vec![serde_json::json!("Inference Mode"), serde_json::json!(design_mode)],
                vec![serde_json::json!("R²"), serde_json::json!(round4(r2))],
                vec![serde_json::json!("Adjusted R²"), serde_json::json!(round4(adj_r2))],
                vec![serde_json::json!(spread_lbl), serde_json::json!(round4(spread_val))],
                vec![serde_json::json!("Significance Threshold"), serde_json::json!(round4(crit_threshold))],
            ],
        },
        StatTable {
            caption: "Coded Effects & Model Coefficients".into(),
            headers: vec![
                "Term",
                "Effect",
                "Coef",
                if df_err > 0 { "SE Coef" } else { "Lenth PSE" },
                "Std. Effect |t|",
                "p-value",
                "Significant",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            rows: eff_rows,
        },
        StatTable {
            caption: "Factor Coding & Main Effects".into(),
            headers: vec![
                "Factor",
                "Low (-1)",
                "Low Mean",
                "High (+1)",
                "High Mean",
                "Main Effect (Δ)",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            rows: main_rows,
        },
    ];

    let has_sig = !sig_terms.is_empty();
    let factors_joined = clean_factors.join(", ");
    let r_factors = clean_factors.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>();
    let r_rhs = if order == 1 {
        r_factors.join(" + ")
    } else {
        format!("({})^{order}", r_factors.join(" + "))
    };
    let r_lenth = if df_err > 0 {
        ""
    } else {
        "\n# Unreplicated design: Lenth pseudo standard error\ne <- 2 * coef(fit)[-1]; s0 <- 1.5 * median(abs(e)); pse <- 1.5 * median(abs(e)[abs(e) < 2.5 * s0])\n2 * pt(-abs(e / pse), length(e) / 3)"
    };

    Ok(AnalysisResult {
        title: format!("DoE 2^{k} Factorial Analysis — {response_col}"),
        decision: if has_sig {
            format!(
                "R² = {r2:.4} (Adj. R² = {}); {} significant term(s) at α = {alpha:.2}: {}.",
                adj_r2_txt(4),
                sig_terms.len(),
                sig_terms.join(", ")
            )
        } else {
            format!(
                "R² = {r2:.4} (Adj. R² = {}); no factorial effects exceeded the α = {alpha:.2} threshold ({crit_threshold:.2}).",
                adj_r2_txt(4)
            )
        },
        apa: Some(format!(
            "A 2^{k} factorial DoE (N = {n}, max order = {order}) on {response_col} with factors [{factors_joined}] explained {:.1}% of variance (R² = {r2:.3}, Adj. R² = {}).",
            r2 * 100.0,
            adj_r2_txt(3)
        )),
        reject_h0: Some(has_sig),
        decision_tone: None,
        tables,
        charts: vec![
            ChartSpec {
                title: format!("Pareto Chart of Standardized Effects (α = {alpha:.2})"),
                chart_type: "doe_pareto".into(),
                payload: serde_json::json!({
                    "labels": pareto_labels,
                    "values": pareto_vals,
                    "crit": round4(crit_threshold),
                    "crit_label": crit_label,
                    "x_name": x_pareto_name,
                }),
            },
            ChartSpec {
                title: format!("Main Effects Plot for {response_col}"),
                chart_type: "line_multi".into(),
                payload: serde_json::json!({
                    "labels": ["Low (-1)", "High (+1)"],
                    "series": main_series,
                }),
            },
        ],
        r_code: format!(
            "f <- c({})\ndata[f] <- lapply(data[f], function(v) ifelse(v == sort(unique(v))[1], -1, 1))  # low = -1, high = +1\nfit <- lm(`{response_col}` ~ {r_rhs}, data = data)\nsummary(fit)  # effect = 2 * coefficient{r_lenth}",
            clean_factors.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(", ")
        ),
        spss_syntax: format!(
            "UNIANOVA {response_col} BY {}\n  /DESIGN={}\n  /PRINT=PARAMETER ETASQ.",
            clean_factors.join(" "),
            clean_factors.join(" ")
        ),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
