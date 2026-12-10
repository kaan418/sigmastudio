use crate::dataset::Dataset;
use crate::stats::{
    mean, one_way_anova_core, round4, sample_var, AnalysisResult, ChartSpec, StatTable,
};
use nalgebra::DMatrix;
use statrs::distribution::{ContinuousCDF, FisherSnedecor};
use std::collections::{BTreeMap, HashSet};

struct MvTestRow {
    name: &'static str,
    value: f64,
    f_val: f64,
    df1: f64,
    df2: f64,
    p_val: f64,
    partial_eta2: f64,
}

fn f_sf(f_val: f64, df1: f64, df2: f64) -> Result<f64, String> {
    if !(f_val.is_finite() && df1 > 0.0 && df2 > 0.0 && df1.is_finite() && df2.is_finite()) {
        return Ok(1.0);
    }
    if f_val <= 0.0 {
        return Ok(1.0);
    }
    let dist = FisherSnedecor::new(df1, df2)
        .map_err(|e| format!("F-distribution parameter error: {e}"))?;
    Ok((1.0 - dist.cdf(f_val)).clamp(0.0, 1.0))
}

/// One-Way Multivariate Analysis of Variance (MANOVA) with Pillai's Trace,
/// Wilks' Lambda (Rao's F), Hotelling-Lawley Trace, Roy's Largest Root,
/// univariate follow-up ANOVAs, and standardized group profile chart.
pub fn manova_one_way(
    ds: &Dataset,
    dv_cols: &[String],
    grp_col: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    if !(alpha.is_finite() && alpha > 0.0 && alpha < 1.0) {
        return Err("Significance level α must be strictly between 0 and 1.".into());
    }
    if dv_cols.len() < 2 {
        return Err("One-Way MANOVA requires at least 2 numeric dependent variables.".into());
    }
    let g_idx = ds
        .col_index(grp_col)
        .ok_or_else(|| format!("Grouping column not found: {grp_col}"))?;

    let mut seen_dvs = HashSet::new();
    let mut clean_dvs = Vec::with_capacity(dv_cols.len());
    let mut dv_indices = Vec::with_capacity(dv_cols.len());
    for dv in dv_cols {
        if dv == grp_col {
            return Err("Grouping variable cannot also be a dependent variable.".into());
        }
        if seen_dvs.insert(dv.as_str()) {
            let idx = ds
                .col_index(dv)
                .ok_or_else(|| format!("Dependent variable not found: {dv}"))?;
            clean_dvs.push(dv.clone());
            dv_indices.push(idx);
        }
    }
    if clean_dvs.len() < 2 {
        return Err("Select at least 2 distinct numeric dependent variables.".into());
    }

    let p_dim = clean_dvs.len();
    let g_meta = &ds.variables[g_idx];
    let mut group_rows: BTreeMap<String, Vec<Vec<f64>>> = BTreeMap::new();

    for r in 0..ds.n_rows {
        let raw_g = ds.columns[g_idx].raw_string(r);
        if raw_g.is_empty() || g_meta.is_missing_code(&raw_g) {
            continue;
        }
        let mut y_vec = Vec::with_capacity(p_dim);
        let mut complete = true;
        for &di in &dv_indices {
            if let Some(val) = ds.valid_numeric_at(di, r) {
                y_vec.push(val);
            } else {
                complete = false;
                break;
            }
        }
        if complete {
            let label = g_meta.format_label(&raw_g).unwrap_or(&raw_g).to_string();
            group_rows.entry(label).or_default().push(y_vec);
        }
    }

    let k_groups = group_rows.len();
    if k_groups < 2 {
        return Err("One-Way MANOVA requires at least 2 valid groups.".into());
    }
    let n_total: usize = group_rows.values().map(|v| v.len()).sum();
    if n_total <= k_groups + p_dim {
        return Err(format!(
            "MANOVA requires error degrees of freedom (N − k = {}) > number of DVs ({p_dim}).",
            n_total.saturating_sub(k_groups)
        ));
    }

    let group_names: Vec<String> = group_rows.keys().cloned().collect();
    let df_h = k_groups - 1;
    let df_e = n_total - k_groups;

    // Grand mean & group means
    let mut grand_means = vec![0.0_f64; p_dim];
    for obs_list in group_rows.values() {
        for row in obs_list {
            for a in 0..p_dim {
                grand_means[a] += row[a];
            }
        }
    }
    for gm in &mut grand_means {
        *gm /= n_total as f64;
    }

    let mut group_means: Vec<Vec<f64>> = Vec::with_capacity(k_groups);
    let mut group_ns: Vec<usize> = Vec::with_capacity(k_groups);
    for name in &group_names {
        let obs = &group_rows[name];
        let ng = obs.len();
        let mut gm = vec![0.0_f64; p_dim];
        for row in obs {
            for a in 0..p_dim {
                gm[a] += row[a];
            }
        }
        for v in &mut gm {
            *v /= ng as f64;
        }
        group_means.push(gm);
        group_ns.push(ng);
    }

    // Build H (between-group SSCP) and E (within-group error SSCP)
    let mut h_flat = vec![0.0_f64; p_dim * p_dim];
    let mut e_flat = vec![0.0_f64; p_dim * p_dim];

    for (gi, name) in group_names.iter().enumerate() {
        let ng = group_ns[gi] as f64;
        let gm = &group_means[gi];
        for a in 0..p_dim {
            let da = gm[a] - grand_means[a];
            for b in 0..p_dim {
                let db = gm[b] - grand_means[b];
                h_flat[a * p_dim + b] += ng * da * db;
            }
        }
        for row in &group_rows[name] {
            for a in 0..p_dim {
                let ra = row[a] - gm[a];
                for b in 0..p_dim {
                    let rb = row[b] - gm[b];
                    e_flat[a * p_dim + b] += ra * rb;
                }
            }
        }
    }

    let h_mat = DMatrix::from_row_slice(p_dim, p_dim, &h_flat);
    let e_mat = DMatrix::from_row_slice(p_dim, p_dim, &e_flat);
    for a in 0..p_dim {
        if e_mat[(a, a)] <= 1e-15 || !e_mat[(a, a)].is_finite() {
            return Err(format!(
                "Dependent variable '{}' has zero within-group variance.",
                clean_dvs[a]
            ));
        }
    }

    let chol = e_mat.clone().cholesky().ok_or_else(|| {
        "Within-group error SSCP matrix is singular (collinear or linearly dependent variables)."
            .to_string()
    })?;
    let l_inv = chol.l().try_inverse().ok_or_else(|| {
        "Unable to invert Cholesky factor of error SSCP matrix (near-singular DVs).".to_string()
    })?;
    let m_raw = &l_inv * &h_mat * l_inv.transpose();
    let m_sym = (&m_raw + m_raw.transpose()) * 0.5;
    let eig = m_sym.symmetric_eigen();

    let mut lambdas: Vec<f64> = eig
        .eigenvalues
        .iter()
        .map(|&v| if v > 1e-12 { v } else { 0.0 })
        .collect();
    lambdas.sort_by(|a, b| b.total_cmp(a));

    let p = p_dim as f64;
    let q = df_h as f64;
    let v = df_e as f64;
    let s = p.min(q);
    let m = ((p - q).abs() - 1.0) / 2.0;
    let n_param = (v - p - 1.0) / 2.0;

    let pillai_val: f64 = lambdas.iter().map(|&lam| lam / (1.0 + lam)).sum();
    let wilks_val: f64 = lambdas.iter().map(|&lam| 1.0 / (1.0 + lam)).product();
    let hotelling_val: f64 = lambdas.iter().sum();
    let roy_val: f64 = lambdas.first().copied().unwrap_or(0.0);

    // 1. Pillai's Trace
    let pillai_df1 = s * (2.0 * m + s + 1.0);
    let pillai_df2 = s * (2.0 * n_param + s + 1.0);
    let pillai_f = if pillai_val <= 1e-15 || (s - pillai_val).abs() <= 1e-15 {
        0.0
    } else {
        (pillai_df2 / pillai_df1) * (pillai_val / (s - pillai_val))
    };
    let pillai_p = f_sf(pillai_f, pillai_df1, pillai_df2)?;
    let pillai_eta = (pillai_val / s).clamp(0.0, 1.0);

    // 2. Wilks' Lambda (Rao's exact/approximate F)
    let r_wilks = v - (p - q + 1.0) / 2.0;
    let u_wilks = (p * q - 2.0) / 4.0;
    let t_wilks = if p * p + q * q - 5.0 > 0.0 {
        ((p * p * q * q - 4.0) / (p * p + q * q - 5.0)).sqrt()
    } else {
        1.0
    };
    let wilks_df1 = p * q;
    let wilks_df2 = r_wilks * t_wilks - 2.0 * u_wilks;
    let wilks_root = wilks_val.max(1e-15).powf(1.0 / t_wilks);
    let wilks_f = if wilks_val >= 1.0 - 1e-15 || wilks_df2 <= 0.0 {
        0.0
    } else {
        ((1.0 - wilks_root) / wilks_root) * (wilks_df2 / wilks_df1)
    };
    let wilks_p = f_sf(wilks_f, wilks_df1, wilks_df2)?;
    let wilks_eta = (1.0 - wilks_val.max(0.0).powf(1.0 / s)).clamp(0.0, 1.0);

    // 3. Hotelling-Lawley Trace (SAS/SPSS/statsmodels Pillai-Samson F)
    let (hot_df1, hot_df2, hot_f) = if n_param > 1.0 {
        let b = (p + 2.0 * n_param) * (q + 2.0 * n_param)
            / (2.0 * (2.0 * n_param + 1.0) * (n_param - 1.0));
        let df1 = p * q;
        let df2 = if (b - 1.0).abs() > 1e-12 {
            4.0 + (p * q + 2.0) / (b - 1.0)
        } else {
            s * (s * n_param + 1.0)
        };
        let c = (df2 - 2.0) / (2.0 * n_param);
        let f_v = if c > 0.0 {
            (df2 / df1) * (hotelling_val / c)
        } else {
            0.0
        };
        (df1, df2, f_v)
    } else {
        let df1 = s * (2.0 * m + s + 1.0);
        let df2 = (s * (s * n_param + 1.0)).max(1.0);
        let f_v = (df2 / (df1 * s)) * hotelling_val;
        (df1, df2, f_v)
    };
    let hot_p = f_sf(hot_f, hot_df1, hot_df2)?;
    let hot_eta = ((hotelling_val / s) / (1.0 + hotelling_val / s)).clamp(0.0, 1.0);

    // 4. Roy's Largest Root (upper-bound F)
    let roy_df1 = p.max(q);
    let roy_df2 = v - roy_df1 + q;
    let roy_f = if roy_df2 > 0.0 {
        (roy_df2 / roy_df1) * roy_val
    } else {
        0.0
    };
    let roy_p = f_sf(roy_f, roy_df1, roy_df2)?;
    let roy_eta = (roy_val / (1.0 + roy_val)).clamp(0.0, 1.0);

    let mv_tests = [
        MvTestRow {
            name: "Pillai's Trace",
            value: pillai_val,
            f_val: pillai_f,
            df1: pillai_df1,
            df2: pillai_df2,
            p_val: pillai_p,
            partial_eta2: pillai_eta,
        },
        MvTestRow {
            name: "Wilks' Lambda",
            value: wilks_val,
            f_val: wilks_f,
            df1: wilks_df1,
            df2: wilks_df2,
            p_val: wilks_p,
            partial_eta2: wilks_eta,
        },
        MvTestRow {
            name: "Hotelling-Lawley Trace",
            value: hotelling_val,
            f_val: hot_f,
            df1: hot_df1,
            df2: hot_df2,
            p_val: hot_p,
            partial_eta2: hot_eta,
        },
        MvTestRow {
            name: "Roy's Largest Root",
            value: roy_val,
            f_val: roy_f,
            df1: roy_df1,
            df2: roy_df2,
            p_val: roy_p,
            partial_eta2: roy_eta,
        },
    ];

    let mv_rows: Vec<Vec<serde_json::Value>> = mv_tests
        .iter()
        .map(|row| {
            vec![
                serde_json::json!(row.name),
                serde_json::json!(round4(row.value)),
                serde_json::json!(round4(row.f_val)),
                serde_json::json!(round4(row.df1)),
                serde_json::json!(round4(row.df2)),
                serde_json::json!(round4(row.p_val)),
                serde_json::json!(round4(row.partial_eta2)),
            ]
        })
        .collect();

    // Univariate Follow-up ANOVAs & Group Descriptive Means on the exact MANOVA complete-case sample
    let mut univ_rows: Vec<Vec<serde_json::Value>> = Vec::with_capacity(p_dim);
    let mut profile_series: Vec<serde_json::Value> = Vec::with_capacity(k_groups);
    let mut dv_overall_sd = Vec::with_capacity(p_dim);

    for d_idx in 0..p_dim {
        let all_dv: Vec<f64> = group_names
            .iter()
            .flat_map(|gn| group_rows[gn].iter().map(move |obs| obs[d_idx]))
            .collect();
        dv_overall_sd.push(sample_var(&all_dv).sqrt());

        let groups_for_dv: Vec<Vec<f64>> = group_names
            .iter()
            .map(|gn| group_rows[gn].iter().map(|obs| obs[d_idx]).collect())
            .collect();
        if groups_for_dv.iter().all(|g| g.len() >= 2) {
            if let Ok(core) = one_way_anova_core(&groups_for_dv) {
                let pf = f_sf(core.f_stat, core.df_between as f64, core.df_within as f64)?;
                univ_rows.push(vec![
                    serde_json::json!(clean_dvs[d_idx]),
                    serde_json::json!(round4(core.ss_between)),
                    serde_json::json!(core.df_between),
                    serde_json::json!(round4(core.ms_between)),
                    serde_json::json!(round4(core.ss_within)),
                    serde_json::json!(core.df_within),
                    serde_json::json!(round4(core.f_stat)),
                    serde_json::json!(round4(pf)),
                    serde_json::json!(round4(core.r_squared)),
                ]);
            }
        }
    }

    let mut desc_rows: Vec<Vec<serde_json::Value>> = Vec::new();
    for gname in &group_names {
        let obs = &group_rows[gname];
        let mut z_means = Vec::with_capacity(p_dim);
        for d_idx in 0..p_dim {
            let vals: Vec<f64> = obs.iter().map(|row| row[d_idx]).collect();
            let gm = mean(&vals);
            let sd = if vals.len() >= 2 {
                sample_var(&vals).sqrt()
            } else {
                0.0
            };
            desc_rows.push(vec![
                serde_json::json!(gname),
                serde_json::json!(clean_dvs[d_idx]),
                serde_json::json!(obs.len()),
                serde_json::json!(round4(gm)),
                serde_json::json!(round4(sd)),
            ]);
            let sdv = dv_overall_sd[d_idx];
            let z_val = if sdv > 1e-12 && sdv.is_finite() {
                (gm - grand_means[d_idx]) / sdv
            } else {
                0.0
            };
            z_means.push(round4(z_val));
        }
        profile_series.push(serde_json::json!({
            "name": gname,
            "data": z_means,
        }));
    }

    let mut tables = vec![StatTable {
        caption: format!("Multivariate Tests — Effect: {grp_col} (N = {n_total}, Groups = {k_groups})"),
        headers: vec![
            "Test",
            "Value",
            "F",
            "Hypothesis df",
            "Error df",
            "p-value",
            "Partial η²",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        rows: mv_rows,
    }];
    if !univ_rows.is_empty() {
        tables.push(StatTable {
            caption: "Tests of Between-Subjects Effects (Univariate Follow-Up ANOVAs)".into(),
            headers: vec![
                "Dependent Variable",
                "SS Between",
                "df₁",
                "MS Between",
                "SS Error",
                "df₂",
                "F",
                "p-value",
                "Partial η²",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            rows: univ_rows,
        });
    }
    tables.push(StatTable {
        caption: "Group Descriptive Statistics (Complete Cases)".into(),
        headers: vec![grp_col, "Dependent Variable", "N", "Mean", "SD"]
            .into_iter()
            .map(String::from)
            .collect(),
        rows: desc_rows,
    });

    let reject = pillai_p < alpha;
    let dv_joined = clean_dvs.join(", ");
    let r_dvs = clean_dvs
        .iter()
        .map(|d| format!("data[[\"{d}\"]]"))
        .collect::<Vec<_>>()
        .join(", ");
    let spss_dvs = clean_dvs.join(" ");

    Ok(AnalysisResult {
        title: format!("One-Way MANOVA — {dv_joined} by {grp_col}"),
        decision: if reject {
            format!(
                "Pillai's Trace V = {pillai_val:.4}, F({:.0}, {:.0}) = {pillai_f:.4}, p = {pillai_p:.4} < {alpha:.2} (Wilks' Λ = {wilks_val:.4}, partial η² = {pillai_eta:.4}) → Reject H₀; multivariate group profiles differ significantly.",
                pillai_df1, pillai_df2
            )
        } else {
            format!(
                "Pillai's Trace V = {pillai_val:.4}, F({:.0}, {:.0}) = {pillai_f:.4}, p = {pillai_p:.4} ≥ {alpha:.2} (Wilks' Λ = {wilks_val:.4}) → Fail to reject H₀.",
                pillai_df1, pillai_df2
            )
        },
        apa: Some(format!(
            "A one-way MANOVA revealed a {} multivariate effect of {grp_col} on [{dv_joined}], Pillai's Trace = {pillai_val:.3}, F({:.0}, {:.0}) = {pillai_f:.2}, {}, partial η² = {pillai_eta:.3}; Wilks' Λ = {wilks_val:.3}, F({:.0}, {:.1}) = {wilks_f:.2}, {}.",
            if reject { "statistically significant" } else { "non-significant" },
            pillai_df1,
            pillai_df2,
            crate::stats::fmt_p_apa(pillai_p),
            wilks_df1,
            wilks_df2,
            crate::stats::fmt_p_apa(wilks_p)
        )),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts: vec![ChartSpec {
            title: format!("Standardized Group Means Profile ({grp_col})"),
            chart_type: "line_multi".into(),
            payload: serde_json::json!({
                "labels": clean_dvs,
                "series": profile_series,
            }),
        }],
        r_code: format!(
            "fit <- manova(cbind({r_dvs}) ~ factor(data[[\"{grp_col}\"]]))\nsummary(fit, test = \"Pillai\")\nsummary(fit, test = \"Wilks\")\nsummary.aov(fit)"
        ),
        spss_syntax: format!(
            "GLM {spss_dvs} BY {grp_col}\n  /PRINT=DESCRIPTIVE ETASQ\n  /CRITERIA=ALPHA({alpha:.2})\n  /DESIGN={grp_col}."
        ),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
