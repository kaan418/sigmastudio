use sigma_core::dataset::{Dataset, VarType, VariableMeta, MAX_GRID_COLS, MAX_GRID_ROWS};
use sigma_core::stats::compare_means::{one_way_anova_configured, OneWayAnovaOptions};
use sigma_core::stats::descriptive::descriptives;

#[test]
fn empty_dataset_auto_activates_on_non_empty_input_only() {
    let mut ds = Dataset::new_empty();
    assert_eq!(ds.n_rows, 0);
    assert_eq!(ds.variables.len(), 0);

    // Clearing or setting empty text in passive cells must NOT activate rows/columns
    let noop = ds.set_cell(10, 5, "   ").expect("passive empty edit ok");
    assert_eq!(noop.new_value, "");
    assert_eq!(ds.n_rows, 0);
    assert_eq!(ds.variables.len(), 0);
    assert_eq!(ds.clear_range(0, 0, 39, 39).expect("passive clear ok"), 0);

    // Entering values at R3C2 and R4C2 activates rows 0..=3 and cols 0..=1
    let edit = ds.set_cell(2, 1, "42.5").expect("activate cell");
    assert_eq!(edit.new_value, "42.5");
    ds.set_cell(3, 1, "57.5").expect("activate second row");
    assert_eq!(ds.n_rows, 4);
    assert_eq!(ds.variables.len(), 2);
    assert_eq!(ds.variables[0].name, "VAR01");
    assert_eq!(ds.variables[1].name, "VAR02");

    // Analysis only sees active rows (2 valid values in VAR02, no passive pollution)
    let res = descriptives(&ds, &["VAR02".to_string()]).expect("descriptives ok");
    assert_eq!(res.tables[0].rows[0][1], serde_json::json!(2));
}

#[test]
fn insert_row_insert_col_and_update_or_create_variable_work() {
    let mut ds = Dataset::new_empty();
    ds.set_cell(0, 0, "10").expect("r0");
    ds.set_cell(1, 0, "30").expect("r1");

    ds.insert_row_at(1).expect("insert row at 1");
    assert_eq!(ds.n_rows, 3);
    assert_eq!(ds.columns[0].raw_string(0), "10");
    assert_eq!(ds.columns[0].raw_string(1), "");
    assert_eq!(ds.columns[0].raw_string(2), "30");

    ds.insert_column_at(0, Some("ID".into()), VarType::Text)
        .expect("insert ID col at 0");
    assert_eq!(ds.variables.len(), 2);
    assert_eq!(ds.variables[0].name, "ID");
    assert_eq!(ds.variables[1].name, "VAR01");
    assert_eq!(ds.columns[1].raw_string(2), "30");

    // Creating a variable directly in passive Variable View row 3 pads intermediate column
    ds.update_or_create_variable(3, VariableMeta::numeric("Score"))
        .expect("create var at idx 3");
    assert_eq!(ds.variables.len(), 4);
    assert_eq!(ds.variables[3].name, "Score");
}

#[test]
fn grid_mutation_enforces_oom_bounds() {
    let mut ds = Dataset::new_empty();
    assert!(ds.set_cell(MAX_GRID_ROWS, 0, "1").is_err());
    assert!(ds.set_cell(0, MAX_GRID_COLS, "1").is_err());
    assert!(ds.insert_column_at(MAX_GRID_COLS, None, VarType::Numeric).is_err());
}

#[test]
fn one_way_anova_spss_levene_options_brown_forsythe_and_five_posthocs() {
    let mut ds = Dataset::new_blank(15, 2);
    ds.variables[0].name = "Score".into();
    ds.variables[1].name = "Group".into();
    let data = [
        // Group A (mean = 10.0)
        (10.0, "A"), (12.0, "A"), (8.0, "A"), (9.0, "A"), (11.0, "A"),
        // Group B (mean = 14.0)
        (13.0, "B"), (15.0, "B"), (14.0, "B"), (12.0, "B"), (16.0, "B"),
        // Group C (mean = 22.0, higher variance)
        (18.0, "C"), (25.0, "C"), (21.0, "C"), (20.0, "C"), (26.0, "C"),
    ];
    for (r, (val, grp)) in data.iter().enumerate() {
        ds.set_cell(r, 0, &val.to_string()).expect("val");
        ds.set_cell(r, 1, grp).expect("grp");
    }

    let opts = OneWayAnovaOptions {
        show_tukey: false,
        show_bonferroni: false,
        show_games_howell: false,
        show_holm: false,
        show_fdr: false,
        show_lsd: true,
        show_scheffe: true,
        show_tamhane_t2: true,
        show_dunnett: true,
        dunnett_control: Some("A".into()),
        dunnett_side: "two-sided".into(),
        show_duncan: true,
        levene_method: "both".into(),
        show_descriptives: true,
        show_homogeneity: true,
        show_welch: true,
        show_brown_forsythe: true,
        show_means_plot: true,
        missing_mode: "analysis".into(),
    };
    let res = one_way_anova_configured(&ds, "Score", "Group", 0.05, &opts).expect("anova ok");

    // Check Robust Tests contains both Welch & Brown-Forsythe
    let robust = res
        .tables
        .iter()
        .find(|t| t.caption == "Robust Tests of Equality of Means")
        .expect("robust table");
    assert_eq!(robust.rows.len(), 2);
    assert_eq!(robust.rows[1][0], serde_json::json!("Brown–Forsythe ANOVA"));
    let bf_f = robust.rows[1][1].as_f64().expect("bf F");
    assert!(bf_f > 20.0, "expected strong BF F*, got {bf_f}");

    // Check Levene table has Based on Mean first
    let lev = res
        .tables
        .iter()
        .find(|t| t.caption.contains("Test of Homogeneity of Variances (Levene)"))
        .expect("levene table");
    assert_eq!(lev.rows.len(), 2);
    assert_eq!(lev.rows[0][0], serde_json::json!("Based on Mean"));

    // Check all 5 new Post-Hocs exist
    assert!(res.tables.iter().any(|t| t.caption.contains("Fisher's LSD")));
    assert!(res.tables.iter().any(|t| t.caption.contains("Scheffé")));
    assert!(res.tables.iter().any(|t| t.caption.contains("Tamhane's T2")));
    let dunnett = res
        .tables
        .iter()
        .find(|t| t.caption.contains("Dunnett"))
        .expect("dunnett table");
    // B vs A (diff=4) and C vs A (diff=12)
    assert_eq!(dunnett.rows.len(), 2);
    let c_vs_a_p = dunnett.rows[1][5].as_f64().expect("dunnett p");
    assert!(c_vs_a_p < 0.001, "C vs A should be highly significant, got {c_vs_a_p}");

    let duncan = res
        .tables
        .iter()
        .find(|t| t.caption.contains("Duncan Homogeneous Subsets"))
        .expect("duncan table");
    assert!(duncan.headers.len() >= 4); // Group, N, Subset 1, Subset 2...

    // Means plot chart added alongside boxplot
    assert_eq!(res.charts.len(), 2);
    assert_eq!(res.charts[1].chart_type, "line_multi");
}

#[test]
fn fisher_exact_2x2_matches_r_and_triggers_chisquare_guard_fallback() {
    use sigma_core::stats::relationships::{chi_square_crosstab, fisher_exact_2x2, fisher_exact_2x2_counts};

    // Lady Tasting Tea: [[3,1],[1,3]] -> p_two = 17/35 = 0.485714, p_greater = 0.242857, OR = 9.0
    let (p2, _pl, pg, or) = fisher_exact_2x2_counts(3, 1, 1, 3);
    assert!((p2 - 17.0 / 35.0).abs() < 1e-6, "p2={p2}");
    assert!((pg - 17.0 / 70.0).abs() < 1e-6, "pg={pg}");
    assert!((or - 9.0).abs() < 1e-9, "or={or}");

    // Asymmetric [[1,9],[11,3]] -> R fisher.test p = 0.002759456
    let (p2_asym, _, _, _) = fisher_exact_2x2_counts(1, 9, 11, 3);
    assert!((p2_asym - 0.002759456).abs() < 1e-5, "p2_asym={p2_asym}");

    // Zero cell [[0,5],[5,0]] -> p = 1 / C(10,5) * 2 = 2/252 = 0.0079365, OR = 0.0
    let (p2_zero, _, _, or_zero) = fisher_exact_2x2_counts(0, 5, 5, 0);
    assert!((p2_zero - 2.0 / 252.0).abs() < 1e-6, "p2_zero={p2_zero}");
    assert_eq!(or_zero, 0.0);

    // Build sparse 2x2 dataset -> Chi-Square emits guard with FisherExact action_request
    let mut ds = Dataset::new_blank(8, 2);
    ds.variables[0].name = "Treatment".into();
    ds.variables[1].name = "Outcome".into();
    let pairs = [
        ("Drug", "Yes"), ("Drug", "Yes"), ("Drug", "Yes"), ("Drug", "No"),
        ("Placebo", "Yes"), ("Placebo", "No"), ("Placebo", "No"), ("Placebo", "No"),
    ];
    for (r, (a, b)) in pairs.iter().enumerate() {
        ds.set_cell(r, 0, a).expect("a");
        ds.set_cell(r, 1, b).expect("b");
    }
    let chi_res = chi_square_crosstab(&ds, "Treatment", "Outcome", 0.05, true).expect("chi ok");
    let guard = chi_res
        .guards
        .iter()
        .find(|g| g.action_request.is_some())
        .expect("sparse 2x2 guard must provide Fisher fallback");
    assert_eq!(
        guard.action_request.as_ref().and_then(|v| v.get("kind")).and_then(|v| v.as_str()),
        Some("FisherExact")
    );

    let fisher_res = fisher_exact_2x2(&ds, "Treatment", "Outcome", 0.05).expect("fisher ok");
    assert!(fisher_res.title.contains("Fisher's Exact Test"));
    assert_eq!(fisher_res.tables[1].rows[0][1], serde_json::json!(0.4857));
}

#[test]
fn duncan_step_down_and_games_howell_constant_groups_and_var01_create() {
    // 1. Duncan step-down protection: n=5, MS_W ~ 2.5, SE_h ~ 0.707
    // ranges[2] ~ 2.18, ranges[3] ~ 2.28 -> means [0.0, 2.21, 2.24] must stay in 1 subset!
    let mut ds = Dataset::new_blank(15, 2);
    ds.variables[0].name = "Y".into();
    ds.variables[1].name = "G".into();
    let g_a = [-2.0, -1.0, 0.0, 1.0, 2.0];   // mean 0.00, var 2.5
    let g_b = [0.21, 1.21, 2.21, 3.21, 4.21]; // mean 2.21, var 2.5
    let g_c = [0.24, 1.24, 2.24, 3.24, 4.24]; // mean 2.24, var 2.5
    for i in 0..5 {
        ds.set_cell(i, 0, &g_a[i].to_string()).expect("a");
        ds.set_cell(i, 1, "A").expect("ga");
        ds.set_cell(i + 5, 0, &g_b[i].to_string()).expect("b");
        ds.set_cell(i + 5, 1, "B").expect("gb");
        ds.set_cell(i + 10, 0, &g_c[i].to_string()).expect("c");
        ds.set_cell(i + 10, 1, "C").expect("gc");
    }
    let res = one_way_anova_configured(
        &ds,
        "Y",
        "G",
        0.05,
        &OneWayAnovaOptions {
            show_tukey: false,
            show_bonferroni: false,
            show_games_howell: false,
            show_duncan: true,
            ..Default::default()
        },
    )
    .expect("duncan ok");
    let duncan = res
        .tables
        .iter()
        .find(|t| t.caption.contains("Duncan Homogeneous Subsets"))
        .expect("duncan table");
    // All 3 groups in 1 subset -> headers = [Group, N, Subset 1]
    assert_eq!(duncan.headers.len(), 3, "headers={:?}", duncan.headers);

    // 2. Games-Howell with 2 constant groups + 1 varying group -> no NaN / Inf
    let mut ds2 = Dataset::new_blank(9, 2);
    ds2.variables[0].name = "Y".into();
    ds2.variables[1].name = "G".into();
    let rows2 = [
        (5.0, "C1"), (5.0, "C1"), (5.0, "C1"),
        (8.0, "C2"), (8.0, "C2"), (8.0, "C2"),
        (1.0, "V3"), (4.0, "V3"), (7.0, "V3"),
    ];
    for (r, (v, g)) in rows2.iter().enumerate() {
        ds2.set_cell(r, 0, &v.to_string()).expect("v");
        ds2.set_cell(r, 1, g).expect("g");
    }
    let gh_res = one_way_anova_configured(
        &ds2,
        "Y",
        "G",
        0.05,
        &OneWayAnovaOptions {
            show_tukey: false,
            show_bonferroni: false,
            show_games_howell: true,
            show_tamhane_t2: true,
            ..Default::default()
        },
    )
    .expect("gh + tamhane constant groups ok");
    let gh = gh_res
        .tables
        .iter()
        .find(|t| t.caption.contains("Games-Howell"))
        .expect("gh table");
    let p_c1_c2 = gh.rows[0][5].as_f64().expect("finite p_adj");
    assert!(p_c1_c2.is_finite() && p_c1_c2 < 0.001);
    let tamhane = gh_res
        .tables
        .iter()
        .find(|t| t.caption.contains("Tamhane's T2"))
        .expect("tamhane table");
    let tam_p = tamhane.rows[0][5].as_f64().expect("finite tamhane p_adj");
    assert!(tam_p.is_finite() && tam_p < 0.001);

    // 3. Empty dataset: creating VAR01 at passive row 2 (col = 2) avoids VAR01 auto-name collision
    let mut empty = Dataset::new_empty();
    empty
        .update_or_create_variable(2, VariableMeta::numeric("VAR01"))
        .expect("create VAR01 at col 2");
    let names: Vec<&str> = empty.variables.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, vec!["VAR02", "VAR03", "VAR01"]);
}
