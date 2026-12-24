//! v0.3.6 import: text encodings and delimiter detection for external files.

use sigma_core::io::{decode_text_bytes, read_csv_bytes, read_csv_file, read_csv_str};
use sigma_core::{ColumnData, Dataset};

const LETTERS: &str = "ğüşıİöçĞÜŞÖÇ";

fn cp1254(text: &str) -> Vec<u8> {
    let (bytes, _, unmappable) = encoding_rs::WINDOWS_1254.encode(text);
    assert!(!unmappable);
    bytes.into_owned()
}

fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    std::iter::once(0xfeff_u16)
        .chain(text.encode_utf16())
        .flat_map(|u| if big_endian { u.to_be_bytes() } else { u.to_le_bytes() })
        .collect()
}

fn names(ds: &Dataset) -> Vec<&str> {
    ds.variables.iter().map(|v| v.name.as_str()).collect()
}

fn numbers(ds: &Dataset, col: usize) -> Vec<f64> {
    match &ds.columns[col] {
        ColumnData::Numeric(v) => v.iter().map(|x| x.expect("value")).collect(),
        ColumnData::Text(v) => panic!("column {col} is text: {v:?}"),
    }
}

fn texts(ds: &Dataset, col: usize) -> Vec<String> {
    (0..ds.n_rows).map(|r| ds.columns[col].raw_string(r)).collect()
}

fn turkish_table(d: char) -> String {
    format!("{LETTERS}{d}Boy\r\nIşık {LETTERS}{d}12,5\r\nÇağrı{d}13,25\r\n")
}

fn assert_turkish_table(ds: &Dataset) {
    assert_eq!(names(ds), [LETTERS, "Boy"]);
    assert_eq!(texts(ds, 0), [format!("Işık {LETTERS}"), "Çağrı".to_string()]);
    assert_eq!(numbers(ds, 1), [12.5, 13.25]);
}

#[test]
fn windows_1254_semicolon_csv() {
    let bytes = cp1254(&turkish_table(';'));
    assert!(std::str::from_utf8(&bytes).is_err());
    assert_turkish_table(&read_csv_bytes(&bytes).unwrap());
}

#[test]
fn windows_1254_file_on_disk() {
    let path = std::env::temp_dir().join(format!("sigma_v036_{}.csv", std::process::id()));
    std::fs::write(&path, cp1254(&turkish_table(';'))).unwrap();
    let ds = read_csv_file(&path);
    let _ = std::fs::remove_file(&path);
    assert_turkish_table(&ds.unwrap());
}

#[test]
fn utf8_with_and_without_bom() {
    let plain = turkish_table(';');
    assert_turkish_table(&read_csv_bytes(plain.as_bytes()).unwrap());
    let mut bom = vec![0xef, 0xbb, 0xbf];
    bom.extend_from_slice(plain.as_bytes());
    assert_eq!(decode_text_bytes(&bom), plain);
    assert_turkish_table(&read_csv_bytes(&bom).unwrap());
}

#[test]
fn utf16_tab_separated_both_byte_orders() {
    for big_endian in [false, true] {
        let bytes = utf16(&turkish_table('\t'), big_endian);
        assert_turkish_table(&read_csv_bytes(&bytes).unwrap());
    }
}

#[test]
fn utf8_tab_separated_with_decimal_commas() {
    let ds = read_csv_str("a\tb\n1,5\t2,25\n3,5\t4\n").unwrap();
    assert_eq!(names(&ds), ["a", "b"]);
    assert_eq!(numbers(&ds, 0), [1.5, 3.5]);
    assert_eq!(numbers(&ds, 1), [2.25, 4.0]);
}

#[test]
fn comma_files_still_split_on_comma() {
    let ds = read_csv_str("x,y,note\n1.5,2,a;b\n3,4,c\n").unwrap();
    assert_eq!(names(&ds), ["x", "y", "note"]);
    assert_eq!(numbers(&ds, 0), [1.5, 3.0]);
    assert_eq!(texts(&ds, 2), ["a;b", "c"]);
}

#[test]
fn quoted_delimiters_are_ignored() {
    let ds = read_csv_str("\"a;b;c;d\",y\n\"1;2\",3\n\"say \"\"x;y\"\"\",4\n").unwrap();
    assert_eq!(names(&ds), ["a;b;c;d", "y"]);
    assert_eq!(texts(&ds, 0), ["1;2", "say \"x;y\""]);

    let ds = read_csv_str("id;\"ad, soyad, unvan\"\n1;\"Ak, Ali\"\n").unwrap();
    assert_eq!(names(&ds), ["id", "ad, soyad, unvan"]);
    assert_eq!(texts(&ds, 1), ["Ak, Ali"]);

    // A quoted field spanning lines must not be counted as extra records.
    let ds = read_csv_str("a,b\n\"x;\ny;z\",1\n").unwrap();
    assert_eq!(names(&ds), ["a", "b"]);
    assert_eq!(ds.n_rows, 1);
}

#[test]
fn stray_quote_inside_field_does_not_hide_delimiters() {
    let ds = read_csv_str("boru 5\";adet\n1;2\n").unwrap();
    assert_eq!(names(&ds), ["boru 5\"", "adet"]);
}

#[test]
fn header_with_decimal_commas_does_not_win() {
    let ds = read_csv_str("Doz 1,5 mg;Doz 2,5 mg\n12,5;13,5\n14,5;15,5\n").unwrap();
    assert_eq!(names(&ds), ["Doz 1,5 mg", "Doz 2,5 mg"]);
    assert_eq!(numbers(&ds, 1), [13.5, 15.5]);

    // More commas than semicolons in the header; the rows settle it.
    let ds = read_csv_str("a (1,2,3);b\n1;2,5\n3;4\n").unwrap();
    assert_eq!(names(&ds), ["a (1,2,3)", "b"]);
    assert_eq!(numbers(&ds, 1), [2.5, 4.0]);

    let ds = read_csv_str("Ad, Soyad\tNot, ort.\nAk, Ali\t12,5\n").unwrap();
    assert_eq!(names(&ds), ["Ad, Soyad", "Not, ort."]);
    assert_eq!(numbers(&ds, 1), [12.5]);
}

#[test]
fn sep_line_is_honoured_and_removed() {
    for (sep, d) in [(";", ';'), (",", ','), ("\t", '\t'), ("|", '|')] {
        let text = format!("sep={sep}\r\na{d}b\r\n1{d}2\r\n");
        let ds = read_csv_str(&text).unwrap();
        assert_eq!(names(&ds), ["a", "b"], "sep={sep:?}");
        assert_eq!(numbers(&ds, 1), [2.0]);
    }
    let ds = read_csv_bytes(&utf16("sep=;\na;b\n1;2\n", false)).unwrap();
    assert_eq!(names(&ds), ["a", "b"]);
}

#[test]
fn single_column_files() {
    let ds = read_csv_str("Sınav notu\n85\n90\n").unwrap();
    assert_eq!(names(&ds), ["Sınav notu"]);
    assert_eq!(numbers(&ds, 0), [85.0, 90.0]);

    // Unquoted decimal commas must not be cut at the comma.
    let ds = read_csv_str("Boy\n12,5\n13,75\n").unwrap();
    assert_eq!(names(&ds), ["Boy"]);
    assert_eq!(numbers(&ds, 0), [12.5, 13.75]);

    let ds = read_csv_str("Boy, cm\n170\n180\n").unwrap();
    assert_eq!(names(&ds), ["Boy, cm"]);
    assert_eq!(numbers(&ds, 0), [170.0, 180.0]);
}

#[test]
fn header_only_and_carriage_return_files() {
    let ds = read_csv_str("a;b;c\r\n").unwrap();
    assert_eq!(names(&ds), ["a", "b", "c"]);
    assert_eq!(ds.n_rows, 0);

    let ds = read_csv_str("a;b\r1,5;2\r").unwrap();
    assert_eq!(numbers(&ds, 0), [1.5]);
}

#[test]
fn empty_and_tiny_inputs_do_not_panic() {
    for bytes in [
        &b""[..],
        b"\n",
        b"\r\n\r\n",
        b"\xef\xbb\xbf",
        b"\xff\xfe",
        b"\xfe\xff\x00",
        b"sep=;",
        b"\"",
        b"\xfd",
    ] {
        let _ = read_csv_bytes(bytes).map(|ds| assert_eq!(ds.n_rows, 0));
    }
}

#[test]
fn text_saved_with_an_excel_ending_opens_as_text() {
    use sigma_core::io::{list_excel_sheets_bytes, read_xlsx_bytes_noted, write_xlsx_file};
    for bytes in [utf16("62\t69\r\n68\t61\r\n", false), b"62\t69\r\n68\t61\r\n".to_vec()] {
        assert!(list_excel_sheets_bytes(&bytes).unwrap().is_empty());
        let (ds, note) = read_xlsx_bytes_noted(&bytes, None).unwrap();
        assert_eq!((numbers(&ds, 0), numbers(&ds, 1)), (vec![62.0, 68.0], vec![69.0, 61.0]));
        assert!(note.unwrap().starts_with("This file has an Excel ending but holds plain text"));
    }
    // "PK" alone is a column name, not a workbook
    assert_eq!(names(&read_xlsx_bytes_noted(b"PK;Puan\n1;2\n", None).unwrap().0), ["PK", "Puan"]);
    let refused = |bytes: &[u8], why: &str| {
        let e = read_xlsx_bytes_noted(bytes, None).unwrap_err();
        assert!(e.contains(why), "{e}");
        assert_eq!(list_excel_sheets_bytes(bytes).unwrap_err(), e);
    };
    refused(b"", "empty");
    refused(b"<html><table><tr><td>1</td></tr></table></html>", "web page");
    refused(&[1, 0, 2, 0, 3, 0], "not an Excel workbook");
    refused(b"PK\x03\x04broken", "Failed to open Excel");

    let path = std::env::temp_dir().join(format!("sigma_real_{}.xlsx", std::process::id()));
    write_xlsx_file(&read_csv_str("a,b\n1,2\n3,4\n").unwrap(), &path).unwrap();
    let real = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(list_excel_sheets_bytes(&real).unwrap()[0].rows, 2);
    assert_eq!(read_xlsx_bytes_noted(&real, None).unwrap().1, None);
}
