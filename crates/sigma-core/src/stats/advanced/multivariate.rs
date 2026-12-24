use crate::dataset::Dataset;
use crate::stats::{mean, round2, round4, sample_var, AnalysisResult, ChartSpec, StatTable};
use nalgebra::{DMatrix, SymmetricEigen};
use statrs::distribution::{ContinuousCDF, ChiSquared};

fn mcdonalds_omega_1factor(
    rows_mat: &[Vec<f64>],
    subset: &[usize],
) -> Option<(f64, f64, bool, bool)> {
    let m = subset.len();
    let n = rows_mat.len();
    if m < 3 || n < 3 {
        return None;
    }
    let mut item_sds = Vec::with_capacity(m);
    let mut z_cols: Vec<Vec<f64>> = Vec::with_capacity(m);
    for &j in subset {
        let col_v: Vec<f64> = rows_mat.iter().map(|r| r[j]).collect();
        let mu = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        if !sd.is_finite() || sd <= 1e-12 {
            return None;
        }
        item_sds.push(sd);
        z_cols.push(col_v.into_iter().map(|x| (x - mu) / sd).collect());
    }

    let mut r_mat = DMatrix::zeros(m, m);
    let mut max_off_diag = 0.0_f64;
    for a in 0..m {
        r_mat[(a, a)] = 1.0;
        for b in (a + 1)..m {
            let corr: f64 = z_cols[a]
                .iter()
                .zip(&z_cols[b])
                .map(|(x, y)| x * y)
                .sum::<f64>()
                / (n - 1) as f64;
            max_off_diag = max_off_diag.max(corr.abs());
            r_mat[(a, b)] = corr;
            r_mat[(b, a)] = corr;
        }
    }
    if max_off_diag <= 1e-12 {
        return Some((0.0, 0.0, false, false));
    }

    let mut h2 = vec![0.0_f64; m];
    if let Some(inv_r) = r_mat.clone().try_inverse() {
        for j in 0..m {
            let d = inv_r[(j, j)];
            h2[j] = if d.is_finite() && d >= 1.0 - 1e-12 {
                (1.0 - 1.0 / d.max(1.0)).clamp(0.0, 0.995)
            } else {
                0.0
            };
        }
    } else {
        for j in 0..m {
            let mut mx = 0.0_f64;
            for i in 0..m {
                if i != j {
                    mx = mx.max(r_mat[(i, j)].abs());
                }
            }
            h2[j] = mx.clamp(0.0, 0.995);
        }
    }

    let mut ell = vec![0.0_f64; m];
    for _ in 0..200 {
        let mut r_red = r_mat.clone();
        for j in 0..m {
            r_red[(j, j)] = h2[j];
        }
        let eig = SymmetricEigen::new(r_red);
        let mut best_idx = 0usize;
        let mut best_ev = f64::NEG_INFINITY;
        for j in 0..m {
            if eig.eigenvalues[j] > best_ev {
                best_ev = eig.eigenvalues[j];
                best_idx = j;
            }
        }
        if !best_ev.is_finite() || best_ev <= 1e-12 {
            break;
        }
        let s_ev = best_ev.sqrt();
        for j in 0..m {
            ell[j] = eig.eigenvectors[(j, best_idx)] * s_ev;
        }
        if ell.iter().sum::<f64>() < 0.0 {
            for v in &mut ell {
                *v = -*v;
            }
        }
        let mut max_diff = 0.0_f64;
        for j in 0..m {
            let nh = (ell[j] * ell[j]).clamp(0.0, 0.9999);
            max_diff = max_diff.max((nh - h2[j]).abs());
            h2[j] = nh;
        }
        if max_diff < 1e-9 {
            break;
        }
    }

    let heywood_hit = ell.iter().any(|&v| v.abs() >= 0.999);
    let mixed_signs = ell.iter().any(|&v| v > 0.05) && ell.iter().any(|&v| v < -0.05);

    let mut sum_lam = 0.0_f64;
    let mut sum_psi = 0.0_f64;
    let mut sum_ell = 0.0_f64;
    let mut sum_u_std = 0.0_f64;
    for j in 0..m {
        let l_std = ell[j].clamp(-0.9999, 0.9999);
        let u_std = (1.0 - l_std * l_std).max(0.0);
        let s_j = item_sds[j];
        sum_lam += l_std * s_j;
        sum_psi += s_j * s_j * u_std;
        sum_ell += l_std;
        sum_u_std += u_std;
    }
    let den = sum_lam * sum_lam + sum_psi;
    let den_std = sum_ell * sum_ell + sum_u_std;
    if den <= 1e-15 || den_std <= 1e-15 {
        return None;
    }
    let omega = ((sum_lam * sum_lam) / den).clamp(0.0, 1.0);
    let omega_std = ((sum_ell * sum_ell) / den_std).clamp(0.0, 1.0);
    Some((omega, omega_std, heywood_hit, mixed_signs))
}

pub fn reliability_cronbach(ds: &Dataset, cols: &[String]) -> Result<AnalysisResult, String> {
    if cols.len() < 2 {
        return Err("Reliability analysis requires at least 2 numeric items.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;

    let k = cols.len();
    let mut rows_mat: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let mut row = Vec::with_capacity(k);
        let mut ok = true;
        for &ci in &idxs {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || ds.variables[ci].is_missing_code(&raw) {
                ok = false; break;
            }
            match raw.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => row.push(v),
                _ => { ok = false; break; }
            }
        }
        if ok { rows_mat.push(row); }
    }
    let n = rows_mat.len();
    if n < 3 {
        return Err("Requires at least 3 complete cases across selected items.".into());
    }

    let cronbach = |subset: &[usize]| -> f64 {
        let m = subset.len() as f64;
        if m < 2.0 { return 0.0; }
        let sum_item_vars: f64 = subset
            .iter()
            .map(|&j| {
                let v: Vec<f64> = rows_mat.iter().map(|r| r[j]).collect();
                sample_var(&v)
            })
            .sum();
        let totals: Vec<f64> = rows_mat.iter().map(|r| subset.iter().map(|&j| r[j]).sum()).collect();
        let tot_var = sample_var(&totals);
        if tot_var <= 0.0 { 0.0 } else { (m / (m - 1.0)) * (1.0 - sum_item_vars / tot_var) }
    };

    let all_idx: Vec<usize> = (0..k).collect();
    let alpha_val = cronbach(&all_idx);
    let omega_pair = mcdonalds_omega_1factor(&rows_mat, &all_idx);
    let interp = if alpha_val >= 0.9 {
        "Excellent (≥ 0.90)"
    } else if alpha_val >= 0.8 {
        "Good (0.80–0.89)"
    } else if alpha_val >= 0.7 {
        "Acceptable (0.70–0.79)"
    } else {
        "Low (< 0.70)"
    };

    let mut item_rows = Vec::new();
    for j in 0..k {
        let rest: Vec<usize> = (0..k).filter(|&i| i != j).collect();
        let rest_totals: Vec<f64> = rows_mat.iter().map(|r| rest.iter().map(|&i| r[i]).sum()).collect();
        let item_v: Vec<f64> = rows_mat.iter().map(|r| r[j]).collect();
        let scale_mean = mean(&rest_totals);
        let scale_var = sample_var(&rest_totals);
        // Corrected item-total Pearson r
        let mx = mean(&item_v);
        let my = scale_mean;
        let num: f64 = item_v.iter().zip(&rest_totals).map(|(x, y)| (x - mx) * (y - my)).sum();
        let dx: f64 = item_v.iter().map(|x| (x - mx).powi(2)).sum::<f64>().sqrt();
        let dy: f64 = rest_totals.iter().map(|y| (y - my).powi(2)).sum::<f64>().sqrt();
        let r_it = if dx * dy > 0.0 { num / (dx * dy) } else { 0.0 };
        let alpha_del = if rest.len() >= 2 { Some(round4(cronbach(&rest))) } else { None };
        let omega_del = if rest.len() >= 3 {
            mcdonalds_omega_1factor(&rows_mat, &rest).map(|(om, _, _, _)| round4(om))
        } else {
            None
        };
        item_rows.push(vec![
            serde_json::json!(cols[j]),
            serde_json::json!(round4(scale_mean)),
            serde_json::json!(round4(scale_var)),
            serde_json::json!(round4(r_it)),
            match alpha_del { Some(a) => serde_json::json!(a), None => serde_json::json!("—") },
            match omega_del { Some(om) => serde_json::json!(om), None => serde_json::json!("—") },
        ]);
    }

    let mut rel_guards = Vec::new();
    let (omega_cell, omega_std_cell, omega_desc, omega_apa) = match omega_pair {
        Some((om, om_std, heywood_hit, mixed_signs)) => {
            if heywood_hit {
                rel_guards.push(crate::stats::AssumptionGuard {
                    severity: "warning".into(),
                    assumption: "McDonald's ω (Heywood Case)".into(),
                    message: "One or more factor loadings reached the ±1.0 communality boundary (Heywood case). Interpret McDonald's ω cautiously or inspect inter-item correlations for multi-factor structure.".into(),
                    action_label: None,
                    action_request: None,
                });
            }
            if mixed_signs {
                rel_guards.push(crate::stats::AssumptionGuard {
                    severity: "warning".into(),
                    assumption: "Scale Direction (Reverse-Coded Items?)".into(),
                    message: "Mixed positive and negative item loadings detected. If some items are reverse-worded, reverse-code them before computing α and ω.".into(),
                    action_label: None,
                    action_request: None,
                });
            }
            (
                serde_json::json!(round4(om)),
                serde_json::json!(round4(om_std)),
                format!(", McDonald's ω = {om:.4}"),
                format!(" and McDonald's ω = {om:.3}"),
            )
        }
        None => (
            serde_json::json!(if k < 3 { "— (needs ≥3)" } else { "— (N/A: constant item)" }),
            serde_json::json!("—"),
            String::new(),
            String::new(),
        ),
    };
    let col_list_r = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");

    Ok(AnalysisResult {
        title: "Reliability Analysis (Cronbach's α & McDonald's ω)".into(),
        decision: format!("Cronbach's α = {alpha_val:.4}{omega_desc} ({k} items, N = {n}) → Internal consistency: {interp}."),
        apa: Some(format!("The {k}-item scale showed Cronbach's α = {alpha_val:.3}{omega_apa} (N = {n}).")),
        reject_h0: Some(alpha_val >= 0.70),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Reliability Statistics".into(),
                headers: vec![
                    "Cronbach's Alpha (α)",
                    "McDonald's Omega (ω)",
                    "Std. Omega (ω_std)",
                    "N of Items",
                    "Valid N",
                    "Interpretation",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                rows: vec![vec![
                    serde_json::json!(round4(alpha_val)),
                    omega_cell,
                    omega_std_cell,
                    serde_json::json!(k),
                    serde_json::json!(n),
                    serde_json::json!(interp),
                ]],
            },
            StatTable {
                caption: "Item-Total Statistics".into(),
                headers: vec![
                    "Item",
                    "Scale Mean if Deleted",
                    "Scale Variance if Deleted",
                    "Corrected Item-Total r",
                    "Cronbach's α if Deleted",
                    "McDonald's ω if Deleted",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                rows: item_rows,
            },
        ],
        charts: vec![],
        r_code: format!(
            "psych::alpha(data[, c({col_list_r})])\npsych::omega(data[, c({col_list_r})], nfactors = 1, plot = FALSE)"
        ),
        spss_syntax: format!("RELIABILITY /VARIABLES={} /STATISTICS=DESCRIPTIVE SCALE /SUMMARY=TOTAL.", cols.join(" ")),
        save_columns: None,
        guards: rel_guards, sample_note: None })
}

fn varimax_rotate(raw_loadings: &DMatrix<f64>) -> DMatrix<f64> {
    let (p, k) = (raw_loadings.nrows(), raw_loadings.ncols());
    if k < 2 {
        return raw_loadings.clone();
    }
    // Kaiser normalization (SPSS and R varimax() default): rotate rows scaled to unit communality.
    let comm: Vec<f64> = (0..p)
        .map(|i| (0..k).map(|j| raw_loadings[(i, j)].powi(2)).sum::<f64>().sqrt().max(1e-12))
        .collect();
    let loadings = &DMatrix::from_fn(p, k, |i, j| raw_loadings[(i, j)] / comm[i]);
    let mut r = DMatrix::<f64>::identity(k, k);
    let mut d_prev = 0.0;
    for _ in 0..500 {
        let lam = loadings * &r;
        let mut u = DMatrix::<f64>::zeros(p, k);
        for j in 0..k {
            let col_sq_mean: f64 = (0..p).map(|i| lam[(i, j)].powi(2)).sum::<f64>() / p as f64;
            for i in 0..p {
                u[(i, j)] = lam[(i, j)].powi(3) - lam[(i, j)] * col_sq_mean;
            }
        }
        let svd = (loadings.transpose() * u).svd(true, true);
        let d_new: f64 = svd.singular_values.iter().sum();
        if let (Some(u_m), Some(vt_m)) = (svd.u, svd.v_t) {
            r = u_m * vt_m;
        }
        if (d_new - d_prev).abs() < 1e-10 {
            break;
        }
        d_prev = d_new;
    }
    raw_loadings * r
}

pub fn factor_pca(
    ds: &Dataset,
    cols: &[String],
    n_factors: Option<usize>,
    use_varimax: bool,
) -> Result<AnalysisResult, String> {
    if cols.len() < 3 {
        return Err("Factor Analysis / PCA requires at least 3 numeric variables.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;
    let p = cols.len();

    let mut data: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let mut row = Vec::with_capacity(p);
        let mut ok = true;
        for &ci in &idxs {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || ds.variables[ci].is_missing_code(&raw) { ok = false; break; }
            match raw.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => row.push(v),
                _ => { ok = false; break; }
            }
        }
        if ok { data.push(row); }
    }
    let n = data.len();
    if n < p + 2 {
        return Err("Not enough complete observations for PCA.".into());
    }

    // Correlation matrix R
    let mut z_cols: Vec<Vec<f64>> = Vec::with_capacity(p);
    for j in 0..p {
        let col_v: Vec<f64> = data.iter().map(|r| r[j]).collect();
        let m = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        if sd <= 1e-12 {
            return Err(format!("Variable '{}' has zero variance.", cols[j]));
        }
        z_cols.push(col_v.iter().map(|x| (x - m) / sd).collect());
    }
    let mut r_mat = DMatrix::zeros(p, p);
    for i in 0..p {
        r_mat[(i, i)] = 1.0;
        for j in (i + 1)..p {
            let corr: f64 = z_cols[i].iter().zip(&z_cols[j]).map(|(a, b)| a * b).sum::<f64>() / (n - 1) as f64;
            r_mat[(i, j)] = corr;
            r_mat[(j, i)] = corr;
        }
    }

    // KMO & Bartlett
    let det_r = r_mat.determinant().max(1e-15);
    let bartlett_chi2 = -((n as f64 - 1.0) - (2.0 * p as f64 + 5.0) / 6.0) * det_r.ln();
    let bartlett_df = p * (p - 1) / 2;
    let bartlett_p = 1.0
        - ChiSquared::new(bartlett_df as f64)
            .map_err(|e| e.to_string())?
            .cdf(bartlett_chi2.max(0.0));

    let kmo = if let Some(inv_r) = r_mat.clone().try_inverse() {
        let mut sum_r2 = 0.0;
        let mut sum_p2 = 0.0;
        for i in 0..p {
            #[allow(clippy::needless_range_loop)]
        for j in 0..p {
                if i != j {
                    sum_r2 += r_mat[(i, j)].powi(2);
                    let denom = (inv_r[(i, i)] * inv_r[(j, j)]).abs().sqrt();
                    let pr = if denom > 1e-12 { -inv_r[(i, j)] / denom } else { 0.0 };
                    sum_p2 += pr * pr;
                }
            }
        }
        if sum_r2 + sum_p2 > 0.0 { sum_r2 / (sum_r2 + sum_p2) } else { 0.0 }
    } else {
        0.0
    };
    let kmo_lbl = if kmo >= 0.8 { "Great (≥0.80)" } else if kmo >= 0.7 { "Good (0.70–0.79)" } else if kmo >= 0.6 { "Acceptable (0.60–0.69)" } else { "Poor (<0.60)" };

    // Symmetric eigendecomposition sorted descending
    let eig = SymmetricEigen::new(r_mat);
    let mut pairs: Vec<(f64, Vec<f64>)> = (0..p)
        .map(|j| (eig.eigenvalues[j].max(0.0), (0..p).map(|i| eig.eigenvectors[(i, j)]).collect()))
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));

    let k_keep = n_factors
        .unwrap_or_else(|| pairs.iter().filter(|(ev, _)| *ev >= 1.0).count().max(1))
        .min(p)
        .max(1);

    let mut var_rows = Vec::new();
    let mut cum = 0.0;
    let mut eig_vals = Vec::new();
    for (idx, (ev, _)) in pairs.iter().enumerate() {
        let pct = ev / p as f64 * 100.0;
        cum += pct;
        eig_vals.push(round4(*ev));
        var_rows.push(vec![
            serde_json::json!(idx + 1),
            serde_json::json!(round4(*ev)),
            serde_json::json!(round2(pct)),
            serde_json::json!(round2(cum)),
        ]);
    }

    let mut load_mat = DMatrix::zeros(p, k_keep);
    for j in 0..k_keep {
        let s = pairs[j].0.sqrt();
        for i in 0..p {
            load_mat[(i, j)] = pairs[j].1[i] * s;
        }
    }
    let final_load = if use_varimax && k_keep >= 2 { varimax_rotate(&load_mat) } else { load_mat };

    let mut load_headers = vec!["Variable".to_string()];
    for j in 0..k_keep {
        load_headers.push(format!("Factor {}", j + 1));
    }
    load_headers.push("Communality (h²)".into());

    let mut load_rows = Vec::new();
    for i in 0..p {
        let mut r = vec![serde_json::json!(cols[i])];
        let mut h2 = 0.0;
        for j in 0..k_keep {
            let v = final_load[(i, j)];
            h2 += v * v;
            r.push(serde_json::json!(round4(v)));
        }
        r.push(serde_json::json!(round4(h2)));
        load_rows.push(r);
    }

    let explained = pairs.iter().take(k_keep).map(|(ev, _)| ev / p as f64 * 100.0).sum::<f64>();

    Ok(AnalysisResult {
        title: format!("Factor Analysis / PCA ({})", if use_varimax { "Varimax" } else { "Unrotated" }),
        decision: format!("KMO = {kmo:.3} ({kmo_lbl}), Bartlett p = {bartlett_p:.4}. {k_keep} factor(s) explain {explained:.1}% of total variance."),
        apa: Some(format!("PCA with {} rotation retained {k_keep} factors explaining {explained:.1}% of variance (KMO = {kmo:.3}, Bartlett χ²({bartlett_df}) = {bartlett_chi2:.2}, {}).", if use_varimax { "Varimax" } else { "no" }, crate::stats::fmt_p_apa(bartlett_p))),
        reject_h0: Some(bartlett_p < 0.05 && kmo >= 0.6),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "KMO and Bartlett's Test".into(),
                headers: vec!["KMO Adequacy", "Rating", "Bartlett χ²", "df", "p-value"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!(round4(kmo)), serde_json::json!(kmo_lbl), serde_json::json!(round2(bartlett_chi2)), serde_json::json!(bartlett_df), serde_json::json!(round4(bartlett_p))]],
            },
            StatTable {
                caption: "Total Variance Explained".into(),
                headers: vec!["Component", "Eigenvalue", "Variance (%)", "Cumulative (%)"].into_iter().map(String::from).collect(),
                rows: var_rows,
            },
            StatTable {
                caption: format!("Component Loadings ({})", if use_varimax { "Varimax Rotated" } else { "Unrotated" }),
                headers: load_headers,
                rows: load_rows,
            },
        ],
        charts: vec![ChartSpec {
            title: "Scree Plot (Eigenvalues)".into(),
            chart_type: "scree".into(),
            payload: serde_json::json!({ "components": (1..=p).collect::<Vec<_>>(), "eigenvalues": eig_vals }),
        }],
        r_code: format!(
            "X <- na.omit(data[, c({})]); R <- cor(X); e <- eigen(R); e$values\nL <- e$vectors[, 1:{k_keep}, drop = FALSE] %*% diag(sqrt(e$values[1:{k_keep}]), {k_keep}); rownames(L) <- colnames(X)\n{}\nchi2 <- -(nrow(X) - 1 - (2 * ncol(X) + 5) / 6) * log(det(R)); pchisq(chi2, ncol(X) * (ncol(X) - 1) / 2, lower.tail = FALSE)  # Bartlett\niR <- solve(R); P <- -iR / sqrt(outer(diag(iR), diag(iR))); diag(P) <- 0; R0 <- R; diag(R0) <- 0\nsum(R0^2) / (sum(R0^2) + sum(P^2))  # KMO",
            cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "),
            if use_varimax && k_keep >= 2 { "varimax(L, eps = 1e-10)" } else { "L" }
        ),
        spss_syntax: format!("FACTOR /VARIABLES {} /EXTRACTION PC /ROTATION {}.", cols.join(" "), if use_varimax { "VARIMAX" } else { "NOROTATE" }),
        save_columns: None,
        guards: vec![], sample_note: None })
}

pub fn kmeans_clustering(
    ds: &Dataset,
    cols: &[String],
    k: usize,
    save_cluster: bool,
) -> Result<AnalysisResult, String> {
    if cols.len() < 2 {
        return Err("K-Means requires at least 2 numeric variables.".into());
    }
    if k < 2 {
        return Err("Number of clusters K must be at least 2.".into());
    }
    let idxs: Vec<usize> = cols
        .iter()
        .map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}")))
        .collect::<Result<Vec<_>, _>>()?;
    let p = cols.len();

    let mut valid_rows: Vec<usize> = Vec::new();
    let mut raw_pts: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let mut pt = Vec::with_capacity(p);
        let mut ok = true;
        for &ci in &idxs {
            let raw = ds.columns[ci].raw_string(r);
            if raw.is_empty() || ds.variables[ci].is_missing_code(&raw) { ok = false; break; }
            match raw.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => pt.push(v),
                _ => { ok = false; break; }
            }
        }
        if ok {
            valid_rows.push(r);
            raw_pts.push(pt);
        }
    }
    let n = raw_pts.len();
    if n <= k {
        return Err(format!("Requires more complete rows ({n}) than clusters ({k})."));
    }

    // Standardize features
    let mut means = vec![0.0; p];
    let mut sds = vec![1.0; p];
    for j in 0..p {
        let col_v: Vec<f64> = raw_pts.iter().map(|pt| pt[j]).collect();
        means[j] = mean(&col_v);
        let sd = sample_var(&col_v).sqrt();
        sds[j] = if sd > 1e-12 { sd } else { 1.0 };
    }
    let z_pts: Vec<Vec<f64>> = raw_pts
        .iter()
        .map(|pt| (0..p).map(|j| (pt[j] - means[j]) / sds[j]).collect())
        .collect();

    let dist2 = |a: &[f64], b: &[f64]| -> f64 {
        a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum()
    };

    // First start: deterministic farthest-first initialization
    let mut centroids: Vec<Vec<f64>> = Vec::with_capacity(k);
    centroids.push(z_pts[0].clone());
    while centroids.len() < k {
        let mut best_i = 0;
        let mut best_d = -1.0;
        for (i, pt) in z_pts.iter().enumerate() {
            let d = centroids.iter().map(|c| dist2(pt, c)).fold(f64::INFINITY, f64::min);
            if d > best_d {
                best_d = d;
                best_i = i;
            }
        }
        centroids.push(z_pts[best_i].clone());
    }

    // Lloyd's algorithm stops at a local optimum, so further starts use k distinct rows drawn by a
    // fixed-seed generator (reproducible); the solution with the smallest within-cluster SS is kept.
    let n_starts = (40_000_000 / (n * k * p).max(1)).clamp(5, 100);
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = |bound: usize| -> usize {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    let mut starts = vec![centroids];
    for _ in 1..n_starts {
        let mut picks: Vec<usize> = Vec::with_capacity(k);
        while picks.len() < k {
            let i = next(n);
            if !picks.contains(&i) {
                picks.push(i);
            }
        }
        starts.push(picks.into_iter().map(|i| z_pts[i].clone()).collect());
    }

    let lloyd = |mut centroids: Vec<Vec<f64>>| -> (f64, Vec<usize>) {
    let mut labels = vec![usize::MAX; n];
    for _ in 0..100 {
        let mut changed = false;
        for (i, pt) in z_pts.iter().enumerate() {
            let mut best_c = 0;
            let mut best_d = f64::INFINITY;
            for (c, cen) in centroids.iter().enumerate() {
                let d = dist2(pt, cen);
                if d < best_d { best_d = d; best_c = c; }
            }
            if labels[i] != best_c {
                labels[i] = best_c;
                changed = true;
            }
        }
        if !changed { break; }
        let mut sums = vec![vec![0.0; p]; k];
        let mut cnts = vec![0usize; k];
        for (i, pt) in z_pts.iter().enumerate() {
            let c = labels[i];
            cnts[c] += 1;
            #[allow(clippy::needless_range_loop)]
        for j in 0..p { sums[c][j] += pt[j]; }
        }
        for c in 0..k {
            if cnts[c] > 0 {
                #[allow(clippy::needless_range_loop)]
        for j in 0..p { centroids[c][j] = sums[c][j] / cnts[c] as f64; }
            }
        }
    }
        let wss = z_pts.iter().zip(&labels).map(|(pt, &c)| dist2(pt, &centroids[c])).sum();
        (wss, labels)
    };
    let (mut best_wss, mut labels) = lloyd(starts.swap_remove(0));
    for start in starts {
        let (wss, l) = lloyd(start);
        if wss < best_wss * (1.0 - 1e-9) {
            (best_wss, labels) = (wss, l);
        }
    }

    // Silhouette score
    let mut sil_sum = 0.0;
    for i in 0..n {
        let ci = labels[i];
        let mut a_sum = 0.0;
        let mut a_cnt = 0;
        let mut b_sums = vec![0.0; k];
        let mut b_cnts = vec![0usize; k];
        for j in 0..n {
            if i == j { continue; }
            let d = dist2(&z_pts[i], &z_pts[j]).sqrt();
            let cj = labels[j];
            if cj == ci { a_sum += d; a_cnt += 1; } else { b_sums[cj] += d; b_cnts[cj] += 1; }
        }
        let a_val = if a_cnt > 0 { a_sum / a_cnt as f64 } else { 0.0 };
        let b_val = (0..k)
            .filter(|&c| c != ci && b_cnts[c] > 0)
            .map(|c| b_sums[c] / b_cnts[c] as f64)
            .fold(f64::INFINITY, f64::min);
        let s = if a_cnt > 0 && b_val.is_finite() && a_val.max(b_val) > 0.0 {
            (b_val - a_val) / a_val.max(b_val)
        } else {
            0.0
        };
        sil_sum += s;
    }
    let silhouette = sil_sum / n as f64;

    let mut headers = vec!["Cluster".into(), "N".into(), "Share (%)".into()];
    headers.extend(cols.iter().cloned());

    let mut center_rows = Vec::new();
    for c in 0..k {
        let idxs_c: Vec<usize> = (0..n).filter(|&i| labels[i] == c).collect();
        let mut row = vec![
            serde_json::json!(format!("Cluster {}", c + 1)),
            serde_json::json!(idxs_c.len()),
            serde_json::json!(round2(idxs_c.len() as f64 / n as f64 * 100.0)),
        ];
        #[allow(clippy::needless_range_loop)]
        for j in 0..p {
            let m = if idxs_c.is_empty() {
                0.0
            } else {
                idxs_c.iter().map(|&i| raw_pts[i][j]).sum::<f64>() / idxs_c.len() as f64
            };
            row.push(serde_json::json!(round2(m)));
        }
        center_rows.push(row);
    }

    let save_columns = if save_cluster {
        let mut out_col = vec![None; ds.n_rows];
        for (idx_i, &orig_r) in valid_rows.iter().enumerate() {
            out_col[orig_r] = Some((labels[idx_i] + 1) as f64);
        }
        Some(vec![(format!("Cluster_K{k}"), out_col)])
    } else {
        None
    };

    // 2D cluster scatter (first 2 features)
    let x_vals: Vec<f64> = raw_pts.iter().map(|pt| pt[0]).collect();
    let y_vals: Vec<f64> = raw_pts.iter().map(|pt| pt[1]).collect();
    let c_vals: Vec<usize> = labels.iter().map(|c| c + 1).collect();

    Ok(AnalysisResult {
        title: format!("K-Means Clustering (K = {k})"),
        decision: format!("Partitioned {n} observations into {k} clusters (Silhouette = {silhouette:.3})."),
        apa: Some(format!("K-means clustering (K = {k}, N = {n}) achieved a mean Silhouette score of {silhouette:.3}.")),
        reject_h0: Some(silhouette >= 0.25),
        decision_tone: None,
        tables: vec![StatTable {
            caption: "Final Cluster Centers (Original Scale)".into(),
            headers,
            rows: center_rows,
        }],
        charts: vec![ChartSpec {
            title: format!("Clusters: {} vs {}", cols[0], cols[1]),
            chart_type: "cluster_scatter".into(),
            payload: serde_json::json!({ "x": x_vals, "y": y_vals, "clusters": c_vals, "x_name": cols[0], "y_name": cols[1] }),
        }],
        r_code: format!("set.seed(1)\nkm <- kmeans(scale(na.omit(data[, c({})])), centers = {k}, nstart = 100, iter.max = 100)\nkm$size; km$tot.withinss", cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")),
        spss_syntax: format!("QUICK CLUSTER {} /CRITERIA=CLUSTER({k}) /SAVE=CLUSTER.", cols.join(" ")),
        save_columns,
        guards: Vec::new(), sample_note: None })
}
