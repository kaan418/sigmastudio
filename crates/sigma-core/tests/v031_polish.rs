use sigma_core::dataset::{ColumnData, Dataset, Measure, VariableMeta};
use sigma_core::pipeline::AnalysisRequest;
use sigma_core::stats::{
    linear_regression, logistic_regression, one_sample_t, two_sample_t, two_sample_t_with_opts,
};

#[test]
fn apa_p_formatting_follows_apa7_no_zero_p_or_leading_zero() {
    // Very small p-value -> must use "p < .001" and never "p = 0.0000"
    let xs: Vec<Option<f64>> = (1..=30).map(|i| Some(100.0 + (i as f64) * 0.2)).collect();
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Score")],
        columns: vec![ColumnData::Numeric(xs)],
        n_rows: 30,
    };
    let res_small = one_sample_t(&ds, "Score", 0.0, "two-sided", 0.05).expect("1-t small p");
    let apa_small = res_small.apa.expect("apa present");
    assert!(
        apa_small.contains("p < .001"),
        "expected APA 7 'p < .001', got: {apa_small}"
    );
    assert!(
        !apa_small.contains("p = 0.0000"),
        "must not emit 'p = 0.0000', got: {apa_small}"
    );

    // Moderate p-value -> must strip leading zero ("p = .xxx", not "p = 0.xxx")
    let mod_xs: Vec<Option<f64>> = vec![
        Some(10.0),
        Some(12.0),
        Some(9.0),
        Some(11.0),
        Some(10.5),
        Some(11.5),
    ];
    let ds_mod = Dataset {
        variables: vec![VariableMeta::numeric("Score")],
        columns: vec![ColumnData::Numeric(mod_xs)],
        n_rows: 6,
    };
    let res_mod = one_sample_t(&ds_mod, "Score", 10.0, "two-sided", 0.05).expect("1-t mod p");
    let apa_mod = res_mod.apa.expect("apa present");
    assert!(
        apa_mod.contains("p = ."),
        "expected leading-zero-free APA p ('p = .xxx'), got: {apa_mod}"
    );
    assert!(
        !apa_mod.contains("p = 0."),
        "must not emit leading zero in APA p, got: {apa_mod}"
    );

    // Linear regression with tiny p-value
    let x: Vec<Option<f64>> = (1..=25).map(|i| Some(i as f64)).collect();
    let y: Vec<Option<f64>> = (1..=25)
        .map(|i| Some(5.0 + 3.0 * (i as f64) + ((i % 3) as f64) * 0.1))
        .collect();
    let ds_reg = Dataset {
        variables: vec![VariableMeta::numeric("X"), VariableMeta::numeric("Y")],
        columns: vec![ColumnData::Numeric(x), ColumnData::Numeric(y)],
        n_rows: 25,
    };
    let reg = linear_regression(&ds_reg, "Y", &["X".into()], 0.05, false).expect("linreg ok");
    let apa_reg = reg.apa.expect("reg apa");
    assert!(
        apa_reg.contains("p < .001"),
        "expected regression APA 'p < .001', got: {apa_reg}"
    );
}

#[test]
fn two_sample_t_defaults_to_welch_and_supports_student_opt_in() {
    // Equal-variance groups: Levene does NOT reject, yet default must still be Welch's t-test
    let vals = vec![
        Some(10.0),
        Some(11.0),
        Some(12.0),
        Some(13.0),
        Some(14.0),
        Some(20.0),
        Some(21.0),
        Some(22.0),
        Some(23.0),
        Some(24.0),
    ];
    let grps = vec![
        "A", "A", "A", "A", "A", "B", "B", "B", "B", "B",
    ]
    .into_iter()
    .map(|s| Some(s.to_string()))
    .collect();
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Val"), VariableMeta::text("Grp")],
        columns: vec![ColumnData::Numeric(vals), ColumnData::Text(grps)],
        n_rows: 10,
    };

    let def_res = two_sample_t(&ds, "Val", "Grp", "A", "B", "two-sided", 0.05).expect("default welch");
    assert!(
        def_res.decision.contains("Welch t-test"),
        "expected Welch decision by default, got: {}",
        def_res.decision
    );
    let def_apa = def_res.apa.expect("apa");
    assert!(
        def_apa.contains("Welch's"),
        "expected Welch's in APA by default, got: {def_apa}"
    );

    let stu_res = two_sample_t_with_opts(&ds, "Val", "Grp", "A", "B", "two-sided", 0.05, true)
        .expect("student opt-in");
    assert!(
        stu_res.decision.contains("Student t-test"),
        "expected Student decision when opted in, got: {}",
        stu_res.decision
    );
    let stu_apa = stu_res.apa.expect("apa");
    assert!(
        stu_apa.contains("Student's"),
        "expected Student's in APA when opted in, got: {stu_apa}"
    );

    // Legacy AnalysisRequest JSON without assume_equal_var must deserialize cleanly to false
    let legacy_json = r#"{
        "kind": "TwoSampleT",
        "val_col": "Val",
        "grp_col": "Grp",
        "g1": "A",
        "g2": "B"
    }"#;
    let parsed: AnalysisRequest =
        serde_json::from_str(legacy_json).expect("legacy TwoSampleT JSON deserializes");
    match parsed {
        AnalysisRequest::TwoSampleT {
            assume_equal_var, ..
        } => assert!(!assume_equal_var),
        other => panic!("unexpected variant: {other:?}"),
    }
}

#[test]
fn regression_guards_warn_on_nominal_and_ordinal_predictors() {
    let mut x_nom = VariableMeta::numeric("RegionCode");
    x_nom.measure = Measure::Nominal;
    let mut x_ord = VariableMeta::numeric("Tier");
    x_ord.measure = Measure::Ordinal;
    let x_scale = VariableMeta::numeric("Age");
    let y_num = VariableMeta::numeric("Spend");
    let y_bin = VariableMeta::numeric("Bought");

    let n = 20usize;
    let col_nom: Vec<Option<f64>> = (0..n).map(|i| Some(((i % 3) + 1) as f64)).collect();
    let col_ord: Vec<Option<f64>> = (0..n).map(|i| Some(((i % 4) + 1) as f64)).collect();
    let col_scale: Vec<Option<f64>> = (0..n).map(|i| Some(20.0 + i as f64)).collect();
    let col_y: Vec<Option<f64>> = (0..n)
        .map(|i| Some(100.0 + 5.0 * (i as f64) + ((i % 3) as f64) * 2.0))
        .collect();
    let col_bin: Vec<Option<f64>> = (0..n).map(|i| Some(if i >= 10 { 1.0 } else { 0.0 })).collect();

    let ds = Dataset {
        variables: vec![x_nom, x_ord, x_scale, y_num, y_bin],
        columns: vec![
            ColumnData::Numeric(col_nom),
            ColumnData::Numeric(col_ord),
            ColumnData::Numeric(col_scale),
            ColumnData::Numeric(col_y),
            ColumnData::Numeric(col_bin),
        ],
        n_rows: n,
    };

    let lin_warn = linear_regression(
        &ds,
        "Spend",
        &["RegionCode".into(), "Tier".into()],
        0.05,
        false,
    )
    .expect("linreg");
    assert!(
        lin_warn
            .guards
            .iter()
            .any(|g| g.assumption == "Categorical Predictor Coding" && g.severity == "info"),
        "expected Categorical Predictor Coding info guard in linear_regression, got: {:?}",
        lin_warn.guards
    );
    assert!(
        lin_warn.tables[2]
            .rows
            .iter()
            .any(|r| r[0].as_str().is_some_and(|s| s.starts_with("RegionCode ["))),
        "expected dummy-coded RegionCode rows in Coefficients table"
    );

    let log_warn =
        logistic_regression(&ds, "Bought", &["RegionCode".into()], 0.05).expect("logreg");
    assert!(
        log_warn
            .guards
            .iter()
            .any(|g| g.assumption == "Categorical Predictor Coding" && g.severity == "info"),
        "expected Categorical Predictor Coding info guard in logistic_regression, got: {:?}",
        log_warn.guards
    );
    assert!(
        log_warn.tables[1]
            .rows
            .iter()
            .any(|r| r[0].as_str().is_some_and(|s| s.starts_with("RegionCode ["))),
        "expected dummy-coded RegionCode rows in Logistic Coefficients table"
    );

    let lin_clean =
        linear_regression(&ds, "Spend", &["Age".into()], 0.05, false).expect("linreg scale");
    assert!(
        !lin_clean
            .guards
            .iter()
            .any(|g| g.assumption == "Categorical Predictor Coding"),
        "Scale predictor must not trigger Categorical Predictor Coding guard"
    );
}
