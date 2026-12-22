use serde_json::json;
use sigma_core::io::load_golden_grid_json;
use sigma_core::report::{export_report_docx, export_report_html};
use sigma_core::sav::{read_sav_file, write_sav_file};
use sigma_core::stats::{
    chi_square_crosstab, correlation_matrix, descriptives, factor_pca, frequencies, friedman_test,
    gof_chisquare, graphical_summary, imr_control_chart, kmeans_clustering, kruskal_wallis_test,
    linear_regression, logistic_regression, mann_whitney_test, mcnemar_test, means_report,
    normality, one_sample_t, one_way_anova, paired_t, partial_correlation, power_analysis,
    probability_calc, ratio_stats, reliability_cronbach, summarized_test, time_series_analysis,
    two_sample_t, two_variances_test, two_way_anova, wilcoxon_test,
};
use sigma_core::transform::{
    compute_variable, filter_rows, impute_missing, recode_column, sort_rows, standardize_columns,
};
use std::fs;
use std::path::PathBuf;

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("golden-tests")
}

fn load_sample() -> sigma_core::Dataset {
    let raw = fs::read_to_string(golden_dir().join("datasets").join("sample_80.json"))
        .expect("read sample_80.json");
    load_golden_grid_json(&raw).expect("parse sample_80.json")
}

fn load_expected(name: &str) -> serde_json::Value {
    let raw = fs::read_to_string(golden_dir().join("expected").join(format!("{name}.json")))
        .expect("read expected json");
    serde_json::from_str(&raw).expect("parse expected json")
}

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: actual={actual} expected={expected} diff={}",
        (actual - expected).abs()
    );
}

#[test]
fn golden_descriptives_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("descriptives");
    let res = descriptives(
        &ds,
        &["Yas".into(), "Arac_Yasi".into(), "Hasar_Tutari".into(), "Prim_Tutari".into()],
    )
    .expect("descriptives ok");
    let rows = &res.tables[0].rows;
    let exp_rows = exp["result"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), exp_rows.len());

    for (i, er) in exp_rows.iter().enumerate() {
        assert_close(rows[i][5].as_f64().unwrap(), er["Ortalama"].as_f64().unwrap(), 1e-3, "mean");
        assert_close(rows[i][7].as_f64().unwrap(), er["Std. Sapma"].as_f64().unwrap(), 1e-3, "sd");
        assert_close(rows[i][9].as_f64().unwrap(), er["Medyan"].as_f64().unwrap(), 1e-3, "median");
        assert_close(rows[i][13].as_f64().unwrap(), er["Çarpıklık"].as_f64().unwrap(), 1e-3, "skew");
        assert_close(rows[i][14].as_f64().unwrap(), er["Basıklık"].as_f64().unwrap(), 1e-3, "kurt");
    }
}

#[test]
fn golden_frequencies_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("frequencies");
    let res = frequencies(&ds, &["Cinsiyet".into(), "Egitim".into()], "bar").expect("freq ok");
    assert_eq!(res.tables.len(), 2);
    let exp_t0 = exp["result"]["tables"][0]["rows"].as_array().unwrap();
    assert_eq!(res.tables[0].rows.len(), exp_t0.len());
    assert_eq!(res.tables[0].rows[0][1].as_u64(), exp_t0[0]["Frekans (N)"].as_u64());
}

#[test]
fn golden_normality_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("normality");
    let res = normality(&ds, "Hasar_Tutari", 0.05).expect("normality ok");
    let tests = &res.tables[0].rows;
    let exp_tests = exp["result"]["tests"].as_array().unwrap();
    // Shapiro-Wilk W and p
    assert_close(tests[0][1].as_f64().unwrap(), exp_tests[0]["İstatistik"].as_f64().unwrap(), 1e-3, "sw_w");
    assert_close(tests[0][3].as_f64().unwrap(), exp_tests[0]["p-Değeri"].as_f64().unwrap(), 5e-3, "sw_p");
    // Anderson-Darling A²
    assert_close(tests[1][1].as_f64().unwrap(), exp_tests[1]["İstatistik"].as_f64().unwrap(), 1e-3, "ad_stat");
    // K-S D
    assert_close(tests[2][1].as_f64().unwrap(), exp_tests[2]["İstatistik"].as_f64().unwrap(), 1e-3, "ks_d");
}

#[test]
fn golden_graphical_summary_matches_scipy() {
    let ds = load_sample();
    let res = graphical_summary(&ds, "Hasar_Tutari", 0.05).expect("graphical ok");
    assert_eq!(res.tables[0].rows.len(), 7);
    assert!(res.tables[0].rows[0][1].as_str().unwrap().contains("0.3176"));
}

#[test]
fn golden_ratio_stats_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("ratio");
    let res = ratio_stats(&ds, "Hasar_Tutari", "Prim_Tutari", Some("Cinsiyet")).expect("ratio ok");
    let e0 = &exp["result"]["rows"][0];
    let r0 = &res.tables[0].rows[0];
    assert_close(r0[2].as_f64().unwrap(), e0["Ortalama"].as_f64().unwrap(), 1e-3, "ratio_mean");
    assert_close(r0[3].as_f64().unwrap(), e0["Ağırlıklı Ort."].as_f64().unwrap(), 1e-3, "ratio_wmean");
    assert_close(r0[4].as_f64().unwrap(), e0["Medyan"].as_f64().unwrap(), 1e-3, "ratio_med");
    assert_close(r0[5].as_f64().unwrap(), e0["PRD"].as_f64().unwrap(), 1e-3, "ratio_prd");
    assert_close(r0[6].as_f64().unwrap(), e0["COD (%)"].as_f64().unwrap(), 0.05, "ratio_cod");
}

#[test]
fn golden_means_report_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("means");
    let res = means_report(&ds, "Hasar_Tutari", "Bolge").expect("means ok");
    let eta_row = &res.tables[1].rows[0];
    let e_eta = &exp["result"]["eta_table"][0];
    assert_close(eta_row[1].as_f64().unwrap(), e_eta["F"].as_f64().unwrap(), 1e-3, "means_f");
    assert_close(eta_row[3].as_f64().unwrap(), e_eta["Eta (η)"].as_f64().unwrap(), 1e-3, "means_eta");
    assert_close(eta_row[4].as_f64().unwrap(), e_eta["Eta-Kare (η²)"].as_f64().unwrap(), 1e-3, "means_eta2");
}

#[test]
fn golden_one_sample_t_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("one_sample_t");
    let res = one_sample_t(&ds, "Hasar_Tutari", 25000.0, "two-sided", 0.05).expect("1t ok");
    let t_row = &res.tables[1].rows[0];
    let e_row = &exp["result"]["test_table"][0];
    assert_close(t_row[1].as_f64().unwrap(), e_row["t"].as_f64().unwrap(), 1e-3, "t");
    assert_close(t_row[3].as_f64().unwrap(), e_row["p-Değeri"].as_f64().unwrap(), 1e-3, "p");
    assert_close(t_row[7].as_f64().unwrap(), e_row["Cohen's d"].as_f64().unwrap(), 1e-3, "d");
}

#[test]
fn golden_two_sample_t_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("two_sample_t");
    let res = two_sample_t(&ds, "Hasar_Tutari", "Cinsiyet", "1", "2", "two-sided", 0.05).expect("2t ok");
    let eq_row = &res.tables[1].rows[0];
    let w_row = &res.tables[1].rows[1];
    let e_eq = &exp["result"]["test_table"][0];
    let e_w = &exp["result"]["test_table"][1];
    // v0.3.5: Independent-Samples t-Test Levene switched from median to SPSS classic mean-centered (0.0524, p=0.8195)
    assert_close(eq_row[1].as_f64().unwrap(), 0.0524, 1e-3, "levene_f");
    assert_close(eq_row[2].as_f64().unwrap(), 0.8195, 1e-3, "levene_p");
    assert_close(eq_row[3].as_f64().unwrap(), e_eq["t"].as_f64().unwrap(), 1e-3, "t_eq");
    assert_close(eq_row[5].as_f64().unwrap(), e_eq["p-Değeri"].as_f64().unwrap(), 1e-3, "p_eq");
    assert_close(w_row[3].as_f64().unwrap(), e_w["t"].as_f64().unwrap(), 1e-3, "t_w");
    assert_close(w_row[4].as_f64().unwrap(), e_w["df"].as_f64().unwrap(), 1e-2, "df_w");
    assert_close(w_row[5].as_f64().unwrap(), e_w["p-Değeri"].as_f64().unwrap(), 1e-3, "p_w");
}

#[test]
fn golden_paired_t_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("paired_t");
    let res = paired_t(&ds, "Onceki_Yil_Hasar", "Sonraki_Yil_Hasar", "two-sided", 0.05).expect("paired_t ok");
    let row = &res.tables[1].rows[0];
    let e = &exp["result"]["test_table"][0];
    assert_close(row[1].as_f64().unwrap(), e["Ort. Fark"].as_f64().unwrap(), 1e-2, "paired_diff");
    assert_close(row[5].as_f64().unwrap(), e["t"].as_f64().unwrap(), 1e-3, "paired_t");
    assert_close(row[7].as_f64().unwrap(), e["p-Değeri"].as_f64().unwrap(), 1e-3, "paired_p");
    assert_close(row[8].as_f64().unwrap(), e["Cohen's dz"].as_f64().unwrap(), 1e-3, "paired_dz");
}

/// Pairwise row by its two groups; the row order follows the Turkish alphabet, not the reference file.
fn pair_row<'a>(t: &'a sigma_core::stats::StatTable, a: &str, b: &str) -> &'a Vec<serde_json::Value> {
    t.rows
        .iter()
        .find(|r| {
            let names = r[..2].iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" ");
            names.contains(a) && names.contains(b)
        })
        .expect("pair present")
}

#[test]
fn golden_one_way_anova_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("anova");
    let res = one_way_anova(&ds, "Hasar_Tutari", "Bolge", 0.05, true, true, true).expect("anova ok");
    // ANOVA Between row
    let between = &res.tables[1].rows[0];
    let e_bet = &exp["result"]["anova_table"][0];
    assert_close(between[1].as_f64().unwrap(), e_bet["SS"].as_f64().unwrap(), 1.0, "anova_ss");
    assert_close(between[4].as_f64().unwrap(), e_bet["F"].as_f64().unwrap(), 1e-3, "anova_f");
    assert_close(between[5].as_f64().unwrap(), e_bet["p-Değeri"].as_f64().unwrap(), 1e-3, "anova_p");
    // Welch ANOVA
    let welch = &res.tables[2].rows[0];
    let e_w = &exp["result"]["welch_table"][0];
    assert_close(welch[1].as_f64().unwrap(), e_w["F"].as_f64().unwrap(), 1e-3, "welch_f");
    assert_close(welch[3].as_f64().unwrap(), e_w["df2"].as_f64().unwrap(), 0.05, "welch_df2");
    assert_close(welch[4].as_f64().unwrap(), e_w["p-Değeri"].as_f64().unwrap(), 1e-3, "welch_p");
    // Tukey HSD p-adj (Ege vs Marmara)
    let tukey = pair_row(&res.tables[3], "Ege", "Marmara");
    let e_tuk = &exp["result"]["tukey_table"][0];
    assert_close(tukey[3].as_f64().unwrap(), e_tuk["p-adj"].as_f64().unwrap(), 5e-3, "tukey_p");
    // Bonferroni p-adj
    let bonf = pair_row(&res.tables[4], "Ege", "Marmara");
    let e_bonf = &exp["result"]["bonferroni_table"][0];
    assert_close(bonf[4].as_f64().unwrap(), e_bonf["p-adj"].as_f64().unwrap(), 1e-3, "bonf_p");
    // Games-Howell df & p-adj
    let gh = pair_row(&res.tables[5], "Ege", "Marmara");
    let e_gh = &exp["result"]["games_howell_table"][0];
    assert_close(gh[4].as_f64().unwrap(), e_gh["df"].as_f64().unwrap(), 0.1, "gh_df");
    assert_close(gh[5].as_f64().unwrap(), e_gh["p-adj"].as_f64().unwrap(), 5e-3, "gh_p");
}

#[test]
fn golden_summarized_tests_match_scipy() {
    let exp1 = load_expected("summarized_1t");
    let res1 = summarized_test(
        "one_sample_t",
        &json!({"n": 25, "mean": 54.0, "sd": 8.0, "mu0": 50.0, "alternative": "two-sided"}),
        0.05,
    )
    .expect("sum 1t ok");
    let r1 = &res1.tables[0].rows[0];
    let e1 = &exp1["result"]["table"][0];
    assert_close(r1[4].as_f64().unwrap(), e1["t"].as_f64().unwrap(), 1e-3, "sum1_t");
    assert_close(r1[6].as_f64().unwrap(), e1["p-Değeri"].as_f64().unwrap(), 1e-3, "sum1_p");

    let exp2 = load_expected("summarized_2t");
    let res2 = summarized_test(
        "two_sample_t",
        &json!({"n1": 30, "mean1": 82.0, "sd1": 10.0, "n2": 32, "mean2": 76.0, "sd2": 11.0, "alternative": "two-sided"}),
        0.05,
    )
    .expect("sum 2t ok");
    let r2 = &res2.tables[0].rows[0];
    let e2 = &exp2["result"]["table"][0];
    assert_close(r2[3].as_f64().unwrap(), e2["t"].as_f64().unwrap(), 1e-3, "sum2_t");
    assert_close(r2[5].as_f64().unwrap(), e2["p-Değeri"].as_f64().unwrap(), 1e-3, "sum2_p");

    // 1-Proportion (41/80 vs 0.5)
    let exp_p1 = load_expected("one_proportion");
    let res_p1 = summarized_test(
        "one_proportion",
        &json!({"x": 41, "n": 80, "p0": 0.5, "alternative": "two-sided"}),
        0.05,
    )
    .expect("1p ok");
    assert_close(
        res_p1.tables[0].rows[0][5].as_f64().unwrap(),
        exp_p1["result"]["table"][0]["Exact p-Değeri"].as_f64().unwrap(),
        1e-3,
        "1p_exact",
    );

    // 2-Proportions (17/40 vs 24/40)
    let exp_p2 = load_expected("two_proportions");
    let res_p2 = summarized_test(
        "two_proportions",
        &json!({"x1": 17, "n1": 40, "x2": 24, "n2": 40, "alternative": "two-sided"}),
        0.05,
    )
    .expect("2p ok");
    assert_close(
        res_p2.tables[0].rows[0][3].as_f64().unwrap(),
        exp_p2["result"]["test_table"][0]["z-İstatistiği"].as_f64().unwrap(),
        1e-3,
        "2p_z",
    );

    // 1-Variance (N=80, s=3959.0434, sigma0=4000)
    let exp_v1 = load_expected("one_variance");
    let res_v1 = summarized_test(
        "one_variance",
        &json!({"n": 80, "sd": 3959.0434, "sigma0": 4000.0, "alternative": "two-sided"}),
        0.05,
    )
    .expect("1v ok");
    assert_close(
        res_v1.tables[0].rows[0][3].as_f64().unwrap(),
        exp_v1["result"]["table"][0]["χ²"].as_f64().unwrap(),
        1e-2,
        "1v_chi2",
    );
}

#[test]
fn golden_correlations_match_scipy() {
    let ds = load_sample();
    let cols: Vec<String> = vec!["Yas".into(), "Arac_Yasi".into(), "Hasar_Tutari".into(), "Prim_Tutari".into()];

    let res_p = correlation_matrix(&ds, &cols, "pearson").expect("pearson ok");
    let exp_p = load_expected("correlation_pearson");
    let r_p = res_p.charts[0].payload["matrix"][0][1].as_f64().unwrap();
    let e_p = exp_p["result"]["pair_rows"][0]["Katsayı"].as_f64().unwrap();
    assert_close(r_p, e_p, 1e-3, "pearson_r");
    assert!(res_p.tables[0].rows[0][3].as_str().unwrap().starts_with("-0.2420*"));

    let res_s = correlation_matrix(&ds, &cols, "spearman").expect("spearman ok");
    let r_s = res_s.charts[0].payload["matrix"][0][2].as_f64().unwrap();
    assert_close(r_s, -0.3155, 1e-3, "spearman_rho");

    let res_k = correlation_matrix(&ds, &cols, "kendall").expect("kendall ok");
    let r_k = res_k.charts[0].payload["matrix"][0][2].as_f64().unwrap();
    assert_close(r_k, -0.2138, 1e-3, "kendall_tau");
}

#[test]
fn golden_partial_correlation_matches_scipy() {
    let ds = load_sample();
    let exp = load_expected("partial_corr");
    let res = partial_correlation(&ds, "Hasar_Tutari", "Prim_Tutari", &["Arac_Yasi".into()], 0.05)
        .expect("partial ok");
    assert_close(
        res.tables[0].rows[0][1].as_f64().unwrap(),
        exp["result"]["table"][0]["r"].as_f64().unwrap(),
        1e-3,
        "zero_order_r",
    );
    assert_close(
        res.tables[0].rows[1][1].as_f64().unwrap(),
        0.6686,
        1e-3,
        "partial_r",
    );
}

#[test]
fn golden_linear_regression_matches_statsmodels() {
    let ds = load_sample();
    let exp = load_expected("regression");
    let res = linear_regression(
        &ds,
        "Hasar_Tutari",
        &["Arac_Yasi".into(), "Yas".into()],
        0.05,
        true,
    )
    .expect("reg ok");

    let ms = &res.tables[0].rows[0];
    let e_ms = &exp["result"]["model_summary"][0];
    assert_close(ms[1].as_f64().unwrap(), e_ms["R²"].as_f64().unwrap(), 1e-3, "reg_r2");
    assert_close(ms[2].as_f64().unwrap(), e_ms["Düz. R²"].as_f64().unwrap(), 1e-3, "reg_adj_r2");
    assert_close(ms[4].as_f64().unwrap(), e_ms["Durbin-Watson"].as_f64().unwrap(), 1e-3, "reg_dw");

    let anova = &res.tables[1].rows[0];
    let e_an = &exp["result"]["anova_table"][0];
    assert_close(anova[4].as_f64().unwrap(), e_an["F"].as_f64().unwrap(), 1e-3, "reg_f");
    assert_close(anova[5].as_f64().unwrap(), e_an["p-Değeri"].as_f64().unwrap(), 1e-3, "reg_p");

    let c0 = &res.tables[2].rows[0];
    let e_c0 = &exp["result"]["coef_table"][0];
    assert_close(c0[1].as_f64().unwrap(), e_c0["B"].as_f64().unwrap(), 0.05, "reg_b0");
    assert_close(c0[4].as_f64().unwrap(), e_c0["t"].as_f64().unwrap(), 1e-2, "reg_t0");

    // Verify save_columns creates PRE_ and RES_
    let saved = res.save_columns.as_ref().expect("save_columns present");
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].0, "PRE_Hasar_Tutari");
    assert_eq!(saved[1].0, "RES_Hasar_Tutari");
    assert_eq!(saved[0].1.len(), 80);
}

#[test]
fn golden_chisquare_and_gof_match_scipy() {
    let ds = load_sample();
    let exp_chi = load_expected("chisquare");
    let res_chi = chi_square_crosstab(&ds, "Cinsiyet", "Egitim", 0.05, true).expect("chi ok");
    let row = &res_chi.tables[2].rows[0];
    let e = &exp_chi["result"]["test_table"][0];
    assert_close(row[1].as_f64().unwrap(), e["Değer"].as_f64().unwrap(), 1e-3, "chi2");
    assert_close(row[3].as_f64().unwrap(), e["p-Değeri"].as_f64().unwrap(), 1e-3, "chi2_p");
    assert_close(row[4].as_f64().unwrap(), e["Cramér's V"].as_f64().unwrap(), 1e-3, "cramers_v");

    let exp_gof = load_expected("gof_chisquare");
    let res_gof = gof_chisquare(&ds, "Egitim", None, 0.05).expect("gof ok");
    let gr = &res_gof.tables[1].rows[0];
    let eg = &exp_gof["result"]["test_table"][0];
    assert_close(gr[2].as_f64().unwrap(), eg["χ²"].as_f64().unwrap(), 1e-3, "gof_chi2");
    assert_close(gr[3].as_f64().unwrap(), eg["p-Değeri"].as_f64().unwrap(), 1e-3, "gof_p");
}

#[test]
fn golden_nonparametric_and_prob_match_scipy() {
    let ds = load_sample();

    let exp_mw = load_expected("mann_whitney");
    let res_mw = mann_whitney_test(&ds, "Hasar_Tutari", "Cinsiyet", "1", "2", 0.05).expect("mw ok");
    assert_close(
        res_mw.tables[1].rows[0][1].as_f64().unwrap(),
        exp_mw["result"]["test_table"][0]["U İstatistiği"].as_f64().unwrap(),
        1e-2,
        "mw_u",
    );
    assert_close(
        res_mw.tables[1].rows[0][3].as_f64().unwrap(),
        exp_mw["result"]["test_table"][0]["p-Değeri"].as_f64().unwrap(),
        5e-3,
        "mw_p",
    );

    let exp_w = load_expected("wilcoxon");
    let res_w = wilcoxon_test(&ds, "Onceki_Yil_Hasar", "Sonraki_Yil_Hasar", 0.05).expect("wilcoxon ok");
    assert_close(
        res_w.tables[1].rows[0][1].as_f64().unwrap(),
        exp_w["result"]["test_table"][0]["W İstatistiği"].as_f64().unwrap(),
        1e-2,
        "wilcoxon_w",
    );
    assert_close(
        res_w.tables[1].rows[0][3].as_f64().unwrap(),
        exp_w["result"]["test_table"][0]["p-Değeri"].as_f64().unwrap(),
        1e-3,
        "wilcoxon_p",
    );

    let exp_kw = load_expected("kruskal");
    let res_kw = kruskal_wallis_test(&ds, "Hasar_Tutari", "Bolge", 0.05, true).expect("kw ok");
    assert_close(
        res_kw.tables[1].rows[0][1].as_f64().unwrap(),
        exp_kw["result"]["test_table"][0]["H İstatistiği"].as_f64().unwrap(),
        1e-3,
        "kw_h",
    );
    assert_close(
        res_kw.tables[1].rows[0][3].as_f64().unwrap(),
        exp_kw["result"]["test_table"][0]["p-Değeri"].as_f64().unwrap(),
        1e-3,
        "kw_p",
    );
    assert_close(
        pair_row(&res_kw.tables[2], "Ege", "Marmara")[4].as_f64().unwrap(),
        exp_kw["result"]["dunn_table"][0]["p-adj (Bonf.)"].as_f64().unwrap(),
        1e-3,
        "dunn_p",
    );

    let exp_fr = load_expected("friedman");
    let res_fr = friedman_test(
        &ds,
        &["Hasar_Tutari".into(), "Onceki_Yil_Hasar".into(), "Sonraki_Yil_Hasar".into()],
        0.05,
    )
    .expect("friedman ok");
    assert_close(
        res_fr.tables[1].rows[0][1].as_f64().unwrap(),
        exp_fr["result"]["test_table"][0]["χ²"].as_f64().unwrap(),
        1e-2,
        "friedman_chi2",
    );
    assert_close(
        res_fr.tables[1].rows[0][3].as_f64().unwrap(),
        exp_fr["result"]["test_table"][0]["Kendall's W"].as_f64().unwrap(),
        1e-3,
        "friedman_w",
    );

    let exp_mc = load_expected("mcnemar");
    let res_mc = mcnemar_test(&ds, "Cinsiyet", "Police_Turu", 0.05).expect("mcnemar ok");
    assert_close(
        res_mc.tables[1].rows[0][4].as_f64().unwrap(),
        exp_mc["result"]["test_table"][0]["Exact p-Değeri"].as_f64().unwrap(),
        1e-3,
        "mcnemar_exact_p",
    );

    let exp_pr = load_expected("prob_norm");
    let res_pr = probability_calc("normal", "cdf", 1.96, &json!({"mu": 0.0, "sigma": 1.0}))
        .expect("prob ok");
    assert_close(
        res_pr.tables[0].rows[0][1].as_f64().unwrap(),
        exp_pr["result"]["rows"][0]["Değer"].as_f64().unwrap(),
        1e-4,
        "prob_norm_cdf",
    );
}

#[test]
fn dataset_paste_tsv_and_save_column() {
    let mut ds = sigma_core::Dataset::new_blank(3, 2);
    let pasted = ds.paste_tsv(1, 0, "10\t20\t30\n40\t50\t60\n70\t80\t90").expect("paste ok");
    assert_eq!(pasted, 9);
    assert_eq!(ds.n_rows, 4);
    assert_eq!(ds.variables.len(), 3);
    assert_eq!(ds.numeric_values("VAR03").unwrap(), vec![30.0, 60.0, 90.0]);

    ds.set_numeric_column("PRE_Y".into(), vec![Some(1.5), None, Some(3.5), Some(4.5)]);
    assert_eq!(ds.variables.len(), 4);
    assert_eq!(ds.numeric_values("PRE_Y").unwrap(), vec![1.5, 3.5, 4.5]);
}

#[test]
fn golden_phase3_advanced_stats_match_scipy() {
    let ds = load_sample();

    // Two-Way ANOVA
    let res_2w = two_way_anova(&ds, "Hasar_Tutari", "Cinsiyet", "Police_Turu", 0.05).expect("2w anova ok");
    // Type III, R 4.6.1: drop1(aov(y ~ A * B, contrasts = list(A = contr.sum, B = contr.sum)), ~ ., test = "F")
    assert_close(res_2w.tables[0].rows[0][4].as_f64().unwrap(), 3.90460, 1e-4, "2w_f_a");
    assert_close(res_2w.tables[0].rows[1][4].as_f64().unwrap(), 31.15062, 1e-4, "2w_f_b");
    assert_close(res_2w.tables[0].rows[2][4].as_f64().unwrap(), 0.34212, 1e-4, "2w_f_ab");

    // Two Variances
    let exp_2v = load_expected("two_variances");
    let res_2v = two_variances_test(&ds, "Hasar_Tutari", "Cinsiyet", "1", "2", 0.05).expect("2var ok");
    assert_close(res_2v.tables[1].rows[0][1].as_f64().unwrap(), exp_2v["result"]["test_table"][0]["İstatistik"].as_f64().unwrap(), 1e-3, "2v_f");
    assert_close(res_2v.tables[1].rows[1][1].as_f64().unwrap(), exp_2v["result"]["test_table"][1]["İstatistik"].as_f64().unwrap(), 1e-3, "2v_lev");

    // Reliability (Cronbach's Alpha)
    let exp_rel = load_expected("reliability");
    let res_rel = reliability_cronbach(
        &ds,
        &["Hasar_Tutari".into(), "Onceki_Yil_Hasar".into(), "Sonraki_Yil_Hasar".into()],
    )
    .expect("rel ok");
    assert_close(
        res_rel.tables[0].rows[0][0].as_f64().unwrap(),
        exp_rel["result"]["summary_table"][0]["Cronbach's Alpha (α)"].as_f64().unwrap(),
        1e-3,
        "cronbach_alpha",
    );
    assert_close(
        res_rel.tables[1].rows[0][4].as_f64().unwrap(),
        exp_rel["result"]["item_table"][0]["Silinirse Cronbach's α"].as_f64().unwrap(),
        1e-3,
        "alpha_if_del",
    );

    // Factor / PCA + Varimax
    let exp_pca = load_expected("factor_pca");
    let res_pca = factor_pca(
        &ds,
        &["Yas".into(), "Arac_Yasi".into(), "Hasar_Tutari".into(), "Prim_Tutari".into()],
        None,
        true,
    )
    .expect("pca ok");
    assert_close(
        res_pca.tables[0].rows[0][0].as_f64().unwrap(),
        exp_pca["result"]["adequacy_table"][0]["KMO Örneklem Yeterliliği"].as_f64().unwrap(),
        1e-3,
        "pca_kmo",
    );
    assert_close(
        res_pca.tables[0].rows[0][2].as_f64().unwrap(),
        exp_pca["result"]["adequacy_table"][0]["Bartlett χ²"].as_f64().unwrap(),
        0.1,
        "pca_bartlett",
    );
    assert_close(
        res_pca.tables[1].rows[0][1].as_f64().unwrap(),
        exp_pca["result"]["variance_table"][0]["Özdeğer (Eigenvalue)"].as_f64().unwrap(),
        1e-3,
        "pca_eig1",
    );
    assert_close(
        res_pca.tables[2].rows[0][3].as_f64().unwrap(),
        exp_pca["result"]["loadings_table"][0]["Ortak Varyans (h²)"].as_f64().unwrap(),
        1e-3,
        "pca_h2",
    );

    // Logistic Regression
    let res_log = logistic_regression(
        &ds,
        "Police_Turu",
        &["Hasar_Tutari".into(), "Prim_Tutari".into()],
        0.05,
    )
    .expect("logistic ok");
    let acc = res_log.tables[0].rows[0][7].as_f64().unwrap();
    assert!(acc > 60.0 && acc <= 100.0, "logistic acc={acc}");

    // K-Means Clustering
    let res_km = kmeans_clustering(
        &ds,
        &["Yas".into(), "Hasar_Tutari".into(), "Prim_Tutari".into()],
        3,
        true,
    )
    .expect("kmeans ok");
    let sum_n: u64 = res_km.tables[0].rows.iter().map(|r| r[1].as_u64().unwrap()).sum();
    assert_eq!(sum_n, 80);
    assert!(res_km.save_columns.is_some());
}

#[test]
fn golden_phase3_quality_power_ts_match_scipy() {
    let ds = load_sample();

    // Power Analysis (2-sample t, d=0.5, alpha=0.05, power=0.80 => n=64)
    let exp_pw = load_expected("power_2t");
    let res_pw = power_analysis("two_sample_t", "n", 0.5, 0.05, 0.80, 30).expect("power ok");
    let n_sol = res_pw.tables[0].rows[0][2].as_u64().unwrap();
    let e_n = exp_pw["result"]["table"][0]["Sonuç"].as_u64().unwrap();
    assert!((n_sol as i64 - e_n as i64).abs() <= 1, "power n={n_sol} expected={e_n}");

    // I-MR Control Chart
    let exp_imr = load_expected("imr_chart");
    let res_imr = imr_control_chart(&ds, "Hasar_Tutari").expect("imr ok");
    assert_close(res_imr.tables[0].rows[0][1].as_f64().unwrap(), exp_imr["result"]["summary_table"][0]["Merkez (CL)"].as_f64().unwrap(), 1e-2, "imr_cl");
    assert_close(res_imr.tables[0].rows[0][3].as_f64().unwrap(), exp_imr["result"]["summary_table"][0]["Üst Limit (UCL)"].as_f64().unwrap(), 1e-1, "imr_ucl");
    assert_close(res_imr.tables[0].rows[1][1].as_f64().unwrap(), exp_imr["result"]["summary_table"][1]["Merkez (CL)"].as_f64().unwrap(), 1e-2, "mr_cl");
    assert_eq!(res_imr.tables[0].rows[1][4].as_u64().unwrap(), 3);

    // Time Series Trend & Moving Average
    let exp_ts = load_expected("time_series");
    let res_ts = time_series_analysis(&ds, "Hasar_Tutari", 5, 5).expect("ts ok");
    assert_close(res_ts.tables[0].rows[0][2].as_f64().unwrap(), exp_ts["result"]["summary_table"][0]["Eğim (Trend)"].as_f64().unwrap(), 1e-3, "ts_slope");
    assert_close(res_ts.tables[0].rows[0][5].as_f64().unwrap(), exp_ts["result"]["summary_table"][0]["MAPE (%)"].as_f64().unwrap(), 0.05, "ts_mape");
    assert_close(res_ts.tables[1].rows[0][1].as_f64().unwrap(), exp_ts["result"]["forecast_table"][0]["Trend Öngörüsü (Ŷ)"].as_f64().unwrap(), 1e-2, "ts_fc1");
}

#[test]
fn transform_sav_and_docx_roundtrip() {
    let mut ds = load_sample();
    // Compute Variable
    let cnt = compute_variable(&mut ds, "LossRatio", "Hasar_Tutari / Prim_Tutari * 100").expect("compute ok");
    assert_eq!(cnt, 80);
    // Standardize
    let zcols = standardize_columns(&mut ds, &["Hasar_Tutari".into()]).expect("zscore ok");
    assert_eq!(zcols, vec!["Z_Hasar_Tutari"]);
    // Recode
    let chg = recode_column(&mut ds, "Yas", "AgeBand", "0..35 -> Young\n36..100 -> Senior").expect("recode ok");
    assert_eq!(chg, 80);
    // Sort
    sort_rows(&mut ds, "Yas", true).expect("sort ok");
    let ages = ds.numeric_values("Yas").unwrap();
    assert!(ages[0] <= ages[ages.len() - 1]);
    // Impute
    let yas_ci = ds.col_index("Yas").unwrap();
    ds.set_cell(0, yas_ci, "").unwrap();
    let filled = impute_missing(&mut ds, &["Yas".into()], "median", None).expect("impute ok");
    assert_eq!(filled, 1);

    // Pure-Rust .sav round-trip preserving names, labels, value labels, decimals & data!
    let tmp = std::env::temp_dir();
    let sav_path = tmp.join("sigmastudio_test_roundtrip.sav");
    write_sav_file(&ds, &sav_path).expect("write sav ok");
    let loaded = read_sav_file(&sav_path).expect("read sav ok");
    assert_eq!(loaded.n_rows, ds.n_rows);
    assert_eq!(loaded.variables.len(), ds.variables.len());
    assert_eq!(loaded.variables[0].name, ds.variables[0].name);
    let cins_i = loaded.col_index("Cinsiyet").expect("long var name Cinsiyet preserved");
    assert_eq!(loaded.variables[cins_i].value_labels.get("1").map(|s| s.as_str()), Some("Erkek"));
    let _ = fs::remove_file(&sav_path);

    // Filter rows
    let (before, after) = filter_rows(&mut ds, "Cinsiyet", "==", "1").expect("filter ok");
    assert_eq!(before, 80);
    assert_eq!(after, 40);

    // .docx and .html report export
    let res = descriptives(&ds, &["Yas".into(), "Hasar_Tutari".into()]).unwrap();
    let docx_path = tmp.join("sigmastudio_test_report.docx");
    let html_path = tmp.join("sigmastudio_test_report.html");
    export_report_docx(std::slice::from_ref(&res), &docx_path).expect("docx ok");
    export_report_html(&[res], &html_path).expect("html ok");
    assert!(fs::metadata(&docx_path).unwrap().len() > 400);
    assert!(fs::read_to_string(&html_path).unwrap().contains("SigmaStudio"));
    let _ = fs::remove_file(&docx_path);
    let _ = fs::remove_file(&html_path);
}

#[test]
fn v5_parity_split_grouped_graphs_and_raw_tests() {
    let ds = load_sample();
    // Grouped Descriptives (Erkek / Kadın)
    let gd = sigma_core::stats::descriptives_grouped(&ds, &["Hasar_Tutari".into(), "Yas".into()], Some("Cinsiyet")).expect("grouped desc ok");
    assert_eq!(gd.tables.len(), 2);
    assert!(gd.tables[0].caption.contains("Erkek"));
    assert!(gd.tables[1].caption.contains("Kadın"));

    // Raw-data 1-Proportion, 2-Proportions, 1-Variance
    let p1 = sigma_core::stats::one_proportion_col(&ds, "Police_Turu", "1", 0.5, "two-sided", 0.05).expect("1p raw ok");
    assert_eq!(p1.tables[0].rows[0][1].as_u64().unwrap(), 80);
    let p2 = sigma_core::stats::two_proportions_col(&ds, "Police_Turu", "1", "Cinsiyet", "1", "2", "two-sided", 0.05).expect("2p raw ok");
    assert_eq!(p2.tables.len(), 2);
    let v1 = sigma_core::stats::one_variance_col(&ds, "Hasar_Tutari", 4000.0, "two-sided", 0.05).expect("1v raw ok");
    assert_eq!(v1.tables[0].rows[0][4].as_u64().unwrap(), 79);

    // All 9 standalone graphs
    for (gt, x, y, grp) in [
        ("histogram", "Hasar_Tutari", None, None),
        ("boxplot", "Hasar_Tutari", None, Some("Cinsiyet")),
        ("scatter", "Prim_Tutari", Some("Hasar_Tutari"), None),
        ("bar", "Egitim", None, None),
        ("interval_plot", "Hasar_Tutari", None, Some("Bolge")),
        ("dotplot", "Hasar_Tutari", None, None),
        ("pareto", "Egitim", None, None),
        ("pp_plot", "Hasar_Tutari", None, None),
        ("qq_plot", "Hasar_Tutari", None, None),
    ] {
        let g = sigma_core::stats::standalone_graph(&ds, gt, x, y, grp, 0.05).expect(gt);
        assert_eq!(g.charts.len(), 1);
    }

    // Extra v5.0 transforms
    let mut ds2 = ds.clone();
    assert_eq!(sigma_core::transform::rank_cases(&mut ds2, &["Yas".into()]).unwrap(), vec!["RANK_Yas"]);
    assert_eq!(sigma_core::transform::math_transform(&mut ds2, &["Hasar_Tutari".into()], "ln").unwrap(), vec!["LN_Hasar_Tutari"]);
    assert_eq!(sigma_core::transform::math_transform(&mut ds2, &["Hasar_Tutari".into()], "sqrt").unwrap(), vec!["SQRT_Hasar_Tutari"]);
    let mut ds_agg = ds.clone();
    assert_eq!(sigma_core::transform::aggregate_by_group(&mut ds_agg, "Bolge", &["Hasar_Tutari".into()]).unwrap(), 3);
    let mut ds_un = ds.clone();
    assert_eq!(sigma_core::transform::unstack_column(&mut ds_un, "Hasar_Tutari", "Cinsiyet").unwrap(), 2);

    // Column Quick Peek (numeric & categorical)
    let pk_num = sigma_core::stats::column_quick_peek(&ds, "Hasar_Tutari").expect("peek num");
    assert!(pk_num.is_numeric && pk_num.valid_n == 80 && pk_num.bins.len() == 12);
    let pk_cat = sigma_core::stats::column_quick_peek(&ds, "Cinsiyet").expect("peek cat");
    assert!(!pk_cat.is_numeric && pk_cat.top_cats.len() == 2);
}

#[test]
fn sav_interop_with_real_pyreadstat_compressed_file() {
    let sav_path = golden_dir().join("datasets").join("pyreadstat_compressed.sav");
    let ds = read_sav_file(&sav_path).expect("pure-Rust reader must parse pyreadstat compressed .sav");
    assert_eq!(ds.n_rows, 80);
    assert_eq!(ds.variables.len(), 12);
    assert_eq!(ds.variables[0].name, "Policy_ID");
    assert_eq!(ds.columns[0].raw_string(0), "POL-1001");

    let g_idx = ds.col_index("Gender").expect("long name Gender preserved");
    assert_eq!(ds.variables[g_idx].value_labels.get("1").map(|s| s.as_str()), Some("Male"));
    assert_eq!(ds.variables[g_idx].value_labels.get("2").map(|s| s.as_str()), Some("Female"));
    assert_eq!(ds.variables[g_idx].label, "Policyholder Gender");

    // Row 0 Claim_Amount was set to NaN (SYSMIS)
    let c_idx = ds.col_index("Claim_Amount").expect("Claim_Amount exists");
    assert_eq!(ds.columns[c_idx].raw_string(0), "");
    assert_eq!(ds.numeric_values("Claim_Amount").unwrap().len(), 79);

    // Export via pure-Rust writer for pyreadstat verification
    let out_path = std::env::temp_dir().join("sigmastudio_export_check.sav");
    write_sav_file(&ds, &out_path).expect("pure-Rust write_sav_file ok");
    let _ = fs::remove_file(&out_path);

    // Custom selectable Descriptives & Frequencies statistics
    let custom_d = sigma_core::stats::descriptives_custom(
        &ds,
        &["Claim_Amount".into(), "Age".into()],
        Some("Gender"),
        Some(&["mean".into(), "std".into(), "mode".into(), "range".into()]),
    )
    .expect("custom descriptives ok");
    assert_eq!(custom_d.tables.len(), 2);
    assert_eq!(custom_d.tables[0].headers, vec!["Variable", "N", "Range", "Mean", "SD", "Mode"]);

    let custom_f = sigma_core::stats::frequencies_custom(
        &ds,
        &["Age".into()],
        "histogram",
        true,
        Some(&["mean".into(), "median".into(), "mode".into()]),
        None,
    )
    .expect("custom frequencies ok");
    assert_eq!(custom_f.tables.len(), 2); // Statistics + Frequency table
    assert_eq!(custom_f.charts[0].chart_type, "histogram");
}
