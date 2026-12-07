use sigma_core::dataset::{ColumnData, Dataset, VariableMeta};
use sigma_core::io::load_golden_grid_json;
use sigma_core::pipeline::{execute_analysis_request, AnalysisRequest};
use sigma_core::recipe::{
    execute_recipe, inspect_recipe_against_dataset, RecipeStep, SigmaRecipe, RECIPE_FORMAT,
};
use sigma_core::stats::{cox_proportional_hazards, manova_one_way, mixed_linear_model};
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

fn make_lmm_dataset() -> Dataset {
    let group_sizes = [8usize, 7, 9, 6, 8, 8];
    let u_true = [-4.2, -1.8, 0.5, 2.9, 4.1, -1.5];
    let mut clusters = Vec::new();
    let mut x1s = Vec::new();
    let mut x2s = Vec::new();
    let mut ys = Vec::new();
    for (g_idx, &sz) in group_sizes.iter().enumerate() {
        for i in 0..sz {
            let x1 = ((1.0 + 0.7 * i as f64 + 0.3 * g_idx as f64) * 10000.0).round() / 10000.0;
            let x2 = ((((i * 3 + g_idx * 5) % 11) as f64 * 0.4 - 1.5) * 10000.0).round() / 10000.0;
            let eps = (((g_idx * 17 + i * 29) % 13) as f64 - 6.0) * 0.28;
            let y =
                ((12.0 + 1.85 * x1 - 1.15 * x2 + u_true[g_idx] + eps) * 1_000_000.0).round()
                    / 1_000_000.0;
            clusters.push(Some(format!("Cluster_{}", g_idx + 1)));
            x1s.push(Some(x1));
            x2s.push(Some(x2));
            ys.push(Some(y));
        }
    }
    let n_rows = ys.len();
    Dataset {
        variables: vec![
            VariableMeta::text("cluster"),
            VariableMeta::numeric("x1"),
            VariableMeta::numeric("x2"),
            VariableMeta::numeric("y"),
        ],
        columns: vec![
            ColumnData::Text(clusters),
            ColumnData::Numeric(x1s),
            ColumnData::Numeric(x2s),
            ColumnData::Numeric(ys),
        ],
        n_rows,
    }
}

fn make_cox_dataset() -> Dataset {
    let mut times = Vec::with_capacity(36);
    let mut statuses = Vec::with_capacity(36);
    let mut ages = Vec::with_capacity(36);
    let mut bios = Vec::with_capacity(36);
    let censored = [3usize, 7, 11, 15, 19, 23, 27, 31, 34, 35];
    for i in 0..36usize {
        let age = ((42.0 + (i % 9) as f64 * 3.5 + (i / 9) as f64 * 1.2) * 10000.0).round()
            / 10000.0;
        let bio = ((1.2 + ((i * 7 + 3) % 10) as f64 * 0.35) * 10000.0).round() / 10000.0;
        let mut time = 2.0 + ((i * 5 + 1) % 12) as f64 * 2.0;
        let status = if censored.contains(&i) { 0.0 } else { 1.0 };
        if bio > 3.0 && status == 1.0 && time > 6.0 {
            time -= 2.0;
        }
        times.push(Some(time));
        statuses.push(Some(status));
        ages.push(Some(age));
        bios.push(Some(bio));
    }
    Dataset {
        variables: vec![
            VariableMeta::numeric("time"),
            VariableMeta::numeric("status"),
            VariableMeta::numeric("age"),
            VariableMeta::numeric("bio"),
        ],
        columns: vec![
            ColumnData::Numeric(times),
            ColumnData::Numeric(statuses),
            ColumnData::Numeric(ages),
            ColumnData::Numeric(bios),
        ],
        n_rows: 36,
    }
}

#[test]
fn golden_manova_matches_statsmodels_multi_group() {
    let ds = load_golden_grid_json(SAMPLE_INS_JSON).unwrap();
    let res = manova_one_way(
        &ds,
        &["Claim_Amount".into(), "Premium".into(), "Age".into()],
        "Region",
        0.05,
    )
    .unwrap();

    assert_eq!(res.reject_h0, Some(true));
    let mv = &res.tables[0].rows;
    // Pillai's Trace: 0.2974, F=4.4255, df1=6, df2=152, p=0.0004
    assert_close(cell_f64(&mv[0][1]), 0.2974, 2e-4, "Pillai val");
    assert_close(cell_f64(&mv[0][2]), 4.4255, 5e-4, "Pillai F");
    assert_close(cell_f64(&mv[0][3]), 6.0, 1e-4, "Pillai df1");
    assert_close(cell_f64(&mv[0][4]), 152.0, 1e-4, "Pillai df2");
    assert_close(cell_f64(&mv[0][5]), 0.0004, 2e-4, "Pillai p");

    // Wilks' Lambda: 0.7092, F=4.6870, df1=6, df2=150, p=0.0002
    assert_close(cell_f64(&mv[1][1]), 0.7092, 2e-4, "Wilks val");
    assert_close(cell_f64(&mv[1][2]), 4.6870, 5e-4, "Wilks F");
    assert_close(cell_f64(&mv[1][3]), 6.0, 1e-4, "Wilks df1");
    assert_close(cell_f64(&mv[1][4]), 150.0, 1e-4, "Wilks df2");
    assert_close(cell_f64(&mv[1][5]), 0.0002, 2e-4, "Wilks p");

    // Hotelling-Lawley Trace: 0.4008, F=4.9780, df1=6, df2=98.2422, p=0.0002
    assert_close(cell_f64(&mv[2][1]), 0.4008, 2e-4, "Hotelling val");
    assert_close(cell_f64(&mv[2][2]), 4.9780, 5e-4, "Hotelling F");
    assert_close(cell_f64(&mv[2][3]), 6.0, 1e-4, "Hotelling df1");
    assert_close(cell_f64(&mv[2][4]), 98.2422, 1e-3, "Hotelling df2");
    assert_close(cell_f64(&mv[2][5]), 0.0002, 2e-4, "Hotelling p");

    // Roy's Largest Root: 0.3761, F=9.5284, df1=3, df2=76, p=0.0000
    assert_close(cell_f64(&mv[3][1]), 0.3761, 2e-4, "Roy val");
    assert_close(cell_f64(&mv[3][2]), 9.5284, 5e-4, "Roy F");
    assert_close(cell_f64(&mv[3][3]), 3.0, 1e-4, "Roy df1");
    assert_close(cell_f64(&mv[3][4]), 76.0, 1e-4, "Roy df2");
    assert_close(cell_f64(&mv[3][5]), 0.0000, 2e-4, "Roy p");

    // Follow-up univariate ANOVA table present (3 DVs) and profile chart present
    assert_eq!(res.tables[1].rows.len(), 3);
    assert_eq!(res.charts[0].chart_type, "line_multi");
}

#[test]
fn golden_manova_two_group_exact_f_equivalence() {
    let grps: Vec<Option<String>> = (0..8)
        .map(|_| Some("A".to_string()))
        .chain((0..8).map(|_| Some("B".to_string())))
        .collect();
    let y1 = vec![
        10.2, 11.4, 9.8, 12.1, 10.7, 11.9, 10.5, 11.2, 14.1, 15.3, 13.7, 14.8, 15.0, 14.2, 13.9,
        14.6,
    ];
    let y2 = vec![
        5.1, 4.9, 5.4, 5.0, 4.8, 5.2, 5.3, 4.7, 7.2, 7.5, 6.9, 7.1, 7.4, 7.0, 6.8, 7.3,
    ];
    let ds = Dataset {
        variables: vec![
            VariableMeta::text("grp"),
            VariableMeta::numeric("y1"),
            VariableMeta::numeric("y2"),
        ],
        columns: vec![
            ColumnData::Text(grps),
            ColumnData::Numeric(y1.into_iter().map(Some).collect()),
            ColumnData::Numeric(y2.into_iter().map(Some).collect()),
        ],
        n_rows: 16,
    };

    let res = manova_one_way(&ds, &["y1".into(), "y2".into()], "grp", 0.05).unwrap();
    let mv = &res.tables[0].rows;
    assert_close(cell_f64(&mv[0][1]), 0.9623, 2e-4, "Pillai 2-grp");
    assert_close(cell_f64(&mv[1][1]), 0.0377, 2e-4, "Wilks 2-grp");
    assert_close(cell_f64(&mv[2][1]), 25.5555, 1e-3, "Hotelling 2-grp");
    assert_close(cell_f64(&mv[3][1]), 25.5555, 1e-3, "Roy 2-grp");
    for row in mv.iter().take(4) {
        assert_close(cell_f64(&row[2]), 166.1105, 5e-3, "All 4 tests exact F");
        assert_close(cell_f64(&row[3]), 2.0, 1e-4, "df1=2");
        assert_close(cell_f64(&row[4]), 13.0, 1e-4, "df2=13");
    }
}

#[test]
fn golden_mixed_lm_reml_and_ml_match_statsmodels() {
    let ds = make_lmm_dataset();
    let res_reml = mixed_linear_model(
        &ds,
        "y",
        &["x1".into(), "x2".into()],
        "cluster",
        true,
        0.05,
    )
    .unwrap();

    let sum_reml = &res_reml.tables[0].rows;
    assert_close(cell_f64(&sum_reml[3][1]), 10.4267, 1.5e-3, "REML tau2");
    assert_close(cell_f64(&sum_reml[4][1]), 1.2709, 5e-4, "REML sigma2");
    assert_close(cell_f64(&sum_reml[5][1]), 0.8914, 5e-4, "REML ICC");
    assert_close(cell_f64(&sum_reml[6][1]), -82.9652, 5e-4, "REML loglik");
    assert!(cell_f64(&sum_reml[9][1]) > 60.0, "LRT vs OLS should be large");

    let fe_reml = &res_reml.tables[1].rows;
    assert_close(cell_f64(&fe_reml[0][1]), 11.8886, 5e-4, "REML intercept");
    assert_close(cell_f64(&fe_reml[0][2]), 1.3979, 5e-4, "REML intercept SE");
    assert_close(cell_f64(&fe_reml[1][1]), 1.8910, 5e-4, "REML x1 beta");
    assert_close(cell_f64(&fe_reml[1][2]), 0.1062, 5e-4, "REML x1 SE");
    assert_close(cell_f64(&fe_reml[2][1]), -1.2171, 5e-4, "REML x2 beta");
    assert_close(cell_f64(&fe_reml[2][2]), 0.1320, 5e-4, "REML x2 SE");

    // ML comparison
    let res_ml = mixed_linear_model(
        &ds,
        "y",
        &["x1".into(), "x2".into()],
        "cluster",
        false,
        0.05,
    )
    .unwrap();
    let sum_ml = &res_ml.tables[0].rows;
    assert_close(cell_f64(&sum_ml[3][1]), 8.6634, 5e-4, "ML tau2");
    assert_close(cell_f64(&sum_ml[4][1]), 1.2075, 5e-4, "ML sigma2");
    assert_close(cell_f64(&sum_ml[5][1]), 0.8777, 5e-4, "ML ICC");
    assert_close(cell_f64(&sum_ml[6][1]), -81.6611, 5e-4, "ML loglik");

    let fe_ml = &res_ml.tables[1].rows;
    assert_close(cell_f64(&fe_ml[0][1]), 11.8858, 5e-4, "ML intercept");
    assert_close(cell_f64(&fe_ml[0][2]), 1.2843, 5e-4, "ML intercept SE");
    assert_close(cell_f64(&fe_ml[1][1]), 1.8915, 5e-4, "ML x1 beta");
    assert_close(cell_f64(&fe_ml[2][1]), -1.2166, 5e-4, "ML x2 beta");
    assert_eq!(res_reml.charts[0].chart_type, "forest");
}

#[test]
fn golden_mixed_lm_unconditional_null_and_boundary_zero() {
    let ds = make_lmm_dataset();
    let res_null = mixed_linear_model(&ds, "y", &[], "cluster", true, 0.05).unwrap();
    let sum_null = &res_null.tables[0].rows;
    assert_close(cell_f64(&sum_null[3][1]), 12.1356, 2e-3, "Null REML tau2");
    assert_close(cell_f64(&sum_null[4][1]), 13.1058, 2e-3, "Null REML sigma2");
    assert_close(cell_f64(&sum_null[5][1]), 0.4808, 5e-4, "Null REML ICC");
    assert_close(cell_f64(&sum_null[6][1]), -128.8706, 5e-4, "Null REML loglik");
    assert_close(
        cell_f64(&res_null.tables[1].rows[0][1]),
        18.8834,
        1e-3,
        "Null intercept",
    );

    // Pure boundary dataset where between-cluster means are identical (tau2 == 0)
    let mut g = Vec::new();
    let mut y = Vec::new();
    for cl in ["A", "B", "C"] {
        for v in [1.0, 2.0, 3.0, 4.0] {
            g.push(Some(cl.to_string()));
            y.push(Some(v));
        }
    }
    let ds_zero = Dataset {
        variables: vec![VariableMeta::text("g"), VariableMeta::numeric("y")],
        columns: vec![ColumnData::Text(g), ColumnData::Numeric(y)],
        n_rows: 12,
    };
    let res_zero = mixed_linear_model(&ds_zero, "y", &[], "g", true, 0.05).unwrap();
    assert_close(cell_f64(&res_zero.tables[0].rows[3][1]), 0.0, 1e-4, "Boundary tau2=0");
    assert_close(cell_f64(&res_zero.tables[0].rows[5][1]), 0.0, 1e-4, "Boundary ICC=0");
}

#[test]
fn golden_cox_ph_breslow_matches_statsmodels() {
    let ds = make_cox_dataset();
    let res = cox_proportional_hazards(
        &ds,
        "time",
        "status",
        "1",
        &["age".into(), "bio".into()],
        0.05,
    )
    .unwrap();

    let sum = &res.tables[0].rows;
    assert_eq!(sum[0][1].as_u64(), Some(36));
    assert_eq!(sum[1][1].as_u64(), Some(26));
    assert_close(cell_f64(&sum[3][1]), -68.3130, 5e-4, "Cox null loglik");
    assert_close(cell_f64(&sum[4][1]), -67.0612, 5e-4, "Cox full loglik");
    assert_close(cell_f64(&sum[5][1]), 2.5035, 5e-4, "Cox LR chi2");

    let coef = &res.tables[1].rows;
    assert_close(cell_f64(&coef[0][1]), -0.0227, 2e-4, "age coef");
    assert_close(cell_f64(&coef[0][2]), 0.0214, 2e-4, "age SE");
    assert_close(cell_f64(&coef[0][3]), 0.9775, 2e-4, "age HR");
    assert_close(cell_f64(&coef[0][4]), -1.0605, 5e-4, "age z");
    assert_close(cell_f64(&coef[0][5]), 0.2889, 5e-4, "age p");

    assert_close(cell_f64(&coef[1][1]), 0.2430, 2e-4, "bio coef");
    assert_close(cell_f64(&coef[1][2]), 0.2008, 2e-4, "bio SE");
    assert_close(cell_f64(&coef[1][3]), 1.2750, 2e-4, "bio HR");
    assert_close(cell_f64(&coef[1][4]), 1.2099, 5e-4, "bio z");
    assert_close(cell_f64(&coef[1][5]), 0.2263, 5e-4, "bio p");

    assert_eq!(res.charts.len(), 2);
    assert_eq!(res.charts[0].chart_type, "forest");
    assert_eq!(res.charts[1].chart_type, "km_curve");
}

#[test]
fn advanced_models_edge_cases_zero_panic() {
    // 1. MANOVA collinear DVs -> clean Err
    let ds_col = Dataset {
        variables: vec![
            VariableMeta::text("g"),
            VariableMeta::numeric("a"),
            VariableMeta::numeric("b"),
        ],
        columns: vec![
            ColumnData::Text(["A", "A", "A", "B", "B", "B"].iter().map(|s| Some(s.to_string())).collect()),
            ColumnData::Numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0].into_iter().map(Some).collect()),
            ColumnData::Numeric(vec![2.0, 4.0, 6.0, 8.0, 10.0, 12.0].into_iter().map(Some).collect()),
        ],
        n_rows: 6,
    };
    assert!(manova_one_way(&ds_col, &["a".into(), "b".into()], "g", 0.05).is_err());

    // 2. Mixed Model single observation per cluster -> clean Err
    let ds_sing = Dataset {
        variables: vec![VariableMeta::text("g"), VariableMeta::numeric("y")],
        columns: vec![
            ColumnData::Text(["A", "B", "C", "D"].iter().map(|s| Some(s.to_string())).collect()),
            ColumnData::Numeric(vec![1.0, 2.0, 3.0, 4.0].into_iter().map(Some).collect()),
        ],
        n_rows: 4,
    };
    assert!(mixed_linear_model(&ds_sing, "y", &[], "g", true, 0.05).is_err());

    // 3. Cox PH negative time & zero events -> clean Err
    let ds_cox_err = Dataset {
        variables: vec![
            VariableMeta::numeric("t"),
            VariableMeta::numeric("e"),
            VariableMeta::numeric("x"),
        ],
        columns: vec![
            ColumnData::Numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0].into_iter().map(Some).collect()),
            ColumnData::Numeric(vec![0.0, 0.0, 0.0, 0.0, 0.0].into_iter().map(Some).collect()),
            ColumnData::Numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0].into_iter().map(Some).collect()),
        ],
        n_rows: 5,
    };
    assert!(cox_proportional_hazards(&ds_cox_err, "t", "e", "1", &["x".into()], 0.05).is_err());
}

#[test]
fn advanced_models_work_in_recipe_pipeline_and_remapping() {
    let mut ds = make_lmm_dataset();
    let req_mixed = AnalysisRequest::MixedModel {
        y_col: "y".into(),
        x_cols: vec!["x1".into(), "x2".into()],
        grp_col: "cluster".into(),
        reml: true,
        alpha: 0.05,
    };
    let direct = execute_analysis_request(&ds, &req_mixed).unwrap();
    assert!(direct.title.contains("Linear Mixed Model"));

    // Rename columns and replay recipe with mapping
    let recipe = SigmaRecipe {
        format: RECIPE_FORMAT.into(),
        version: "0.3.0".into(),
        name: "HLM Replay".into(),
        description: String::new(),
        created_at: String::new(),
        steps: vec![RecipeStep::Analysis {
            label: "HLM".into(),
            request: req_mixed,
            chart_styles: vec![],
        }],
    };
    for v in &mut ds.variables {
        v.name = format!("{}_new", v.name);
    }
    let compat = inspect_recipe_against_dataset(&recipe, &ds).unwrap();
    assert_eq!(compat.missing_columns.len(), 4);
    let mut map = HashMap::new();
    map.insert("y".into(), "y_new".into());
    map.insert("x1".into(), "x1_new".into());
    map.insert("x2".into(), "x2_new".into());
    map.insert("cluster".into(), "cluster_new".into());
    let mut split = None;
    let mut filt = None;
    let out = execute_recipe(&mut ds, &mut split, &mut filt, &recipe, &map, true).unwrap();
    assert_eq!(out.succeeded_steps, 1);
    assert_eq!(out.outputs.len(), 1);
}
