use sigma_core::dataset::{ColumnData, Dataset, VariableMeta};
use sigma_core::io::load_golden_grid_json;
use sigma_core::pipeline::AnalysisRequest;
use sigma_core::recipe::{
    execute_recipe, inspect_recipe_against_dataset, RecipeStep, SigmaRecipe, RECIPE_FORMAT,
};
use sigma_core::stats::{doe_factorial, weibull_reliability};
use sigma_core::syntax::{execute_syntax_script, parse_syntax_script};
use std::collections::HashMap;

const SAMPLE_INS_JSON: &str = include_str!("../../../src-tauri/assets/sample_en_80.json");

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: actual={actual}, expected={expected}, diff={}",
        (actual - expected).abs()
    );
}

fn cell_f64(val: &serde_json::Value) -> f64 {
    val.as_f64().expect("numeric table cell")
}

fn make_doe_replicated_dataset() -> Dataset {
    let mut a_col = Vec::new();
    let mut b_col = Vec::new();
    let mut c_col = Vec::new();
    let mut y_col = Vec::new();
    for rep in 0..2 {
        for c in [-1.0_f64, 1.0] {
            for b in [-1.0_f64, 1.0] {
                for a in [-1.0_f64, 1.0] {
                    let sgn = if a * b * c > 0.0 { 1.0 } else { -1.0 };
                    let noise = (if rep == 0 { 0.45 } else { -0.45 }) * sgn
                        + (if rep == 0 { 0.2 } else { -0.2 }) * a;
                    let y = 50.0 + 4.5 * a - 3.2 * b + 0.8 * c + 2.6 * (a * b)
                        - 0.3 * (a * c)
                        + 0.2 * (b * c)
                        + noise;
                    a_col.push(Some(a));
                    b_col.push(Some(b));
                    c_col.push(Some(c));
                    y_col.push(Some((y * 1_000_000.0).round() / 1_000_000.0));
                }
            }
        }
    }
    let n_rows = y_col.len();
    Dataset {
        variables: vec![
            VariableMeta::numeric("A"),
            VariableMeta::numeric("B"),
            VariableMeta::numeric("C"),
            VariableMeta::numeric("Y"),
        ],
        columns: vec![
            ColumnData::Numeric(a_col),
            ColumnData::Numeric(b_col),
            ColumnData::Numeric(c_col),
            ColumnData::Numeric(y_col),
        ],
        n_rows,
    }
}

fn make_doe_unreplicated_dataset() -> Dataset {
    let mut a_col = Vec::new();
    let mut b_col = Vec::new();
    let mut c_col = Vec::new();
    let mut y_col = Vec::new();
    for c in [-1.0_f64, 1.0] {
        for b in [-1.0_f64, 1.0] {
            for a in [-1.0_f64, 1.0] {
                let y = 40.0 + 5.0 * a - 3.0 * b + 0.4 * c + 2.5 * (a * b) + 0.1 * (a * c)
                    - 0.15 * (b * c)
                    + 0.05 * (a * b * c);
                a_col.push(Some(a));
                b_col.push(Some(b));
                c_col.push(Some(c));
                y_col.push(Some((y * 1_000_000.0).round() / 1_000_000.0));
            }
        }
    }
    Dataset {
        variables: vec![
            VariableMeta::numeric("A"),
            VariableMeta::numeric("B"),
            VariableMeta::numeric("C"),
            VariableMeta::numeric("Y"),
        ],
        columns: vec![
            ColumnData::Numeric(a_col),
            ColumnData::Numeric(b_col),
            ColumnData::Numeric(c_col),
            ColumnData::Numeric(y_col),
        ],
        n_rows: 8,
    }
}

#[test]
fn golden_doe_replicated_2x3_matches_statsmodels() {
    let ds = make_doe_replicated_dataset();
    let res = doe_factorial(&ds, "Y", &["A".into(), "B".into(), "C".into()], 2, 0.05).unwrap();

    let sum = &res.tables[0].rows;
    assert_eq!(sum[0][1].as_u64(), Some(16));
    assert_close(cell_f64(&sum[4][1]), 0.9937, 2e-4, "DoE R2");
    assert_close(cell_f64(&sum[5][1]), 0.9894, 2e-4, "DoE AdjR2");
    assert_close(cell_f64(&sum[6][1]), 0.6566, 2e-4, "DoE ResSD");
    assert_close(cell_f64(&sum[7][1]), 2.2622, 2e-4, "DoE t_crit");

    let eff = &res.tables[1].rows;
    // Constant, A, B, C, A*B, A*C, B*C
    assert_close(cell_f64(&eff[0][2]), 50.0000, 1e-4, "Intercept");
    assert_close(cell_f64(&eff[1][1]), 9.0000, 1e-4, "A eff");
    assert_close(cell_f64(&eff[1][4]), 27.4143, 5e-4, "A |t|");
    assert_close(cell_f64(&eff[2][1]), -6.4000, 1e-4, "B eff");
    assert_close(cell_f64(&eff[2][4]), 19.4946, 5e-4, "B |t|");
    assert_close(cell_f64(&eff[3][1]), 1.6000, 1e-4, "C eff");
    assert_close(cell_f64(&eff[3][5]), 0.0009, 2e-4, "C p");
    assert_close(cell_f64(&eff[4][1]), 5.2000, 1e-4, "A*B eff");
    assert_close(cell_f64(&eff[4][4]), 15.8394, 5e-4, "A*B |t|");
    assert_eq!(eff[5][6].as_str(), Some("No"));
    assert_eq!(res.charts[0].chart_type, "doe_pareto");
    assert_eq!(res.charts[1].chart_type, "line_multi");
}

#[test]
fn golden_doe_unreplicated_lenth_pse_exact() {
    let ds = make_doe_unreplicated_dataset();
    let res = doe_factorial(&ds, "Y", &["A".into(), "B".into(), "C".into()], 3, 0.05).unwrap();

    let sum = &res.tables[0].rows;
    assert_close(cell_f64(&sum[6][1]), 0.3750, 2e-4, "Lenth PSE");
    assert_close(cell_f64(&sum[7][1]), 3.7641, 5e-4, "Lenth crit_t");

    let eff = &res.tables[1].rows;
    assert_close(cell_f64(&eff[1][1]), 10.0, 1e-4, "Unrep A eff");
    assert_eq!(eff[1][6].as_str(), Some("Yes *"));
    assert_close(cell_f64(&eff[2][1]), -6.0, 1e-4, "Unrep B eff");
    assert_eq!(eff[2][6].as_str(), Some("Yes *"));
    assert_close(cell_f64(&eff[4][1]), 5.0, 1e-4, "Unrep A*B eff");
    assert_eq!(eff[4][6].as_str(), Some("Yes *"));
    assert_eq!(eff[3][6].as_str(), Some("No"));
}

#[test]
fn golden_weibull_complete_matches_scipy() {
    let times = vec![
        12.4, 18.7, 22.1, 25.6, 29.0, 31.5, 34.2, 37.8, 40.1, 42.6, 45.3, 48.0, 51.2, 54.5, 57.1,
        60.4, 63.8, 67.2, 71.0, 75.3, 80.1, 85.4, 92.0, 101.5,
    ];
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("hours")],
        columns: vec![ColumnData::Numeric(times.into_iter().map(Some).collect())],
        n_rows: 24,
    };

    let res = weibull_reliability(&ds, "hours", None, None, 0.05).unwrap();
    let p = &res.tables[0].rows;
    assert_close(cell_f64(&p[0][1]), 2.3724, 5e-4, "Weibull shape beta");
    assert_close(cell_f64(&p[1][1]), 58.7451, 5e-3, "Weibull scale eta");

    let fit = &res.tables[1].rows;
    assert_close(cell_f64(&fit[3][1]), 52.0659, 5e-3, "Weibull MTTF");
    assert_close(cell_f64(&fit[5][1]), -109.0701, 5e-4, "Weibull loglik");

    let b = &res.tables[2].rows;
    assert_close(cell_f64(&b[2][1]), 22.7518, 5e-3, "B10");
    assert_close(cell_f64(&b[4][1]), 50.3358, 5e-3, "B50");
    assert_close(cell_f64(&b[5][1]), 83.4931, 5e-3, "B90");
    assert_eq!(res.charts[0].chart_type, "km_curve");
    assert_eq!(res.charts[1].chart_type, "qq");
}

#[test]
fn golden_weibull_right_censored_matches_exact_mle() {
    let pairs = [
        (12.0, 1.0), (15.5, 1.0), (19.0, 1.0), (21.5, 0.0), (24.0, 1.0),
        (27.5, 1.0), (30.0, 1.0), (33.0, 0.0), (35.5, 1.0), (38.0, 1.0),
        (41.0, 1.0), (44.0, 0.0), (46.5, 1.0), (49.0, 1.0), (52.0, 1.0),
        (55.0, 0.0), (58.5, 1.0), (61.0, 1.0), (64.0, 1.0), (67.5, 0.0),
        (70.0, 1.0), (73.5, 1.0), (77.0, 1.0), (80.0, 0.0), (84.0, 1.0),
        (88.0, 1.0), (92.0, 1.0), (96.0, 0.0), (102.0, 1.0), (110.0, 0.0),
    ];
    let ds = Dataset {
        variables: vec![VariableMeta::numeric("t"), VariableMeta::numeric("fail")],
        columns: vec![
            ColumnData::Numeric(pairs.iter().map(|(t, _)| Some(*t)).collect()),
            ColumnData::Numeric(pairs.iter().map(|(_, d)| Some(*d)).collect()),
        ],
        n_rows: 30,
    };

    let res = weibull_reliability(&ds, "t", Some("fail"), Some("1"), 0.05).unwrap();
    let p = &res.tables[0].rows;
    assert_close(cell_f64(&p[0][1]), 2.0327, 5e-4, "Censored beta");
    assert_close(cell_f64(&p[0][2]), 0.3537, 5e-4, "Censored SE(beta)");
    assert_close(cell_f64(&p[1][1]), 72.1906, 5e-3, "Censored eta");
    assert_close(cell_f64(&p[1][2]), 7.5804, 5e-4, "Censored SE(eta)");

    let fit = &res.tables[1].rows;
    assert_eq!(fit[1][1].as_u64(), Some(22));
    assert_eq!(fit[2][1].as_u64(), Some(8));
    assert_close(cell_f64(&fit[3][1]), 63.9604, 5e-3, "Censored MTTF");
    assert_close(cell_f64(&fit[5][1]), -111.0669, 5e-4, "Censored loglik");

    let b = &res.tables[2].rows;
    assert_close(cell_f64(&b[2][1]), 23.8600, 5e-3, "Censored B10");
    assert_close(cell_f64(&b[4][1]), 60.2798, 5e-3, "Censored B50");
    assert_close(cell_f64(&b[5][1]), 108.8125, 1e-2, "Censored B90");
}

#[test]
fn syntax_runner_multi_step_transforms_views_and_analyses() {
    let mut ds = load_golden_grid_json(SAMPLE_INS_JSON).unwrap();
    let mut split_col = None;
    let mut active_filter = None;

    let script = r#"
        # Insurance multi-step pipeline
        COMPUTE Loss_Ratio = Claim_Amount / Premium
        FILTER Age >= 25
        TTEST Loss_Ratio BY Gender
        ANOVA Loss_Ratio BY Region
        REGRESSION Claim_Amount ~ Age Premium Vehicle_Age
        WEIBULL Age
        FILTER CLEAR
    "#;
    let res = execute_syntax_script(&mut ds, &mut split_col, &mut active_filter, script, true)
        .unwrap();
    assert!(!res.aborted);
    assert_eq!(res.succeeded_steps, 7);
    assert_eq!(res.outputs.len(), 4);
    assert!(active_filter.is_none());
    assert!(ds.col_index("Loss_Ratio").is_some());
}

#[test]
fn syntax_runner_parse_errors_and_atomic_rollback() {
    let err = parse_syntax_script("COMPUTE X = 1\nBADCOMMAND foo bar").unwrap_err();
    assert!(err.contains("Line 2"));
    assert!(err.contains("BADCOMMAND"));

    let mut ds = load_golden_grid_json(SAMPLE_INS_JSON).unwrap();
    let mut split_col = None;
    let mut active_filter = None;
    let res = execute_syntax_script(
        &mut ds,
        &mut split_col,
        &mut active_filter,
        "COMPUTE Missing = NonExistent * 2\nDESCRIPTIVES Missing",
        true,
    )
    .unwrap();
    assert!(res.aborted);
}

#[test]
fn stage8b_edge_cases_and_recipe_remapping() {
    // 1. DoE rejects 3-level factor cleanly
    let ds3 = Dataset {
        variables: vec![
            VariableMeta::text("f1"),
            VariableMeta::text("f2"),
            VariableMeta::numeric("y"),
        ],
        columns: vec![
            ColumnData::Text(["L", "M", "H", "L"].iter().map(|s| Some(s.to_string())).collect()),
            ColumnData::Text(["A", "B", "A", "B"].iter().map(|s| Some(s.to_string())).collect()),
            ColumnData::Numeric(vec![1.0, 2.0, 3.0, 4.0].into_iter().map(Some).collect()),
        ],
        n_rows: 4,
    };
    assert!(doe_factorial(&ds3, "y", &["f1".into(), "f2".into()], 2, 0.05).is_err());

    // 2. Weibull rejects t <= 0 cleanly
    let ds_neg = Dataset {
        variables: vec![VariableMeta::numeric("t")],
        columns: vec![ColumnData::Numeric(vec![0.0, 2.0, 3.0, 4.0].into_iter().map(Some).collect())],
        n_rows: 4,
    };
    assert!(weibull_reliability(&ds_neg, "t", None, None, 0.05).is_err());

    // 3. Recipe remapping works for DoE & Weibull
    let mut ds = make_doe_replicated_dataset();
    for v in &mut ds.variables {
        v.name = format!("{}_x", v.name);
    }
    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "DoE Replay".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![RecipeStep::Analysis {
            label: "DoE".into(),
            request: AnalysisRequest::DoeFactorial {
                response_col: "Y".into(),
                factor_cols: vec!["A".into(), "B".into(), "C".into()],
                max_order: 2,
                alpha: 0.05,
            },
            chart_styles: vec![],
        }],
    };
    let compat = inspect_recipe_against_dataset(&recipe, &ds).unwrap();
    assert_eq!(compat.missing_columns.len(), 4);
    let mut map = HashMap::new();
    map.insert("Y".into(), "Y_x".into());
    map.insert("A".into(), "A_x".into());
    map.insert("B".into(), "B_x".into());
    map.insert("C".into(), "C_x".into());
    let mut split = None;
    let mut filt = None;
    let out = execute_recipe(&mut ds, &mut split, &mut filt, &recipe, &map, true).unwrap();
    assert_eq!(out.succeeded_steps, 1);
    assert_eq!(out.outputs.len(), 1);
}

#[test]
fn syntax_runner_utf8_safe_and_modal_templates_parse_cleanly() {
    // 1. Multi-byte UTF-8 characters near key=value prefix boundaries must never panic
    let utf8_script = "\
TTEST Puan BY Grup Şık
DOE Yanıt ~ Şıcaklık Basınç /ORDER=2
SPLIT Şehir
SPLIT OFF";
    let utf8_steps = parse_syntax_script(utf8_script).expect("UTF-8 syntax should parse without panic");
    assert_eq!(utf8_steps.len(), 4);

    // 2. All SyntaxModal.tsx preset templates and newly added commands parse cleanly
    let modal_script = "\
IMPUTE Claim_Amount /STRATEGY=median
PCA Age Claim_Amount Premium /NFACTORS=2 /VARIMAX=true
KMEANS Age Premium /K=3 /SAVE=true
XBARR Claim_Amount /SUBGROUP=5
CAPABILITY Claim_Amount /LSL=100 /USL=5000
DOE Yield ~ Temp Pressure Catalyst /ORDER=2
WEIBULL Failure_Hours /EVENT=Status:1";
    let modal_steps = parse_syntax_script(modal_script).expect("SyntaxModal templates should parse cleanly");
    assert_eq!(modal_steps.len(), 7);

    // 3. Invalid extra token on WEIBULL must return a parse error rather than silently ignoring it
    assert!(parse_syntax_script("WEIBULL Failure_Hours /BOGUS=1").is_err());
}
