use sigma_core::dataset::{ColumnData, Dataset, Measure, VariableMeta};
use sigma_core::pipeline::AnalysisRequest;
use sigma_core::stats::{
    correlation_matrix, linear_regression_with_opts, logistic_regression_with_opts, one_sample_t,
    one_way_anova, paired_t, two_sample_t,
};
use std::collections::BTreeMap;

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: actual={actual} expected={expected} diff={}",
        (actual - expected).abs()
    );
}

#[test]
fn effect_size_cis_match_r_noncentral_and_fisher_z() {
    // 1-Sample t-Test & Pearson r dataset (exact values verified in R 4.6.1)
    let x = vec![10.0, 12.0, 15.0, 18.0, 22.0, 25.0, 29.0, 31.0, 35.0, 40.0];
    let y = vec![14.0, 13.0, 19.0, 21.0, 20.0, 28.0, 30.0, 36.0, 33.0, 44.0];
    let ds_xy = Dataset {
        variables: vec![VariableMeta::numeric("X"), VariableMeta::numeric("Y")],
        columns: vec![
            ColumnData::Numeric(x.iter().copied().map(Some).collect()),
            ColumnData::Numeric(y.iter().copied().map(Some).collect()),
        ],
        n_rows: x.len(),
    };

    // One-Sample t vs mu0 = 20:
    // R: d = 0.3675376, CI: [-0.2837962, 1.000157] | g = 0.3358834, CI: [-0.2593543, 0.9140186]
    let res_1t = one_sample_t(&ds_xy, "X", 20.0, "two-sided", 0.05).expect("1-sample t");
    let es1 = res_1t
        .tables
        .iter()
        .find(|t| t.caption.starts_with("Effect Sizes"))
        .expect("Effect Sizes table");
    assert_close(es1.rows[0][1].as_f64().unwrap(), 0.3675, 1e-3, "1t d");
    assert_close(es1.rows[0][2].as_f64().unwrap(), -0.2838, 1e-3, "1t d_lo");
    assert_close(es1.rows[0][3].as_f64().unwrap(), 1.0002, 1e-3, "1t d_hi");
    assert_close(es1.rows[1][1].as_f64().unwrap(), 0.3359, 1e-3, "1t g");
    assert_close(es1.rows[1][2].as_f64().unwrap(), -0.2594, 1e-3, "1t g_lo");
    assert_close(es1.rows[1][3].as_f64().unwrap(), 0.9140, 1e-3, "1t g_hi");

    // Pearson r CI:
    // R cor.test: r = 0.9688698, CI: [0.8699127, 0.9928387]
    let res_cor =
        correlation_matrix(&ds_xy, &["X".into(), "Y".into()], "pearson").expect("pearson");
    let cor_ci = &res_cor.tables[1];
    assert_close(cor_ci.rows[0][2].as_f64().unwrap(), 0.9689, 1e-3, "r");
    assert_close(cor_ci.rows[0][3].as_f64().unwrap(), 0.8699, 1e-3, "r_lo");
    assert_close(cor_ci.rows[0][4].as_f64().unwrap(), 0.9928, 1e-3, "r_hi");

    // Paired t-Test: same X vs Y -> diffs = X - Y
    let res_pt = paired_t(&ds_xy, "X", "Y", "two-sided", 0.05).expect("paired t");
    let es_pt = res_pt
        .tables
        .iter()
        .find(|t| t.caption.starts_with("Effect Sizes"))
        .expect("Paired Effect Sizes");
    assert_eq!(es_pt.rows[0][0].as_str().unwrap(), "Cohen's dz");
    assert_eq!(es_pt.rows[1][0].as_str().unwrap(), "Hedges' gz");
    let dz = es_pt.rows[0][1].as_f64().unwrap();
    let dz_lo = es_pt.rows[0][2].as_f64().unwrap();
    let dz_hi = es_pt.rows[0][3].as_f64().unwrap();
    assert!(dz_lo < dz && dz < dz_hi, "paired dz CI brackets dz: {dz_lo} < {dz} < {dz_hi}");

    // Two-Sample t-Test:
    // R: a = c(21,24,25,28,29,31,34), b = c(15,17,18,20,22,23)
    // d = 2.136145, CI: [0.7051151, 3.509472] | g = 1.986529, CI: [0.6557287, 3.263668]
    let a = [21.0, 24.0, 25.0, 28.0, 29.0, 31.0, 34.0];
    let b = [15.0, 17.0, 18.0, 20.0, 22.0, 23.0];
    let mut vals = Vec::new();
    let mut grps = Vec::new();
    for &v in &a {
        vals.push(Some(v));
        grps.push(Some("A".to_string()));
    }
    for &v in &b {
        vals.push(Some(v));
        grps.push(Some("B".to_string()));
    }
    let ds_2t = Dataset {
        variables: vec![VariableMeta::numeric("Val"), VariableMeta::text("Grp")],
        columns: vec![ColumnData::Numeric(vals), ColumnData::Text(grps)],
        n_rows: a.len() + b.len(),
    };
    let res_2t = two_sample_t(&ds_2t, "Val", "Grp", "A", "B", "two-sided", 0.05).expect("2-sample t");
    let es2 = res_2t
        .tables
        .iter()
        .find(|t| t.caption.starts_with("Effect Sizes"))
        .expect("2-sample Effect Sizes");
    assert_close(es2.rows[0][1].as_f64().unwrap(), 2.1361, 1e-3, "2t d");
    assert_close(es2.rows[0][2].as_f64().unwrap(), 0.7051, 1e-3, "2t d_lo");
    assert_close(es2.rows[0][3].as_f64().unwrap(), 3.5095, 1e-3, "2t d_hi");
    assert_close(es2.rows[1][1].as_f64().unwrap(), 1.9865, 1e-3, "2t g");
    assert_close(es2.rows[1][2].as_f64().unwrap(), 0.6557, 1e-3, "2t g_lo");
    assert_close(es2.rows[1][3].as_f64().unwrap(), 3.2637, 1e-3, "2t g_hi");
}

#[test]
fn anova_reports_both_levene_rows_and_effect_size_cis() {
    // R: F = 72.66667, eta2 = 0.9237288, omega2 = 0.9052632, eta2 CI = [0.7553303, 0.9514093]
    let vals = [10.0, 12.0, 11.0, 13.0, 14.0, 16.0, 18.0, 17.0, 19.0, 15.0, 22.0, 25.0, 24.0, 23.0, 26.0];
    let grps = ["A", "A", "A", "A", "A", "B", "B", "B", "B", "B", "C", "C", "C", "C", "C"];
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Val"), VariableMeta::text("Grp")],
        columns: vec![
            ColumnData::Numeric(vals.iter().copied().map(Some).collect()),
            ColumnData::Text(grps.iter().map(|s| Some(s.to_string())).collect()),
        ],
        n_rows: vals.len(),
    };
    let res = one_way_anova(&ds, "Val", "Grp", 0.05, true, false, false).expect("anova");
    let lev_tbl = res
        .tables
        .iter()
        .find(|t| t.caption.contains("Test of Homogeneity of Variances (Levene)"))
        .expect("Levene table");
    // v0.3.5: Default SPSS Levene reports Based on Mean; "both" option includes Median as well.
    assert_eq!(lev_tbl.rows.len(), 1);
    assert!(lev_tbl.rows[0][0].as_str().unwrap().contains("Based on Mean"));

    let both_res = sigma_core::stats::one_way_anova_configured(
        &ds,
        "Val",
        "Grp",
        0.05,
        &sigma_core::stats::OneWayAnovaOptions {
            levene_method: "both".into(),
            ..Default::default()
        },
    )
    .expect("anova both");
    let both_lev = both_res
        .tables
        .iter()
        .find(|t| t.caption.contains("Test of Homogeneity of Variances (Levene)"))
        .expect("both Levene table");
    assert_eq!(both_lev.rows.len(), 2);
    assert!(both_lev.rows[1][0].as_str().unwrap().contains("Based on Median"));

    let es_tbl = res
        .tables
        .iter()
        .find(|t| t.caption.starts_with("ANOVA Effect Sizes"))
        .expect("ANOVA Effect Sizes table");
    assert_close(es_tbl.rows[0][1].as_f64().unwrap(), 0.9237, 1e-3, "eta2");
    assert_close(es_tbl.rows[0][2].as_f64().unwrap(), 0.7553, 1e-3, "eta2_lo");
    assert_close(es_tbl.rows[0][3].as_f64().unwrap(), 0.9514, 1e-3, "eta2_hi");
    assert_close(es_tbl.rows[1][1].as_f64().unwrap(), 0.9053, 1e-3, "omega2");
}

#[test]
fn regression_dummy_coding_matches_r_and_respects_reference_level() {
    let y = vec![10.0, 12.0, 14.0, 20.0, 22.0, 24.0, 31.0, 33.0, 35.0, 11.0, 13.0, 15.0, 21.0, 23.0, 25.0, 30.0, 32.0, 34.0];
    let x = vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0, 1.0, 2.0, 3.0, 1.5, 2.5, 3.5, 1.5, 2.5, 3.5, 1.5, 2.5, 3.5];
    let grp = ["A", "A", "A", "B", "B", "B", "C", "C", "C", "A", "A", "A", "B", "B", "B", "C", "C", "C"];
    let bin = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0];

    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::numeric("X"),
            VariableMeta::text("Grp"),
            VariableMeta::numeric("Bin"),
        ],
        columns: vec![
            ColumnData::Numeric(y.into_iter().map(Some).collect()),
            ColumnData::Numeric(x.into_iter().map(Some).collect()),
            ColumnData::Text(grp.iter().map(|s| Some(s.to_string())).collect()),
            ColumnData::Numeric(bin.into_iter().map(Some).collect()),
        ],
        n_rows: 18,
    };

    // Default reference ("A"): Intercept = 8.2571, X = 1.8857, Grp[B vs A] = 10.0, Grp[C vs A] = 20.0
    let res_def = linear_regression_with_opts(
        &ds,
        "Y",
        &["X".into(), "Grp".into()],
        0.05,
        false,
        &BTreeMap::new(),
    )
    .expect("ols default ref");
    let coef_def = &res_def.tables[2].rows;
    assert_eq!(coef_def.len(), 4);
    assert_close(coef_def[0][1].as_f64().unwrap(), 8.2571, 1e-3, "b0 def");
    assert_close(coef_def[1][1].as_f64().unwrap(), 1.8857, 1e-3, "bx def");
    assert_eq!(coef_def[2][0].as_str().unwrap(), "Grp [B vs A]");
    assert_close(coef_def[2][1].as_f64().unwrap(), 10.0, 1e-3, "b_B def");
    assert_eq!(coef_def[3][0].as_str().unwrap(), "Grp [C vs A]");
    assert_close(coef_def[3][1].as_f64().unwrap(), 20.0, 1e-3, "b_C def");

    // Custom reference ("B"): Intercept = 18.2571, Grp[A vs B] = -10.0, Grp[C vs B] = 10.0
    let mut refs = BTreeMap::new();
    refs.insert("Grp".to_string(), "B".to_string());
    let res_ref_b =
        linear_regression_with_opts(&ds, "Y", &["X".into(), "Grp".into()], 0.05, false, &refs)
            .expect("ols ref B");
    let coef_b = &res_ref_b.tables[2].rows;
    assert_close(coef_b[0][1].as_f64().unwrap(), 18.2571, 1e-3, "b0 refB");
    assert_eq!(coef_b[2][0].as_str().unwrap(), "Grp [A vs B]");
    assert_close(coef_b[2][1].as_f64().unwrap(), -10.0, 1e-3, "b_A refB");
    assert_eq!(coef_b[3][0].as_str().unwrap(), "Grp [C vs B]");
    assert_close(coef_b[3][1].as_f64().unwrap(), 10.0, 1e-3, "b_C refB");

    // Logistic regression with Text predictor
    let mut log_refs = BTreeMap::new();
    log_refs.insert("Grp".to_string(), "B".to_string());
    let res_log =
        logistic_regression_with_opts(&ds, "Bin", &["X".into(), "Grp".into()], 0.05, &log_refs)
            .expect("logistic with text predictor");
    assert!(res_log.tables[1]
        .rows
        .iter()
        .any(|r| r[0].as_str().unwrap() == "Grp [A vs B]"));

    // Legacy AnalysisRequest JSON without reference_levels deserializes cleanly
    let legacy_lin = r#"{"kind":"LinearRegression","y_col":"Y","x_cols":["X"]}"#;
    let parsed: AnalysisRequest =
        serde_json::from_str(legacy_lin).expect("legacy LinearRegression JSON");
    match parsed {
        AnalysisRequest::LinearRegression {
            reference_levels, ..
        } => assert!(reference_levels.is_empty()),
        other => panic!("unexpected variant: {other:?}"),
    }

    let mut ord_meta = VariableMeta::numeric("Tier");
    ord_meta.measure = Measure::Ordinal;
    let ds_ord = Dataset {
        variables: vec![VariableMeta::numeric("Y"), ord_meta],
        columns: vec![
            ColumnData::Numeric((0..12).map(|i| Some(10.0 + (i % 3) as f64 * 5.0)).collect()),
            ColumnData::Numeric((0..12).map(|i| Some(((i % 3) + 1) as f64)).collect()),
        ],
        n_rows: 12,
    };
    let res_ord =
        linear_regression_with_opts(&ds_ord, "Y", &["Tier".into()], 0.05, false, &BTreeMap::new())
            .expect("ordinal dummy coding");
    assert!(res_ord.tables[2]
        .rows
        .iter()
        .any(|r| r[0].as_str().unwrap().starts_with("Tier [")));
}

#[test]
fn dataset_range_copy_clear_sparse_paste_and_edge_jump() {
    let mut ds = Dataset::new_blank(6, 4);
    ds.paste_tsv(0, 0, "10\t20\n\t\n30\t40").expect("sparse paste");
    assert_eq!(ds.columns[0].raw_string(0), "10");
    assert_eq!(ds.columns[0].raw_string(1), "");
    assert_eq!(ds.columns[0].raw_string(2), "30");
    assert_eq!(ds.columns[1].raw_string(2), "40");

    let copied = ds.copy_range_tsv(0, 0, 2, 1, false).expect("copy range");
    assert_eq!(copied, "10\t20\n\t\n30\t40");

    // Edge jump from (0,0) down across blank row 1 -> lands on (2,0)
    assert_eq!(ds.find_edge_cell(0, 0, 1, 0), (2, 0));
    // Edge jump from (0,0) right -> (0,1)
    assert_eq!(ds.find_edge_cell(0, 0, 0, 1), (0, 1));
    // Edge jump from (0,1) right -> (0,3) (last col since all empty)
    assert_eq!(ds.find_edge_cell(0, 1, 0, 1), (0, 3));

    let cleared = ds.clear_range(0, 0, 2, 1).expect("clear range");
    assert_eq!(cleared, 4);
    assert_eq!(ds.columns[0].raw_string(0), "");
    assert_eq!(ds.columns[1].raw_string(2), "");
}

#[test]
fn one_way_anova_extreme_f_effect_size_ci_fast_and_finite() {
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::text("Grp")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(0.0),
                Some(0.0001),
                Some(-0.0001),
                Some(1000.0),
                Some(1000.0001),
                Some(999.9999),
                Some(2000.0),
                Some(2000.0001),
                Some(1999.9999),
            ]),
            ColumnData::Text(
                ["A", "A", "A", "B", "B", "B", "C", "C", "C"]
                    .iter()
                    .map(|s| Some(s.to_string()))
                    .collect(),
            ),
        ],
        n_rows: 9,
    };

    let res = one_way_anova(&ds, "Y", "Grp", 0.05, false, false, false).expect("extreme F anova");
    let es = res
        .tables
        .iter()
        .find(|t| t.caption.starts_with("ANOVA Effect Sizes"))
        .expect("ANOVA Effect Sizes table");
    let eta = es.rows[0][1].as_f64().expect("eta_sq");
    let lo = es.rows[0][2].as_f64().expect("eta_sq CI lower");
    let hi = es.rows[0][3].as_f64().expect("eta_sq CI upper");
    assert!(eta.is_finite() && lo.is_finite() && hi.is_finite());
    assert!(0.0 <= lo && lo <= eta && eta <= hi && hi <= 1.0);
}

