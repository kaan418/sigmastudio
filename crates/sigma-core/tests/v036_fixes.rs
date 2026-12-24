use sigma_core::dataset::Dataset;
use sigma_core::pipeline::{execute_analysis_with_views, AnalysisRequest};
fn data(csv: &str) -> Dataset {
    sigma_core::io::read_csv_bytes(csv.as_bytes()).unwrap()
}
fn run(ds: &Dataset, req: &str) -> sigma_core::stats::AnalysisResult {
    let r: AnalysisRequest = serde_json::from_str(req).unwrap();
    execute_analysis_with_views(ds, &r, None, None).unwrap().0
}
#[test]
fn missing_codes_are_left_out_of_means_and_scatter() {
    let mut ds = data("g,y,x\na,1,1\na,2,2\nb,20,3\nb,22,4\nb,99,5\n");
    ds.variables[1].missing_codes = vec!["99".into()];
    let t = &run(&ds, r#"{"kind":"Means","val_col":"y","grp_col":"g"}"#).tables[0];
    assert_eq!((t.rows[1][1].as_f64(), t.rows[1][2].as_f64()), (Some(2.0), Some(21.0)));
    let mut ds = data("x,y\n1,2\n2,4\n3,6\n4,8\n5,99\n");
    ds.variables[1].missing_codes = vec!["99".into()];
    let d = run(&ds, r#"{"kind":"Graph","graph_type":"scatter","x_col":"x","y_col":"y","grp_col":null}"#).decision;
    assert!(d.starts_with("N = 4") && d.contains("2.0000·x"), "{d}");
}
#[test]
fn unstack_keeps_pairs_together() {
    let mut ds = data("t,v\npre,10\npre,\npre,20\npost,12\npost,15\npost,26\n");
    sigma_core::transform::unstack_column(&mut ds, "v", "t").unwrap();
    let pre = ds.col_index("v_pre").unwrap();
    assert_eq!((0..3).map(|r| ds.valid_numeric_at(pre, r)).collect::<Vec<_>>(), [Some(10.0), None, Some(20.0)]);
}
#[test]
fn silhouette_of_a_lone_case_is_zero_like_r() {
    let ds = data("x,y\n1,1\n1.2,1.1\n0.9,1\n1.1,0.9\n1,1.2\n9,9\n");
    let d = run(&ds, r#"{"kind":"KMeans","columns":["x","y"],"k":2}"#).decision;
    assert!(d.contains("0.817"), "{d}"); // R cluster::silhouette 0.8170944
}
#[test]
fn residual_qq_and_histogram_axis() {
    let ds = data("x,y\n1,2.3\n2,3.8\n3,6.5\n4,7.4\n5,10.1\n6,12.4\n7,13.7\n8,16.2\n9,17.5\n10,20.1\n");
    let r = run(&ds, r#"{"kind":"LinearRegression","y_col":"y","x_cols":["x"]}"#);
    let q = r.charts.iter().find(|c| c.chart_type == "qq").unwrap().payload["x"].as_array().unwrap().clone();
    assert!((q[0].as_f64().unwrap() + 1.5466).abs() < 1e-3 && (q[9].as_f64().unwrap() - 1.5466).abs() < 1e-3, "{q:?}");
    let ds = data("y\n0.21\n0.24\n0.26\n0.27\n0.29\n0.30\n0.31\n0.33\n0.35\n0.38\n0.41\n");
    let h = run(&ds, r#"{"kind":"Graph","graph_type":"histogram","x_col":"y","y_col":null,"grp_col":null}"#);
    let mut l: Vec<String> = h.charts[0].payload["labels"].as_array().unwrap().iter().map(|v| v.to_string()).collect();
    l.dedup();
    assert_eq!(l.len(), 6);
}
#[test]
fn pasted_table_with_names_on_top() {
    let mut ds = Dataset::new_blank(5, 2);
    ds.paste_tsv(0, 0, "Şube\tPuan\nA\t12,5\nB\t13").unwrap();
    assert_eq!((ds.variables[0].name.as_str(), ds.variables[1].name.as_str()), ("Şube", "Puan"));
    assert_eq!(ds.valid_numeric_at(1, 0), Some(12.5));
}
#[test]
fn pasted_names_stay_unique() {
    let mut ds = Dataset::new_blank(5, 4);
    ds.paste_tsv(0, 0, "X_2\tX\tX\n1\t2\t3").unwrap();
    let names: Vec<&str> = ds.variables.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(&names[..3], ["X_2", "X", "X_3"]);
}
