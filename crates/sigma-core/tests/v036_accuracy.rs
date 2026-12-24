//! v0.3.6 accuracy regressions. Reference values come from R 4.6.1 (calls quoted per test).
use serde_json::{json, Value};
use sigma_core::dataset::Dataset;
use sigma_core::io::read_csv_bytes;
use sigma_core::pipeline::{execute_analysis_with_views, AnalysisRequest};
use sigma_core::AnalysisResult;

fn ds(csv: &str) -> Dataset {
    read_csv_bytes(csv.as_bytes()).expect("csv")
}
fn run(ds: &Dataset, req: Value) -> AnalysisResult {
    let req: AnalysisRequest = serde_json::from_value(req).expect("request");
    execute_analysis_with_views(ds, &req, None, None).expect("analysis").0
}
fn cell(r: &AnalysisResult, caption: &str, row: usize, col: usize) -> Value {
    let t = r.tables.iter().find(|t| t.caption.contains(caption)).unwrap_or_else(|| panic!("no table {caption}"));
    t.rows[row][col].clone()
}
fn close(v: &Value, want: f64, tol: f64) {
    let got = v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"));
    assert!((got - want).abs() <= tol, "got {got}, want {want}");
}

const PAIRS: &str = "a,b,hit\n5.3,5.1,0\n4.9,4.7,0\n6.1,5.8,0\n5.8,5.9,1\n5.0,4.7,0\n6.4,6.1,1\n5.5,5.7,1\n4.7,4.4,1\n6.0,5.6,0\n5.2,5.3,1\n5.9,5.4,1\n6.6,6.0,1\n";
const KMEANS_R_SIZES: [u64; 4] = [15, 16, 19, 30];
const SKEW: &str = "z\n2.1\n3.4\n1.9\n5.6\n4.4\n3.8\n2.7\n9.1\n4.0\n3.3\n6.2\n2.5\n";

#[test]
fn wilcoxon_ranks_equal_decimal_differences_as_ties() {
    // d <- round(a - b, 10); wilcox.test(d, exact = FALSE, correct = FALSE): V = 71 (W = 7), p = 0.011573
    let r = run(&ds(PAIRS), json!({"kind":"Wilcoxon","col1":"a","col2":"b"}));
    close(&cell(&r, "Test Statistics", 0, 1), 7.0, 1e-9);
    close(&cell(&r, "Test Statistics", 0, 5), 0.0116, 1e-4);
}

#[test]
fn kendall_p_uses_tie_corrected_variance() {
    // cor.test(x, y, method = "kendall", exact = FALSE): tau = 0.7, p = 0.0087975
    let d = ds("x,y\n1,2\n2,1\n2,3\n3,3\n3,4\n3,3\n4,5\n5,5\n5,6\n6,4\n");
    let r = run(&d, json!({"kind":"Correlation","columns":["x","y"],"method":"kendall"}));
    let c = cell(&r, "Correlations", 0, 2);
    assert!(c.as_str().unwrap().contains("0.7000**") && c.as_str().unwrap().contains("p=0.0088"), "{c}");
}

#[test]
fn gof_matches_proportions_to_category_order_not_appearance() {
    // counts: 1 = 30, 2 = 10, 3 = 20; chisq.test(c(30,10,20), p = c(.2,.3,.5)): X2 = 33.8889
    let mut csv = String::from("k\n");
    for (code, n) in [(3, 20), (1, 30), (2, 10)] {
        csv.push_str(&format!("{code}\n").repeat(n));
    }
    for p in ["0.2, 0.3, 0.5", "0,2; 0,3; 0,5"] {
        let r = run(&ds(&csv), json!({"kind":"GofChiSquare","column":"k","expected_probs":p}));
        close(&cell(&r, "Goodness-of-Fit", 0, 2), 33.8889, 1e-4);
        assert_eq!(cell(&r, "Goodness-of-Fit", 0, 3), json!("< .001"));
        assert_eq!(cell(&r, "Observed", 0, 1), json!(30));
    }
}

#[test]
fn ks_uses_lilliefors_p() {
    // D = 0.18869, nortest::lillie.test (Stephens branch, p > .1) = 0.2801; 40 000 simulated samples give 0.277
    let r = run(&ds(SKEW), json!({"kind":"Normality","column":"z"}));
    close(&cell(&r, "Tests of Normality", 2, 1), 0.1887, 1e-4);
    close(&cell(&r, "Tests of Normality", 2, 3), 0.2801, 1e-4);
}

#[test]
fn graphical_summary_median_ci_is_order_statistic_interval() {
    // sort(z)[c(j, n + 1 - j)] with j = qbinom(.025, 12, .5) = 3: [2.5, 5.6]
    let r = run(&ds(SKEW), json!({"kind":"GraphicalSummary","column":"z"}));
    let t = &r.tables[0];
    let row = t.rows.iter().find(|x| x[0].as_str().unwrap().contains("CI for Median")).unwrap();
    assert_eq!(row[1], json!("[2.5000, 5.6000]"));
}

#[test]
fn varimax_applies_kaiser_normalization() {
    // varimax(L)$loadings on the first two principal components of cor(m)
    let d = ds("p,q,r,s\n1,2,5,6\n2,1,3,3\n3,4,8,7\n4,3,1,2\n5,6,9,10\n6,5,2,1\n7,8,7,8\n8,7,4,4\n9,10,10,9\n10,9,6,5\n");
    let r = run(&d, json!({"kind":"FactorPca","columns":["p","q","r","s"],"n_factors":2,"use_varimax":true}));
    let want = [[0.050968, 0.996823], [0.365067, 0.928041], [0.957586, 0.248208], [0.984517, 0.113138]];
    for (i, w) in want.iter().enumerate() {
        let got: Vec<f64> = (1..3).map(|c| cell(&r, "Component Loadings", i, c).as_f64().unwrap().abs()).collect();
        let same = (got[0] - w[0]).abs() < 2e-4 && (got[1] - w[1]).abs() < 2e-4;
        let swapped = (got[0] - w[1]).abs() < 2e-4 && (got[1] - w[0]).abs() < 2e-4;
        assert!(same || swapped, "{got:?} vs {w:?}");
    }
}

#[test]
fn logistic_or_ci_and_labels_follow_alpha() {
    // exp(confint.default(glm(hit ~ a, binomial), level = .9))["a", ]: 0.3977, 12.8457
    let r = run(&ds(PAIRS), json!({"kind":"LogisticRegression","y_col":"hit","x_cols":["a"],"alpha":0.1}));
    let t = r.tables.iter().find(|t| t.caption.contains("Variables in the Equation")).unwrap();
    assert!(t.headers.iter().any(|h| h == "90% OR CI"), "{:?}", t.headers);
    let ci = t.rows[1].last().unwrap().to_string();
    assert!(ci.contains("0.398") && ci.contains("12.84") || ci.contains("0.3977"), "{ci}");
    let r = run(&ds(PAIRS), json!({"kind":"PairedT","col1":"a","col2":"b","alpha":0.025}));
    assert!(r.tables.iter().any(|t| t.headers.iter().any(|h| h.contains("97.5%"))));
}

#[test]
fn one_tailed_t_reports_direction_everywhere() {
    // t.test(z, mu = 3, alternative = "greater"): t(11) = 1.83, p = .04735, mean-difference CI [0.0193, Inf)
    let r = run(&ds(SKEW), json!({"kind":"OneSampleT","column":"z","mu0":3,"alternative":"greater"}));
    let apa = r.apa.clone().unwrap();
    assert!(apa.contains("t(11) = 1.83"), "{apa}");
    assert!(apa.contains("one-tailed"), "{apa}");
    let tables = serde_json::to_string(&r.tables).unwrap();
    assert!(tables.contains("∞") && tables.contains("0.0193"), "{tables}");
    assert!(r.r_code.contains("alternative = \"greater\""), "{}", r.r_code);
}

#[test]
fn two_way_anova_empty_cell_is_an_explicit_error() {
    let d = ds("y,A,B\n1,a,p\n2,a,p\n3,a,q\n4,a,q\n5,b,p\n6,b,p\n");
    let req: AnalysisRequest =
        serde_json::from_value(json!({"kind":"TwoWayAnova","val_col":"y","factor1":"A","factor2":"B"})).unwrap();
    assert!(execute_analysis_with_views(&d, &req, None, None).is_err());
}

#[test]
fn kmeans_escapes_poor_farthest_first_start() {
    // kmeans(scale(X), 3, nstart = 500) on the bundled sample must not beat the app's solution
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden-tests/datasets/sample_80.json")).unwrap();
    let d = sigma_core::io::load_golden_grid_json(&raw).unwrap();
    let req = json!({"kind":"KMeans","columns":["Yas","Arac_Yasi","Hasar_Tutari","Prim_Tutari"],"k":4});
    let (a, b) = (run(&d, req.clone()), run(&d, req));
    assert_eq!(serde_json::to_value(&a.tables).unwrap(), serde_json::to_value(&b.tables).unwrap());
    let mut sizes: Vec<u64> = a.tables[0].rows.iter().map(|r| r[1].as_u64().unwrap()).collect();
    sizes.sort_unstable();
    assert_eq!(sizes, KMEANS_R_SIZES);
}

#[test]
fn turkish_thousands_grouping_in_decimal_comma_columns() {
    let d = ds("v;w;k\n1.250;1.5;1.234.567\n12,5;1.250;2.000.000\n");
    assert_eq!(d.numeric_values("v").unwrap(), vec![1250.0, 12.5]);
    assert_eq!(d.numeric_values("w").unwrap(), vec![1.5, 1.25]);
    assert_eq!(d.numeric_values("k").unwrap(), vec![1_234_567.0, 2_000_000.0]);
}

#[test]
fn gof_text_categories_follow_the_turkish_alphabet() {
    let csv = String::from("k\n") + &"Kahve\n".repeat(30) + &"Çay\n".repeat(10) + &"ayran\n".repeat(20);
    let r = run(&ds(&csv), json!({"kind":"GofChiSquare","column":"k","expected_probs":"0.3, 0.2, 0.5"}));
    let order: Vec<Value> = (0..3).map(|i| cell(&r, "Observed", i, 0)).collect();
    assert_eq!(order, vec![json!("ayran"), json!("Çay"), json!("Kahve")]);
    assert!(r.r_code.contains("levels = c(\"ayran\", \"Çay\", \"Kahve\")"), "{}", r.r_code);
}

#[test]
fn borderline_p_reads_the_same_in_text_and_table() {
    // z = 3.3, two-sided p = 0.00096685
    let r = run(&ds("x\n1\n"), json!({"kind":"SummarizedTest","test_type":"one_sample_z",
        "params":{"n":100,"mean":10.33,"mu0":10,"sigma":1.0,"alternative":"two-sided"}}));
    assert!(serde_json::to_string(&r.tables).unwrap().contains("< .001"), "{:?}", r.tables);
    assert!(r.decision.contains("p < .001") && !r.decision.contains("0.0010"), "{}", r.decision);
}

#[test]
fn stray_quote_does_not_hide_the_tab_delimiter() {
    let d = ds("note\tscore\nsee,\"foo\t10\nbar\t20\n");
    assert_eq!(d.numeric_values("score").unwrap(), vec![10.0, 20.0]);
}

#[test]
fn discrete_inverse_probability_can_be_zero() {
    // qpois(.05, 1), qpois(.01, 4), qbinom(.5, 20, .03), qbinom(.5, 1, .5), qbinom(.5, 15, .5), qbinom(.05, 10, .5), qpois(.95, 4)
    for (dist, p, params, want) in [
        ("poisson", 0.05, json!({"lam": 1}), 0),
        ("poisson", 0.01, json!({"lam": 4}), 0),
        ("binom", 0.5, json!({"n": 20, "p": 0.03}), 0),
        ("binom", 0.5, json!({"n": 1, "p": 0.5}), 0),
        ("binom", 0.5, json!({"n": 15, "p": 0.5}), 7),
        ("binom", 0.05, json!({"n": 10, "p": 0.5}), 2),
        ("poisson", 0.95, json!({"lam": 4}), 8),
    ] {
        let r = sigma_core::stats::probability_calc(dist, "inv", p, &params).expect("inverse");
        assert_eq!(r.tables[0].rows[0][1], json!(want), "{dist} {params} p = {p}");
    }
}
