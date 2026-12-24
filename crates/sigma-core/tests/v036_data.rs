//! Missing-value ranges, repeated column names and Excel worksheets / dates.

use sigma_core::dataset::{parse_missing_range, ColumnData, Dataset, VarType};
use sigma_core::io::{read_csv_bytes, read_csv_bytes_noted};
use sigma_core::sav::{read_sav_bytes, write_sav_bytes};
use sigma_core::stats::column_quick_peek;

fn with_codes(codes: &[&str]) -> Dataset {
    let mut ds = read_csv_bytes(b"score\n10\n20\n30\n97\n98\n99\n-5\n").unwrap();
    ds.variables[0].missing_codes = codes.iter().map(|c| c.to_string()).collect();
    ds
}

fn valid(ds: &Dataset) -> (usize, usize) {
    let p = column_quick_peek(ds, "score").unwrap();
    (p.valid_n, p.missing_n)
}

#[test]
fn ranges_of_missing_values_are_left_out() {
    assert_eq!(valid(&with_codes(&["97 THRU 99"])), (4, 3));
    assert_eq!(valid(&with_codes(&["97 thru 99", "-5"])), (3, 4));
    assert_eq!(valid(&with_codes(&["LO THRU 0", "99"])), (5, 2));
    assert_eq!(valid(&with_codes(&["90 thru highest"])), (4, 3));
    assert_eq!(valid(&with_codes(&["-5"])), (6, 1));
    for bad in ["99 THRU 97", "97-99", "97 THRU", "97 THRU 99 100", "a THRU b", "-1", "THRU"] {
        assert_eq!(parse_missing_range(bad), None, "{bad}");
    }
}

#[test]
fn sav_files_keep_missing_ranges_and_codes() {
    let cases: [&[&str]; 6] = [
        &["97 THRU 99"],
        &["97 THRU 99", "-5"],
        &["LO THRU 0"],
        &["0.5 THRU HI", "-5"],
        &["97", "98", "99"],
        &[],
    ];
    for codes in cases {
        let ds = with_codes(codes);
        let back = read_sav_bytes(&write_sav_bytes(&ds).unwrap()).unwrap();
        assert_eq!(back.variables[0].missing_codes, codes);
        assert_eq!(valid(&back), valid(&ds));
    }
}

#[test]
fn sav_files_keep_missing_codes_of_text() {
    let mut ds = read_csv_bytes("city,n\nIzmir,1\nyok,2\nVan,3\n".as_bytes()).unwrap();
    assert_eq!(ds.variables[0].var_type, VarType::Text);
    ds.variables[0].missing_codes = vec!["yok".into(), "?".into()];
    let back = read_sav_bytes(&write_sav_bytes(&ds).unwrap()).unwrap();
    assert_eq!(back.variables[0].missing_codes, ["yok", "?"]);
    let p = column_quick_peek(&back, "city").unwrap();
    assert_eq!((p.valid_n, p.missing_n), (2, 1));
}

#[test]
fn repeated_column_names_become_unique() {
    let (ds, note) = read_csv_bytes_noted(b"not,not,not_2,ad,not\n1,2,3,a,5\n4,5,6,b,8\n").unwrap();
    let names: Vec<&str> = ds.variables.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["not", "not_3", "not_2", "ad", "not_4"]);
    let ColumnData::Numeric(second) = &ds.columns[ds.col_index("not_3").unwrap()] else { panic!() };
    assert_eq!(second, &[Some(2.0), Some(5.0)]);
    assert_eq!(note.unwrap(), "Repeated column names were renamed: not_3, not_4");
    assert_eq!(read_csv_bytes_noted(b"a,b\n1,2\n").unwrap().1, None);
}

#[cfg(feature = "excel")]
mod excel {
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
    use sigma_core::io::{list_excel_sheets, read_xlsx_file, read_xlsx_file_noted};

    fn file(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("sigma_{}_{name}.xlsx", std::process::id()))
    }

    #[test]
    fn dates_and_times_are_readable() {
        let path = file("dates");
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        for (c, h) in ["day", "moment", "clock", "elapsed", "n"].iter().enumerate() {
            ws.write(0, c as u16, *h).unwrap();
        }
        let day = ExcelDateTime::from_ymd(2026, 12, 20).unwrap();
        let moment = ExcelDateTime::from_ymd(2026, 12, 20).unwrap().and_hms(14, 30, 0).unwrap();
        let clock = ExcelDateTime::from_hms(9, 5, 7).unwrap();
        ws.write_with_format(1, 0, &day, &Format::new().set_num_format("dd.mm.yyyy")).unwrap();
        ws.write_with_format(1, 1, &moment, &Format::new().set_num_format("dd.mm.yyyy hh:mm")).unwrap();
        ws.write_with_format(1, 2, &clock, &Format::new().set_num_format("hh:mm:ss")).unwrap();
        ws.write_with_format(1, 3, 1.5, &Format::new().set_num_format("[h]:mm")).unwrap();
        ws.write(1, 4, 46376).unwrap();
        // One hair before midnight, as formulas such as =A1+24*(1/24) leave it
        ws.write_with_format(2, 1, 46380.99999999999, &Format::new().set_num_format("dd.mm.yyyy")).unwrap();
        wb.save(&path).unwrap();
        let ds = read_xlsx_file(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let row: Vec<String> = ds.columns.iter().map(|c| c.raw_string(0)).collect();
        assert_eq!(row, ["2026-12-20", "2026-12-20 14:30", "09:05:07", "1.5", "46376"]);
        assert_eq!(ds.columns[1].raw_string(1), "2026-12-25");
    }

    #[test]
    fn worksheets_with_data_are_listed_and_can_be_picked() {
        let path = file("sheets");
        let mut wb = Workbook::new();
        wb.add_worksheet().set_name("Kapak").unwrap();
        for (name, value) in [("Vize", 50), ("Final", 80)] {
            let ws = wb.add_worksheet();
            ws.set_name(name).unwrap();
            ws.write(0, 0, "not").unwrap();
            ws.write(1, 0, value).unwrap();
            ws.write(2, 0, value).unwrap();
        }
        let hidden = wb.add_worksheet();
        hidden.set_name("Gizli").unwrap().set_hidden(true);
        hidden.write(0, 0, "x").unwrap();
        wb.save(&path).unwrap();

        let sheets = list_excel_sheets(&path).unwrap();
        let first = read_xlsx_file(&path).unwrap();
        let (last, _) = read_xlsx_file_noted(&path, Some("Final")).unwrap();
        let missing = read_xlsx_file_noted(&path, Some("Yok"));
        std::fs::remove_file(&path).unwrap();
        let got: Vec<(&str, usize, usize)> =
            sheets.iter().map(|s| (s.name.as_str(), s.rows, s.cols)).collect();
        assert_eq!(got, [("Vize", 2, 1), ("Final", 2, 1)]);
        assert_eq!(first.columns[0].raw_string(0), "50");
        assert_eq!(last.columns[0].raw_string(0), "80");
        assert!(missing.is_err());
    }
}
