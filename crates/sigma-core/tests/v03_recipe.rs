use sigma_core::dataset::{ColumnData, Dataset, VariableMeta};
use sigma_core::pipeline::{AnalysisRequest, TransformRequest};
use sigma_core::recipe::{
    execute_recipe, inspect_recipe_against_dataset, load_recipe_file, remap_recipe_columns,
    save_recipe_file, validate_recipe, RecipeStep, SigmaRecipe, MAX_RECIPE_BYTES,
    MAX_RECIPE_STEPS, RECIPE_FORMAT,
};
use std::collections::HashMap;
use std::path::PathBuf;

fn sample_ds() -> Dataset {
    Dataset {
        variables: vec![
            VariableMeta::text("Dept"),
            VariableMeta::text("Group"),
            VariableMeta::numeric("Score"),
            VariableMeta::numeric("Hours"),
        ],
        columns: vec![
            ColumnData::Text(vec![
                Some("  eng  ".into()),
                Some("eng".into()),
                Some(" ENG ".into()),
                Some("eng".into()),
                Some("sales".into()),
                Some("  SALES".into()),
                Some("sales ".into()),
                Some("sales".into()),
            ]),
            ColumnData::Text(vec![
                Some("A".into()),
                Some("A".into()),
                Some("B".into()),
                Some("B".into()),
                Some("A".into()),
                Some("A".into()),
                Some("B".into()),
                Some("B".into()),
            ]),
            ColumnData::Numeric(vec![
                Some(10.0),
                Some(12.0),
                Some(14.0),
                Some(15.0),
                Some(20.0),
                Some(22.0),
                Some(24.0),
                Some(500.0), // extreme outlier to be winsorized
            ]),
            ColumnData::Numeric(vec![
                Some(2.0),
                Some(3.0),
                Some(4.0),
                Some(5.0),
                Some(6.0),
                Some(7.0),
                Some(8.0),
                Some(9.0),
            ]),
        ],
        n_rows: 8,
    }
}

fn temp_path(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("sigmastudio_test_{}_{}.sigmarecipe", std::process::id(), name));
    p
}

#[test]
fn recipe_end_to_end_wrangling_filter_split_and_analyses() {
    let mut ds = sample_ds();
    let mut split_col = None;
    let mut active_filter = None;

    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Full Wrangling & Stats".into(),
        description: "End-to-end deterministic recipe".into(),
        created_at: "2026-12-07".into(),
        steps: vec![
            RecipeStep::Transform {
                label: "Clean Dept".into(),
                request: TransformRequest::CleanText {
                    columns: vec!["Dept".into()],
                    trim: true,
                    collapse_spaces: true,
                    case_mode: "upper".into(),
                },
            },
            RecipeStep::Transform {
                label: "Winsorize Score".into(),
                request: TransformRequest::Outliers {
                    columns: vec!["Score".into()],
                    method: "iqr".into(),
                    threshold: 1.5,
                    action: "winsorize".into(),
                },
            },
            RecipeStep::Transform {
                label: "Compute AdjustedScore".into(),
                request: TransformRequest::Compute {
                    target_name: "AdjustedScore".into(),
                    formula: "Score + 2 * Hours".into(),
                },
            },
            RecipeStep::SetFilter {
                col_name: "Dept".into(),
                operator: "==".into(),
                value: "ENG".into(),
            },
            RecipeStep::SetSplit {
                col_name: Some("Group".into()),
            },
            RecipeStep::Analysis {
                label: "Descriptives (ENG by Group)".into(),
                request: AnalysisRequest::Descriptives {
                    columns: vec!["AdjustedScore".into()],
                    grp_col: None,
                    metrics: None,
                },
                chart_styles: vec![],
            },
            RecipeStep::ClearFilter,
            RecipeStep::SetSplit { col_name: None },
            RecipeStep::Analysis {
                label: "One-Way ANOVA".into(),
                request: AnalysisRequest::OneWayAnova {
                    val_col: "Score".into(),
                    grp_col: "Dept".into(),
                    alpha: 0.05,
                    show_tukey: false,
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
                },
                chart_styles: vec![],
            },
            RecipeStep::Analysis {
                label: "OLS Regression".into(),
                request: AnalysisRequest::LinearRegression {
                    y_col: "Score".into(),
                    x_cols: vec!["Hours".into()],
                    alpha: 0.05,
                    save_cols: true,
                    reference_levels: Default::default(),
                    robust_se: false,
                },
                chart_styles: vec![],
            },
        ],
    };

    let report = execute_recipe(
        &mut ds,
        &mut split_col,
        &mut active_filter,
        &recipe,
        &HashMap::new(),
        true,
    )
    .expect("recipe execution");

    assert!(!report.aborted);
    assert_eq!(report.total_steps, 10);
    assert_eq!(report.succeeded_steps, 10);
    assert_eq!(report.failed_steps, 0);
    assert_eq!(report.outputs.len(), 3);
    assert!(report.outputs[0].result.title.contains("Split by Group"));
    assert!(report.outputs[0].result.title.contains("[Filter: Dept == ENG]"));

    // Verify CleanText normalized "  SALES" -> "SALES"
    assert_eq!(ds.columns[0].raw_string(5), "SALES");
    // Verify Winsorize clamped extreme 500.0 below 100.0
    let winsorized = ds.valid_numeric_at(2, 7).expect("winsorized value");
    assert!(winsorized < 100.0, "expected clamped score, got {winsorized}");
    // Verify Compute and LinearRegression saved columns exist
    assert!(ds.col_index("AdjustedScore").is_some());
    assert!(ds.col_index("PRE_Score").is_some());
    assert!(ds.col_index("RES_Score").is_some());
}

#[test]
fn recipe_inspect_compatibility_derived_columns_and_suggestions() {
    let ds = Dataset {
        variables: vec![
            VariableMeta::numeric("var_x"),
            VariableMeta::numeric("Var Y"),
            VariableMeta::text("Tag"),
            VariableMeta::numeric("OldMetric"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(1.0), Some(2.0), Some(3.0)]),
            ColumnData::Numeric(vec![Some(4.0), Some(5.0), Some(6.0)]),
            ColumnData::Text(vec![Some("a-1".into()), Some("b-2".into()), Some("c-3".into())]),
            ColumnData::Numeric(vec![Some(10.0), Some(11.0), Some(12.0)]),
        ],
        n_rows: 3,
    };

    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Compatibility Check".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![
            RecipeStep::Transform {
                label: "Compute Target".into(),
                request: TransformRequest::Compute {
                    target_name: "Target_Comp".into(),
                    formula: "Var_X + 1".into(),
                },
            },
            RecipeStep::Transform {
                label: "Z-Score".into(),
                request: TransformRequest::Standardize {
                    columns: vec!["Var_X".into()],
                },
            },
            RecipeStep::Transform {
                label: "Flag Outliers".into(),
                request: TransformRequest::Outliers {
                    columns: vec!["Var_Y".into()],
                    method: "iqr".into(),
                    threshold: 1.5,
                    action: "flag".into(),
                },
            },
            RecipeStep::Transform {
                label: "Split Tag".into(),
                request: TransformRequest::SplitColumn {
                    col_name: "Tag".into(),
                    delimiter: "-".into(),
                    max_parts: 2,
                    trim_parts: true,
                },
            },
            RecipeStep::Analysis {
                label: "Inspect Derived & Original".into(),
                request: AnalysisRequest::Descriptives {
                    columns: vec![
                        "Target_Comp".into(),
                        "Z_Var_X".into(),
                        "OUT_Var_Y".into(),
                        "Old_Metric".into(),
                    ],
                    grp_col: Some("Tag_Part1".into()),
                    metrics: None,
                },
                chart_styles: vec![],
            },
        ],
    };

    let compat = inspect_recipe_against_dataset(&recipe, &ds).expect("compat check");
    // Derived columns must NOT appear in required or missing columns
    for derived in ["Target_Comp", "Z_Var_X", "OUT_Var_Y", "Tag_Part1"] {
        assert!(!compat.required_columns.contains(&derived.to_string()));
        assert!(!compat.missing_columns.contains(&derived.to_string()));
    }
    assert!(compat.matched_columns.contains(&"Tag".to_string()));
    assert_eq!(
        compat.missing_columns,
        vec!["Var_X".to_string(), "Var_Y".to_string(), "Old_Metric".to_string()]
    );
    assert_eq!(compat.suggested_map.get("Var_X").map(String::as_str), Some("var_x"));
    assert_eq!(compat.suggested_map.get("Var_Y").map(String::as_str), Some("Var Y"));
    assert_eq!(
        compat.suggested_map.get("Old_Metric").map(String::as_str),
        Some("OldMetric")
    );
}

#[test]
fn recipe_column_remapping_including_compute_formula_and_sci_notation() {
    let mut ds = Dataset {
        variables: vec![
            VariableMeta::numeric("New_X"),
            VariableMeta::numeric("New_Y"),
            VariableMeta::text("New_Group"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![Some(10.0), Some(20.0), Some(30.0), Some(40.0)]),
            ColumnData::Numeric(vec![Some(1000.0), Some(2000.0), Some(3000.0), Some(4000.0)]),
            ColumnData::Text(vec![
                Some("T".into()),
                Some("T".into()),
                Some("T".into()),
                Some("C".into()),
            ]),
        ],
        n_rows: 4,
    };

    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Formula & View Remap".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![
            RecipeStep::Transform {
                label: "Compute Derived".into(),
                request: TransformRequest::Compute {
                    target_name: "Derived".into(),
                    formula: "ln(Old_X) + 1e-3 * Old_Y".into(),
                },
            },
            RecipeStep::SetFilter {
                col_name: "Old_Group".into(),
                operator: "==".into(),
                value: "T".into(),
            },
            RecipeStep::SetSplit {
                col_name: Some("Old_Group".into()),
            },
            RecipeStep::Analysis {
                label: "Correlation".into(),
                request: AnalysisRequest::Correlation {
                    columns: vec!["Old_X".into(), "Old_Y".into()],
                    method: "pearson".into(),
                    p_adjust: "none".into(),
                },
                chart_styles: vec![],
            },
            RecipeStep::Analysis {
                label: "Descriptives".into(),
                request: AnalysisRequest::Descriptives {
                    columns: vec!["Derived".into()],
                    grp_col: None,
                    metrics: None,
                },
                chart_styles: vec![],
            },
        ],
    };

    let mut map = HashMap::new();
    map.insert("Old_X".into(), "New_X".into());
    map.insert("Old_Y".into(), "New_Y".into());
    map.insert("Old_Group".into(), "New_Group".into());

    let remapped = remap_recipe_columns(&recipe, &map).expect("remap");
    if let RecipeStep::Transform {
        request: TransformRequest::Compute { formula, .. },
        ..
    } = &remapped.steps[0]
    {
        assert_eq!(formula, "ln(New_X) + 1e-3 * New_Y");
    } else {
        panic!("expected Compute step at index 0");
    }

    let mut split_col = None;
    let mut active_filter = None;
    let report = execute_recipe(
        &mut ds,
        &mut split_col,
        &mut active_filter,
        &recipe,
        &map,
        true,
    )
    .expect("execute remapped recipe");

    assert!(!report.aborted);
    assert_eq!(report.succeeded_steps, 5);
    assert_eq!(report.failed_steps, 0);
    let derived_idx = ds.col_index("Derived").expect("Derived column");
    let v0 = ds.valid_numeric_at(derived_idx, 0).expect("row 0 derived");
    let expected = 10.0_f64.ln() + 1e-3 * 1000.0;
    assert!((v0 - expected).abs() < 1e-3, "got {v0}, expected {expected}");
}

#[test]
fn recipe_stop_on_transform_error_aborts_while_analysis_errors_continue() {
    let mut ds = sample_ds();
    let mut split = None;
    let mut filt = None;

    // 1. Failing transform aborts immediately when stop_on_transform_error == true
    let abort_recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Abort Test".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![
            RecipeStep::Transform {
                label: "Missing Col Sort".into(),
                request: TransformRequest::Sort {
                    col_name: "NonExistent".into(),
                    ascending: true,
                },
            },
            RecipeStep::Analysis {
                label: "Should Not Run".into(),
                request: AnalysisRequest::Descriptives {
                    columns: vec!["Score".into()],
                    grp_col: None,
                    metrics: None,
                },
                chart_styles: vec![],
            },
        ],
    };

    let abort_rep = execute_recipe(
        &mut ds,
        &mut split,
        &mut filt,
        &abort_recipe,
        &HashMap::new(),
        true,
    )
    .expect("aborted run report");
    assert!(abort_rep.aborted);
    assert_eq!(abort_rep.failed_steps, 1);
    assert_eq!(abort_rep.step_reports.len(), 1);
    assert!(abort_rep.outputs.is_empty());

    // 2. Failing analysis logs error but continues to subsequent analysis
    let cont_recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Continue Analysis Test".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![
            RecipeStep::Analysis {
                label: "Failing t-test".into(),
                request: AnalysisRequest::TwoSampleT {
                    val_col: "Score".into(),
                    grp_col: "Group".into(),
                    g1: "A".into(),
                    g2: "GhostGroup".into(),
                    alternative: "two-sided".into(),
                    alpha: 0.05,
                    assume_equal_var: false,
                },
                chart_styles: vec![],
            },
            RecipeStep::Analysis {
                label: "Valid Descriptives".into(),
                request: AnalysisRequest::Descriptives {
                    columns: vec!["Score".into()],
                    grp_col: None,
                    metrics: None,
                },
                chart_styles: vec![],
            },
        ],
    };

    let cont_rep = execute_recipe(
        &mut ds,
        &mut split,
        &mut filt,
        &cont_recipe,
        &HashMap::new(),
        true,
    )
    .expect("continue analysis report");
    assert!(!cont_rep.aborted);
    assert_eq!(cont_rep.failed_steps, 1);
    assert_eq!(cont_rep.succeeded_steps, 1);
    assert_eq!(cont_rep.outputs.len(), 1);
    assert!(!cont_rep.step_reports[0].ok);
    assert!(cont_rep.step_reports[1].ok);
}

#[test]
fn recipe_save_load_roundtrip_preserves_chart_styles() {
    let path = temp_path("roundtrip");
    let style = serde_json::json!({
        "title": "Publication Chart",
        "theme": "apa_grayscale",
        "fontSize": 14,
        "fontFamily": "serif"
    });
    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Plot Styled Recipe".into(),
        description: "Preserves Plot Studio styles".into(),
        created_at: "2026-12-07".into(),
        steps: vec![
            RecipeStep::Transform {
                label: "Trim".into(),
                request: TransformRequest::CleanEmptyRows,
            },
            RecipeStep::Analysis {
                label: "Normality".into(),
                request: AnalysisRequest::Normality {
                    column: "Score".into(),
                    alpha: 0.05,
                },
                chart_styles: vec![Some(style.clone()), None],
            },
        ],
    };

    let bytes = save_recipe_file(&recipe, &path).expect("save recipe");
    assert!(bytes > 0);
    let loaded = load_recipe_file(&path).expect("load recipe");
    let _ = std::fs::remove_file(&path);

    assert_eq!(loaded.format, RECIPE_FORMAT);
    assert_eq!(loaded.name, "Plot Styled Recipe");
    assert_eq!(loaded.steps.len(), 2);
    if let RecipeStep::Analysis { chart_styles, .. } = &loaded.steps[1] {
        assert_eq!(chart_styles.len(), 2);
        assert_eq!(chart_styles[0].as_ref(), Some(&style));
        assert_eq!(chart_styles[1], None);
    } else {
        panic!("expected Analysis step at index 1");
    }
}

#[test]
fn recipe_validation_rejects_bad_format_excess_steps_and_oversized_file() {
    let bad_format = SigmaRecipe {
        format: "unknown-format".into(),
        version: "0.3.0".into(),
        name: "Bad".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![],
    };
    assert!(validate_recipe(&bad_format).is_err());

    let excess = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Too Many".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![RecipeStep::ClearFilter; MAX_RECIPE_STEPS + 1],
    };
    assert!(validate_recipe(&excess).is_err());

    let mut ds = sample_ds();
    let mut split = None;
    let mut filt = None;
    let empty = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Empty".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![],
    };
    assert!(execute_recipe(&mut ds, &mut split, &mut filt, &empty, &HashMap::new(), true).is_err());

    let big_path = temp_path("oversized");
    let payload = "x".repeat(MAX_RECIPE_BYTES + 128);
    std::fs::write(&big_path, payload).expect("write oversized file");
    let res = load_recipe_file(&big_path);
    let _ = std::fs::remove_file(&big_path);
    assert!(res.is_err());
}

#[test]
fn recipe_remapping_chains_derived_columns_across_steps() {
    let ds_src = Dataset {
        variables: vec![VariableMeta::numeric("patient_age")],
        columns: vec![ColumnData::Numeric(
            vec![20.0, 30.0, 40.0, 50.0].into_iter().map(Some).collect(),
        )],
        n_rows: 4,
    };
    let mut ds = ds_src;
    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "Derived Chain".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![
            RecipeStep::Transform {
                label: "Standardize Age".into(),
                request: TransformRequest::Standardize {
                    columns: vec!["Age".into()],
                },
            },
            RecipeStep::Analysis {
                label: "Describe Z_Age".into(),
                request: AnalysisRequest::Descriptives {
                    columns: vec!["Z_Age".into()],
                    grp_col: None,
                    metrics: None,
                },
                chart_styles: vec![],
            },
        ],
    };
    let mut map = HashMap::new();
    map.insert("Age".into(), "patient_age".into());
    let mut split = None;
    let mut filt = None;
    let res = execute_recipe(&mut ds, &mut split, &mut filt, &recipe, &map, true)
        .expect("derived-column recipe chain should succeed");
    assert!(!res.aborted);
    assert_eq!(res.failed_steps, 0);
    assert_eq!(res.succeeded_steps, 2);
    assert!(ds.col_index("Z_patient_age").is_some());
}
