use facet_formats::{Sheet, csv, read, xlsx};

#[test]
fn csv_preserves_quoted_fields_and_utf8() {
    let data = "ID,備考,円\r\n001,\"京,都\n東口\",-123\r\n";
    let sheet = read("path/to/入金.CSV", data.as_bytes()).unwrap().remove(0);
    assert_eq!(sheet.name, "入金");
    assert_eq!(sheet.rows[0], ["001", "京,都\n東口", "-123"]);
    let exported = csv(&sheet).unwrap();
    assert_eq!(exported, format!("\u{feff}{data}").as_bytes());
    assert_eq!(read("入金.csv", &exported).unwrap(), [sheet]);
}

#[test]
fn csv_escapes_formula_prefixes_in_headers_and_values() {
    let sheet = Sheet {
        name: "test".into(),
        columns: ["=1", "b", "c", "d", "e"].map(String::from).into(),
        rows: vec![
            ["\t+1", "@A1", "-1+1", " =2", "＝3"]
                .map(String::from)
                .into(),
        ],
    };
    let exported = csv(&sheet).unwrap();
    let escaped = read("escaped.csv", &exported).unwrap().remove(0);
    assert_eq!(escaped.columns[0], "'=1");
    assert_eq!(escaped.rows[0], ["'\t+1", "'@A1", "'-1+1", "' =2", "'＝3"]);
}

#[test]
fn rejects_invalid_inputs() {
    for bytes in [
        b"".as_slice(),
        b"\xff",
        b"a, \n",
        b"a, a\n",
        b"a,b\n1\n",
        b"a\n\0",
        b"\"id,yen",
        b"id\n\"open",
        b"id\n\"bad\"tail",
    ] {
        assert!(read("bad.csv", bytes).is_err());
    }
    assert!(read("bad.xls", b"a\n").is_err());
    assert!(read("large.csv", &vec![b' '; 8 * 1024 * 1024 + 1]).is_err());
    assert!(
        read(
            "long.csv",
            format!("a\n{}", "1\n".repeat(10_001)).as_bytes()
        )
        .is_err()
    );
}

#[test]
fn sqlite_reads_only_user_tables_and_stored_input_columns() {
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch(
        r#"
        CREATE TABLE "売""上" ("注文 ID", yen INTEGER, 倍 AS (yen*2), 備考);
        INSERT INTO "売""上" VALUES ('001', 5000, NULL);
        CREATE TABLE empty (id INTEGER PRIMARY KEY AUTOINCREMENT);
        CREATE VIEW summary AS SELECT * FROM "売""上";
        CREATE VIRTUAL TABLE search USING fts5(body);
    "#,
    )
    .unwrap();
    let bytes = db.serialize(rusqlite::MAIN_DB).unwrap();
    let sheets = read("bank.sqlite3", &bytes).unwrap();
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets[0].name, "empty");
    assert!(sheets[0].rows.is_empty());
    assert_eq!(sheets[1].name, "売\"上");
    assert_eq!(sheets[1].columns, ["注文 ID", "yen", "備考"]);
    assert_eq!(sheets[1].rows[0], ["001", "5000", ""]);
}

#[test]
fn rejects_invalid_sqlite_and_binary_columns() {
    assert!(read("bad.db", b"bad").is_err());
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE files(data); INSERT INTO files VALUES (x'ff');")
        .unwrap();
    let bytes = db.serialize(rusqlite::MAIN_DB).unwrap();
    assert!(read("files.sqlite", &bytes).is_err());
}

#[test]
fn xlsx_keeps_ids_literal_and_writes_safe_yen_as_numbers() {
    use calamine::{Data, Reader, Xlsx};
    use std::io::{Cursor, Read};
    let input = "ID,売上額（円）,メモ\n001,12000,=1+2\n002,-900,\n003,18446744073709551615,@A\n004,001,+1\n";
    let mut sheets = read("売上.csv", input.as_bytes()).unwrap();
    sheets.extend(read("入金.csv", b"ID,yen\nB01,11100").unwrap());
    let bytes = xlsx(&sheets).unwrap();
    assert_eq!(read("report.xlsx", &bytes).unwrap(), sheets);

    let mut workbook = Xlsx::new(Cursor::new(&bytes)).unwrap();
    let range = workbook.worksheet_range("売上").unwrap();
    assert_eq!(range[(1, 0)], Data::String("001".into()));
    assert_eq!(range[(1, 1)], Data::Float(12000.0));
    assert_eq!(range[(1, 2)], Data::String("=1+2".into()));
    assert_eq!(range[(2, 1)], Data::Float(-900.0));
    assert_eq!(range[(3, 1)], Data::String("18446744073709551615".into()));
    assert_eq!(range[(4, 1)], Data::String("001".into()));
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("state=\"frozen\"") && xml.contains("ySplit=\"1\""));
    assert!(xml.contains("<autoFilter"));
    assert!(!xml.contains("<f>"));
    xml.clear();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("FF0F766E"));
}

#[test]
fn xlsx_skips_empty_sheets_and_rows_and_fills_missing_cells() {
    let mut book = rust_xlsxwriter::Workbook::new();
    book.add_worksheet();
    let ws = book.add_worksheet();
    ws.write_string(2, 1, "id").unwrap();
    ws.write_string(2, 2, "yen").unwrap();
    ws.write_string(3, 1, "A").unwrap();
    ws.write_number(1_048_575, 2, 50).unwrap();
    let sheets = read("file.xlsx", &book.save_to_buffer().unwrap()).unwrap();
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0].columns, ["id", "yen"]);
    assert_eq!(sheets[0].rows, [["A", ""], ["", "50"]]);
}

#[test]
fn rejects_empty_invalid_and_ragged_workbooks() {
    assert!(read("empty.xlsx", b"broken").is_err());
    let mut book = rust_xlsxwriter::Workbook::new();
    book.add_worksheet();
    assert!(read("empty.xlsx", &book.save_to_buffer().unwrap()).is_err());
    let sheet = book.add_worksheet();
    sheet.write_string(0, 0, "id").unwrap();
    sheet.write_string(0, 2, "yen").unwrap();
    assert!(read("missing.xlsx", &book.save_to_buffer().unwrap()).is_err());
    assert!(xlsx(&[]).is_err());
    let mut malformed = read("test.csv", b"a,b\n1,2").unwrap();
    malformed[0].rows[0].pop();
    assert!(xlsx(&malformed).is_err());
    assert!(csv(&malformed[0]).is_err());
}

#[test]
fn xlsx_reads_formatted_dates_and_cached_values() {
    use rust_xlsxwriter::{ExcelDateTime, Format, Formula, Workbook};
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_string(0, 0, "日付").unwrap();
    sheet.write_string(0, 1, "金額").unwrap();
    let date = ExcelDateTime::from_ymd(2025, 6, 1).unwrap();
    sheet
        .write_datetime_with_format(1, 0, date, &Format::new().set_num_format("yyyy-mm-dd"))
        .unwrap();
    sheet
        .write_formula(1, 1, Formula::new("=500+40").set_result("540"))
        .unwrap();
    let sheets = read("daily.xlsx", &book.save_to_buffer().unwrap()).unwrap();
    assert_eq!(sheets[0].rows[0], ["2025-06-01", "540"]);
}

#[test]
fn limits_apply_to_expanded_shared_strings() {
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_string(0, 0, "備考").unwrap();
    let text = "a".repeat(30_000);
    for row in 1..=560 {
        sheet.write_string(row, 0, &text).unwrap();
    }
    let bytes = book.save_to_buffer().unwrap();
    assert!(read("large.xlsx", &bytes).is_err());
}

#[test]
fn xlsx_keeps_header_only_tables() {
    let sheets = read("empty.csv", b"id,yen\n").unwrap();
    let bytes = xlsx(&sheets).unwrap();
    assert_eq!(read("empty.xlsx", &bytes).unwrap(), sheets);
}

#[test]
fn rejects_large_zip_expansion_even_for_unused_entries() {
    use std::io::{self, Cursor, Read};
    use zip::{ZipWriter, write::SimpleFileOptions};
    let sheets = read("sales.csv", b"id,yen\nA,10\n").unwrap();
    let mut archive = ZipWriter::new_append(Cursor::new(xlsx(&sheets).unwrap())).unwrap();
    archive
        .start_file(
            "extra.bin",
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
    io::copy(&mut io::repeat(0).take(32 * 1024 * 1024), &mut archive).unwrap();
    let bytes = archive.finish().unwrap().into_inner();
    assert!(bytes.len() < 8 * 1024 * 1024);
    assert!(read("large.xlsx", &bytes).is_err());
}
