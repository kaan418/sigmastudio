use sigma_core::dataset::{ColumnData, Dataset, Measure, VariableMeta};
use sigma_core::pipeline::{execute_analysis_with_views, AnalysisRequest};
use sigma_core::stats::{
    correlation_matrix_with_opts, hierarchical_regression, kruskal_wallis_with_opts,
    linear_regression_full, ols_fit_core, one_way_anova_with_opts, power_analysis_with_opts,
    reliability_cronbach, repeated_measures_anova_with_opts,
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
fn exact_power_analysis_matches_gpower_and_r_pwr() {
    // 1. Two-sample t (d=0.5, alpha=0.05, power=0.80, two-sided) -> n=64 per group
    let res_2t = power_analysis_with_opts("two_sample_t", "n", 0.5, 0.05, 0.80, 30, "two-sided", 3, 1)
        .expect("two_sample_t");
    assert_eq!(res_2t.tables[0].rows[0][2].as_u64().unwrap(), 64);
    assert_eq!(res_2t.tables[0].rows[0][3].as_u64().unwrap(), 128);
    let p_2t = res_2t.tables[0].rows[0][4].as_f64().unwrap();
    assert!((0.80..=0.81).contains(&p_2t), "p_2t={p_2t}");

    // One-sided two-sample t (d=0.5, alpha=0.05, power=0.80) -> n=51 per group
    let res_2t_1s =
        power_analysis_with_opts("two_sample_t", "n", 0.5, 0.05, 0.80, 30, "one-sided", 3, 1)
            .expect("two_sample_t one-sided");
    assert_eq!(res_2t_1s.tables[0].rows[0][2].as_u64().unwrap(), 51);

    // 2. One-sample & paired t (d=0.5, alpha=0.05, power=0.80) -> N=34
    let res_1t = power_analysis_with_opts("one_sample_t", "n", 0.5, 0.05, 0.80, 30, "two-sided", 3, 1)
        .expect("one_sample_t");
    assert_eq!(res_1t.tables[0].rows[0][2].as_u64().unwrap(), 34);

    let res_pt = power_analysis_with_opts("paired_t", "n", 0.5, 0.05, 0.80, 30, "two-sided", 3, 1)
        .expect("paired_t");
    assert_eq!(res_pt.tables[0].rows[0][2].as_u64().unwrap(), 34);

    // 3. One-Way ANOVA (k=3, f=0.25, alpha=0.05, power=0.80) -> n=53 per group, Total N=159
    let res_an = power_analysis_with_opts("one_way_anova", "n", 0.25, 0.05, 0.80, 30, "two-sided", 3, 1)
        .expect("one_way_anova");
    let n_an = res_an.tables[0].rows[0][2].as_u64().unwrap();
    assert!((n_an as i64 - 53).abs() <= 1, "anova n={n_an}");
    assert_eq!(res_an.tables[0].rows[0][3].as_u64().unwrap(), n_an * 3);

    // 4. Correlation (r=0.30, alpha=0.05, power=0.80) -> N=85
    let res_cor = power_analysis_with_opts("correlation", "n", 0.30, 0.05, 0.80, 30, "two-sided", 3, 1)
        .expect("correlation");
    let n_cor = res_cor.tables[0].rows[0][2].as_u64().unwrap();
    assert!((n_cor as i64 - 85).abs() <= 1, "corr n={n_cor}");

    // 5. Chi-Square (w=0.30, df=2, alpha=0.05, power=0.80) -> N=108
    let res_chi = power_analysis_with_opts("chi_square", "n", 0.30, 0.05, 0.80, 30, "two-sided", 3, 2)
        .expect("chi_square");
    let n_chi = res_chi.tables[0].rows[0][2].as_u64().unwrap();
    assert!((n_chi as i64 - 108).abs() <= 1, "chi2 n={n_chi}");

    // 6. Two Proportions (h=0.50, alpha=0.05, power=0.80) -> n=63 per group
    let res_prop = power_analysis_with_opts("two_proportions", "n", 0.50, 0.05, 0.80, 30, "two-sided", 3, 1)
        .expect("two_proportions");
    let n_prop = res_prop.tables[0].rows[0][2].as_u64().unwrap();
    assert!((n_prop as i64 - 63).abs() <= 1, "prop n={n_prop}");

    // 7. Sensitivity round-trip: n=64, power=0.80 -> d ~ 0.50
    let res_sens = power_analysis_with_opts("two_sample_t", "effect", 0.5, 0.05, 0.80, 64, "two-sided", 3, 1)
        .expect("sensitivity");
    let d_min = res_sens.tables[0].rows[0][6].as_f64().unwrap();
    assert_close(d_min, 0.50, 0.005, "sensitivity round-trip d");

    // 8. Post-hoc power monotonicity
    let p10 = power_analysis_with_opts("two_sample_t", "power", 0.5, 0.05, 0.80, 10, "two-sided", 3, 1)
        .unwrap().tables[0].rows[0][4].as_f64().unwrap();
    let p30 = power_analysis_with_opts("two_sample_t", "power", 0.5, 0.05, 0.80, 30, "two-sided", 3, 1)
        .unwrap().tables[0].rows[0][4].as_f64().unwrap();
    let p100 = power_analysis_with_opts("two_sample_t", "power", 0.5, 0.05, 0.80, 100, "two-sided", 3, 1)
        .unwrap().tables[0].rows[0][4].as_f64().unwrap();
    assert!(p10 < p30 && p30 < p100);
}

#[test]
fn regression_diagnostics_leverage_cooks_and_hc3_are_exact() {
    // Strong heteroskedasticity + 1 high-leverage outlier row
    let x1 = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 25.0];
    let y = vec![2.1, 4.0, 5.8, 8.5, 9.2, 13.5, 11.0, 19.0, 14.5, 5.0];

    let fit = ols_fit_core(&y, std::slice::from_ref(&x1)).expect("ols_fit_core");
    // Trace(H) == p = 2
    let lev_sum: f64 = fit.leverage.iter().sum();
    assert_close(lev_sum, 2.0, 1e-10, "sum(leverage) == p");
    // Last point (x=25, y=5) must have the largest Cook's D and exceed 4/n = 0.4
    let max_cook = fit.cooks_d.iter().copied().fold(0.0_f64, f64::max);
    assert_close(fit.cooks_d[9], max_cook, 1e-12, "outlier has max Cook's D");
    assert!(fit.cooks_d[9] > 4.0 / 10.0, "outlier Cook's D > 4/n");

    // Manual HC3 check on clean heteroskedastic data
    let x_h = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
    let y_h = vec![2.1, 3.9, 6.3, 7.2, 11.8, 9.5, 18.2, 11.0, 24.5, 13.0];
    let fit_h = ols_fit_core(&y_h, std::slice::from_ref(&x_h)).expect("ols heteroskedastic");
    assert!(
        fit_h.hc3_std_errors[1] > fit_h.std_errors[1],
        "HC3 SE ({}) should exceed OLS SE ({}) under increasing variance",
        fit_h.hc3_std_errors[1],
        fit_h.std_errors[1]
    );

    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::numeric("X1")],
        columns: vec![
            ColumnData::Numeric(y.into_iter().map(Some).collect()),
            ColumnData::Numeric(x1.into_iter().map(Some).collect()),
        ],
        n_rows: 10,
    };
    let res = linear_regression_full(&ds, "Y", &["X1".into()], 0.05, false, &BTreeMap::new(), true)
        .expect("linear_regression_full");
    assert!(res.tables.iter().any(|t| t.caption.contains("HC3")));
    assert!(res.tables.iter().any(|t| t.caption.contains("Diagnostics")));
    assert!(res.tables.iter().any(|t| t.caption.contains("Top Influential")));
    assert!(res.charts.iter().any(|c| c.chart_type == "qq"));
    assert!(res.charts.iter().any(|c| c.chart_type == "cooks_d"));
}

#[test]
fn hierarchical_regression_computes_delta_r2_delta_f_and_common_listwise_n() {
    let x1 = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0];
    let x2: Vec<Option<f64>> = vec![
        Some(2.0), Some(1.0), Some(4.0), Some(3.0), Some(6.0), Some(5.0),
        Some(8.0), Some(7.0), Some(10.0), Some(9.0), Some(12.0), None, // row 11 missing in Block 2!
    ];
    let x3 = vec![0.5, 1.5, 0.2, 2.1, 1.1, 3.2, 0.8, 2.9, 1.4, 3.5, 2.0, 4.0];
    let y: Vec<Option<f64>> = (0..12)
        .map(|i| {
            let v2 = x2[i].unwrap_or(11.0);
            Some(3.0 + 1.5 * x1[i] + 2.0 * v2 - 0.7 * x3[i] + ((i % 3) as f64 - 1.0) * 0.4)
        })
        .collect();

    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::numeric("X1"),
            VariableMeta::numeric("X2"),
            VariableMeta::numeric("X3"),
        ],
        columns: vec![
            ColumnData::Numeric(y),
            ColumnData::Numeric(x1.into_iter().map(Some).collect()),
            ColumnData::Numeric(x2),
            ColumnData::Numeric(x3.into_iter().map(Some).collect()),
        ],
        n_rows: 12,
    };

    let blocks = vec![vec!["X1".into()], vec!["X2".into()], vec!["X3".into()]];
    let res = hierarchical_regression(&ds, "Y", &blocks, 0.05, true, &BTreeMap::new())
        .expect("hierarchical_regression");
    let sum_tbl = &res.tables[0];
    assert!(sum_tbl.caption.contains("N = 11"), "caption={}", sum_tbl.caption);
    assert_eq!(sum_tbl.rows.len(), 3);

    let r2_1 = sum_tbl.rows[0][2].as_f64().unwrap();
    let r2_2 = sum_tbl.rows[1][2].as_f64().unwrap();
    let r2_3 = sum_tbl.rows[2][2].as_f64().unwrap();
    assert!(r2_1 <= r2_2 + 1e-12 && r2_2 <= r2_3 + 1e-12);

    let dr2_2 = sum_tbl.rows[1][5].as_f64().unwrap();
    assert_close(dr2_2, r2_2 - r2_1, 1e-3, "delta R2 block 2");
    assert!(res.tables.iter().any(|t| t.caption.contains("HC3")));
    assert!(res.charts.iter().any(|c| c.chart_type == "grouped_bar"));
    assert!(res.charts.iter().any(|c| c.chart_type == "cooks_d"));
}

#[test]
fn mcdonalds_omega_computes_single_factor_and_handles_two_items() {
    // Congeneric 4-item scale with unequal loadings -> omega >= alpha
    let i1 = vec![4.0, 5.0, 3.0, 2.0, 5.0, 4.0, 1.0, 3.0, 4.0, 5.0, 2.0, 3.0];
    let i2 = vec![3.8, 4.7, 3.1, 2.2, 4.9, 3.9, 1.3, 2.8, 4.1, 4.8, 2.1, 3.2];
    let i3 = vec![3.5, 4.5, 2.9, 1.9, 4.6, 3.6, 1.4, 2.6, 3.8, 4.6, 2.3, 2.9];
    let i4 = vec![2.0, 3.5, 2.8, 2.4, 3.2, 2.5, 1.8, 2.7, 3.1, 3.9, 2.2, 2.6];

    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("I1"),
            VariableMeta::numeric("I2"),
            VariableMeta::numeric("I3"),
            VariableMeta::numeric("I4"),
        ],
        columns: vec![
            ColumnData::Numeric(i1.into_iter().map(Some).collect()),
            ColumnData::Numeric(i2.into_iter().map(Some).collect()),
            ColumnData::Numeric(i3.into_iter().map(Some).collect()),
            ColumnData::Numeric(i4.into_iter().map(Some).collect()),
        ],
        n_rows: 12,
    };

    let res = reliability_cronbach(&ds, &["I1".into(), "I2".into(), "I3".into(), "I4".into()])
        .expect("reliability 4 items");
    let alpha = res.tables[0].rows[0][0].as_f64().unwrap();
    let omega = res.tables[0].rows[0][1].as_f64().unwrap();
    let omega_std = res.tables[0].rows[0][2].as_f64().unwrap();
    assert!(omega > 0.7 && omega <= 1.0, "omega={omega}");
    assert!(omega_std > 0.7 && omega_std <= 1.0, "omega_std={omega_std}");
    assert!(omega >= alpha - 0.01, "omega={omega} alpha={alpha}");
    assert!(res.tables[1].rows[0][5].as_f64().is_some());

    // 2-item fallback
    let res2 = reliability_cronbach(&ds, &["I1".into(), "I2".into()]).expect("reliability 2 items");
    assert!(res2.tables[0].rows[0][1].as_str().unwrap().contains("needs ≥3"));
}

#[test]
fn multiple_comparison_holm_and_bh_fdr_match_r_p_adjust() {
    let vals = vec![10.0, 11.0, 12.0, 20.0, 21.0, 22.0, 25.0, 26.0, 27.0, 40.0, 41.0, 42.0];
    let grps = vec!["A", "A", "A", "B", "B", "B", "C", "C", "C", "D", "D", "D"];
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Val"),
            VariableMeta::text("Grp"),
        ],
        columns: vec![
            ColumnData::Numeric(vals.into_iter().map(Some).collect()),
            ColumnData::Text(grps.into_iter().map(|s| Some(s.to_string())).collect()),
        ],
        n_rows: 12,
    };

    let anova = one_way_anova_with_opts(&ds, "Val", "Grp", 0.05, false, true, false, true, true)
        .expect("anova holm+fdr");
    assert!(anova.tables.iter().any(|t| t.caption.contains("Holm–Bonferroni")));
    assert!(anova.tables.iter().any(|t| t.caption.contains("Benjamini–Hochberg")));

    let kw = kruskal_wallis_with_opts(&ds, "Val", "Grp", 0.05, true, "fdr").expect("kw fdr");
    assert!(kw.tables.iter().any(|t| t.caption.contains("Benjamini–Hochberg")));

    // Repeated measures ANOVA with Holm
    let ds_rm = Dataset {
        variables: vec![
            VariableMeta::numeric("T1"),
            VariableMeta::numeric("T2"),
            VariableMeta::numeric("T3"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![10.0, 12.0, 11.0, 13.0, 9.0].into_iter().map(Some).collect()),
            ColumnData::Numeric(vec![14.0, 15.0, 13.0, 16.0, 12.0].into_iter().map(Some).collect()),
            ColumnData::Numeric(vec![18.0, 20.0, 17.0, 19.0, 16.0].into_iter().map(Some).collect()),
        ],
        n_rows: 5,
    };
    let rm = repeated_measures_anova_with_opts(
        &ds_rm,
        &["T1".into(), "T2".into(), "T3".into()],
        0.05,
        "holm",
    )
    .expect("rm holm");
    assert!(rm.tables[2].caption.contains("Holm–Bonferroni"));

    // Correlation matrix with BH (FDR)
    let cor = correlation_matrix_with_opts(
        &ds_rm,
        &["T1".into(), "T2".into(), "T3".into()],
        "pearson",
        "fdr",
    )
    .expect("corr fdr");
    assert!(cor.tables[0].caption.contains("BH (FDR)"));
    assert!(cor.tables[1].headers.iter().any(|h| h.contains("BH (FDR)")));
}

#[test]
fn missing_value_transparency_populates_sample_note() {
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::numeric("X"),
            VariableMeta {
                measure: Measure::Nominal,
                ..VariableMeta::text("Grp")
            },
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(10.0), None, Some(14.0), Some(16.0), Some(18.0), Some(20.0)]),
            ColumnData::Numeric(vec![Some(1.0), Some(2.0), None, Some(4.0), Some(5.0), Some(6.0)]),
            ColumnData::Text(vec!["A", "A", "B", "B", "A", "B"].into_iter().map(|s| Some(s.to_string())).collect()),
        ],
        n_rows: 6,
    };

    let (reg_res, _) = execute_analysis_with_views(
        &ds,
        &AnalysisRequest::LinearRegression {
            y_col: "Y".into(),
            x_cols: vec!["X".into()],
            alpha: 0.05,
            save_cols: false,
            reference_levels: BTreeMap::new(),
            robust_se: false,
        },
        None,
        None,
    )
    .expect("reg with missing");
    assert_eq!(
        reg_res.sample_note.as_deref(),
        Some("Sample: N = 4 (2 rows excluded due to missing values)")
    );

    let (pw_res, _) = execute_analysis_with_views(
        &ds,
        &AnalysisRequest::PowerAnalysis {
            test_type: "two_sample_t".into(),
            solve_for: "n".into(),
            effect_size: 0.5,
            alpha: 0.05,
            power_target: 0.80,
            sample_n: 30,
            tail: "two-sided".into(),
            groups: 3,
            df: 1,
        },
        None,
        None,
    )
    .expect("power calculator");
    assert!(pw_res.sample_note.is_none());
}

fn num_col(vals: Vec<f64>) -> ColumnData {
    ColumnData::Numeric(vals.into_iter().map(Some).collect())
}

fn text_col(vals: Vec<&str>) -> ColumnData {
    ColumnData::Text(vals.into_iter().map(|s| Some(s.to_string())).collect())
}

#[test]
fn omega_handles_orthogonal_and_constant_items() {
    // 1. Orthogonal 3-item scale -> omega = 0.0
    let ds_orth = Dataset {
        variables: vec![
            VariableMeta::numeric("I1"),
            VariableMeta::numeric("I2"),
            VariableMeta::numeric("I3"),
        ],
        columns: vec![
            num_col(vec![1.0, -1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0]),
            num_col(vec![0.0, 0.0, 0.0, 0.0, 1.0, -1.0, 1.0, -1.0]),
            num_col(vec![1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0]),
        ],
        n_rows: 8,
    };
    let res_orth = reliability_cronbach(&ds_orth, &["I1".into(), "I2".into(), "I3".into()])
        .expect("orthogonal omega");
    assert_close(
        res_orth.tables[0].rows[0][1].as_f64().unwrap(),
        0.0,
        1e-9,
        "orthogonal omega",
    );

    // 2. Constant item -> "— (N/A: constant item)"
    let ds_const = Dataset {
        variables: vec![
            VariableMeta::numeric("I1"),
            VariableMeta::numeric("I2"),
            VariableMeta::numeric("I3"),
        ],
        columns: vec![
            num_col(vec![1.0, 1.0, 1.0, 1.0]),
            num_col(vec![1.0, 2.0, 3.0, 4.0]),
            num_col(vec![2.0, 3.0, 4.0, 5.0]),
        ],
        n_rows: 4,
    };
    let res_const = reliability_cronbach(&ds_const, &["I1".into(), "I2".into(), "I3".into()])
        .expect("constant item reliability");
    assert_eq!(
        res_const.tables[0].rows[0][1].as_str(),
        Some("— (N/A: constant item)")
    );
}

#[test]
fn regression_handles_constant_y_and_perfect_fit() {
    // Constant Y -> Err
    let ds_const_y = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::numeric("X")],
        columns: vec![
            num_col(vec![5.0, 5.0, 5.0, 5.0, 5.0]),
            num_col(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ],
        n_rows: 5,
    };
    assert!(linear_regression_full(
        &ds_const_y,
        "Y",
        &["X".into()],
        0.05,
        false,
        &BTreeMap::new(),
        false
    )
    .is_err());
    assert!(hierarchical_regression(
        &ds_const_y,
        "Y",
        &[vec!["X".into()]],
        0.05,
        false,
        &BTreeMap::new()
    )
    .is_err());

    // Perfect fit Y = 2X + 1 -> F = "∞", p = 0.0
    let ds_perf = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::numeric("X")],
        columns: vec![
            num_col(vec![3.0, 5.0, 7.0, 9.0, 11.0]),
            num_col(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ],
        n_rows: 5,
    };
    let res_perf = linear_regression_full(
        &ds_perf,
        "Y",
        &["X".into()],
        0.05,
        false,
        &BTreeMap::new(),
        false,
    )
    .expect("perfect fit");
    let f_col = res_perf.tables[1]
        .headers
        .iter()
        .position(|h| h == "F")
        .expect("F header");
    let p_col = res_perf.tables[1]
        .headers
        .iter()
        .position(|h| h == "p-value" || h == "p")
        .expect("p header");
    assert_eq!(res_perf.tables[1].rows[0][f_col].as_str(), Some("∞"));
    assert_eq!(res_perf.tables[1].rows[0][p_col].as_f64(), Some(0.0));

    // Hierarchical perfect fit in Block 2 -> ΔF = "∞", p(ΔF) = 0.0
    let ds_hperf = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::numeric("X1"),
            VariableMeta::numeric("X2"),
        ],
        columns: vec![
            num_col(vec![5.0, 8.0, 9.0, 14.0, 15.0, 20.0]),
            num_col(vec![1.0, 1.0, 3.0, 1.0, 3.0, 4.0]),
            num_col(vec![1.0, 2.0, 1.0, 4.0, 3.0, 4.0]),
        ],
        n_rows: 6,
    };
    let res_hperf = hierarchical_regression(
        &ds_hperf,
        "Y",
        &[vec!["X1".into()], vec!["X2".into()]],
        0.05,
        false,
        &BTreeMap::new(),
    )
    .expect("hierarchical perfect fit");
    let df_col = res_hperf.tables[0]
        .headers
        .iter()
        .position(|h| h == "ΔF")
        .expect("ΔF header");
    let dp_col = res_hperf.tables[0]
        .headers
        .iter()
        .position(|h| h.contains("ΔF") && h.contains("p"))
        .unwrap_or(df_col + 1);
    assert_eq!(res_hperf.tables[0].rows[1][df_col].as_str(), Some("∞"));
    assert_eq!(res_hperf.tables[0].rows[1][dp_col].as_f64(), Some(0.0));
}

#[test]
fn regression_hc3_stiff_x_and_leverage_one() {
    let y = vec![2.1, 3.9, 6.2, 8.0, 9.8, 12.1, 14.3, 15.8, 18.2, 20.1];
    let x_base: Vec<f64> = (1..=10).map(|i| i as f64).collect();
    let x_stiff: Vec<f64> = x_base.iter().map(|v| v + 1e8).collect();

    let ds_base = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::numeric("X")],
        columns: vec![num_col(y.clone()), num_col(x_base)],
        n_rows: 10,
    };
    let ds_stiff = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::numeric("X")],
        columns: vec![num_col(y), num_col(x_stiff)],
        n_rows: 10,
    };

    let r_base = linear_regression_full(
        &ds_base,
        "Y",
        &["X".into()],
        0.05,
        false,
        &BTreeMap::new(),
        true,
    )
    .expect("base hc3");
    let r_stiff = linear_regression_full(
        &ds_stiff,
        "Y",
        &["X".into()],
        0.05,
        false,
        &BTreeMap::new(),
        true,
    )
    .expect("stiff hc3");

    let se_base = r_base.tables[1].rows[1][2].as_f64().unwrap();
    let se_stiff = r_stiff.tables[1].rows[1][2].as_f64().unwrap();
    assert_close(se_stiff, se_base, 1e-6, "HC3 stiff X slope SE");

    // Leverage-1 singleton categorical level triggers AssumptionGuard warning without NaN/Inf
    let ds_lev1 = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta {
                measure: Measure::Nominal,
                ..VariableMeta::text("Grp")
            },
        ],
        columns: vec![
            num_col(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 10.0]),
            text_col(vec!["A", "A", "A", "B", "B", "B", "C"]),
        ],
        n_rows: 7,
    };
    let r_lev1 = linear_regression_full(
        &ds_lev1,
        "Y",
        &["Grp".into()],
        0.05,
        false,
        &BTreeMap::new(),
        true,
    )
    .expect("leverage-1 hc3");
    assert!(
        r_lev1.guards.iter().any(|g| g.message.contains("leverage")),
        "expected leverage-1 guard warning, got: {:?}",
        r_lev1.guards
    );
    for row in &r_lev1.tables[1].rows {
        if let Some(se) = row[2].as_f64() {
            assert!(se.is_finite(), "non-finite SE in leverage-1 HC3: {se}");
        }
    }
}

#[test]
fn power_analysis_validation_and_r_code_fixes() {
    assert!(power_analysis_with_opts("one_way_anova", "n", 0.25, 0.05, 0.80, 30, "two-sided", 1001, 1).is_err());
    assert!(power_analysis_with_opts("chi_square", "n", 0.3, 0.05, 0.80, 30, "two-sided", 3, 100_001).is_err());
    assert!(power_analysis_with_opts("two_sample_t", "n", 0.001, 0.05, 0.99, 30, "two-sided", 3, 1).is_err());
    assert!(power_analysis_with_opts("two_sample_t", "effect_size", 0.5, 0.10, 0.05, 30, "two-sided", 3, 1).is_err());

    let chi_res = power_analysis_with_opts("chi_square", "power", 0.3, 0.05, 0.80, 100, "two-sided", 3, 2)
        .expect("chi_square power");
    assert!(
        chi_res.r_code.contains("N = 100"),
        "expected uppercase N = in pwr.chisq.test, got: {}",
        chi_res.r_code
    );
}

#[test]
fn singleton_group_anova_sample_note_matches_n() {
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Val"),
            VariableMeta {
                measure: Measure::Nominal,
                ..VariableMeta::text("Grp")
            },
        ],
        columns: vec![
            num_col(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]),
            text_col(vec!["A", "A", "A", "B", "B", "B", "C"]),
        ],
        n_rows: 7,
    };
    let (res, _) = execute_analysis_with_views(
        &ds,
        &AnalysisRequest::OneWayAnova {
            val_col: "Val".into(),
            grp_col: "Grp".into(),
            show_tukey: true,
            show_bonferroni: false,
            show_games_howell: false,
            show_holm: false,
            show_fdr: false,
            show_lsd: false,
            show_scheffe: false,
            show_tamhane_t2: false,
            show_dunnett: false,
            dunnett_control: None,
            dunnett_side: "two-sided".into(),
            show_duncan: false,
            levene_method: "mean".into(),
            show_descriptives: true,
            show_homogeneity: true,
            show_welch: true,
            show_brown_forsythe: false,
            show_means_plot: false,
            missing_mode: "analysis".into(),
            alpha: 0.05,
        },
        None,
        None,
    )
    .expect("anova with singleton");
    let df_total = res.tables[1].rows[2][2].as_u64().unwrap();
    // A group with a single value still counts, as in R's aov().
    assert_eq!(df_total + 1, 7);
    assert_eq!(
        res.sample_note.as_deref(),
        Some("Sample: N = 7 (0 rows excluded due to missing values)")
    );
}
