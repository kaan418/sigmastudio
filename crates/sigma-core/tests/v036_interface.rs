//! v0.3.6: Clear semantics, category order, one-tailed wording, measurement-level warning.

use sigma_core::dataset::{compare_levels, ClearScope, ColumnData, Dataset, Measure, VariableMeta};
use sigma_core::pipeline::{execute_analysis_with_views, AnalysisRequest};
use sigma_core::stats::AnalysisResult;

fn sheet() -> Dataset {
    Dataset {
        variables: vec![VariableMeta::numeric("Puan"), VariableMeta::text("Sehir")],
        columns: vec![
            ColumnData::Numeric((1..=6).map(|v| Some(f64::from(v))).collect()),
            ColumnData::Text(["Muğla", "İzmir", "Çorum", "Muğla", "İzmir", "Çorum"].iter().map(|s| Some(s.to_string())).collect()),
        ],
        n_rows: 6,
    }
}

fn run(ds: &Dataset, req: serde_json::Value) -> AnalysisResult {
    let req: AnalysisRequest = serde_json::from_value(req).expect("request");
    execute_analysis_with_views(ds, &req, None, None).expect("analysis").0
}

fn check_shape(ds: &Dataset, rows: usize, cols: usize) {
    assert_eq!((ds.n_rows, ds.variables.len(), ds.columns.len()), (rows, cols, cols));
    assert!(ds.columns.iter().all(|c| c.len() == rows));
}

#[test]
fn clearing_whole_rows_and_variables_releases_them() {
    let mut ds = sheet();
    assert!(ds.clear_selection(1, 0, 2, 1, ClearScope::Rows).unwrap());
    check_shape(&ds, 4, 2);
    assert_eq!(ds.columns[0].raw_string(1), "4");

    // Reaches into unused rows, and starts beyond the data
    assert!(ds.clear_selection(3, 0, 60, 1, ClearScope::Rows).unwrap());
    check_shape(&ds, 3, 2);
    assert!(!ds.clear_selection(3, 0, 5, 1, ClearScope::Rows).unwrap());

    assert!(ds.clear_selection(0, 0, 2, 0, ClearScope::Cols).unwrap());
    check_shape(&ds, 3, 1);
    assert_eq!(ds.variables[0].name, "Sehir");
    assert!(ds.clear_selection(0, 0, 2, 0, ClearScope::Cols).unwrap());
    check_shape(&ds, 0, 0);

    let mut all = sheet();
    assert!(all.clear_selection(0, 0, 5, 1, ClearScope::All).unwrap());
    check_shape(&all, 0, 0);
}

#[test]
fn clearing_cells_only_empties_them() {
    let mut ds = sheet();
    assert!(ds.clear_selection(1, 0, 2, 0, ClearScope::Cells).unwrap());
    check_shape(&ds, 6, 2);
    assert_eq!(ds.columns[0].raw_string(1), "");
    assert_eq!(ds.columns[1].raw_string(1), "İzmir");

    // The whole first column, marked cell by cell: the variable itself stays
    assert!(ds.clear_selection(0, 0, 5, 0, ClearScope::Cells).unwrap());
    check_shape(&ds, 6, 2);

    // One variable: a single cell is not a whole case
    let mut one = Dataset {
        variables: vec![VariableMeta::numeric("X")],
        columns: vec![ColumnData::Numeric(vec![Some(1.0), Some(2.0), Some(3.0)])],
        n_rows: 3,
    };
    assert!(one.clear_selection(1, 0, 1, 0, ClearScope::Cells).unwrap());
    check_shape(&one, 3, 1);
}

#[test]
fn clearing_a_stray_cell_releases_the_rows_and_variables_it_created() {
    let mut ds = sheet();
    ds.set_cell(9, 4, "7").unwrap();
    check_shape(&ds, 10, 5);
    assert!(ds.clear_selection(9, 4, 9, 4, ClearScope::Cells).unwrap());
    check_shape(&ds, 6, 2);

    // Also when blank slots already followed the cleared cell
    ds.set_cell(9, 4, "7").unwrap();
    ds.set_cell(7, 3, "8").unwrap();
    ds.clear_selection(9, 4, 9, 4, ClearScope::Cells).unwrap();
    check_shape(&ds, 8, 4);
    ds.add_rows(2);
    ds.clear_selection(7, 3, 7, 3, ClearScope::Cells).unwrap();
    check_shape(&ds, 6, 2);

    // A blank variable the user set up is kept
    ds.set_cell(0, 2, "1").unwrap();
    ds.variables[2].measure = Measure::Ordinal;
    ds.clear_selection(0, 2, 0, 2, ClearScope::Cells).unwrap();
    check_shape(&ds, 6, 3);
    ds.clear_selection(0, 2, 0, 2, ClearScope::Cols).unwrap();
    ds.add_column("Not".into(), sigma_core::dataset::VarType::Numeric).unwrap();
    ds.set_cell(0, 2, "1").unwrap();
    assert!(ds.clear_selection(0, 2, 0, 2, ClearScope::Cells).unwrap());
    check_shape(&ds, 6, 3);
}

#[test]
fn groups_follow_the_turkish_alphabet_and_numbers_their_value() {
    let ds = sheet();
    let names: Vec<String> = ds.unique_groups("Sehir").unwrap().into_iter().map(|g| g.0).collect();
    assert_eq!(names, ["Çorum", "İzmir", "Muğla"]);
    let split: Vec<String> = ds.split_by_column("Sehir").unwrap().into_iter().map(|g| g.0).collect();
    assert_eq!(split, ["Çorum", "İzmir", "Muğla"]);

    let anova = run(&ds, serde_json::json!({"kind": "OneWayAnova", "val_col": "Puan", "grp_col": "Sehir"}));
    let first: Vec<&str> = anova.tables[0].rows.iter().filter_map(|r| r[0].as_str()).take(3).collect();
    assert_eq!(first, ["Çorum", "İzmir", "Muğla"]);

    let mut codes = vec!["10", "2", "1", "B", "a"];
    codes.sort_by(|a, b| compare_levels(a, b));
    assert_eq!(codes, ["1", "2", "10", "a", "B"]);
}

#[test]
fn one_tailed_tests_name_the_tested_direction() {
    let ds = sheet();
    let sum = |test: &str, alt: &str, mut p: serde_json::Value| {
        p["alternative"] = serde_json::json!(alt);
        run(&ds, serde_json::json!({"kind": "SummarizedTest", "test_type": test, "params": p}))
    };
    let cases = [
        ("one_proportion", serde_json::json!({"x": 80, "n": 100, "p0": 0.5}), "The proportion was significantly greater than p₀ = 0.5 (one-tailed)."),
        ("two_proportions", serde_json::json!({"x1": 80, "n1": 100, "x2": 40, "n2": 100}), "The proportion in group 1 was significantly greater than the proportion in group 2 (one-tailed)."),
        ("one_variance", serde_json::json!({"n": 40, "sd": 9.0, "sigma0": 5.0}), "The variance was significantly greater than σ₀² = 25 (one-tailed)."),
        ("one_sample_t", serde_json::json!({"n": 40, "mean": 9.0, "sd": 2.0, "mu0": 5.0}), "The mean was significantly greater than μ₀ = 5 (one-tailed)."),
        ("one_sample_z", serde_json::json!({"n": 40, "mean": 9.0, "sigma": 2.0, "mu0": 5.0}), "The mean was significantly greater than μ₀ = 5 (one-tailed)."),
        ("two_sample_t", serde_json::json!({"n1": 40, "mean1": 9.0, "sd1": 2.0, "n2": 40, "mean2": 5.0, "sd2": 2.0}), "The mean of group 1 was significantly greater than the mean of group 2 (one-tailed)."),
    ];
    for (test, params, want) in cases {
        let up = sum(test, "greater", params.clone());
        assert!(up.apa.as_deref().unwrap().ends_with(want), "{test}: {:?}", up.apa);
        assert!(up.decision.ends_with(want), "{test}: {}", up.decision);
        let down = sum(test, "less", params.clone());
        let not = want.replace("was significantly greater", "was not significantly lower");
        assert!(down.apa.as_deref().unwrap().ends_with(&not), "{test}: {:?}", down.apa);
        let two = sum(test, "two-sided", params);
        assert!(!two.apa.unwrap().contains("one-tailed") && !two.decision.contains("one-tailed"));
    }

    // Raw-data version names the real groups
    let raw = run(&ds, serde_json::json!({"kind": "TwoProportionsCol", "column": "Puan", "success_val": "1",
        "grp_col": "Sehir", "g1": "Muğla", "g2": "İzmir", "alternative": "greater"}));
    assert!(raw.apa.as_deref().unwrap().contains("Muğla") && raw.decision.contains("İzmir"), "{:?}", raw.apa);
}

#[test]
fn nominal_dependent_variable_is_flagged() {
    let mut ds = sheet();
    let req = serde_json::json!({"kind": "OneWayAnova", "val_col": "Puan", "grp_col": "Sehir"});
    let level = |r: &AnalysisResult| r.guards.iter().any(|g| g.assumption == "Measurement Level");
    assert!(!level(&run(&ds, req.clone())));
    ds.variables[0].measure = Measure::Nominal;
    assert!(level(&run(&ds, req)));
}

#[test]
fn mixed_model_labels_information_criteria_by_method() {
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("y"), VariableMeta::text("g")],
        columns: vec![
            ColumnData::Numeric([4.1, 5.0, 4.7, 8.2, 7.9, 8.8, 6.1, 6.6, 5.9].iter().map(|v| Some(*v)).collect()),
            ColumnData::Text(["a", "a", "a", "b", "b", "b", "c", "c", "c"].iter().map(|s| Some(s.to_string())).collect()),
        ],
        n_rows: 9,
    };
    for (reml, name) in [(true, "REML"), (false, "ML")] {
        let r = run(&ds, serde_json::json!({"kind": "MixedModel", "y_col": "y", "x_cols": [], "grp_col": "g", "reml": reml}));
        let get = |k: &str| {
            r.tables[0].rows.iter().find(|row| row[0] == k).unwrap_or_else(|| panic!("{k}"))[1].as_f64().unwrap()
        };
        // 3 parameters: intercept, group variance, residual variance
        let want = -2.0 * get("Log-Likelihood") + 6.0;
        assert!((get(&format!("AIC ({name})")) - want).abs() < 1e-3);
    }
}

fn from_csv(text: &str) -> Dataset {
    sigma_core::io::read_csv_str(text).unwrap()
}

#[test]
fn charts_say_how_many_rows_are_left_out() {
    let ds = from_csv("x,y,g\n1,2,a\n2,,a\n3,5,b\n,6,b\n5,9,\n6,11,b\n7,12,a\n");
    let note = |g: &str, y: Option<&str>, grp: Option<&str>, x: &str| {
        run(&ds, serde_json::json!({"kind": "Graph", "graph_type": g, "x_col": x, "y_col": y, "grp_col": grp})).sample_note.unwrap()
    };
    for g in ["histogram", "dotplot", "pp_plot", "qq_plot"] {
        assert_eq!(note(g, None, None, "x"), "Sample: N = 6 (1 row excluded due to missing values)", "{g}");
    }
    assert!(note("boxplot", None, None, "x").contains("N = 6 (1 "));
    assert!(note("boxplot", None, Some("g"), "x").contains("N = 5 (2 "));
    assert!(note("interval_plot", None, Some("g"), "x").contains("N = 5 (2 "));
    assert!(note("scatter", Some("y"), None, "x").contains("N = 5 (2 "));
    assert!(note("bar", Some("y"), None, "g").contains("N = 5 (2 "));
    assert!(note("bar", None, None, "g").contains("N = 6 (1 "));
    assert!(note("pareto", None, None, "g").contains("N = 6 (1 "));
    // The note and the chart count the same rows
    let r = run(&ds, serde_json::json!({"kind": "Graph", "graph_type": "scatter", "x_col": "x", "y_col": "y"}));
    assert!(r.decision.starts_with("N = 5 pairs"), "{}", r.decision);
}

#[test]
fn interval_plot_names_groups_with_one_value() {
    let ds = from_csv("x,g\n1,a\n2,a\n3,b\n4,c\n6,c\n");
    let r = run(&ds, serde_json::json!({"kind": "Graph", "graph_type": "interval_plot", "x_col": "x", "grp_col": "g"}));
    assert!(r.decision.ends_with("Not shown, because one value gives no interval: b."), "{}", r.decision);
}

#[test]
fn a_score_column_as_group_is_flagged() {
    let flagged = |csv: &str, kind: &str| {
        run(&from_csv(csv), serde_json::json!({"kind": kind, "val_col": "A", "grp_col": "B"}))
            .guards
            .iter()
            .any(|g| g.assumption == "Grouping Variable" && g.message.contains("Stack Columns"))
    };
    let scores = "A,B\n62,69\n68,61\n55,75\n71,69\n66,58\n74,61\n";
    let codes = "A,B\n62,1\n68,1\n55,2\n71,2\n66,3\n74,3\n";
    let doses = "A,B\n62,0.5\n68,0.5\n55,1\n71,1\n66,1\n74,2\n70,2\n61,2\n59,4\n";
    let names = "A,B\n62,a\n68,b\n55,c\n71,d\n66,e\n74,e\n";
    for kind in ["OneWayAnova", "KruskalWallis"] {
        assert!(flagged(scores, kind), "{kind}");
        for fine in [codes, doses, names] {
            assert!(!flagged(fine, kind), "{kind}: {fine}");
        }
    }

    // Every score different: ANOVA cannot run at all and says why
    let ds = from_csv("A,B\n62,69\n68,61\n55,75\n71,64\n");
    let req: AnalysisRequest = serde_json::from_value(serde_json::json!({"kind": "OneWayAnova", "val_col": "A", "grp_col": "B"})).unwrap();
    let e = execute_analysis_with_views(&ds, &req, None, None).unwrap_err();
    assert!(e.contains("Stack Columns"), "{e}");
}
