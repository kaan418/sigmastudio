use crate::dataset::Dataset;
use crate::stats::{
    fmt_p_apa, median, quantile, rank_data, round4, AnalysisResult, ChartSpec, StatTable,
};
use statrs::distribution::{
    Binomial, ChiSquared, Continuous, ContinuousCDF, Discrete, DiscreteCDF, FisherSnedecor, Normal,
    Poisson, StudentsT,
};
use std::collections::{BTreeMap, BTreeSet};

fn tie_correction_sum(sorted_vals: &[f64]) -> f64 {
    let mut s = sorted_vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let mut sum = 0.0;
    let mut i = 0;
    while i < s.len() {
        let mut j = i;
        while j + 1 < s.len() && (s[j + 1] - s[i]).abs() <= 1e-15 {
            j += 1;
        }
        let t = (j - i + 1) as f64;
        if t > 1.0 {
            sum += t * t * t - t;
        }
        i = j + 1;
    }
    sum
}

/// `a - b` without binary round-off (5.3 - 5.1 = 0.2), so equal differences are ranked as ties.
fn decimal_diff(a: f64, b: f64) -> f64 {
    let scale = a.abs().max(b.abs());
    if scale <= 0.0 || !scale.is_finite() {
        return a - b;
    }
    let digits = 13 - scale.log10().floor() as i32;
    if !(0..=22).contains(&digits) {
        return a - b;
    }
    let f = 10f64.powi(digits);
    ((a - b) * f).round() / f
}

/// Exact two-sided permutation p-value for Mann-Whitney U (rank-sum) using DP over doubled ranks.
/// Handles both untied and tied samples exactly for total N = n1 + n2 <= 25 in < 0.2 ms.
fn mann_whitney_exact_p(ranks: &[f64], n1: usize, r1_obs: f64) -> Option<f64> {
    let n = ranks.len();
    if n == 0 || n > 25 || n1 == 0 || n1 >= n {
        return None;
    }
    let doubled: Vec<usize> = ranks.iter().map(|&r| (r * 2.0).round() as usize).collect();
    let total_sum: usize = doubled.iter().sum();
    let mut dp = vec![vec![0u128; total_sum + 1]; n1 + 1];
    dp[0][0] = 1;
    let mut cur_max = 0usize;
    for (idx, &w) in doubled.iter().enumerate() {
        let max_c = (idx + 1).min(n1);
        for c in (1..=max_c).rev() {
            for s in (0..=cur_max).rev() {
                let cnt = dp[c - 1][s];
                if cnt > 0 {
                    dp[c][s + w] += cnt;
                }
            }
        }
        cur_max += w;
    }

    let total_ways: u128 = dp[n1].iter().sum();
    if total_ways == 0 {
        return None;
    }
    let mu_2r1 = (n1 as f64) * (total_sum as f64) / (n as f64);
    let obs_dev = ((r1_obs * 2.0) - mu_2r1).abs();
    let mut extreme: u128 = 0;
    for (s, &cnt) in dp[n1].iter().enumerate() {
        if cnt > 0 && ((s as f64) - mu_2r1).abs() + 1e-9 >= obs_dev {
            extreme += cnt;
        }
    }
    Some(((extreme as f64) / (total_ways as f64)).clamp(0.0, 1.0))
}

/// Exact two-sided permutation p-value for Wilcoxon Signed-Rank test using DP over doubled ranks.
/// Handles both untied and tied |d| ranks exactly for non-zero count n <= 25 in < 0.1 ms.
fn wilcoxon_exact_p(ranks: &[f64], w_obs: f64) -> Option<f64> {
    let n = ranks.len();
    if n == 0 || n > 25 {
        return None;
    }
    let doubled: Vec<usize> = ranks.iter().map(|&r| (r * 2.0).round() as usize).collect();
    let max_sum: usize = doubled.iter().sum();
    let mut dp = vec![0u128; max_sum + 1];
    dp[0] = 1;
    let mut cur_max = 0usize;
    for &w in &doubled {
        for s in (0..=cur_max).rev() {
            let cnt = dp[s];
            if cnt > 0 {
                dp[s + w] += cnt;
            }
        }
        cur_max += w;
    }
    let total_ways = 1u128 << n;
    let obs_2w = (w_obs * 2.0).round() as usize;
    let low_tail: u128 = dp.iter().take(obs_2w + 1).sum();
    Some(((2.0 * (low_tail as f64)) / (total_ways as f64)).clamp(0.0, 1.0))
}

pub fn mann_whitney_test(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    g1: &str,
    g2: &str,
    alpha: f64,
) -> Result<AnalysisResult, String> {
    let vi = ds.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
    let gi = ds.col_index(grp_col).ok_or_else(|| format!("Column not found: {grp_col}"))?;
    let gm = &ds.variables[gi];
    let mut s1 = Vec::new();
    let mut s2 = Vec::new();
    for r in 0..ds.n_rows {
        let gr = ds.columns[gi].raw_string(r);
        if gr.is_empty() || gm.is_missing_code(&gr) {
            continue;
        }
        let gl = gm.format_label(&gr).unwrap_or(&gr);
        if let Some(v) = ds.valid_numeric_at(vi, r) {
            if gr == g1 || gl == g1 { s1.push(v); } else if gr == g2 || gl == g2 { s2.push(v); }
        }
    }
    if s1.len() < 2 || s2.len() < 2 {
        return Err("Both groups require at least 2 valid numeric observations.".into());
    }
    let n1 = s1.len() as f64;
    let n2 = s2.len() as f64;
    let mut combined = s1.clone();
    combined.extend(&s2);
    let ranks = rank_data(&combined);
    let r1: f64 = ranks[..s1.len()].iter().sum();
    let u1 = r1 - n1 * (n1 + 1.0) / 2.0;
    let mu_u = n1 * n2 / 2.0;
    let n = n1 + n2;
    let tie = tie_correction_sum(&combined);
    let sigma_u = ((n1 * n2 / 12.0) * ((n + 1.0) - tie / (n * (n - 1.0)))).max(1e-12).sqrt();
    let z = ((u1 - mu_u).abs() - 0.5).max(0.0) / sigma_u;
    let p_asymp = (2.0 * (1.0 - Normal::standard().cdf(z))).clamp(0.0, 1.0);
    let exact_p = mann_whitney_exact_p(&ranks, s1.len(), r1);
    let (p_val, method_lbl) = match exact_p {
        Some(pe) => (pe, "Exact Permutation (N ≤ 25)"),
        None => (p_asymp, "Asymptotic Normal"),
    };
    let reject = p_val < alpha;
    let name1 = gm.format_label(g1).unwrap_or(g1).to_string();
    let name2 = gm.format_label(g2).unwrap_or(g2).to_string();

    let mut ss1 = s1.clone(); ss1.sort_by(|a, b| a.total_cmp(b));
    let mut ss2 = s2.clone(); ss2.sort_by(|a, b| a.total_cmp(b));

    Ok(AnalysisResult {
        title: format!("Mann-Whitney U Test — {val_col} by {grp_col}"),
        decision: format!("U = {u1:.2}, p = {p_val:.4} ({method_lbl}) → {}.", if reject { "Reject H₀; groups differ significantly" } else { "Fail to reject H₀" }),
        apa: Some(format!("Mann-Whitney U = {u1:.1}, {} ({method_lbl}).", fmt_p_apa(p_val))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Group Medians".into(),
                headers: vec!["Group", "N", "Median", "IQR"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!(name1), serde_json::json!(s1.len()), serde_json::json!(round4(quantile(&ss1, 0.5))), serde_json::json!(round4(quantile(&ss1, 0.75) - quantile(&ss1, 0.25)))],
                    vec![serde_json::json!(name2), serde_json::json!(s2.len()), serde_json::json!(round4(quantile(&ss2, 0.5))), serde_json::json!(round4(quantile(&ss2, 0.75) - quantile(&ss2, 0.25)))],
                ],
            },
            StatTable {
                caption: "Test Statistics".into(),
                headers: vec!["Test", "U Statistic", "z", "p-value", "Method", "Asymptotic p"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!("Mann-Whitney U"), serde_json::json!(round4(u1)), serde_json::json!(round4(z)), serde_json::json!(round4(p_val)), serde_json::json!(method_lbl), serde_json::json!(round4(p_asymp))]],
            },
        ],
        charts: vec![],
        r_code: format!("{}\nwilcox.test(y ~ g, data = d, exact = {})", crate::stats::r_two_groups(val_col, grp_col, g1, g2), if exact_p.is_some() { "TRUE" } else { "FALSE" }),
        spss_syntax: format!("NPAR TESTS /M-W= {val_col} BY {grp_col}('{g1}' '{g2}')."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn wilcoxon_test(ds: &Dataset, col1: &str, col2: &str, alpha: f64) -> Result<AnalysisResult, String> {
    let i1 = ds.col_index(col1).ok_or_else(|| format!("Column not found: {col1}"))?;
    let i2 = ds.col_index(col2).ok_or_else(|| format!("Column not found: {col2}"))?;
    let mut s1 = Vec::new();
    let mut s2 = Vec::new();
    for r in 0..ds.n_rows {
        if let (Some(v1), Some(v2)) = (ds.valid_numeric_at(i1, r), ds.valid_numeric_at(i2, r)) {
            s1.push(v1);
            s2.push(v2);
        }
    }
    let nz_diffs: Vec<f64> = s1.iter().zip(s2.iter()).map(|(a, b)| decimal_diff(*a, *b)).filter(|d| *d != 0.0).collect();
    if nz_diffs.len() < 2 {
        return Err("Wilcoxon test requires at least 2 non-zero paired differences.".into());
    }
    let abs_d: Vec<f64> = nz_diffs.iter().map(|d| d.abs()).collect();
    let ranks = rank_data(&abs_d);
    let mut r_plus = 0.0;
    let mut r_minus = 0.0;
    for (d, rk) in nz_diffs.iter().zip(ranks.iter()) {
        if *d > 0.0 { r_plus += rk; } else { r_minus += rk; }
    }
    let w = r_plus.min(r_minus);
    let nf = nz_diffs.len() as f64;
    let mu = nf * (nf + 1.0) / 4.0;
    let tie = tie_correction_sum(&abs_d);
    let sd = ((nf * (nf + 1.0) * (2.0 * nf + 1.0) - 0.5 * tie) / 24.0).max(1e-12).sqrt();
    let z = (w - mu).abs() / sd;
    let p_asymp = (2.0 * (1.0 - Normal::standard().cdf(z))).clamp(0.0, 1.0);
    let exact_p = wilcoxon_exact_p(&ranks, w);
    let (p_val, method_lbl) = match exact_p {
        Some(pe) => (pe, "Exact Permutation (n ≤ 25)"),
        None => (p_asymp, "Asymptotic Normal"),
    };
    let reject = p_val < alpha;

    Ok(AnalysisResult {
        title: format!("Wilcoxon Signed-Rank Test — {col1} vs {col2}"),
        decision: format!("W = {w:.2}, p = {p_val:.4} ({method_lbl}) → {}.", if reject { "Reject H₀; significant paired difference" } else { "Fail to reject H₀" }),
        apa: Some(format!("Wilcoxon signed-rank test: W = {w:.1}, {} ({method_lbl}).", fmt_p_apa(p_val))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "Paired Medians".into(),
                headers: vec!["Measurement", "N", "Median"].into_iter().map(String::from).collect(),
                rows: vec![
                    vec![serde_json::json!(col1), serde_json::json!(s1.len()), serde_json::json!(round4(median(&s1)))],
                    vec![serde_json::json!(col2), serde_json::json!(s2.len()), serde_json::json!(round4(median(&s2)))],
                ],
            },
            StatTable {
                caption: "Test Statistics".into(),
                headers: vec!["Test", "W Statistic", "z", "p-value", "Method", "Asymptotic p"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!("Wilcoxon Signed-Rank"), serde_json::json!(round4(w)), serde_json::json!(round4(z)), serde_json::json!(round4(p_val)), serde_json::json!(method_lbl), serde_json::json!(round4(p_asymp))]],
            },
        ],
        charts: vec![],
        r_code: format!("diff <- signif(na.omit(data[[\"{col1}\"]] - data[[\"{col2}\"]]), 8); diff <- diff[diff != 0]\nwilcox.test(diff, exact = {}, correct = FALSE)\nr <- rank(abs(diff)); min(sum(r[diff > 0]), sum(r[diff < 0]))  # W as reported by the app", if exact_p.is_some() { "TRUE" } else { "FALSE" }),
        spss_syntax: format!("NPAR TESTS /WILCOXON={col1} WITH {col2} (PAIRED)."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn kruskal_wallis_test(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    alpha: f64,
    show_dunn: bool,
) -> Result<AnalysisResult, String> {
    kruskal_wallis_with_opts(ds, val_col, grp_col, alpha, show_dunn, "bonferroni")
}

pub fn kruskal_wallis_with_opts(
    ds: &Dataset,
    val_col: &str,
    grp_col: &str,
    alpha: f64,
    show_dunn: bool,
    dunn_adjust: &str,
) -> Result<AnalysisResult, String> {
    let vi = ds.col_index(val_col).ok_or_else(|| format!("Column not found: {val_col}"))?;
    let gi = ds.col_index(grp_col).ok_or_else(|| format!("Column not found: {grp_col}"))?;
    let mut map: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let gm = &ds.variables[gi];
    for r in 0..ds.n_rows {
        let gr = ds.columns[gi].raw_string(r);
        if gr.is_empty() || gm.is_missing_code(&gr) {
            continue;
        }
        if let Some(v) = ds.valid_numeric_at(vi, r) {
            let gl = gm.format_label(&gr).unwrap_or(&gr).to_string();
            map.entry(gl).or_default().push(v);
        }
    }
    let mut groups: Vec<(String, Vec<f64>)> = map.into_iter().collect();
    groups.sort_by(|a, b| crate::dataset::compare_levels(&a.0, &b.0));
    if groups.len() < 2 {
        return Err("Kruskal-Wallis requires at least 2 groups.".into());
    }
    let k = groups.len();
    let combined: Vec<f64> = groups.iter().flat_map(|(_, v)| v.iter().copied()).collect();
    let n = combined.len() as f64;
    let ranks = rank_data(&combined);
    let mut offset = 0;
    let mut sum_term = 0.0;
    let mut mean_ranks = Vec::new();
    for (_, g) in &groups {
        let rk_sum: f64 = ranks[offset..offset + g.len()].iter().sum();
        mean_ranks.push(rk_sum / g.len() as f64);
        sum_term += rk_sum * rk_sum / g.len() as f64;
        offset += g.len();
    }
    let tie = tie_correction_sum(&combined);
    let h_raw = (12.0 / (n * (n + 1.0))) * sum_term - 3.0 * (n + 1.0);
    let denom = 1.0 - tie / (n.powi(3) - n);
    let h_stat = if denom > 0.0 { h_raw / denom } else { h_raw };
    let p_val = 1.0 - ChiSquared::new((k - 1) as f64).map_err(|e| e.to_string())?.cdf(h_stat);
    let reject = p_val < alpha;

    let mut tables = vec![
        StatTable {
            caption: "Group Medians & Mean Ranks".into(),
            headers: vec!["Group", "N", "Median", "Mean Rank"].into_iter().map(String::from).collect(),
            rows: groups.iter().zip(mean_ranks.iter()).map(|((name, g), mr)| {
                vec![serde_json::json!(name), serde_json::json!(g.len()), serde_json::json!(round4(median(g))), serde_json::json!(round4(*mr))]
            }).collect(),
        },
        StatTable {
            caption: "Kruskal-Wallis Test".into(),
            headers: vec!["Test", "H Statistic", "df", "p-value"].into_iter().map(String::from).collect(),
            rows: vec![vec![serde_json::json!("Kruskal-Wallis H"), serde_json::json!(round4(h_stat)), serde_json::json!(k - 1), serde_json::json!(round4(p_val))]],
        },
    ];

    let too_many = show_dunn && k > crate::stats::MAX_POST_HOC_GROUPS;
    if show_dunn && k >= 3 && !too_many {
        let base_var = ((n * (n + 1.0) / 12.0) - tie / (12.0 * (n - 1.0))).max(1e-12);
        let mut pair_meta: Vec<(&str, &str, f64, f64)> = Vec::new();
        let mut raw_ps = Vec::new();
        for i in 0..k {
            for j in (i + 1)..k {
                let se = (base_var * (1.0 / groups[i].1.len() as f64 + 1.0 / groups[j].1.len() as f64)).sqrt();
                let z = (mean_ranks[i] - mean_ranks[j]).abs() / se;
                let p_raw = (2.0 * (1.0 - Normal::standard().cdf(z))).clamp(0.0, 1.0);
                pair_meta.push((groups[i].0.as_str(), groups[j].0.as_str(), mean_ranks[i] - mean_ranks[j], z));
                raw_ps.push(p_raw);
            }
        }
        let adj_method = match dunn_adjust {
            "holm" => "holm",
            "fdr" | "bh" => "fdr",
            _ => "bonferroni",
        };
        let adj_label = match adj_method {
            "holm" => "Holm-Adjusted",
            "fdr" => "Benjamini–Hochberg FDR",
            _ => "Bonferroni-Adjusted",
        };
        let adj_ps = crate::stats::adjust_p_values(&raw_ps, adj_method);
        let d_rows = pair_meta
            .into_iter()
            .zip(adj_ps)
            .map(|((g1, g2, mdiff, z), p_adj)| {
                vec![
                    serde_json::json!(g1),
                    serde_json::json!(g2),
                    serde_json::json!(round4(mdiff)),
                    serde_json::json!(round4(z)),
                    serde_json::json!(round4(p_adj)),
                    serde_json::json!(if p_adj < alpha { "Yes" } else { "No" }),
                ]
            })
            .collect();
        tables.push(StatTable {
            caption: format!("Dunn Post-Hoc ({adj_label})"),
            headers: vec!["Group 1", "Group 2", "Mean Rank Diff", "z", "p-adj", "Significant?"].into_iter().map(String::from).collect(),
            rows: d_rows,
        });
    }

    Ok(AnalysisResult {
        title: format!("Kruskal-Wallis H Test — {val_col} by {grp_col}"),
        decision: format!("H({}) = {h_stat:.4}, p = {p_val:.4} → {}.", k - 1, if reject { "Reject H₀; groups differ significantly" } else { "Fail to reject H₀" }),
        apa: Some(format!("Kruskal-Wallis H({}) = {h_stat:.2}, {}.", k - 1, fmt_p_apa(p_val))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables,
        charts: vec![],
        r_code: format!("kruskal.test(`{val_col}` ~ as.factor(`{grp_col}`), data = data)"),
        spss_syntax: format!("NPAR TESTS /K-W={val_col} BY {grp_col}(1 {k})."),
        save_columns: None,
        guards: crate::stats::guards::check_scores_as_groups(ds, gi, &groups)
            .into_iter()
            .chain(too_many.then(|| crate::stats::post_hoc_left_out(grp_col, k)))
            .collect(),
        sample_note: None })
}

pub fn friedman_test(ds: &Dataset, cols: &[String], alpha: f64) -> Result<AnalysisResult, String> {
    if cols.len() < 3 {
        return Err("Friedman test requires at least 3 dependent numeric columns.".into());
    }
    let idxs: Vec<usize> = cols.iter().map(|c| ds.col_index(c).ok_or_else(|| format!("Column not found: {c}"))).collect::<Result<Vec<_>, _>>()?;
    let mut rows_mat: Vec<Vec<f64>> = Vec::new();
    for r in 0..ds.n_rows {
        let vals: Option<Vec<f64>> = idxs.iter().map(|&i| ds.valid_numeric_at(i, r)).collect();
        if let Some(v) = vals {
            rows_mat.push(v);
        }
    }
    let n = rows_mat.len();
    let k = cols.len();
    if n < 3 {
        return Err("Friedman test requires at least 3 complete rows.".into());
    }
    let mut rank_sums = vec![0.0; k];
    let mut tie_sum = 0.0;
    for row in &rows_mat {
        let rks = rank_data(row);
        for (j, rk) in rks.into_iter().enumerate() {
            rank_sums[j] += rk;
        }
        tie_sum += tie_correction_sum(row);
    }
    let nf = n as f64;
    let kf = k as f64;
    let q_num = (12.0 / (nf * kf * (kf + 1.0))) * rank_sums.iter().map(|r| r * r).sum::<f64>() - 3.0 * nf * (kf + 1.0);
    let c_tie = 1.0 - tie_sum / (nf * kf * (kf * kf - 1.0));
    let chi2 = if c_tie > 0.0 { q_num / c_tie } else { q_num };
    let p_val = 1.0 - ChiSquared::new(kf - 1.0).map_err(|e| e.to_string())?.cdf(chi2);
    let kendall_w = chi2 / (nf * (kf - 1.0));
    let reject = p_val < alpha;

    let mut group_rows = Vec::new();
    for j in 0..k {
        let col_vals: Vec<f64> = rows_mat.iter().map(|r| r[j]).collect();
        group_rows.push(vec![serde_json::json!(cols[j]), serde_json::json!(n), serde_json::json!(round4(median(&col_vals))), serde_json::json!(round4(rank_sums[j] / nf))]);
    }

    Ok(AnalysisResult {
        title: "Friedman Test (Repeated Measures)".into(),
        decision: format!("χ²({}) = {chi2:.4}, p = {p_val:.4}, Kendall's W = {kendall_w:.3} → {}.", k - 1, if reject { "Reject H₀" } else { "Fail to reject H₀" }),
        apa: Some(format!("Friedman χ²({}) = {chi2:.2}, {}, W = {kendall_w:.3}.", k - 1, fmt_p_apa(p_val))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable { caption: "Ranks Summary".into(), headers: vec!["Measurement", "N", "Median", "Mean Rank"].into_iter().map(String::from).collect(), rows: group_rows },
            StatTable { caption: "Friedman Test Statistics".into(), headers: vec!["N", "χ²", "df", "Kendall's W", "p-value"].into_iter().map(String::from).collect(), rows: vec![vec![serde_json::json!(n), serde_json::json!(round4(chi2)), serde_json::json!(k - 1), serde_json::json!(round4(kendall_w)), serde_json::json!(round4(p_val))]] },
        ],
        charts: vec![],
        r_code: format!("friedman.test(as.matrix(na.omit(data[, c({})])))", cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")),
        spss_syntax: format!("NPAR TESTS /FRIEDMAN={}.", cols.join(" ")),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

pub fn mcnemar_test(ds: &Dataset, col1: &str, col2: &str, alpha: f64) -> Result<AnalysisResult, String> {
    let v1 = ds.labeled_values(col1)?;
    let v2 = ds.labeled_values(col2)?;
    let mut r_cats = BTreeSet::new();
    let mut c_cats = BTreeSet::new();
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (a, b) in v1.into_iter().zip(v2) {
        if let (Some(x), Some(y)) = (a, b) {
            r_cats.insert(x.clone());
            c_cats.insert(y.clone());
            *counts.entry((x, y)).or_insert(0) += 1;
        }
    }
    let rl = crate::dataset::sorted_levels(r_cats);
    let cl = crate::dataset::sorted_levels(c_cats);
    if rl.len() != 2 || cl.len() != 2 {
        return Err("McNemar test requires exactly 2 categories in both variables.".into());
    }
    let a = *counts.get(&(rl[0].clone(), cl[0].clone())).unwrap_or(&0);
    let b = *counts.get(&(rl[0].clone(), cl[1].clone())).unwrap_or(&0);
    let c = *counts.get(&(rl[1].clone(), cl[0].clone())).unwrap_or(&0);
    let d = *counts.get(&(rl[1].clone(), cl[1].clone())).unwrap_or(&0);
    let disc = b + c;
    let exact_p = if disc > 0 {
        let bin = Binomial::new(0.5, disc as u64).map_err(|e| e.to_string())?;
        let m = b.min(c) as u64;
        (2.0 * bin.cdf(m)).min(1.0)
    } else {
        1.0
    };
    let chi2_cc = if disc > 0 { (((b as f64 - c as f64).abs() - 1.0).max(0.0)).powi(2) / disc as f64 } else { 0.0 };
    let chi2_p = 1.0 - ChiSquared::new(1.0).map_err(|e| e.to_string())?.cdf(chi2_cc);
    let reject = exact_p < alpha;

    Ok(AnalysisResult {
        title: format!("McNemar Test — {col1} vs {col2}"),
        decision: format!("Discordant pairs: {b} vs {c}. Exact p = {exact_p:.4} → {}.", if reject { "Reject H₀; significant change" } else { "Fail to reject H₀" }),
        apa: Some(format!("McNemar's test exact {} (χ² = {chi2_cc:.2}).", fmt_p_apa(exact_p))),
        reject_h0: Some(reject),
        decision_tone: None,
        tables: vec![
            StatTable {
                caption: "2×2 Paired Crosstabulation".into(),
                headers: vec![col1.into(), cl[0].clone(), cl[1].clone()],
                rows: vec![
                    vec![serde_json::json!(rl[0]), serde_json::json!(a), serde_json::json!(b)],
                    vec![serde_json::json!(rl[1]), serde_json::json!(c), serde_json::json!(d)],
                ],
            },
            StatTable {
                caption: "McNemar Test Statistics".into(),
                headers: vec!["N Pairs", "Discordant (b, c)", "McNemar χ² (Yates)", "χ² p-value", "Exact p-value"].into_iter().map(String::from).collect(),
                rows: vec![vec![serde_json::json!(a + b + c + d), serde_json::json!(format!("{b}, {c}")), serde_json::json!(round4(chi2_cc)), serde_json::json!(round4(chi2_p)), serde_json::json!(round4(exact_p))]],
            },
        ],
        charts: vec![],
        r_code: format!("t <- table(data[[\"{col1}\"]], data[[\"{col2}\"]])\nmcnemar.test(t)\nif (t[1, 2] + t[2, 1] > 0) binom.test(t[1, 2], t[1, 2] + t[2, 1])  # exact p"),
        spss_syntax: format!("NPAR TESTS /MCNEMAR={col1} WITH {col2} (PAIRED)."),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}

/// Smallest k with P(X ≤ k) ≥ p. statrs' own search panics when that k is 0; the tiny
/// tolerance keeps exact ties (the median of B(15, 0.5)) on the lower k, as R does.
fn discrete_quantile(p: f64, cdf: impl Fn(u64) -> f64) -> u64 {
    let target = p * (1.0 - 1e-12);
    let (mut lo, mut hi) = (0u64, 1u64);
    while hi < u64::MAX && cdf(hi) < target {
        hi = hi.saturating_mul(2);
    }
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if cdf(mid) < target { lo = mid + 1 } else { hi = mid }
    }
    lo
}

pub fn probability_calc(
    dist_name: &str,
    mode: &str,
    value: f64,
    p: &serde_json::Value,
) -> Result<AnalysisResult, String> {
    if !value.is_finite() {
        return Err("Input value must be a finite number.".into());
    }
    if mode != "cdf" && !(0.0 < value && value < 1.0) {
        return Err("Probability must be strictly between 0 and 1 (e.g., 0.05 or 0.95).".into());
    }
    // A box left empty arrives as null: ask for it instead of quietly using a default.
    let f = |k: &str, label: &str, def: f64| -> Result<f64, String> {
        match p.get(k) {
            None => Ok(def),
            Some(v) => v
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("Enter a number for {label}.")),
        }
    };
    let mut rows = Vec::new();
    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    let mut is_discrete = false;
    let x_mark: f64;

    match dist_name {
        "normal" => {
            let mu = f("mu", "Mean (μ)", 0.0)?;
            let sigma = f("sigma", "SD (σ)", 1.0)?;
            if sigma <= 0.0 { return Err("σ must be > 0.".into()); }
            let d = Normal::new(mu, sigma).map_err(|e| e.to_string())?;
            if mode == "cdf" {
                x_mark = value;
                rows.push(vec![serde_json::json!(format!("P(X ≤ {value}) — CDF")), serde_json::json!(round4(d.cdf(value)))]);
                rows.push(vec![serde_json::json!(format!("P(X > {value}) — Right Tail")), serde_json::json!(round4(1.0 - d.cdf(value)))]);
                rows.push(vec![serde_json::json!("f(x) — PDF"), serde_json::json!(round4(d.pdf(value)))]);
            } else {
                if !(0.0 < value && value < 1.0) { return Err("Probability must be between 0 and 1.".into()); }
                let ql = d.inverse_cdf(value);
                let qr = d.inverse_cdf(1.0 - value);
                x_mark = ql;
                rows.push(vec![serde_json::json!(format!("Left Tail Critical P(X ≤ x) = {value}")), serde_json::json!(round4(ql))]);
                rows.push(vec![serde_json::json!(format!("Right Tail Critical P(X > x) = {value}")), serde_json::json!(round4(qr))]);
            }
            for i in 0..100 {
                let x = (mu - 4.0 * sigma) + (8.0 * sigma) * (i as f64 / 99.0);
                xs.push(round4(x));
                ys.push(round4(d.pdf(x)));
            }
        }
        "t" => {
            let df = f("df", "df", 10.0)?;
            let d = StudentsT::new(0.0, 1.0, df).map_err(|e| e.to_string())?;
            if mode == "cdf" {
                x_mark = value;
                rows.push(vec![serde_json::json!(format!("P(T ≤ {value}) — CDF")), serde_json::json!(round4(d.cdf(value)))]);
                rows.push(vec![serde_json::json!(format!("P(T > {value}) — Right Tail")), serde_json::json!(round4(1.0 - d.cdf(value)))]);
            } else {
                let ql = d.inverse_cdf(value);
                let qr = d.inverse_cdf(1.0 - value);
                x_mark = ql;
                rows.push(vec![serde_json::json!(format!("Left Critical (p = {value})")), serde_json::json!(round4(ql))]);
                rows.push(vec![serde_json::json!(format!("Right Critical (p = {value})")), serde_json::json!(round4(qr))]);
            }
            for i in 0..100 {
                let x = -4.5 + 9.0 * (i as f64 / 99.0);
                xs.push(round4(x));
                ys.push(round4(d.pdf(x)));
            }
        }
        "chi2" => {
            let df = f("df", "df", 5.0)?;
            let d = ChiSquared::new(df).map_err(|e| e.to_string())?;
            if mode == "cdf" {
                x_mark = value;
                rows.push(vec![serde_json::json!(format!("P(χ² ≤ {value}) — CDF")), serde_json::json!(round4(d.cdf(value)))]);
                rows.push(vec![serde_json::json!(format!("P(χ² > {value}) — Right Tail")), serde_json::json!(round4(1.0 - d.cdf(value)))]);
            } else {
                let ql = crate::stats::chi2_quantile(value, df);
                let qr = crate::stats::chi2_quantile(1.0 - value, df);
                x_mark = ql;
                rows.push(vec![serde_json::json!(format!("Left Critical (p = {value})")), serde_json::json!(round4(ql))]);
                rows.push(vec![serde_json::json!(format!("Right Critical (p = {value})")), serde_json::json!(round4(qr))]);
            }
            let hi = crate::stats::chi2_quantile(0.995, df).max(5.0);
            for i in 1..=100 {
                let x = hi * (i as f64 / 100.0);
                xs.push(round4(x));
                ys.push(round4(d.pdf(x)));
            }
        }
        "f" => {
            let df1 = f("df1", "df₁", 3.0)?;
            let df2 = f("df2", "df₂", 20.0)?;
            let d = FisherSnedecor::new(df1, df2).map_err(|e| e.to_string())?;
            if mode == "cdf" {
                x_mark = value;
                rows.push(vec![serde_json::json!(format!("P(F ≤ {value}) — CDF")), serde_json::json!(round4(d.cdf(value)))]);
                rows.push(vec![serde_json::json!(format!("P(F > {value}) — Right Tail")), serde_json::json!(round4(1.0 - d.cdf(value)))]);
            } else {
                let ql = d.inverse_cdf(value);
                let qr = d.inverse_cdf(1.0 - value);
                x_mark = ql;
                rows.push(vec![serde_json::json!(format!("Left Critical (p = {value})")), serde_json::json!(round4(ql))]);
                rows.push(vec![serde_json::json!(format!("Right Critical (p = {value})")), serde_json::json!(round4(qr))]);
            }
            let hi = d.inverse_cdf(0.99).min(15.0);
            for i in 1..=100 {
                let x = hi * (i as f64 / 100.0);
                xs.push(round4(x));
                ys.push(round4(d.pdf(x)));
            }
        }
        "binom" => {
            is_discrete = true;
            let trials = f("n", "Trials (n)", 10.0)?;
            if trials < 1.0 || trials.fract() != 0.0 || trials > 1e6 {
                return Err("Trials (n) must be a whole number between 1 and 1,000,000.".into());
            }
            let n = trials as u64;
            let pr = f("p", "Prob (p)", 0.5)?;
            let d = Binomial::new(pr, n).map_err(|e| e.to_string())?;
            if mode == "cdf" {
                // Counts below 0 or between two whole numbers have no probability of their own.
                let k = value.floor();
                x_mark = k;
                let at_most = if k < 0.0 { 0.0 } else { d.cdf(k as u64) };
                let exactly = if k < 0.0 || k != value { 0.0 } else { d.pmf(k as u64) };
                rows.push(vec![serde_json::json!(format!("P(X ≤ {value}) — CDF")), serde_json::json!(round4(at_most))]);
                rows.push(vec![serde_json::json!(format!("P(X > {value}) — Right Tail")), serde_json::json!(round4(1.0 - at_most))]);
                rows.push(vec![serde_json::json!(format!("P(X = {value}) — PMF")), serde_json::json!(round4(exactly))]);
            } else {
                let q = discrete_quantile(value, |k| d.cdf(k));
                x_mark = q as f64;
                rows.push(vec![serde_json::json!(format!("Critical k (P(X ≤ k) ≥ {value})")), serde_json::json!(q)]);
            }
            for k in 0..=n {
                xs.push(k as f64);
                ys.push(round4(d.pmf(k)));
            }
        }
        "poisson" => {
            is_discrete = true;
            let lam = f("lam", "Rate (λ)", 4.0)?;
            let d = Poisson::new(lam).map_err(|e| e.to_string())?;
            if mode == "cdf" {
                // Counts below 0 or between two whole numbers have no probability of their own.
                let k = value.floor();
                x_mark = k;
                let at_most = if k < 0.0 { 0.0 } else { d.cdf(k as u64) };
                let exactly = if k < 0.0 || k != value { 0.0 } else { d.pmf(k as u64) };
                rows.push(vec![serde_json::json!(format!("P(X ≤ {value}) — CDF")), serde_json::json!(round4(at_most))]);
                rows.push(vec![serde_json::json!(format!("P(X > {value}) — Right Tail")), serde_json::json!(round4(1.0 - at_most))]);
                rows.push(vec![serde_json::json!(format!("P(X = {value}) — PMF")), serde_json::json!(round4(exactly))]);
            } else {
                let q = discrete_quantile(value, |k| d.cdf(k));
                x_mark = q as f64;
                rows.push(vec![serde_json::json!(format!("Critical k (P(X ≤ k) ≥ {value})")), serde_json::json!(q)]);
            }
            let hi = (lam + 4.0 * lam.sqrt()).max(15.0) as u64;
            for k in 0..=hi {
                xs.push(k as f64);
                ys.push(round4(d.pmf(k)));
            }
        }
        other => return Err(format!("Unsupported distribution: {other}")),
    }

    let used = |k: &str, def: f64| p.get(k).and_then(|v| v.as_f64()).unwrap_or(def);
    let (shape, r_name, r_args) = match dist_name {
        "normal" => (format!("Normal (μ = {}, σ = {})", used("mu", 0.0), used("sigma", 1.0)), "norm", format!("mean = {}, sd = {}", used("mu", 0.0), used("sigma", 1.0))),
        "t" => (format!("Student's t (df = {})", used("df", 10.0)), "t", format!("df = {}", used("df", 10.0))),
        "chi2" => (format!("Chi-Square (df = {})", used("df", 5.0)), "chisq", format!("df = {}", used("df", 5.0))),
        "f" => (format!("F (df₁ = {}, df₂ = {})", used("df1", 3.0), used("df2", 20.0)), "f", format!("df1 = {}, df2 = {}", used("df1", 3.0), used("df2", 20.0))),
        "binom" => (format!("Binomial (n = {}, p = {})", used("n", 10.0), used("p", 0.5)), "binom", format!("size = {}, prob = {}", used("n", 10.0), used("p", 0.5))),
        _ => (format!("Poisson (λ = {})", used("lam", 4.0)), "pois", format!("lambda = {}", used("lam", 4.0))),
    };
    let r_code = if mode == "cdf" {
        format!("p{r_name}({value}, {r_args})                      # P(X <= {value})\np{r_name}({value}, {r_args}, lower.tail = FALSE)  # P(X > {value})\nd{r_name}({value}, {r_args})")
    } else {
        format!("q{r_name}({value}, {r_args})                      # left tail\nq{r_name}({value}, {r_args}, lower.tail = FALSE)  # right tail")
    };

    Ok(AnalysisResult {
        title: format!("Probability Calculator ({})", dist_name.to_uppercase()),
        decision: format!(
            "{shape}: {}.",
            rows.iter()
                .map(|r| format!("{} = {}", r[0].as_str().unwrap_or("").split(" — ").next().unwrap_or(""), r[1]))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        apa: None,
        reject_h0: None,
        decision_tone: None,
        tables: vec![StatTable { caption: format!("Distribution Results — {shape}"), headers: vec!["Calculation".into(), "Value".into()], rows }],
        charts: vec![ChartSpec {
            title: shape.clone(),
            chart_type: if is_discrete { "bar".into() } else { "dist_curve".into() },
            payload: if is_discrete {
                serde_json::json!({ "labels": xs.iter().map(|v| format!("{}", *v as i64)).collect::<Vec<_>>(), "values": ys })
            } else {
                serde_json::json!({ "x": xs, "y": ys, "mark": x_mark })
            },
        }],
        r_code,
        spss_syntax: String::new(),
        save_columns: None,
        guards: Vec::new(), sample_note: None })
}
