use sigma_core::dataset::{ColumnData, Dataset, VariableMeta};
use sigma_core::report::{export_report_docx_rich, export_report_html_rich, ReportItem};
use sigma_core::stats::{
    ancova_one_way, gage_rr_crossed, kaplan_meier_survival, mann_whitney_test, p_chart,
    process_capability, repeated_measures_anova, u_chart, wilcoxon_test, xbar_r_control_chart,
};
use sigma_core::transform::{append_rows, merge_join, reverse_code_likert};
use std::io::Read;

#[test]
fn likert_reverse_code_preserves_missing_and_supports_inplace() {
    let mut meta = VariableMeta::numeric("Q1");
    meta.missing_codes = vec!["99".into()];
    let mut ds = Dataset {
        variables: vec![meta],
        columns: vec![ColumnData::Numeric(vec![
            Some(1.0),
            Some(2.0),
            Some(3.0),
            Some(5.0),
            None,
            Some(99.0),
        ])],
        n_rows: 6,
    };

    // Create new REV_Q1 column on 1..5 Likert scale
    let (created, cnt) = reverse_code_likert(&mut ds, &["Q1".into()], 1.0, 5.0, false)
        .expect("reverse code new col");
    assert_eq!(created, vec!["REV_Q1"]);
    assert_eq!(cnt, 4, "missing and missing_codes must be skipped");
    let rev_idx = ds.col_index("REV_Q1").expect("REV_Q1 exists");
    assert_eq!(ds.valid_numeric_at(rev_idx, 0), Some(5.0));
    assert_eq!(ds.valid_numeric_at(rev_idx, 1), Some(4.0));
    assert_eq!(ds.valid_numeric_at(rev_idx, 2), Some(3.0));
    assert_eq!(ds.valid_numeric_at(rev_idx, 3), Some(1.0));
    assert_eq!(ds.valid_numeric_at(rev_idx, 4), None);
    assert_eq!(ds.valid_numeric_at(rev_idx, 5), None);

    // Reverse in-place back to original 1, 2, 3, 5
    let (touched, cnt2) = reverse_code_likert(&mut ds, &["REV_Q1".into()], 1.0, 5.0, true)
        .expect("reverse code in-place");
    assert_eq!(touched, vec!["REV_Q1"]);
    assert_eq!(cnt2, 4);
    assert_eq!(ds.valid_numeric_at(rev_idx, 0), Some(1.0));
    assert_eq!(ds.valid_numeric_at(rev_idx, 3), Some(5.0));

    // Invalid scale bounds must return Err
    assert!(reverse_code_likert(&mut ds, &["Q1".into()], 5.0, 1.0, false).is_err());
}

#[test]
fn process_capability_matches_exact_scipy_and_aiag_formulas() {
    let vals = vec![10.0, 10.1, 9.9, 10.2, 9.8, 10.0, 10.1, 9.9];
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Dim")],
        columns: vec![ColumnData::Numeric(vals.into_iter().map(Some).collect())],
        n_rows: 8,
    };

    // Individuals mode (subgroup_size = 1)
    let res = process_capability(&ds, "Dim", Some(9.5), Some(10.5), Some(10.0), 1)
        .expect("process capability individuals");
    assert_eq!(res.tables.len(), 3);
    assert_eq!(res.charts.len(), 1);
    assert_eq!(res.charts[0].chart_type, "capability");

    // Table 0: Mean = 10.0, SD_overall = 0.1309, SD_within = 0.1899
    let mean_v = res.tables[0].rows[1][1].as_f64().unwrap();
    let sd_o = res.tables[0].rows[2][1].as_f64().unwrap();
    let sd_w = res.tables[0].rows[3][1].as_f64().unwrap();
    assert!((mean_v - 10.0).abs() < 1e-4);
    assert!((sd_o - 0.1309).abs() < 1e-3, "got sd_o={sd_o}");
    assert!((sd_w - 0.1899).abs() < 1e-3, "got sd_w={sd_w}");

    // Table 1: Cp = 0.8776, Pp = 1.2729, Z.bench (Within) = 2.39, Cpm = Pp
    let cp = res.tables[1].rows[0][1].as_f64().unwrap();
    let pp = res.tables[1].rows[0][3].as_f64().unwrap();
    let cpk = res.tables[1].rows[3][1].as_f64().unwrap();
    let ppk = res.tables[1].rows[3][3].as_f64().unwrap();
    let z_bench_w = res.tables[1].rows[4][1].as_f64().unwrap();
    let cpm = res.tables[1].rows[5][3].as_f64().unwrap();
    assert!((cp - 0.8776).abs() < 1e-3, "got cp={cp}");
    assert!((pp - 1.2729).abs() < 1e-3, "got pp={pp}");
    assert!((cpk - cp).abs() < 1e-4);
    assert!((ppk - pp).abs() < 1e-4);
    assert!((z_bench_w - 2.39).abs() < 0.02, "expected true AIAG Z.bench ~2.39, got {z_bench_w}");
    assert!((cpm - pp).abs() < 1e-4);

    // Subgroup mode (n = 4, 2 subgroups)
    let res_sg = process_capability(&ds, "Dim", Some(9.5), Some(10.5), None, 4)
        .expect("process capability subgroup n=4");
    assert!(res_sg.tables[1].rows[0][1].as_f64().unwrap() > 0.0);

    // Guard rails: no spec limits, inverted limits, or subgroup_size > 10 must return Err
    assert!(process_capability(&ds, "Dim", None, None, None, 1).is_err());
    assert!(process_capability(&ds, "Dim", Some(10.5), Some(9.5), None, 1).is_err());
    assert!(process_capability(&ds, "Dim", Some(9.5), Some(10.5), None, 15).is_err());
}

#[test]
fn xbar_r_control_chart_matches_astm_constants() {
    // 3 subgroups of size 4:
    // SG1: [10, 12, 11, 11] -> mean=11.0, R=2.0
    // SG2: [12, 14, 13, 13] -> mean=13.0, R=2.0
    // SG3: [11, 15, 13, 13] -> mean=13.0, R=4.0
    // Xbar_bar = 37/3 = 12.3333, R_bar = 8/3 = 2.6667
    // n=4: A2=0.729, D3=0.0, D4=2.282
    let vals = vec![
        10.0, 12.0, 11.0, 11.0,
        12.0, 14.0, 13.0, 13.0,
        11.0, 15.0, 13.0, 13.0,
    ];
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("Batch")],
        columns: vec![ColumnData::Numeric(vals.into_iter().map(Some).collect())],
        n_rows: 12,
    };
    let res = xbar_r_control_chart(&ds, "Batch", 4).expect("xbar_r chart");
    assert_eq!(res.charts.len(), 2);
    let cl_x = res.tables[0].rows[0][2].as_f64().unwrap();
    let lcl_x = res.tables[0].rows[0][3].as_f64().unwrap();
    let ucl_x = res.tables[0].rows[0][4].as_f64().unwrap();
    let cl_r = res.tables[0].rows[1][2].as_f64().unwrap();
    let ucl_r = res.tables[0].rows[1][4].as_f64().unwrap();

    let exp_x = 37.0 / 3.0;
    let exp_r = 8.0 / 3.0;
    assert!((cl_x - exp_x).abs() < 1e-3);
    assert!((cl_r - exp_r).abs() < 1e-3);
    assert!((ucl_x - (exp_x + 0.729 * exp_r)).abs() < 1e-3);
    assert!((lcl_x - (exp_x - 0.729 * exp_r)).abs() < 1e-3);
    assert!((ucl_r - (2.282 * exp_r)).abs() < 1e-3);

    // Invalid subgroup sizes must return Err
    assert!(xbar_r_control_chart(&ds, "Batch", 1).is_err());
    assert!(xbar_r_control_chart(&ds, "Batch", 11).is_err());
}

#[test]
fn repeated_measures_anova_matches_scipy_and_greenhouse_geisser() {
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("T1"),
            VariableMeta::numeric("T2"),
            VariableMeta::numeric("T3"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(10.0), Some(14.0), Some(12.0), Some(11.0), Some(15.0), Some(13.0)]),
            ColumnData::Numeric(vec![Some(12.0), Some(16.0), Some(15.0), Some(13.0), Some(19.0), Some(15.0)]),
            ColumnData::Numeric(vec![Some(15.0), Some(20.0), Some(18.0), Some(17.0), Some(22.0), Some(19.0)]),
        ],
        n_rows: 6,
    };

    let res = repeated_measures_anova(&ds, &["T1".into(), "T2".into(), "T3".into()], 0.05)
        .expect("rm anova");
    assert_eq!(res.reject_h0, Some(true));
    assert_eq!(res.tables.len(), 3);

    let ss_c = res.tables[0].rows[0][1].as_f64().unwrap();
    let f_stat = res.tables[0].rows[0][4].as_f64().unwrap();
    let p_val = res.tables[0].rows[0][5].as_f64().unwrap();
    let peta2 = res.tables[0].rows[0][6].as_f64().unwrap();
    let ss_err = res.tables[0].rows[2][1].as_f64().unwrap();
    let df1_gg = res.tables[0].rows[1][2].as_f64().unwrap();

    // Cross-checked against SciPy reference values
    assert!((ss_c - 109.0).abs() < 1e-3);
    assert!((ss_err - 2.3333).abs() < 1e-3);
    assert!((f_stat - 233.5714).abs() < 1e-3, "got F={f_stat}");
    assert!(p_val < 0.0001);
    assert!((peta2 - 0.9790).abs() < 1e-3);
    // df1 = 2, GG epsilon = 0.7903 -> df1_gg ≈ 1.58
    assert!((df1_gg - 1.58).abs() < 0.02, "got df1_gg={df1_gg}");
}

#[test]
fn kaplan_meier_and_logrank_match_exact_mantel_cox() {
    // Group A: (2,1), (4,1), (5,0), (8,1), (10,0), (12,1)
    // Group B: (6,1), (9,0), (11,1), (14,1), (18,0), (20,1)
    let times = vec![2.0, 4.0, 5.0, 8.0, 10.0, 12.0, 6.0, 9.0, 11.0, 14.0, 18.0, 20.0];
    let events = vec![1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
    let groups = vec![
        "A", "A", "A", "A", "A", "A",
        "B", "B", "B", "B", "B", "B",
    ];
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Time"),
            VariableMeta::numeric("Event"),
            VariableMeta::text("Arm"),
        ],
        columns: vec![
            ColumnData::Numeric(times.into_iter().map(Some).collect()),
            ColumnData::Numeric(events.into_iter().map(Some).collect()),
            ColumnData::Text(groups.into_iter().map(|s| Some(s.to_string())).collect()),
        ],
        n_rows: 12,
    };

    let res = kaplan_meier_survival(&ds, "Time", "Event", "1", Some("Arm"), 0.05)
        .expect("kaplan meier with log-rank");
    assert_eq!(res.tables.len(), 3);
    assert_eq!(res.charts[0].chart_type, "km_curve");

    // Log-Rank caption contains exact chi2 = 2.7351 and p = 0.0982
    let cap = &res.tables[1].caption;
    assert!(cap.contains("2.7351"), "expected chi2=2.7351 in '{cap}'");
    assert!(cap.contains("0.0982"), "expected p=0.0982 in '{cap}'");
    assert_eq!(res.reject_h0, Some(false));

    // Terminal event (n_tot == 1) MUST be included in Group B Observed & Expected totals
    let obs_b = res.tables[1].rows[1][1].as_f64().unwrap();
    let exp_b = res.tables[1].rows[1][2].as_f64().unwrap();
    assert!((obs_b - 4.0).abs() < 1e-6, "expected Group B O=4.0, got {obs_b}");
    assert!((exp_b - 5.89).abs() < 0.02, "expected Group B E=5.89, got {exp_b}");

    // Group A median survival = 8.0, Group B median survival = 14.0
    assert_eq!(res.tables[0].rows[0][5].as_f64(), Some(8.0));
    assert_eq!(res.tables[0].rows[1][5].as_f64(), Some(14.0));

    // Negative time must return Err
    let bad_ds = Dataset {
        variables: vec![VariableMeta::numeric("Time"), VariableMeta::numeric("Event")],
        columns: vec![
            ColumnData::Numeric(vec![Some(-1.0), Some(2.0), Some(3.0)]),
            ColumnData::Numeric(vec![Some(1.0), Some(1.0), Some(0.0)]),
        ],
        n_rows: 3,
    };
    assert!(kaplan_meier_survival(&bad_ds, "Time", "Event", "1", None, 0.05).is_err());
}

#[test]
fn rm_anova_zero_variance_shift_dynamic_ci_and_guards() {
    // T2 = T1 + 5.0 exactly for every subject (zero variance difference), T3 adds noise
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("T1"),
            VariableMeta::numeric("T2"),
            VariableMeta::numeric("T3"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(10.0), Some(12.0), Some(14.0), Some(11.0), Some(13.0)]),
            ColumnData::Numeric(vec![Some(15.0), Some(17.0), Some(19.0), Some(16.0), Some(18.0)]),
            ColumnData::Numeric(vec![Some(14.0), Some(20.0), Some(18.0), Some(17.0), Some(22.0)]),
        ],
        n_rows: 5,
    };

    let res = repeated_measures_anova(&ds, &["T1".into(), "T2".into(), "T3".into()], 0.01)
        .expect("rm anova alpha=0.01");
    // Dynamic 99% CI header
    assert_eq!(res.tables[1].headers[5], "99% CI");
    // Error (Greenhouse-Geisser) row exists in Table 0
    assert_eq!(res.tables[0].rows[3][0], "Error (Greenhouse-Geisser)");
    // Pairwise T1 - T2 has constant diff -5.0 -> must be Significant with p = 0.0, t = "-∞"
    assert_eq!(res.tables[2].rows[0][3], "-∞");
    assert_eq!(res.tables[2].rows[0][5].as_f64(), Some(0.0));
    assert_eq!(res.tables[2].rows[0][6], "Significant");

    // Duplicate column & invalid alpha guards
    assert!(repeated_measures_anova(&ds, &["T1".into(), "T1".into()], 0.05).is_err());
    assert!(repeated_measures_anova(&ds, &["T1".into(), "T2".into()], 0.0).is_err());
    assert!(repeated_measures_anova(&ds, &["T1".into(), "T2".into()], 1.0).is_err());
}

#[test]
fn kaplan_meier_zero_events_rank_safe_df_and_dynamic_ci() {
    // 1) All censored (0 events) must produce explicit warning without bogus Log-Rank
    let all_cens = Dataset {
        variables: vec![
            VariableMeta::numeric("Time"),
            VariableMeta::numeric("Event"),
            VariableMeta::text("Arm"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)]),
            ColumnData::Numeric(vec![Some(0.0), Some(0.0), Some(0.0), Some(0.0)]),
            ColumnData::Text(vec![Some("A".into()), Some("A".into()), Some("B".into()), Some("B".into())]),
        ],
        n_rows: 4,
    };
    let r0 = kaplan_meier_survival(&all_cens, "Time", "Event", "1", Some("Arm"), 0.05).expect("0 events");
    assert!(r0.decision.contains("No events matched"));
    assert_eq!(r0.tables.len(), 1);

    // 2) 3 groups where Group C is completely censored before first event -> effective df = 1 (not 2)
    let deg3 = Dataset {
        variables: vec![
            VariableMeta::numeric("Time"),
            VariableMeta::numeric("Event"),
            VariableMeta::text("Arm"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(5.0), Some(10.0), Some(15.0), Some(6.0), Some(12.0), Some(18.0), Some(1.0), Some(2.0)]),
            ColumnData::Numeric(vec![Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(0.0), Some(0.0)]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()),
                Some("C".into()), Some("C".into()),
            ]),
        ],
        n_rows: 8,
    };
    let r3 = kaplan_meier_survival(&deg3, "Time", "Event", "1", Some("Arm"), 0.01).expect("3 groups rank-safe");
    assert!(r3.tables[1].caption.contains("χ²(1)"), "expected effective df=1 in '{}'", r3.tables[1].caption);
    assert_eq!(r3.tables[2].headers[7], "99% CI");
    assert!(kaplan_meier_survival(&deg3, "Time", "Event", "1", None, 1.5).is_err());
}

#[test]
fn likert_atomicity_and_value_label_inversion() {
    let mut m1 = VariableMeta::numeric("Q1");
    m1.value_labels.insert("1".into(), "Strongly Disagree".into());
    m1.value_labels.insert("5".into(), "Strongly Agree".into());
    let m2 = VariableMeta::text("BadCol");
    let mut ds = Dataset {
        variables: vec![m1, m2],
        columns: vec![
            ColumnData::Numeric(vec![Some(1.0), Some(5.0)]),
            ColumnData::Text(vec![Some("abc".into()), Some("def".into())]),
        ],
        n_rows: 2,
    };

    // Atomic rollback check: second column fails, so Q1 must remain untouched
    assert!(reverse_code_likert(&mut ds, &["Q1".into(), "BadCol".into()], 1.0, 5.0, true).is_err());
    assert_eq!(ds.valid_numeric_at(0, 0), Some(1.0));

    // In-place reverse must invert both numeric values and value_labels keys
    reverse_code_likert(&mut ds, &["Q1".into()], 1.0, 5.0, true).expect("in-place ok");
    assert_eq!(ds.valid_numeric_at(0, 0), Some(5.0));
    assert_eq!(ds.variables[0].value_labels.get("5").map(String::as_str), Some("Strongly Disagree"));
    assert_eq!(ds.variables[0].value_labels.get("1").map(String::as_str), Some("Strongly Agree"));
}

#[test]
fn ancova_type3_emm_and_slopes_check() {
    // Two groups with identical covariate slope = 2.0 and true adjusted gap = 10.0 at X_bar = 5.0
    // Group A: X = 1,2,3,4,5 -> Y = 2*X + 10 + small noise
    // Group B: X = 5,6,7,8,9 -> Y = 2*X + 20 + small noise
    let xs = vec![1.0, 2.0, 3.0, 4.0, 5.0, 5.0, 6.0, 7.0, 8.0, 9.0];
    let noise = vec![0.1, -0.2, 0.15, -0.05, 0.0, -0.1, 0.2, -0.15, 0.05, 0.0];
    let mut ys = Vec::new();
    let mut grp = Vec::new();
    for i in 0..10 {
        let base = if i < 5 { 10.0 } else { 20.0 };
        ys.push(Some(base + 2.0 * xs[i] + noise[i]));
        grp.push(Some(if i < 5 { "A".into() } else { "B".into() }));
    }
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::text("Group"),
            VariableMeta::numeric("X"),
        ],
        columns: vec![
            ColumnData::Numeric(ys),
            ColumnData::Text(grp),
            ColumnData::Numeric(xs.into_iter().map(Some).collect()),
        ],
        n_rows: 10,
    };

    let res = ancova_one_way(&ds, "Y", "Group", &["X".into()], 0.05).expect("ancova ok");
    assert_eq!(res.reject_h0, Some(true));
    // Slope should be ~2.0
    let slope_b = res.tables[2].rows[0][2].as_f64().unwrap();
    assert!((slope_b - 2.0).abs() < 0.05, "expected slope ~2.0, got {slope_b}");
    // Adjusted means at X_bar = 5.0: Group A ~ 20.0, Group B ~ 30.0
    let emm_a = res.tables[1].rows[0][3].as_f64().unwrap();
    let emm_b = res.tables[1].rows[1][3].as_f64().unwrap();
    assert!((emm_a - 20.0).abs() < 0.2, "expected EMM_A ~20, got {emm_a}");
    assert!((emm_b - 30.0).abs() < 0.2, "expected EMM_B ~30, got {emm_b}");
    // Homogeneity of slopes should be met (p > 0.05)
    assert_eq!(res.tables[3].rows[0][5], "Met (p ≥ α)");
    assert_eq!(res.charts.len(), 2);
}

#[test]
fn p_chart_and_u_chart_variable_and_constant_limits() {
    // 10 subgroups, subgroup 5 has extreme defect spike
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Def"),
            VariableMeta::numeric("Size"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(2.0), Some(3.0), Some(1.0), Some(2.0), Some(22.0),
                Some(2.0), Some(3.0), Some(2.0), Some(1.0), Some(2.0),
            ]),
            ColumnData::Numeric(vec![
                Some(100.0), Some(120.0), Some(90.0), Some(100.0), Some(100.0),
                Some(110.0), Some(100.0), Some(95.0), Some(105.0), Some(100.0),
            ]),
        ],
        n_rows: 10,
    };

    let pr = p_chart(&ds, "Def", Some("Size"), None).expect("p-chart variable");
    assert_eq!(pr.reject_h0, Some(true));
    assert!(pr.decision.contains("[5]"), "expected OOC at subgroup 5: {}", pr.decision);
    assert_eq!(pr.charts[0].chart_type, "var_control_chart");

    let ur = u_chart(&ds, "Def", None, Some(10.0)).expect("u-chart constant");
    assert_eq!(ur.reject_h0, Some(true));
    assert!(ur.decision.contains("[5]"));

    // Guard: D > n must fail in p-chart
    let bad = Dataset {
        variables: vec![VariableMeta::numeric("D")],
        columns: vec![ColumnData::Numeric(vec![Some(12.0), Some(2.0)])],
        n_rows: 2,
    };
    assert!(p_chart(&bad, "D", None, Some(10.0)).is_err());
}

#[test]
fn gage_rr_crossed_anova_balanced_and_ndc() {
    // 5 Parts x 2 Operators x 2 Replicates = 20 rows; strong part signal, tiny gage error
    let part_base = [10.0, 20.0, 30.0, 40.0, 50.0];
    let mut parts = Vec::new();
    let mut ops = Vec::new();
    let mut meas = Vec::new();
    for (pi, &pb) in part_base.iter().enumerate() {
        for (oi, oname) in ["Op1", "Op2"].iter().enumerate() {
            let op_bias = if oi == 0 { 0.0 } else { 0.05 };
            for rep in 0..2 {
                let rep_err = if rep == 0 { -0.04 } else { 0.04 };
                parts.push(Some(format!("P{}", pi + 1)));
                ops.push(Some((*oname).to_string()));
                meas.push(Some(pb + op_bias + rep_err));
            }
        }
    }
    let ds = Dataset {
        variables: vec![
            VariableMeta::text("Part"),
            VariableMeta::text("Operator"),
            VariableMeta::numeric("Measurement"),
        ],
        columns: vec![
            ColumnData::Text(parts),
            ColumnData::Text(ops),
            ColumnData::Numeric(meas),
        ],
        n_rows: 20,
    };
    let res = gage_rr_crossed(&ds, "Part", "Operator", "Measurement", Some(60.0))
        .expect("gage rr ok");
    // Total Gage R&R %Study Var should be well below 10% and ndc >= 5 -> Acceptable
    let grr_pct_sv = res.tables[0].rows[0][5].as_f64().unwrap();
    assert!(grr_pct_sv < 2.0, "expected very low Gage R&R %SV, got {grr_pct_sv}");
    assert!(res.decision.contains("Acceptable measurement system"));
    assert_eq!(res.tables[0].headers.last().map(String::as_str), Some("%Tolerance"));
    assert_eq!(res.charts.len(), 2);

    // Unbalanced design must error cleanly
    let mut unbal = ds.clone();
    unbal.n_rows = 19;
    assert!(gage_rr_crossed(&unbal, "Part", "Operator", "Measurement", None).is_err());
}

#[test]
fn merge_join_and_append_rows_behavior() {
    let mut left = Dataset {
        variables: vec![VariableMeta::numeric("ID"), VariableMeta::numeric("Score")],
        columns: vec![
            ColumnData::Numeric(vec![Some(1.0), Some(2.0), Some(3.0), None]),
            ColumnData::Numeric(vec![Some(80.0), Some(90.0), Some(70.0), Some(60.0)]),
        ],
        n_rows: 4,
    };
    let right = Dataset {
        variables: vec![
            VariableMeta::numeric("ID"),
            VariableMeta::numeric("Score"), // collides -> Score_2
            VariableMeta::text("Dept"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(2.0), Some(3.0), None]),
            ColumnData::Numeric(vec![Some(95.0), Some(75.0), Some(999.0)]),
            ColumnData::Text(vec![Some("Eng".into()), Some("QA".into()), Some("Bad".into())]),
        ],
        n_rows: 3,
    };

    // Left Join keeps all 4 rows, matches ID=2 and ID=3 only (never matches missing keys!)
    let mut ds_left = left.clone();
    let (rows, matched, added_cols) =
        merge_join(&mut ds_left, &right, "ID", "ID", "left").expect("left join ok");
    assert_eq!((rows, matched, added_cols), (4, 2, 2));
    assert_eq!(ds_left.variables[2].name, "Score_2");
    assert_eq!(ds_left.valid_numeric_at(2, 0), None);
    assert_eq!(ds_left.valid_numeric_at(2, 1), Some(95.0));
    assert_eq!(ds_left.valid_numeric_at(2, 3), None); // missing key never matched

    // Inner Join keeps only matched 2 rows
    let mut ds_inner = left.clone();
    let (rows_i, matched_i, _) =
        merge_join(&mut ds_inner, &right, "ID", "ID", "inner").expect("inner join ok");
    assert_eq!((rows_i, matched_i), (2, 2));

    // Append Rows aligns columns and adds new Dept column
    let (added_r, added_c) = append_rows(&mut left, &right).expect("append ok");
    assert_eq!((added_r, added_c), (3, 1));
    assert_eq!(left.n_rows, 7);
    assert_eq!(left.variables.len(), 3);
}

#[test]
fn report_docx_and_html_embed_png_charts() {
    // Valid 1x1 transparent PNG in base64
    let png_1x1 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("X")],
        columns: vec![ColumnData::Numeric(
            (1..=12).map(|i| Some(10.0 + (i as f64) * 0.1)).collect(),
        )],
        n_rows: 12,
    };
    let analysis = xbar_r_control_chart(&ds, "X", 3).expect("xbar-r ok");
    let item = ReportItem {
        analysis,
        chart_images: vec![Some(png_1x1.to_string()), None],
    };

    let tmp_dir = std::env::temp_dir();
    let docx_path = tmp_dir.join("sigmastudio_v02_chart_test.docx");
    let html_path = tmp_dir.join("sigmastudio_v02_chart_test.html");
    export_report_docx_rich(std::slice::from_ref(&item), &docx_path).expect("docx rich ok");
    export_report_html_rich(std::slice::from_ref(&item), &html_path).expect("html rich ok");

    // Verify DOCX contains embedded PNG media + rels + drawing reference
    let file = std::fs::File::open(&docx_path).expect("open docx");
    let mut archive = zip::ZipArchive::new(file).expect("valid zip");
    assert!(archive.by_name("word/media/chart1.png").is_ok());
    let mut doc_xml = String::new();
    archive
        .by_name("word/document.xml")
        .expect("document.xml")
        .read_to_string(&mut doc_xml)
        .expect("read xml");
    assert!(doc_xml.contains("r:embed=\"rIdImg1\""));
    let mut rels_xml = String::new();
    archive
        .by_name("word/_rels/document.xml.rels")
        .expect("document.xml.rels")
        .read_to_string(&mut rels_xml)
        .expect("read rels");
    assert!(rels_xml.contains("media/chart1.png"));

    // Verify HTML contains embedded data URL
    let html_txt = std::fs::read_to_string(&html_path).expect("read html");
    assert!(html_txt.contains("data:image/png;base64,iVBORw0KGgo"));

    let _ = std::fs::remove_file(&docx_path);
    let _ = std::fs::remove_file(&html_path);
}

#[test]
fn exact_permutation_p_values_for_small_nonparametric_samples() {
    // 1) Mann-Whitney U with n1 = 5, n2 = 5 completely separated -> exact 2-sided p = 2 / C(10,5) = 2/252 = 0.0079365...
    let mw_ds = Dataset {
        variables: vec![VariableMeta::numeric("Val"), VariableMeta::text("Grp")],
        columns: vec![
            ColumnData::Numeric(vec![
                Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0),
                Some(11.0), Some(12.0), Some(13.0), Some(14.0), Some(15.0),
            ]),
            ColumnData::Text(vec![
                Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()), Some("A".into()),
                Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()), Some("B".into()),
            ]),
        ],
        n_rows: 10,
    };
    let mw = mann_whitney_test(&mw_ds, "Val", "Grp", "A", "B", 0.05).expect("mw exact ok");
    let mw_p = mw.tables[1].rows[0][3].as_f64().unwrap();
    assert!((mw_p - (2.0 / 252.0)).abs() < 1e-4, "expected exact p=0.0079, got {mw_p}");
    assert!(mw.tables[1].rows[0][4].as_str().unwrap().contains("Exact"));

    // 2) Wilcoxon Signed-Rank with n = 6 all positive distinct diffs -> exact 2-sided p = 2 / 2^6 = 0.03125
    let wx_ds = Dataset {
        variables: vec![VariableMeta::numeric("Post"), VariableMeta::numeric("Pre")],
        columns: vec![
            ColumnData::Numeric(vec![Some(11.0), Some(13.0), Some(16.0), Some(20.0), Some(25.0), Some(31.0)]),
            ColumnData::Numeric(vec![Some(10.0), Some(11.0), Some(13.0), Some(16.0), Some(20.0), Some(25.0)]),
        ],
        n_rows: 6,
    };
    let wx = wilcoxon_test(&wx_ds, "Post", "Pre", 0.05).expect("wilcoxon exact ok");
    let wx_p = wx.tables[1].rows[0][3].as_f64().unwrap();
    assert!((wx_p - 0.03125).abs() < 1e-4, "expected exact p=0.03125, got {wx_p}");
    assert!(wx.tables[1].rows[0][4].as_str().unwrap().contains("Exact"));
}

#[test]
fn audit_regressions_constant_p_u_charts_and_zero_error_gage_rr() {
    // Constant 1/3 proportion across 12 subgroups must NOT trigger false Nelson Rule 2
    let const_ds = Dataset {
        variables: vec![VariableMeta::numeric("D")],
        columns: vec![ColumnData::Numeric(vec![Some(1.0); 12])],
        n_rows: 12,
    };
    let pr = p_chart(&const_ds, "D", None, Some(3.0)).expect("const p-chart");
    assert_eq!(pr.reject_h0, Some(false));
    assert!(!pr.decision.contains("Nelson Rule 2"));

    let ur = u_chart(&const_ds, "D", None, Some(3.0)).expect("const u-chart");
    assert_eq!(ur.reject_h0, Some(false));
    assert!(!ur.decision.contains("Nelson Rule 2"));

    // Zero-error Gage R&R must output "∞" and p = 0.0 for Part effect (not 0.0 / 1.0)
    let mut parts = Vec::new();
    let mut ops = Vec::new();
    let mut meas = Vec::new();
    for p in 1..=3 {
        for o in ["OpA", "OpB"] {
            for _ in 0..2 {
                parts.push(Some(format!("P{p}")));
                ops.push(Some(o.to_string()));
                meas.push(Some((p * 10) as f64));
            }
        }
    }
    let grr_ds = Dataset {
        variables: vec![
            VariableMeta::text("Part"),
            VariableMeta::text("Operator"),
            VariableMeta::numeric("M"),
        ],
        columns: vec![
            ColumnData::Text(parts),
            ColumnData::Text(ops),
            ColumnData::Numeric(meas),
        ],
        n_rows: 12,
    };
    let grr = gage_rr_crossed(&grr_ds, "Part", "Operator", "M", None).expect("zero-err grr");
    assert_eq!(grr.tables[1].rows[0][4], "∞");
    assert_eq!(grr.tables[1].rows[0][5].as_f64(), Some(0.0));
}

#[test]
fn audit_regressions_ancova_extreme_scale_km_labels_and_likert_missing_preserve() {
    // 1) ANCOVA with 1e10-scale covariate & fractional alpha = 0.025 -> "97.5% CI"
    let xs = vec![1e10, 2e10, 3e10, 4e10, 5e10, 5e10, 6e10, 7e10, 8e10, 9e10];
    let noise = [0.1, -0.2, 0.15, -0.05, 0.0, -0.1, 0.2, -0.15, 0.05, 0.0];
    let ys: Vec<Option<f64>> = (0..10)
        .map(|i| Some((if i < 5 { 10.0 } else { 20.0 }) + 1e-9 * xs[i] + noise[i]))
        .collect();
    let grp: Vec<Option<String>> = (0..10)
        .map(|i| Some(if i < 5 { "A".into() } else { "B".into() }))
        .collect();
    let anc_ds = Dataset {
        variables: vec![
            VariableMeta::numeric("Y"),
            VariableMeta::text("G"),
            VariableMeta::numeric("BigX"),
        ],
        columns: vec![
            ColumnData::Numeric(ys),
            ColumnData::Text(grp),
            ColumnData::Numeric(xs.into_iter().map(Some).collect()),
        ],
        n_rows: 10,
    };
    let anc = ancova_one_way(&anc_ds, "Y", "G", &["BigX".into()], 0.025).expect("ancova big scale");
    assert_eq!(anc.tables[1].headers[5], "97.5% CI");
    assert_eq!(anc.reject_h0, Some(true));

    // 2) Kaplan-Meier matches value_labels for event_val
    let mut ev_meta = VariableMeta::numeric("Status");
    ev_meta.value_labels.insert("1".into(), "Death".into());
    ev_meta.value_labels.insert("0".into(), "Alive".into());
    let km_ds = Dataset {
        variables: vec![VariableMeta::numeric("Time"), ev_meta],
        columns: vec![
            ColumnData::Numeric(vec![Some(2.0), Some(5.0), Some(8.0), Some(10.0)]),
            ColumnData::Numeric(vec![Some(1.0), Some(0.0), Some(1.0), Some(1.0)]),
        ],
        n_rows: 4,
    };
    let km = kaplan_meier_survival(&km_ds, "Time", "Status", "Death", None, 0.05).expect("km label");
    assert_eq!(km.tables[0].rows[0][2], 3);

    // 3) Likert reverse code preserves numeric missing_codes in-place
    let mut q_meta = VariableMeta::numeric("Q1");
    q_meta.missing_codes = vec!["99".into()];
    let mut lk_ds = Dataset {
        variables: vec![q_meta],
        columns: vec![ColumnData::Numeric(vec![Some(1.0), Some(5.0), Some(99.0)])],
        n_rows: 3,
    };
    reverse_code_likert(&mut lk_ds, &["Q1".into()], 1.0, 5.0, true).expect("likert ok");
    assert_eq!(lk_ds.columns[0].raw_string(2), "99");
    assert_eq!(lk_ds.valid_numeric_at(0, 2), None); // still treated as missing
}

#[test]
fn csv_single_comma_thousands_vs_european_decimal_inference() {
    let tmp = std::env::temp_dir();
    let us_path = tmp.join("sigmastudio_us_thousands.csv");
    let eu_path = tmp.join("sigmastudio_eu_decimal.csv");
    std::fs::write(&us_path, "Amount\n500\n\"1,250\"\n\"1,234,567\"\n\"2,500.50\"\n").expect("write us");
    std::fs::write(&eu_path, "Price\n\"1,5\"\n\"1,250\"\n\"2,75\"\n").expect("write eu");

    let us_ds = sigma_core::io::read_csv_file(&us_path).expect("read us csv");
    let us_vals = us_ds.numeric_values("Amount").expect("us vals");
    assert_eq!(us_vals, vec![500.0, 1250.0, 1_234_567.0, 2500.5]);

    let eu_ds = sigma_core::io::read_csv_file(&eu_path).expect("read eu csv");
    let eu_vals = eu_ds.numeric_values("Price").expect("eu vals");
    assert_eq!(eu_vals, vec![1.5, 1.25, 2.75]);

    let _ = std::fs::remove_file(&us_path);
    let _ = std::fs::remove_file(&eu_path);
}

#[test]
fn decision_tone_semantics_and_likert_out_of_range_guard() {
    // 1) Constant in-control p-chart -> "positive"; OOC p-chart -> "danger"
    let ok_ds = Dataset {
        variables: vec![VariableMeta::numeric("D")],
        columns: vec![ColumnData::Numeric(vec![Some(1.0); 10])],
        n_rows: 10,
    };
    let ok_p = p_chart(&ok_ds, "D", None, Some(100.0)).expect("ok p-chart");
    assert_eq!(ok_p.decision_tone.as_deref(), Some("positive"));

    let ooc_ds = Dataset {
        variables: vec![VariableMeta::numeric("D")],
        columns: vec![ColumnData::Numeric(vec![
            Some(1.0), Some(2.0), Some(1.0), Some(25.0), Some(1.0), Some(2.0),
        ])],
        n_rows: 6,
    };
    let ooc_p = p_chart(&ooc_ds, "D", None, Some(100.0)).expect("ooc p-chart");
    assert_eq!(ooc_p.decision_tone.as_deref(), Some("danger"));

    // 2) Likert reverse code rejects unconfigured out-of-range value (55 on 1-5 scale)
    let mut bad_lk = Dataset {
        variables: vec![VariableMeta::numeric("Q1")],
        columns: vec![ColumnData::Numeric(vec![Some(1.0), Some(55.0), Some(5.0)])],
        n_rows: 3,
    };
    let err = reverse_code_likert(&mut bad_lk, &["Q1".into()], 1.0, 5.0, false).unwrap_err();
    assert!(err.contains("outside the [1, 5] scale"), "unexpected err: {err}");
}
