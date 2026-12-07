use sigma_core::dataset::{ColumnData, Dataset, VariableMeta};
use sigma_core::stats::{
    ancova_one_way, chi_square_crosstab, correlation_matrix, linear_regression,
    one_sample_t, one_way_anova, paired_t, repeated_measures_anova, two_sample_t,
};

#[test]
fn two_sample_t_non_normal_triggers_mann_whitney_guard() {
    // Skewed/bimodal group A vs normal-ish group B
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Score"), VariableMeta::text("Grp")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0),
                Some(1.0), Some(1.0), Some(2.0), Some(50.0), Some(200.0),
                Some(10.0), Some(12.0), Some(14.0), Some(16.0), Some(18.0),
                Some(20.0), Some(22.0), Some(24.0), Some(26.0), Some(28.0),
            ]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()),
                Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()),
                Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()),
            ]),
        ],
        n_rows: 20,
    };

    let res = two_sample_t(&ds, "Score", "Grp", "A", "B", "two-sided", 0.05)
        .expect("two_sample_t skewed");
    let norm_guard = res
        .guards
        .iter()
        .find(|g| g.assumption.contains("Normality"))
        .expect("should trigger Normality guard");
    assert_eq!(norm_guard.severity, "warning");
    assert_eq!(norm_guard.action_label.as_deref(), Some("Run Mann-Whitney U (1-Click)"));
    let req = norm_guard.action_request.as_ref().expect("action_request");
    assert_eq!(req["kind"], "MannWhitney");
    assert_eq!(req["val_col"], "Score");
    assert_eq!(req["grp_col"], "Grp");

    // Symmetric bell-like groups must NOT trigger Normality warning
    let normal_ds = Dataset {
        variables: vec![VariableMeta::numeric("Score"), VariableMeta::text("Grp")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(8.0), Some(9.2), Some(9.8), Some(10.0), Some(10.2), Some(10.8), Some(12.0),
                Some(18.0), Some(19.2), Some(19.8), Some(20.0), Some(20.2), Some(20.8), Some(22.0),
            ]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()),
            ]),
        ],
        n_rows: 14,
    };
    let clean = two_sample_t(&normal_ds, "Score", "Grp", "A", "B", "two-sided", 0.05)
        .expect("two_sample_t normal");
    assert!(
        !clean.guards.iter().any(|g| g.assumption.contains("Normality")),
        "normal groups should not trigger normality warning: {:?}",
        clean.guards
    );
}

#[test]
fn paired_t_non_normal_diff_triggers_wilcoxon_guard() {
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Pre"), VariableMeta::numeric("Post")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(10.0), Some(10.0), Some(10.0), Some(10.0),
                Some(10.0), Some(10.0), Some(10.0), Some(10.0), Some(10.0), Some(10.0),
            ]),
            ColumnData::Numeric(vec![
                Some(10.0), Some(10.0), Some(10.0), Some(10.0),
                Some(10.0), Some(10.0), Some(10.0), Some(11.0), Some(50.0), Some(150.0),
            ]),
        ],
        n_rows: 10,
    };
    let res = paired_t(&ds, "Pre", "Post", "two-sided", 0.05).expect("paired_t");
    let g = res.guards.iter().find(|g| g.assumption.contains("Normality")).expect("paired normality guard");
    assert_eq!(g.action_request.as_ref().expect("req")["kind"], "Wilcoxon");
}

#[test]
fn one_way_anova_non_normal_triggers_kruskal_wallis_guard() {
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::text("G")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(500.0),
                Some(10.0), Some(10.0), Some(10.1), Some(10.0), Some(10.1), Some(10.0),
                Some(20.0), Some(20.1), Some(20.0), Some(20.1), Some(20.0), Some(20.1),
            ]),
            ColumnData::Text(vec![
                Some("G1".into()), Some("G1".into()), Some("G1".into()), Some("G1".into()), Some("G1".into()), Some("G1".into()),
                Some("G2".into()), Some("G2".into()), Some("G2".into()), Some("G2".into()), Some("G2".into()), Some("G2".into()),
                Some("G3".into()), Some("G3".into()), Some("G3".into()), Some("G3".into()), Some("G3".into()), Some("G3".into()),
            ]),
        ],
        n_rows: 18,
    };
    let res = one_way_anova(&ds, "Y", "G", 0.05, true, false, true).expect("anova");
    let g = res.guards.iter().find(|g| g.assumption.contains("Normality")).expect("anova normality guard");
    assert_eq!(g.action_request.as_ref().expect("req")["kind"], "KruskalWallis");

    // Distinct spreads with enough observations trigger Levene's variance guard
    let het_ds = Dataset {
        variables: vec![VariableMeta::numeric("Y"), VariableMeta::text("G")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(1.0), Some(50.0), Some(120.0), Some(210.0), Some(340.0), Some(500.0),
                Some(10.0), Some(10.1), Some(10.2), Some(9.9), Some(10.0), Some(10.1),
                Some(20.0), Some(20.1), Some(19.9), Some(20.0), Some(20.2), Some(19.8),
            ]),
            ColumnData::Text(vec![
                Some("G1".into()), Some("G1".into()), Some("G1".into()), Some("G1".into()), Some("G1".into()), Some("G1".into()),
                Some("G2".into()), Some("G2".into()), Some("G2".into()), Some("G2".into()), Some("G2".into()), Some("G2".into()),
                Some("G3".into()), Some("G3".into()), Some("G3".into()), Some("G3".into()), Some("G3".into()), Some("G3".into()),
            ]),
        ],
        n_rows: 18,
    };
    let het_res = one_way_anova(&het_ds, "Y", "G", 0.05, true, false, true).expect("het anova");
    assert!(het_res.guards.iter().any(|g| g.assumption.contains("Levene")));
}

#[test]
fn repeated_anova_non_normal_triggers_friedman_and_wilcoxon_guards() {
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("T1"),
            VariableMeta::numeric("T2"),
            VariableMeta::numeric("T3"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(50.0), Some(200.0),
            ]),
            ColumnData::Numeric(vec![
                Some(5.0), Some(5.0), Some(5.0), Some(5.0), Some(5.0), Some(6.0), Some(60.0), Some(250.0),
            ]),
            ColumnData::Numeric(vec![
                Some(8.0), Some(9.0), Some(10.0), Some(11.0), Some(12.0), Some(13.0), Some(14.0), Some(15.0),
            ]),
        ],
        n_rows: 8,
    };

    // k = 3 -> Friedman suggestion
    let res3 = repeated_measures_anova(&ds, &["T1".into(), "T2".into(), "T3".into()], 0.05)
        .expect("rm anova 3");
    let g3 = res3.guards.iter().find(|g| g.assumption.contains("Normality")).expect("rm3 normality guard");
    assert_eq!(g3.action_request.as_ref().expect("req")["kind"], "Friedman");

    // k = 2 -> Wilcoxon suggestion
    let res2 = repeated_measures_anova(&ds, &["T1".into(), "T3".into()], 0.05)
        .expect("rm anova 2");
    let g2 = res2.guards.iter().find(|g| g.assumption.contains("Normality")).expect("rm2 normality guard");
    assert_eq!(g2.action_request.as_ref().expect("req")["kind"], "Wilcoxon");
}

#[test]
fn pearson_correlation_non_normal_triggers_spearman_guard() {
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("X"), VariableMeta::numeric("Y")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(2.0), Some(100.0), Some(500.0),
            ]),
            ColumnData::Numeric(vec![
                Some(10.0), Some(12.0), Some(14.0), Some(16.0), Some(18.0), Some(20.0), Some(22.0), Some(24.0), Some(26.0),
            ]),
        ],
        n_rows: 9,
    };
    let pearson = correlation_matrix(&ds, &["X".into(), "Y".into()], "pearson").expect("pearson");
    let g = pearson.guards.iter().find(|g| g.assumption.contains("Normality")).expect("pearson normality guard");
    assert_eq!(g.action_request.as_ref().expect("req")["kind"], "Correlation");
    assert_eq!(g.action_request.as_ref().expect("req")["method"], "spearman");

    let spearman = correlation_matrix(&ds, &["X".into(), "Y".into()], "spearman").expect("spearman");
    assert!(spearman.guards.is_empty());
}

#[test]
fn one_sample_t_non_normal_triggers_normality_guard() {
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("V")],
        columns: vec![ColumnData::Numeric(vec![
            Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(2.0), Some(80.0), Some(300.0),
        ])],
        n_rows: 9,
    };
    let res = one_sample_t(&ds, "V", 10.0, "two-sided", 0.05).expect("one_sample_t");
    let g = res.guards.iter().find(|g| g.assumption.contains("Normality")).expect("one_sample normality guard");
    assert_eq!(g.action_request.as_ref().expect("req")["kind"], "Normality");
}

#[test]
fn linear_regression_vif_and_residual_normality_guards() {
    // High multicollinearity (X2 ≈ 2*X1) + duplicate predictor rows so OLS cannot absorb the single outlier
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::numeric("X1"),
            VariableMeta::numeric("X2"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(2.0), Some(2.0), Some(4.0), Some(4.0), Some(6.0),
                Some(6.0), Some(6.0), Some(180.0), Some(8.0), Some(10.0),
            ]),
            ColumnData::Numeric(vec![
                Some(1.0), Some(1.0), Some(2.0), Some(2.0), Some(3.0),
                Some(3.0), Some(3.0), Some(3.0), Some(4.0), Some(5.0),
            ]),
            ColumnData::Numeric(vec![
                Some(2.001), Some(2.001), Some(3.999), Some(3.999), Some(6.002),
                Some(6.002), Some(6.002), Some(6.002), Some(7.998), Some(10.001),
            ]),
        ],
        n_rows: 10,
    };
    let res = linear_regression(&ds, "Y", &["X1".into(), "X2".into()], 0.05, false).expect("regression");
    assert!(res.guards.iter().any(|g| g.assumption.contains("Multicollinearity") && g.severity == "warning"));
    assert!(res.guards.iter().any(|g| g.assumption.contains("Residual Normality") && g.severity == "warning"));
}

#[test]
fn chisquare_expected_counts_and_ancova_slopes_guards() {
    // Sparse 2x2 table -> Cochran warning
    let chi_ds = Dataset {
        variables: vec![VariableMeta::text("R"), VariableMeta::text("C")],
        columns: vec![
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("B".into()), Some("B".into()), Some("B".into()),
            ]),
            ColumnData::Text(vec![
                Some("Yes".into()), Some("No".into()), Some("Yes".into()), Some("No".into()), Some("No".into()),
            ]),
        ],
        n_rows: 5,
    };
    let chi_res = chi_square_crosstab(&chi_ds, "R", "C", 0.05, true).expect("chi2");
    assert!(chi_res.guards.iter().any(|g| g.assumption.contains("Cochran") && g.severity == "warning"));

    // ANCOVA with heterogeneous slopes (opposite signs between groups + realistic noise so MS_error > 0)
    let anc_ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::text("G"),
            VariableMeta::numeric("Cov"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(10.2), Some(19.7), Some(30.4), Some(39.8), Some(50.1),
                Some(49.8), Some(40.3), Some(29.7), Some(20.2), Some(9.9),
            ]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()),
            ]),
            ColumnData::Numeric(vec![
                Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0),
                Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0),
            ]),
        ],
        n_rows: 10,
    };
    let anc_res = ancova_one_way(&anc_ds, "Y", "G", &["Cov".into()], 0.05).expect("ancova");
    assert!(anc_res.guards.iter().any(|g| g.assumption.contains("Homogeneity of Regression Slopes") && g.severity == "warning"));
}
