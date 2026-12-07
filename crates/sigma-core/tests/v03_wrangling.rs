use sigma_core::dataset::{ColumnData, Dataset, VariableMeta};
use sigma_core::stats::missing_value_pattern;
use sigma_core::transform::{
    clean_text_columns, handle_outliers, remove_duplicates, split_text_column,
};

#[test]
fn missing_value_pattern_complete_and_mixed_codes() {
    // 1. Complete dataset -> decision_tone == "positive"
    let clean_ds = Dataset {
        variables: vec![VariableMeta::numeric("A"), VariableMeta::text("B")],
        columns: vec![
            ColumnData::Numeric(vec![Some(10.0), Some(20.0), Some(30.0)]),
            ColumnData::Text(vec![Some("x".into()), Some("y".into()), Some("z".into())]),
        ],
        n_rows: 3,
    };
    let clean_res = missing_value_pattern(&clean_ds, &[]).expect("complete pattern");
    assert_eq!(clean_res.decision_tone.as_deref(), Some("positive"));
    assert_eq!(clean_res.tables.len(), 2);
    assert_eq!(clean_res.charts.len(), 2);
    assert_eq!(clean_res.charts[1].chart_type, "missing_matrix");

    // 2. Mixed system missing + user missing_codes
    let mut m_num = VariableMeta::numeric("Age");
    m_num.missing_codes = vec!["999".into()];
    let mut m_txt = VariableMeta::text("Region");
    m_txt.missing_codes = vec!["N/A".into()];
    let ds = Dataset {
        variables: vec![m_num, m_txt, VariableMeta::numeric("Score")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(25.0),
                None,
                Some(999.0),
                Some(40.0),
            ]),
            ColumnData::Text(vec![
                Some("North".into()),
                Some("N/A".into()),
                Some("South".into()),
                Some("East".into()),
            ]),
            ColumnData::Numeric(vec![
                Some(80.0),
                Some(85.0),
                Some(90.0),
                Some(95.0),
            ]),
        ],
        n_rows: 4,
    };

    let res = missing_value_pattern(&ds, &[]).expect("mixed missingness");
    // Age has 2 missing (50%), Region has 1 missing (25%), Score has 0 missing (0%) -> warning tone (>=5%)
    assert_eq!(res.decision_tone.as_deref(), Some("warning"));
    let summary_rows = &res.tables[0].rows;
    assert_eq!(summary_rows[0][0], "Age");
    assert_eq!(summary_rows[0][3], 2);
    assert_eq!(summary_rows[0][4], 50.0);
    assert_eq!(summary_rows[0][5], "High (>20%)");
    assert_eq!(summary_rows[1][0], "Region");
    assert_eq!(summary_rows[1][3], 1);
    assert_eq!(summary_rows[2][0], "Score");
    assert_eq!(summary_rows[2][3], 0);
    assert_eq!(summary_rows[2][5], "Complete");

    // Complete cases = 2 (rows 0 and 3), P1 should have 2 rows (Complete Case)
    let pat_rows = &res.tables[1].rows;
    assert_eq!(pat_rows[0][1], 2);
    assert_eq!(pat_rows[0][3], 0);
    assert_eq!(pat_rows[0][4], "None (Complete Case)");
    assert_eq!(res.charts[0].chart_type, "bar");
    assert_eq!(res.charts[1].chart_type, "missing_matrix");
}

#[test]
fn outliers_iqr_flag_and_value_labels() {
    let mut meta = VariableMeta::numeric("Val");
    meta.missing_codes = vec!["999".into()];
    let mut ds = Dataset {
        variables: vec![meta],
        columns: vec![ColumnData::Numeric(vec![
            Some(10.0),
            Some(11.0),
            Some(12.0),
            Some(13.0),
            Some(12.0),
            Some(100.0), // extreme high outlier
            None,
            Some(999.0), // user missing code -> must remain None
        ])],
        n_rows: 8,
    };

    let (cols, cells, rows) =
        handle_outliers(&mut ds, &["Val".into()], "iqr", 1.5, "flag").expect("iqr flag");
    assert_eq!(cols, vec!["OUT_Val"]);
    assert_eq!(cells, 1);
    assert_eq!(rows, 1);
    assert_eq!(ds.variables[1].value_labels.get("0").map(String::as_str), Some("Normal"));
    assert_eq!(ds.variables[1].value_labels.get("1").map(String::as_str), Some("Outlier"));

    if let ColumnData::Numeric(v) = &ds.columns[1] {
        assert_eq!(v[0], Some(0.0));
        assert_eq!(v[5], Some(1.0));
        assert_eq!(v[6], None);
        assert_eq!(v[7], None);
    } else {
        panic!("Expected numeric flag column");
    }
}

#[test]
fn outliers_zscore_filter_remove() {
    let mut ds = Dataset {
        variables: vec![VariableMeta::numeric("X"), VariableMeta::text("Tag")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(10.0),
                Some(10.2),
                Some(9.8),
                Some(10.1),
                Some(9.9),
                Some(10.0),
                Some(10.3),
                Some(9.7),
                Some(50.0), // Z >> 2.0
                None,       // missing must be retained
            ]),
            ColumnData::Text(vec![
                Some("r0".into()),
                Some("r1".into()),
                Some("r2".into()),
                Some("r3".into()),
                Some("r4".into()),
                Some("r5".into()),
                Some("r6".into()),
                Some("r7".into()),
                Some("r8".into()),
                Some("r9".into()),
            ]),
        ],
        n_rows: 10,
    };

    let (_, cells, removed) =
        handle_outliers(&mut ds, &["X".into()], "zscore", 2.0, "filter_remove")
            .expect("zscore filter_remove");
    assert_eq!(cells, 1);
    assert_eq!(removed, 1);
    assert_eq!(ds.n_rows, 9);
    let tags: Vec<_> = ds.labeled_values("Tag").expect("tags");
    assert!(!tags.contains(&Some("r8".into())));
    assert!(tags.contains(&Some("r9".into())));
}

#[test]
fn outliers_mad_set_missing_and_zero_mad_guard() {
    // MAD = 0 -> atomic error before mutation
    let mut zero_ds = Dataset {
        variables: vec![VariableMeta::numeric("Z"), VariableMeta::numeric("Valid")],
        columns: vec![
            ColumnData::Numeric(vec![Some(10.0), Some(11.0), Some(12.0), Some(13.0), Some(100.0)]),
            ColumnData::Numeric(vec![Some(5.0), Some(5.0), Some(5.0), Some(5.0), Some(99.0)]),
        ],
        n_rows: 5,
    };
    let err = handle_outliers(&mut zero_ds, &["Z".into(), "Valid".into()], "mad", 3.5, "set_missing")
        .expect_err("zero MAD must fail atomically");
    assert!(err.contains("MAD is zero"));
    // First column must remain untouched on error
    if let ColumnData::Numeric(v) = &zero_ds.columns[0] {
        assert_eq!(v[4], Some(100.0));
    }

    // Non-zero MAD set_missing
    let mut ds = Dataset {
        variables: vec![VariableMeta::numeric("M")],
        columns: vec![ColumnData::Numeric(vec![
            Some(10.0),
            Some(11.0),
            Some(12.0),
            Some(13.0),
            Some(14.0),
            Some(15.0),
            Some(80.0),
        ])],
        n_rows: 7,
    };
    let (_, cells, rows) =
        handle_outliers(&mut ds, &["M".into()], "mad", 3.5, "set_missing").expect("mad set_missing");
    assert_eq!(cells, 1);
    assert_eq!(rows, 1);
    if let ColumnData::Numeric(v) = &ds.columns[0] {
        assert_eq!(v[6], None);
    }
}

#[test]
fn outliers_iqr_winsorize_clamps_to_fences() {
    let mut ds = Dataset {
        variables: vec![VariableMeta::numeric("W")],
        columns: vec![ColumnData::Numeric(vec![
            Some(-50.0),
            Some(10.0),
            Some(12.0),
            Some(14.0),
            Some(16.0),
            Some(18.0),
            Some(20.0),
            Some(200.0),
        ])],
        n_rows: 8,
    };

    let (_, cells, rows) =
        handle_outliers(&mut ds, &["W".into()], "iqr", 1.5, "winsorize").expect("iqr winsorize");
    assert_eq!(cells, 2);
    assert_eq!(rows, 2);
    if let ColumnData::Numeric(v) = &ds.columns[0] {
        let lo = v[0].expect("clamped lo");
        let hi = v[7].expect("clamped hi");
        assert!(lo > -50.0 && lo < 10.0);
        assert!(hi > 20.0 && hi < 200.0);
    }
}

#[test]
fn clean_text_trim_collapse_case_and_missing_preservation() {
    let mut meta = VariableMeta::text("City");
    meta.missing_codes = vec!["NA".into()];
    let mut ds = Dataset {
        variables: vec![meta, VariableMeta::numeric("Num")],
        columns: vec![
            ColumnData::Text(vec![
                Some("  new   YORK  ".into()),
                Some("SAN   francisco".into()),
                Some("NA".into()),
                None,
            ]),
            ColumnData::Numeric(vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)]),
        ],
        n_rows: 4,
    };

    // Atomic rejection if a numeric column is passed
    assert!(clean_text_columns(&mut ds, &["City".into(), "Num".into()], true, true, "title").is_err());

    let mod_cnt =
        clean_text_columns(&mut ds, &["City".into()], true, true, "title").expect("clean text title");
    assert_eq!(mod_cnt, 2);
    if let ColumnData::Text(v) = &ds.columns[0] {
        assert_eq!(v[0].as_deref(), Some("New York"));
        assert_eq!(v[1].as_deref(), Some("San Francisco"));
        assert_eq!(v[2].as_deref(), Some("NA")); // missing_code untouched
        assert_eq!(v[3], None);
    }

    let mod_upper =
        clean_text_columns(&mut ds, &["City".into()], true, true, "upper").expect("upper");
    assert_eq!(mod_upper, 2);
    if let ColumnData::Text(v) = &ds.columns[0] {
        assert_eq!(v[0].as_deref(), Some("NEW YORK"));
    }
}

#[test]
fn split_text_column_delimiter_max_parts_and_collision_safety() {
    let mut ds = Dataset {
        variables: vec![VariableMeta::text("Full"), VariableMeta::text("Full_Part1")],
        columns: vec![
            ColumnData::Text(vec![
                Some("Alice , Smith , Senior".into()),
                Some("Bob".into()),
                None,
            ]),
            ColumnData::Text(vec![Some("existing".into()), None, None]),
        ],
        n_rows: 3,
    };

    let (created, split_rows) =
        split_text_column(&mut ds, "Full", ",", 2, true).expect("split col");
    assert_eq!(split_rows, 1);
    assert_eq!(created.len(), 2);
    // Must not overwrite existing Full_Part1
    assert_ne!(created[0], "Full_Part1");
    assert_eq!(created[1], "Full_Part2");

    let c1 = ds.col_index(&created[0]).expect("p1");
    let c2 = ds.col_index(&created[1]).expect("p2");
    if let (ColumnData::Text(p1), ColumnData::Text(p2)) = (&ds.columns[c1], &ds.columns[c2]) {
        assert_eq!(p1[0].as_deref(), Some("Alice"));
        assert_eq!(p2[0].as_deref(), Some("Smith , Senior"));
        assert_eq!(p1[1].as_deref(), Some("Bob"));
        assert_eq!(p2[1], None);
        assert_eq!(p1[2], None);
        assert_eq!(p2[2], None);
    } else {
        panic!("Expected Text output columns");
    }
}

#[test]
fn remove_duplicates_full_key_and_missing_codes() {
    let mut m_id = VariableMeta::text("ID");
    m_id.missing_codes = vec!["NA".into()];
    let mut ds = Dataset {
        variables: vec![m_id, VariableMeta::numeric("Score")],
        columns: vec![
            ColumnData::Text(vec![
                Some("A".into()),
                Some("A".into()),
                Some("NA".into()),
                None,
                Some("B".into()),
            ]),
            ColumnData::Numeric(vec![
                Some(10.0),
                Some(10.0),
                Some(20.0),
                Some(20.0),
                Some(30.0),
            ]),
        ],
        n_rows: 5,
    };

    // Row 1 duplicates Row 0 ("A", 10), Row 3 duplicates Row 2 (missing, 20)
    let removed = remove_duplicates(&mut ds, &[]).expect("remove duplicates");
    assert_eq!(removed, 2);
    assert_eq!(ds.n_rows, 3);
}
