use crate::dataset::Dataset;
use crate::stats::{round2, round4, AnalysisResult, ChartSpec, StatTable};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ContinuousCDF, ChiSquared, Normal};
use std::collections::BTreeMap;

/// Kaplan-Meier Survival Analysis with Greenwood SE, Median Survival, RMST (up to group max τ),
/// O(N log N) sweep, exact multi-group Mantel-Cox Log-Rank test, and step survival curve.
pub fn kaplan_meier_survival(
    ds: &Dataset,
    time_col: &str,
    event_col: &str,
    event_val: &str,
    grp_col: Option<&str>,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    let ti = ds.col_index(time_col).ok_or_else(|| format!("Time column not found: {time_col}"))?;
    let ei = ds.col_index(event_col).ok_or_else(|| format!("Event column not found: {event_col}"))?;
    let gi = match grp_col.filter(|s| !s.trim().is_empty()) {
        Some(g) => Some(ds.col_index(g).ok_or_else(|| format!("Group column not found: {g}"))?),
        None => None,
    };
    let target_ev = event_val.trim();
    if target_ev.is_empty() {
        return Err("Specify the Event value (e.g., 1 or Yes).".into());
    }

    let ci_pct_raw = (1.0 - alpha) * 100.0;
    let ci_lbl = if (ci_pct_raw - ci_pct_raw.round()).abs() < 1e-6 {
        format!("{}%", ci_pct_raw.round() as i64)
    } else {
        format!("{ci_pct_raw:.1}%")
    };

    // Collect valid (time, is_event, group_label)
    let mut records: Vec<(f64, bool, String)> = Vec::new();
    for r in 0..ds.n_rows {
        let Some(t) = ds.valid_numeric_at(ti, r) else { continue };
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
        let grp_lbl = if let Some(g_idx) = gi {
            let raw_g = ds.columns[g_idx].raw_string(r);
            if raw_g.is_empty() || ds.variables[g_idx].is_missing_code(&raw_g) {
                continue;
            }
            ds.variables[g_idx]
                .format_label(&raw_g)
                .map(String::from)
                .unwrap_or(raw_g)
        } else {
            "Overall".to_string()
        };
        records.push((t, is_ev, grp_lbl));
    }

    if records.len() < 3 {
        return Err("Kaplan-Meier Survival Analysis requires at least 3 valid observations.".into());
    }

    let total_events_all = records.iter().filter(|(_, e, _)| *e).count();

    let mut group_map: BTreeMap<String, Vec<(f64, bool)>> = BTreeMap::new();
    for (t, ev, g) in &records {
        group_map.entry(g.clone()).or_default().push((*t, *ev));
    }
    let group_names = crate::dataset::sorted_levels(group_map.keys().cloned());
    let n_groups = group_names.len();
    let per_group_cap = (120 / n_groups.max(1)).max(15);

    let z_crit = Normal::standard().inverse_cdf(1.0 - alpha / 2.0);
    let mut summary_rows: Vec<Vec<serde_json::Value>> = Vec::new();
    let mut km_table_rows: Vec<Vec<serde_json::Value>> = Vec::new();
    let mut total_km_event_rows = 0usize;
    let mut chart_series: Vec<serde_json::Value> = Vec::new();

    // O(N log N) single-pass sweep per group
    for g_name in &group_names {
        let Some(obs_ref) = group_map.get(g_name) else { continue };
        let mut obs = obs_ref.clone();
        obs.sort_by(|a, b| a.0.total_cmp(&b.0));

        let total_n = obs.len();
        let total_ev = obs.iter().filter(|(_, e)| *e).count();
        let total_cens = total_n - total_ev;
        let max_t = obs.last().map(|x| x.0).unwrap_or(0.0);

        let mut surv = 1.0_f64;
        let mut gw_sum = 0.0_f64;
        let mut median_t: Option<f64> = None;
        let mut rmst = 0.0_f64;
        let mut prev_t = 0.0_f64;

        let mut step_pts: Vec<[f64; 2]> = vec![[0.0, 1.0]];
        let mut cens_pts: Vec<[f64; 2]> = Vec::new();
        let mut group_rows_added = 0usize;

        let mut idx = 0usize;
        let mut n_risk = total_n;
        while idx < total_n {
            let t = obs[idx].0;
            let mut d_ev = 0usize;
            let mut c_cnt = 0usize;
            while idx < total_n && (obs[idx].0 - t).abs() < 1e-12 {
                if obs[idx].1 {
                    d_ev += 1;
                } else {
                    c_cnt += 1;
                }
                idx += 1;
            }

            rmst += surv * (t - prev_t);
            prev_t = t;

            if d_ev > 0 && n_risk > 0 {
                surv *= 1.0 - (d_ev as f64 / n_risk as f64);
                if n_risk > d_ev {
                    gw_sum += (d_ev as f64) / ((n_risk as f64) * ((n_risk - d_ev) as f64));
                }
                let se = surv * gw_sum.sqrt();
                let ci_lo = (surv - z_crit * se).clamp(0.0, 1.0);
                let ci_hi = (surv + z_crit * se).clamp(0.0, 1.0);
                if median_t.is_none() && surv <= 0.5 + 1e-12 {
                    median_t = Some(t);
                }
                step_pts.push([round4(t), round4(surv)]);
                total_km_event_rows += 1;
                if group_rows_added < per_group_cap {
                    km_table_rows.push(vec![
                        serde_json::json!(g_name),
                        serde_json::json!(round4(t)),
                        serde_json::json!(n_risk),
                        serde_json::json!(d_ev),
                        serde_json::json!(c_cnt),
                        serde_json::json!(round4(surv)),
                        serde_json::json!(round4(se)),
                        serde_json::json!(format!("[{:.3}, {:.3}]", ci_lo, ci_hi)),
                    ]);
                    group_rows_added += 1;
                }
            }
            if c_cnt > 0 {
                cens_pts.push([round4(t), round4(surv)]);
                if d_ev == 0 {
                    step_pts.push([round4(t), round4(surv)]);
                }
            }

            n_risk = n_risk.saturating_sub(d_ev + c_cnt);
        }

        summary_rows.push(vec![
            serde_json::json!(g_name),
            serde_json::json!(total_n),
            serde_json::json!(total_ev),
            serde_json::json!(total_cens),
            serde_json::json!(round2(total_cens as f64 / total_n as f64 * 100.0)),
            match median_t {
                Some(mt) => serde_json::json!(round4(mt)),
                None => serde_json::json!("Not Reached"),
            },
            serde_json::json!(round4(rmst)),
            serde_json::json!(round4(max_t)),
        ]);

        chart_series.push(serde_json::json!({
            "name": g_name,
            "steps": step_pts,
            "censored": cens_pts,
        }));
    }

    let mut tables = vec![StatTable {
        caption: "Kaplan-Meier Group Summary (Median Survival & RMST up to Group Max τ)".into(),
        headers: vec!["Group", "Total N", "Events", "Censored", "Censored %", "Median Survival", "Restricted Mean (RMST)", "Max Time (τ)"].into_iter().map(String::from).collect(),
        rows: summary_rows,
    }];

    // Exact O(N log N) Multi-Group Mantel-Cox Log-Rank Test if >= 2 groups and >= 1 event
    let mut logrank_info: Option<(f64, usize, f64)> = None;
    if n_groups >= 2 && total_events_all > 0 {
        let g_index: BTreeMap<&str, usize> = group_names
            .iter()
            .enumerate()
            .map(|(i, s)| (s.as_str(), i))
            .collect();

        let mut all_sorted: Vec<(f64, bool, usize)> = records
            .iter()
            .filter_map(|(t, e, g)| g_index.get(g.as_str()).map(|&gi_idx| (*t, *e, gi_idx)))
            .collect();
        all_sorted.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut n_g = vec![0usize; n_groups];
        for &(_, _, gi_idx) in &all_sorted {
            n_g[gi_idx] += 1;
        }

        let mut obs_vec = vec![0.0_f64; n_groups];
        let mut exp_vec = vec![0.0_f64; n_groups];
        let mut v_mat = DMatrix::<f64>::zeros(n_groups, n_groups);

        let mut idx = 0usize;
        while idx < all_sorted.len() {
            let t = all_sorted[idx].0;
            let mut d_g = vec![0usize; n_groups];
            let mut c_g = vec![0usize; n_groups];
            while idx < all_sorted.len() && (all_sorted[idx].0 - t).abs() < 1e-12 {
                let (_, is_ev, gi_idx) = all_sorted[idx];
                if is_ev {
                    d_g[gi_idx] += 1;
                } else {
                    c_g[gi_idx] += 1;
                }
                idx += 1;
            }

            let d_tot_u: usize = d_g.iter().sum();
            let n_tot_u: usize = n_g.iter().sum();
            if d_tot_u > 0 && n_tot_u > 0 {
                let d_tot = d_tot_u as f64;
                let n_tot = n_tot_u as f64;
                // Always accumulate O and E (including terminal single-subject events where n_tot == 1)
                for a in 0..n_groups {
                    obs_vec[a] += d_g[a] as f64;
                    exp_vec[a] += (n_g[a] as f64) * (d_tot / n_tot);
                }
                // Hypergeometric variance term is defined for n_tot > 1
                if n_tot > 1.0 {
                    let factor = d_tot * (n_tot - d_tot) / (n_tot * n_tot * (n_tot - 1.0));
                    for a in 0..n_groups {
                        let na = n_g[a] as f64;
                        for b in 0..n_groups {
                            let nb = n_g[b] as f64;
                            if a == b {
                                v_mat[(a, a)] += na * (n_tot - na) * factor;
                            } else {
                                v_mat[(a, b)] -= na * nb * factor;
                            }
                        }
                    }
                }
            }

            for a in 0..n_groups {
                n_g[a] = n_g[a].saturating_sub(d_g[a] + c_g[a]);
            }
        }

        let k_red = n_groups - 1;
        let diff_red = DVector::from_fn(k_red, |i, _| obs_vec[i] - exp_vec[i]);
        let v_red = v_mat.view((0, 0), (k_red, k_red)).into_owned();
        let svd = v_red.svd(true, true);
        let max_sv = svd.singular_values.iter().copied().fold(0.0_f64, f64::max);
        let tol = (max_sv * 1e-10).max(1e-12);
        let eff_df = svd.singular_values.iter().filter(|&&s| s > tol).count();
        let (chi2, df, p_val) = if eff_df > 0 {
            let c2 = svd
                .solve(&diff_red, tol)
                .map(|sol| diff_red.dot(&sol).max(0.0))
                .unwrap_or(0.0);
            let pv = ChiSquared::new(eff_df as f64)
                .map(|d| (1.0 - d.cdf(c2)).clamp(0.0, 1.0))
                .unwrap_or(1.0);
            (c2, eff_df, pv)
        } else {
            (0.0, k_red, 1.0)
        };
        logrank_info = Some((chi2, df, p_val));

        let mut lr_rows = Vec::new();
        for (i, g_name) in group_names.iter().enumerate() {
            lr_rows.push(vec![
                serde_json::json!(g_name),
                serde_json::json!(round2(obs_vec[i])),
                serde_json::json!(round2(exp_vec[i])),
                serde_json::json!(round2(obs_vec[i] - exp_vec[i])),
            ]);
        }
        tables.push(StatTable {
            caption: format!("Log-Rank (Mantel-Cox) Test: χ²({df}) = {chi2:.4}, p = {p_val:.4}"),
            headers: vec!["Group", "Observed Events (O)", "Expected Events (E)", "O − E"].into_iter().map(String::from).collect(),
            rows: lr_rows,
        });
    }

    if !km_table_rows.is_empty() {
        let trunc_note = if km_table_rows.len() < total_km_event_rows {
            format!(" — showing {} of {total_km_event_rows} event times", km_table_rows.len())
        } else {
            String::new()
        };
        tables.push(StatTable {
            caption: format!("Kaplan-Meier Survival Table (Event Times, Greenwood SE & {ci_lbl} CI{trunc_note})"),
            headers: vec![
                "Group".into(),
                "Time (t)".into(),
                "At Risk (n)".into(),
                "Events (d)".into(),
                "Tied Censored".into(),
                "Survival S(t)".into(),
                "Greenwood SE".into(),
                format!("{ci_lbl} CI"),
            ],
            rows: km_table_rows,
        });
    }

    let (decision, apa, reject_h0) = if total_events_all == 0 {
        let dec = format!(
            "No events matched '{event_col} = {target_ev}' across N = {} observations (100% censored; S(t) = 1.0 throughout). Verify your Event Code.",
            records.len()
        );
        (dec, None, None)
    } else if let Some((chi2, df, p_val)) = logrank_info {
        let rej = p_val < alpha;
        let dec = if rej {
            format!("Reject H₀ — Survival distributions differ significantly across groups (Log-Rank χ²({df}) = {chi2:.3}, p = {p_val:.4}).")
        } else {
            format!("Fail to reject H₀ — No significant survival difference across groups (Log-Rank χ²({df}) = {chi2:.3}, p = {p_val:.4}).")
        };
        let apa_s = format!(
            "Kaplan-Meier survival analysis with a Mantel-Cox log-rank test (N = {}) revealed {} difference between groups, χ²({df}) = {chi2:.2}, {}.",
            records.len(),
            if rej { "a statistically significant" } else { "no statistically significant" },
            crate::stats::fmt_p_apa(p_val)
        );
        (dec, Some(apa_s), Some(rej))
    } else {
        let dec = format!(
            "Estimated Kaplan-Meier survival curve for N = {} cases ({total_events_all} events).",
            records.len()
        );
        let apa_s = format!(
            "Kaplan-Meier survival estimation was performed on N = {} observations ({total_events_all} events; {event_col} = {target_ev}).",
            records.len()
        );
        (dec, Some(apa_s), None)
    };

    let spss_ev_code = if target_ev.parse::<f64>().is_ok() {
        target_ev.to_string()
    } else {
        format!("'{target_ev}'")
    };
    let r_conf = crate::stats::round4(1.0 - alpha);
    let (r_code, spss_syntax) = if let Some(g) = grp_col.filter(|s| !s.trim().is_empty()) {
        if n_groups >= 2 {
            (
                format!("library(survival)\nfit <- survfit(Surv(data[[\"{time_col}\"]], data[[\"{event_col}\"]] == \"{target_ev}\") ~ data[[\"{g}\"]], conf.type = \"plain\", conf.int = {r_conf})\nsummary(fit); print(fit, rmean = \"common\"); survdiff(Surv(data[[\"{time_col}\"]], data[[\"{event_col}\"]] == \"{target_ev}\") ~ data[[\"{g}\"]])"),
                format!("KM {time_col} BY {g} /STATUS={event_col}({spss_ev_code}) /TEST LOGRANK /PLOT SURVIVAL."),
            )
        } else {
            (
                format!("library(survival)\nfit <- survfit(Surv(data[[\"{time_col}\"]], data[[\"{event_col}\"]] == \"{target_ev}\") ~ 1, conf.type = \"plain\", conf.int = {r_conf})\nsummary(fit)"),
                format!("KM {time_col} /STATUS={event_col}({spss_ev_code}) /PLOT SURVIVAL."),
            )
        }
    } else {
        (
            format!("library(survival)\nfit <- survfit(Surv(data[[\"{time_col}\"]], data[[\"{event_col}\"]] == \"{target_ev}\") ~ 1, conf.type = \"plain\", conf.int = {r_conf})\nsummary(fit)"),
            format!("KM {time_col} /STATUS={event_col}({spss_ev_code}) /PLOT SURVIVAL."),
        )
    };

    Ok(AnalysisResult {
        title: format!(
            "Kaplan-Meier Survival Analysis — {time_col}{}",
            grp_col.filter(|s| !s.trim().is_empty()).map(|g| format!(" by {g}")).unwrap_or_default()
        ),
        decision,
        apa,
        reject_h0,
        decision_tone: None,
        tables,
        charts: vec![ChartSpec {
            title: format!("Kaplan-Meier Survival Curve — {time_col}"),
            chart_type: "km_curve".into(),
            payload: serde_json::json!({
                "series": chart_series,
                "x_name": time_col,
                "y_name": "Survival Probability S(t)"
            }),
        }],
        r_code,
        spss_syntax,
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
