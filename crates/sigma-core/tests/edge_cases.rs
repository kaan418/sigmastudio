use serde_json::json;
use sigma_core::dataset::{ColumnData, Dataset, VarType, VariableMeta};
use sigma_core::io::{read_csv_file, write_csv_file};
use sigma_core::sav::{read_sav_file, write_sav_file};
use sigma_core::stats::{
    correlation_matrix, descriptives, friedman_test, kruskal_wallis_test, linear_regression,
    mann_whitney_test, one_sample_t, one_way_anova, paired_t, partial_correlation,
    probability_calc, two_sample_t, wilcoxon_test,
};
use sigma_core::transform::{compute_variable, filter_indices, recode_column, stack_columns};

#[test]
fn paste_tsv_after_delete_no_infinite_loop() {
    let mut ds = Dataset::new_blank(3, 5); // VAR01..VAR05
    ds.delete_column(1).expect("delete VAR02"); // now 4 cols: VAR01, VAR03, VAR04, VAR05
    let count = ds.paste_tsv(0, 3, "10\t20\t30").expect("paste should not loop");
    assert_eq!(count, 3);
    assert_eq!(ds.variables.len(), 6);
    assert_eq!(ds.variables[4].name, "VAR06");
    assert_eq!(ds.variables[5].name, "VAR07");
}

#[test]
fn update_variable_rejects_duplicate_and_empty_names() {
    let mut ds = Dataset::new_blank(3, 2); // VAR01, VAR02
    let mut dup = ds.variables[1].clone();
    dup.name = "VAR01".into();
    assert!(ds.update_variable(1, dup).is_err());

    let mut empty = ds.variables[1].clone();
    empty.name = "   ".into();
    assert!(ds.update_variable(1, empty).is_err());
}

#[test]
fn probability_calc_guards_invalid_inv_probabilities() {
    for dist in ["normal", "t", "chi2", "f", "binom", "poisson"] {
        for bad_p in [0.0, 1.0, -0.25, 1.5, f64::NAN] {
            let res = probability_calc(dist, "inv", bad_p, &json!({}));
            assert!(
                res.is_err(),
                "expected Err for dist={dist} inv p={bad_p}, got Ok"
            );
        }
        let ok = probability_calc(dist, "inv", 0.05, &json!({}));
        assert!(ok.is_ok(), "expected Ok for dist={dist} inv p=0.05: {ok:?}");
    }
}

#[test]
fn missing_codes_honored_across_tests_and_transforms() {
    let mut ds = Dataset {
        variables: vec![
            VariableMeta::numeric("X"),
            VariableMeta::numeric("Y"),
            VariableMeta::numeric("Z"),
            VariableMeta::text("Grp"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(10.0), Some(12.0), Some(14.0), Some(16.0),
                Some(20.0), Some(22.0), Some(24.0), Some(26.0),
                Some(999.0),
            ]),
            ColumnData::Numeric(vec![
                Some(11.0), Some(14.0), Some(15.0), Some(19.0),
                Some(21.0), Some(25.0), Some(27.0), Some(30.0),
                Some(999.0),
            ]),
            ColumnData::Numeric(vec![
                Some(1.0), Some(2.0), Some(3.0), Some(4.0),
                Some(5.0), Some(6.0), Some(7.0), Some(8.0),
                Some(999.0),
            ]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()),
                Some("B".into()),
            ]),
        ],
        n_rows: 9,
    };
    ds.variables[0].missing_codes = vec!["999".into()];
    ds.variables[1].missing_codes = vec!["999".into()];
    ds.variables[2].missing_codes = vec!["999".into()];

    // Paired t-test must only use 8 pairs (row 8 is 999)
    let pt = paired_t(&ds, "X", "Y", "two-sided", 0.05).expect("paired_t");
    assert_eq!(pt.tables[0].rows[0][1].as_u64(), Some(8));

    // One-Way ANOVA must have N=4 in B (not 5)
    let an = one_way_anova(&ds, "X", "Grp", 0.05, true, true, true).expect("anova");
    assert_eq!(an.tables[0].rows[1][1].as_u64(), Some(4));

    // Partial correlation N=8
    let pc = partial_correlation(&ds, "X", "Y", &["Z".into()], 0.05).expect("pcor");
    assert_eq!(pc.tables[0].rows[0][4].as_u64(), Some(8));

    // Linear regression N=8
    let lr = linear_regression(&ds, "Y", &["X".into()], 0.05, false).expect("linreg");
    assert_eq!(lr.tables[0].rows[0][5].as_u64(), Some(8));

    // Correlation matrix must not be distorted by 999
    let cm = correlation_matrix(&ds, &["X".into(), "Y".into()], "pearson").expect("corr");
    assert!(cm.charts[0].payload["matrix"][0][1].as_f64().unwrap() > 0.95);

    // Nonparametrics: Mann-Whitney, Wilcoxon, Kruskal-Wallis, Friedman must all use 8 valid rows
    let mw = mann_whitney_test(&ds, "X", "Grp", "A", "B", 0.05).expect("mw");
    assert_eq!(mw.tables[0].rows[1][1].as_u64(), Some(4));

    let wx = wilcoxon_test(&ds, "X", "Y", 0.05).expect("wilcoxon");
    assert_eq!(wx.tables[0].rows[0][1].as_u64(), Some(8));

    let kw = kruskal_wallis_test(&ds, "X", "Grp", 0.05, false).expect("kw");
    assert_eq!(kw.tables[0].rows[1][1].as_u64(), Some(4));

    let fr = friedman_test(&ds, &["X".into(), "Y".into(), "Z".into()], 0.05).expect("friedman");
    assert_eq!(fr.tables[1].rows[0][0].as_u64(), Some(8));

    // Stack must skip 999 (8 + 8 = 16 rows, not 18)
    let mut ds_stack = ds.clone();
    let stacked = stack_columns(&mut ds_stack, &["X".into(), "Y".into()], "Val", "Src").expect("stack");
    assert_eq!(stacked, 16);

    // Recode range rule must NOT match missing code 999
    let mut ds_rec = ds.clone();
    recode_column(&mut ds_rec, "X", "X_Rec", "0..1000 -> High").expect("recode");
    let rec_idx = ds_rec.col_index("X_Rec").unwrap();
    assert_eq!(ds_rec.columns[rec_idx].raw_string(8), "");
}

#[test]
fn linear_regression_apa_non_significant_and_svd_stability() {
    // Non-significant model (flat y vs x)
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("X"), VariableMeta::numeric("Y")],
        columns: vec![
            ColumnData::Numeric(vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0), Some(6.0)]),
            ColumnData::Numeric(vec![Some(5.0), Some(7.0), Some(4.0), Some(6.0), Some(5.0), Some(6.0)]),
        ],
        n_rows: 6,
    };
    let res = linear_regression(&ds, "Y", &["X".into()], 0.05, false).expect("linreg");
    assert_eq!(res.reject_h0, Some(false));
    let apa = res.apa.expect("apa present");
    assert!(
        apa.contains("did not significantly predict"),
        "APA must reflect non-significant model, got: {apa}"
    );

    // High-offset ill-conditioned predictor (x = 1e7 + i, y = 2 + 3 * i)
    let xs: Vec<Option<f64>> = (1..=20).map(|i| Some(1e7 + i as f64)).collect();
    let ys: Vec<Option<f64>> = (1..=20).map(|i| Some(2.0 + 3.0 * i as f64 + (i % 2) as f64 * 0.01)).collect();
    let ds_big = Dataset {
        variables: vec![VariableMeta::numeric("X"), VariableMeta::numeric("Y")],
        columns: vec![ColumnData::Numeric(xs), ColumnData::Numeric(ys)],
        n_rows: 20,
    };
    let res_big = linear_regression(&ds_big, "Y", &["X".into()], 0.05, false).expect("svd linreg");
    let slope = res_big.tables[2].rows[1][1].as_f64().unwrap();
    assert!((slope - 3.0).abs() < 1e-2, "SVD slope expected ~3.0, got {slope}");
}

#[test]
fn anova_posthoc_signs_consistent() {
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Val"), VariableMeta::text("Grp")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(10.0), Some(11.0), Some(12.0),
                Some(30.0), Some(31.0), Some(32.0),
                Some(50.0), Some(51.0), Some(52.0),
            ]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()),
                Some("C".into()), Some("C".into()), Some("C".into()),
            ]),
        ],
        n_rows: 9,
    };
    let res = one_way_anova(&ds, "Val", "Grp", 0.05, true, true, true).expect("anova");
    let tukey_diff = res.tables[3].rows[0][2].as_f64().unwrap();
    let bonf_diff = res.tables[4].rows[0][2].as_f64().unwrap();
    let gh_diff = res.tables[5].rows[0][2].as_f64().unwrap();
    // Group A (mean=11) - Group B (mean=31) = -20 across ALL three post-hoc tables
    assert!((tukey_diff + 20.0).abs() < 1e-4, "tukey_diff={tukey_diff}");
    assert!((bonf_diff + 20.0).abs() < 1e-4, "bonf_diff={bonf_diff}");
    assert!((gh_diff + 20.0).abs() < 1e-4, "gh_diff={gh_diff}");
}

#[test]
fn zero_variance_constant_columns_return_clean_error() {
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("C1"),
            VariableMeta::numeric("C2"),
            VariableMeta::text("Grp"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(5.0); 6]),
            ColumnData::Numeric(vec![Some(7.0); 6]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()),
            ]),
        ],
        n_rows: 6,
    };
    assert!(one_sample_t(&ds, "C1", 0.0, "two-sided", 0.05).is_err());
    assert!(two_sample_t(&ds, "C1", "Grp", "A", "B", "two-sided", 0.05).is_err());
    assert!(paired_t(&ds, "C1", "C2", "two-sided", 0.05).is_err());
    assert!(one_way_anova(&ds, "C1", "Grp", 0.05, true, false, false).is_err());
}

#[test]
fn compute_scientific_notation_precedence_and_unknown_fn() {
    let mut ds = Dataset {
        variables: vec![VariableMeta::numeric("X")],
        columns: vec![ColumnData::Numeric(vec![Some(2.0), Some(3.0)])],
        n_rows: 2,
    };
    compute_variable(&mut ds, "Sci", "X * 1e-5").expect("scientific notation");
    let sci = ds.numeric_values("Sci").unwrap();
    assert!((sci[0] - 2e-5).abs() < 1e-12);

    compute_variable(&mut ds, "NegPow", "-2^2").expect("unary power precedence");
    let np = ds.numeric_values("NegPow").unwrap();
    assert!((np[0] + 4.0).abs() < 1e-12, "expected -4, got {}", np[0]);

    compute_variable(&mut ds, "ParenPow", "(-2)^2").expect("paren power");
    let pp = ds.numeric_values("ParenPow").unwrap();
    assert!((pp[0] - 4.0).abs() < 1e-12);

    compute_variable(&mut ds, "NegExp", "2^-3").expect("negative exponent");
    let ne = ds.numeric_values("NegExp").unwrap();
    assert!((ne[0] - 0.125).abs() < 1e-12);

    assert!(
        compute_variable(&mut ds, "BadFn", "sin(X)").is_err(),
        "unknown function must return Err"
    );
}

#[test]
fn filter_not_equal_excludes_missing_cells() {
    let mut ds = Dataset {
        variables: vec![VariableMeta::numeric("Score")],
        columns: vec![ColumnData::Numeric(vec![Some(10.0), Some(20.0), None, Some(999.0)])],
        n_rows: 4,
    };
    ds.variables[0].missing_codes = vec!["999".into()];
    let kept = filter_indices(&ds, "Score", "!=", "10").expect("filter !=");
    assert_eq!(kept, vec![1], "missing and missing_codes must not pass !=");
}

#[test]
fn csv_thousands_separator_and_text_preservation() {
    let tmp = std::env::temp_dir().join("sigmastudio_edge_csv.csv");
    std::fs::write(
        &tmp,
        "Amount,Mixed\n\"1,234.56\",10\n\"2,500.00\",20\n\"3,000.25\",30\n\"4,100.00\",40\n\"5,000.00\",50\n\"6,000.00\",60\n\"7,000.00\",70\n\"8,000.00\",Pending\n",
    )
    .unwrap();
    let ds = read_csv_file(&tmp).expect("read csv");
    let _ = std::fs::remove_file(&tmp);

    // Amount must be Numeric with 1234.56 parsed accurately
    assert_eq!(ds.variables[0].var_type, VarType::Numeric);
    let amts = ds.numeric_values("Amount").unwrap();
    assert!((amts[0] - 1234.56).abs() < 1e-9);

    // Mixed has "Pending" -> must remain Text so "Pending" is not silently wiped
    assert_eq!(ds.variables[1].var_type, VarType::Text);
    assert_eq!(ds.columns[1].raw_string(7), "Pending");

    // Verify write_csv_file roundtrip works too
    let tmp2 = std::env::temp_dir().join("sigmastudio_edge_csv_out.csv");
    write_csv_file(&ds, &tmp2).expect("write csv");
    let _ = std::fs::remove_file(&tmp2);
}

#[test]
fn sav_utf8_missing_codes_and_120_columns_roundtrip() {
    let mut variables = Vec::new();
    let mut columns = Vec::new();
    for i in 1..=120 {
        let mut m = VariableMeta::numeric(format!("Metric_LongPrefix_{i:03}"));
        if i == 1 {
            m.label = "Türkçe ölçüm değeri: şğüöçıŞĞÜÖÇİ".repeat(8); // > 255 bytes UTF-8
            m.missing_codes = vec!["-99".into(), "999".into()];
            m.value_labels.insert("1".into(), "Çok yüksek güvenilirlik ölçeği şğüöçı".repeat(4));
        }
        variables.push(m);
        columns.push(ColumnData::Numeric(vec![Some(i as f64), Some(999.0)]));
    }
    let ds = Dataset {
        variables,
        columns,
        n_rows: 2,
    };
    let tmp = std::env::temp_dir().join("sigmastudio_120cols_utf8.sav");
    write_sav_file(&ds, &tmp).expect("write sav");
    let rt = read_sav_file(&tmp).expect("read sav");
    let _ = std::fs::remove_file(&tmp);

    assert_eq!(rt.variables.len(), 120);
    assert_eq!(rt.variables[0].name, "Metric_LongPrefix_001");
    assert_eq!(rt.variables[119].name, "Metric_LongPrefix_120");
    assert_eq!(rt.variables[0].missing_codes, vec!["-99", "999"]);
    assert!(!rt.variables[0].label.contains('\u{FFFD}'), "UTF-8 label must not be corrupted");
}

#[test]
fn welford_variance_high_offset_accuracy() {
    let base = 10_000_000.0_f64;
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Big")],
        columns: vec![ColumnData::Numeric(vec![
            Some(base + 1.0),
            Some(base + 2.0),
            Some(base + 3.0),
            Some(base + 4.0),
            Some(base + 5.0),
        ])],
        n_rows: 5,
    };
    let res = descriptives(&ds, &["Big".into()]).expect("descriptives");
    let sd_idx = res.tables[0]
        .headers
        .iter()
        .position(|h| h == "SD")
        .expect("SD column");
    // Exact SD of {1,2,3,4,5} = sqrt(2.5) = 1.58113883...
    let sd = res.tables[0].rows[0][sd_idx].as_f64().unwrap();
    assert!((sd - 1.5811).abs() < 1e-4, "expected SD ~1.5811, got {sd}");
}
