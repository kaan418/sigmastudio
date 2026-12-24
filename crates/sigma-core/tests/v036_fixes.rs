use sigma_core::dataset::{ColumnData, Dataset};
use sigma_core::io::{read_csv_bytes_noted, write_csv_file_for};
use sigma_core::pipeline::{apply_transform_request, execute_analysis_with_views, AnalysisRequest, TransformRequest};
use sigma_core::sav::{read_sav_bytes, sav_losses, write_sav_bytes};
use sigma_core::transform::append_rows_noted;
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
fn try_run(ds: &Dataset, req: &str) -> Result<sigma_core::stats::AnalysisResult, String> {
    let r: AnalysisRequest = serde_json::from_str(req).unwrap();
    execute_analysis_with_views(ds, &r, None, None).map(|(r, _)| r)
}
fn transform(ds: &mut Dataset, req: &str) -> Result<String, String> {
    let r: TransformRequest = serde_json::from_str(req).unwrap();
    apply_transform_request(ds, &r)
}
fn num(ds: &Dataset, name: &str) -> Vec<Option<f64>> {
    let c = ds.col_index(name).unwrap();
    (0..ds.n_rows).map(|r| ds.valid_numeric_at(c, r)).collect()
}
fn text(ds: &Dataset, name: &str) -> Vec<String> {
    let c = ds.col_index(name).unwrap();
    (0..ds.n_rows).map(|r| ds.columns[c].raw_string(r)).collect()
}
#[test]
fn groups_with_one_value_count_like_in_r() {
    let ds = data("y,g\n1,a\n2,a\n3,a\n4,b\n6,b\n8,b\n20,c\n");
    let r = run(&ds, r#"{"kind":"OneWayAnova","val_col":"y","grp_col":"g"}"#);
    assert!(r.decision.starts_with("F(2, 4) = 48.6857, p = 0.0016"), "{}", r.decision);
    assert!(r.tables[0].rows[2][3].is_null(), "no SD from one value");
    let r = run(&ds, r#"{"kind":"KruskalWallis","val_col":"y","grp_col":"g"}"#);
    assert!(r.decision.starts_with("H(2) = 5.1429, p = 0.0764"), "{}", r.decision);
}
#[test]
fn logistic_with_large_units_and_constant_predictor() {
    let ds = data("x,y,k\n1200000,0,3\n2500000,0,3\n3100000,1,3\n4700000,0,3\n5200000,1,3\n6100000,0,3\n7400000,1,3\n8800000,1,3\n");
    let r = run(&ds, r#"{"kind":"LogisticRegression","y_col":"y","x_cols":["x"]}"#);
    let row = &r.tables[1].rows[1]; // R: 5.4616e-07, 4.1423e-07, p 0.18734
    assert_eq!((row[1].as_f64(), row[2].as_f64(), row[4].as_f64()), (Some(5.462e-7), Some(4.142e-7), Some(0.1873)));
    let e = try_run(&ds, r#"{"kind":"LogisticRegression","y_col":"y","x_cols":["x","k"]}"#).unwrap_err();
    assert!(e.contains("k"), "{e}");
    let t = &run(&ds, r#"{"kind":"Correlation","columns":["x","k"],"method":"pearson"}"#).tables[0];
    assert_eq!(t.rows[0][2].as_str(), Some("—"));
}
#[test]
fn empty_cells_keep_their_place_in_control_charts() {
    let ds = data("y,l\n10,2\n12,4\n,6\n11,8\n14,10\n13,12\n");
    let r = run(&ds, r#"{"kind":"ImrChart","column":"y"}"#);
    assert_eq!(r.tables[0].rows[1][1].as_f64(), Some(2.0)); // |12-10|, |14-11|, |13-14|
    let r = run(&ds, r#"{"kind":"TimeSeries","column":"l","ma_window":3,"forecast_steps":1}"#);
    assert!(r.decision.contains("p < .001"), "{}", r.decision);
}
#[test]
fn csv_rows_wider_than_the_header_and_files_without_names() {
    let (ds, note) = read_csv_bytes_noted("Ad,Puan\nAli,12,5\nVeli,13\n".as_bytes()).unwrap();
    assert_eq!(num(&ds, "VAR03"), [Some(5.0), None]);
    assert!(note.unwrap().contains("Row 2 has more values"));
    let (ds, note) = read_csv_bytes_noted(b"1.5;2\n3;4\n").unwrap();
    assert_eq!(num(&ds, "VAR01"), [Some(1.5), Some(3.0)]);
    assert!(note.unwrap().contains("only numbers"));
    let (ds, _) = read_csv_bytes_noted(b"2024;2025\n3;4\n").unwrap();
    assert_eq!((ds.n_rows, ds.variables[0].name.as_str()), (1, "2024"));
}
#[test]
fn na_in_text_is_missing_not_a_group() {
    let ds = data("g,x\nA,1\nNA,2\nB,3\nA,4\n");
    assert_eq!(ds.variables[0].missing_codes, ["NA"]);
    assert_eq!(text(&ds, "g")[1], "NA");
    let t = &run(&ds, r#"{"kind":"Means","val_col":"x","grp_col":"g"}"#).tables[0];
    assert!(t.rows.iter().all(|r| r[0].as_str() != Some("NA")));
}
#[test]
fn csv_for_a_decimal_comma_computer_reads_back() {
    let ds = data("Şehir,x,y\nİzmir,3.125,1250\n\"a;b\",0.5,2\n");
    let path = std::env::temp_dir().join("sigma_v036_locale.csv");
    write_csv_file_for(&ds, &path, true).unwrap();
    let raw = std::fs::read(&path).unwrap();
    assert!(raw.starts_with(b"\xEF\xBB\xBF"));
    assert!(String::from_utf8_lossy(&raw).contains("3,125;1250"));
    let back = sigma_core::io::read_csv_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!((num(&back, "x"), num(&back, "y")), (num(&ds, "x"), num(&ds, "y")));
    assert_eq!(text(&back, "Şehir"), text(&ds, "Şehir"));
}
#[test]
fn numbers_of_an_excel_file_are_not_read_as_text() {
    let mut ds = data("ad,x\na,1\nb,2\n");
    ds.columns[1] = ColumnData::Text(vec![Some("1,5".into()), Some("2,5".into())]);
    ds.variables[1].var_type = sigma_core::dataset::VarType::Text;
    let path = std::env::temp_dir().join("sigma_v036_mixed.xlsx");
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "x").unwrap();
    ws.write_number(1, 0, 3.125).unwrap();
    ws.write_string(2, 0, "1,5").unwrap();
    wb.save(&path).unwrap();
    let back = sigma_core::io::read_xlsx_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(num(&back, "x"), [Some(3.125), Some(1.5)]);
}
#[test]
fn sav_keeps_long_text_labels_and_reports_what_does_not_fit() {
    let long = "Çok uzun bir yanıt. ".repeat(40);
    let mut ds = data(&format!("kod,yorum,grup,p\n1,{long},birinci grup,5\n2,kısa,ikinci grup,-1\n"));
    ds.variables[2].value_labels.insert("birinci grup".into(), "Birinci".into());
    ds.variables[3].missing_codes = ["-1", "-2", "-3", "-4"].map(String::from).to_vec();
    let back = read_sav_bytes(&write_sav_bytes(&ds).unwrap()).unwrap();
    assert_eq!(back.variables.len(), 4);
    assert_eq!(text(&back, "yorum"), [long.trim_end(), "kısa"]);
    assert_eq!(back.variables[2].value_labels, ds.variables[2].value_labels);
    let lost = sav_losses(&ds);
    assert!(lost.len() == 1 && lost[0].contains("'p'") && lost[0].contains("-4"), "{lost:?}");
}
#[test]
fn old_turkish_sav_and_dates() {
    // A file with single-byte letters: "Agri" rewritten as A, 0xF0, r, 0xFD, and no encoding record
    let mut ds = data("sehir,t\nA#r%,14017536000\n");
    ds.variables[1].decimals = 0;
    let mut raw = write_sav_bytes(&ds).unwrap();
    for (a, b) in [(b'#', 0xF0), (b'%', 0xFD)] {
        for c in raw[176..].iter_mut().filter(|c| **c == a) {
            *c = b;
        }
    }
    // Numeric format F(5) of the second variable becomes DATE(20)
    let fmt = [0u8, 10, 5, 0, 0, 10, 5, 0];
    let at = raw.windows(8).position(|w| w == fmt).unwrap();
    (raw[at + 2], raw[at + 6]) = (20, 20);
    let back = read_sav_bytes(&raw).unwrap();
    assert_eq!(text(&back, "sehir"), ["Ağrı"]);
    assert_eq!(text(&back, "t"), ["2026-12-25"]);
}
#[test]
fn damaged_project_is_repaired_or_refused() {
    let mut ds = data("a,b\n1,x\n2,y\n");
    ds.n_rows = 9;
    let mut fixed = ds.clone().checked().unwrap();
    assert_eq!(fixed.n_rows, 2);
    assert!(transform(&mut fixed, r#"{"kind":"Sort","col_name":"a","ascending":false}"#).is_ok());
    ds.columns.pop();
    assert!(ds.checked().unwrap_err().contains("damaged"));
}
#[test]
fn recode_else_and_empty_target() {
    let mut ds = data("x\n1\n2\n99\n0.7\n");
    transform(&mut ds, r#"{"kind":"Recode","src_col":"x","target_col":"y","rules_text":"ELSE -> 0\n0,5..1 -> 5\n99 ->"}"#).unwrap();
    assert_eq!(num(&ds, "y"), [Some(5.0), Some(0.0), None, Some(5.0)]);
}
#[test]
fn append_joins_labels_and_missing_codes() {
    let mut ds = data("sex,p\n1,5\n2,99\n");
    ds.variables[0].value_labels.insert("1".into(), "Erkek".into());
    let mut other = data("sex,p\n1,-1\n3,98\n2,99\n");
    other.variables[0].value_labels = [("1", "Kadın"), ("3", "Diğer")].map(|(k, v)| (k.into(), v.into())).into();
    other.variables[1].missing_codes = vec!["-1".into(), "99".into()];
    let (_, _, notes) = append_rows_noted(&mut ds, &other).unwrap();
    assert!(notes[0].contains("1 means 'Erkek' here but 'Kadın'"), "{notes:?}");
    assert_eq!(ds.variables[0].value_labels["3"], "Diğer");
    // 99 is an ordinary value in the first file, so only the added 99 becomes empty
    assert_eq!(num(&ds, "p"), [Some(5.0), Some(99.0), None, Some(98.0), None]);
}
#[test]
fn turkish_letters_when_cleaning_and_sorting() {
    let mut ds = data("ad\nZEYNEP IŞIK\nibrahim\nçınar\nali\n");
    transform(&mut ds, r#"{"kind":"CleanText","columns":["ad"],"trim":true,"collapse_spaces":true,"case_mode":"title"}"#).unwrap();
    transform(&mut ds, r#"{"kind":"Sort","col_name":"ad","ascending":true}"#).unwrap();
    assert_eq!(text(&ds, "ad"), ["Ali", "Çınar", "İbrahim", "Zeynep Işık"]);
    let mut en = data("ad\nMILK\n");
    transform(&mut en, r#"{"kind":"CleanText","columns":["ad"],"trim":true,"collapse_spaces":true,"case_mode":"lower"}"#).unwrap();
    assert_eq!(text(&en, "ad"), ["milk"]);
}
#[test]
fn compute_with_spaces_in_names() {
    let mut ds = data("Exam Score,Exam Score 2,Pre-Test\n10,20,3\n");
    transform(&mut ds, r#"{"kind":"Compute","target_name":"t","formula":"Exam Score + Exam Score 2*2 - [Pre-Test]"}"#).unwrap();
    assert_eq!(num(&ds, "t"), [Some(47.0)]);
    let e = transform(&mut ds, r#"{"kind":"Compute","target_name":"t","formula":"Exam*2"}"#).unwrap_err();
    assert!(e.contains("[Exam Score]"), "{e}");
}
#[test]
fn a_saved_project_keeps_every_digit() {
    let mut ds = data("x\n68.415\n54.211\n60.654\n61.2\n");
    transform(&mut ds, r#"{"kind":"Standardize","columns":["x"]}"#).unwrap();
    ds.columns[0] = ColumnData::Numeric(vec![Some(1.3607331945467467), Some(61.037079089550076), Some(0.1 + 0.2), None]);
    let back: Dataset = serde_json::from_str(&serde_json::to_string_pretty(&ds).unwrap()).unwrap();
    assert_eq!(num(&back, "x"), num(&ds, "x"));
}
#[test]
fn unstack_without_numbers_leaves_the_data_alone() {
    let mut ds = data("g,ad\nA,Ali\nB,Can\n");
    assert!(sigma_core::transform::unstack_column(&mut ds, "ad", "g").is_err());
    assert_eq!(text(&ds, "ad"), ["Ali", "Can"]);
}
#[test]
fn pasting_a_header_wider_than_the_sheet_is_refused_untouched() {
    let mut ds = Dataset::new_blank(1, 1);
    let head: Vec<String> = (0..5001).map(|i| format!("c{i}")).collect();
    assert!(ds.paste_tsv(0, 0, &format!("{}\n1", head.join("\t"))).is_err());
    assert_eq!(ds.columns.len(), 1);
}
#[test]
fn year_headers_are_names_and_first_cases_are_not() {
    let names = |csv: &str| data(csv).variables.iter().map(|v| v.name.clone()).collect::<Vec<_>>();
    assert_eq!(names("2024,2023,2022\n5,6,7\n8,9,10\n"), ["2024", "2023", "2022"]);
    assert_eq!(names(",2018,2020\n1,5,6\n2,8,9\n"), ["VAR01", "2018", "2020"]);
    // Birth years are data, and so are measurements
    assert_eq!(names("1998,2001\n1999,2003\n"), ["VAR01", "VAR02"]);
    assert_eq!(names("12.5,30\n13,31\n"), ["VAR01", "VAR02"]);

    let paste = |t: &str| {
        let mut ds = Dataset::new_blank(0, 0);
        ds.paste_tsv(0, 0, t).unwrap();
        (ds.n_rows, ds.variables[0].name.clone())
    };
    assert_eq!(paste("Ad\tPuan\nAli\t7\nCan\t8").0, 2);
    for t in ["Ali\tNA\nVeli\t7\nCan\t8", "NA\n5\n7", "Kad\u{131}n\t-\nErkek\t12\nErkek\t13"] {
        assert_eq!(paste(t), (3, "VAR01".into()), "{t}");
    }
}
#[test]
fn one_column_csv_with_a_comma_in_its_name() {
    let mut ds = data("Boy\n180.5\n170.2\n");
    ds.variables[0].name = "Boy, cm".into();
    let path = std::env::temp_dir().join("sigma_boy_cm.csv");
    for decimal_comma in [true, false] {
        write_csv_file_for(&ds, &path, decimal_comma).unwrap();
        let back = sigma_core::io::read_csv_file(&path).unwrap();
        assert_eq!((back.variables.len(), back.variables[0].name.as_str()), (1, "Boy, cm"));
        assert_eq!(num(&back, "Boy, cm"), [Some(180.5), Some(170.2)]);
    }
    std::fs::remove_file(path).ok();
}
#[test]
fn an_id_as_group_gives_no_giant_pair_table() {
    let rows: String = (0..60).map(|i| format!("k{i},{}\n", (i * 37) % 61)).collect();
    let ds = data(&format!("id,x\n{rows}k0,3\nk1,9\n"));
    for q in [r#"{"kind":"KruskalWallis","val_col":"x","grp_col":"id","show_dunn":true}"#, r#"{"kind":"OneWayAnova","val_col":"x","grp_col":"id","show_tukey":true}"#] {
        let r = run(&ds, q);
        assert!(r.tables.iter().all(|t| t.rows.len() <= 61), "{q}");
        assert!(r.guards.iter().any(|g| g.assumption == "Post-Hoc Tables Left Out"), "{q}");
    }
}
#[test]
fn recode_open_ranges() {
    let mut ds = data("x\n1\n2\n3\n");
    transform(&mut ds, r#"{"kind":"Recode","src_col":"x","target_col":"y","rules_text":"-inf..2 -> 0\n2..inf -> 1"}"#).unwrap();
    assert_eq!(num(&ds, "y"), [Some(0.0), Some(0.0), Some(1.0)]);
}
#[test]
fn recipes_know_names_with_spaces() {
    use sigma_core::pipeline::{formula_identifiers, remap_formula_identifiers};
    assert_eq!(formula_identifiers("Exam Score 2*2 + sqrt([Pre-Test]) - log (x) + 1e-5"), ["Exam Score 2", "Pre-Test", "x"]);
    let map = [("Exam Score", "Not"), ("Pre-Test", "\u{d6}n Test"), ("x", "Son-Test")].map(|(a, b)| (a.to_string(), b.to_string())).into();
    assert_eq!(remap_formula_identifiers("Exam Score * 2 - [Pre-Test] + x/3", &map), "Not * 2 - \u{d6}n Test + [Son-Test]/3");
}
