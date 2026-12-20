mod excel;
mod sqlite;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

const MAX_INPUT: usize = 8 * 1024 * 1024;
const MAX_SHEETS: usize = 32;
const MAX_COLUMNS: usize = 256;
const MAX_CELL: usize = 32_767;

#[derive(Default)]
struct Budget {
    rows: usize,
    cells: usize,
    bytes: usize,
}

impl Budget {
    fn header(&mut self, columns: &[String]) -> Result<(), String> {
        if columns.is_empty() || columns.len() > MAX_COLUMNS {
            return Err(format!("列数は1〜{MAX_COLUMNS}列にしてください"));
        }
        let mut names = HashSet::new();
        for column in columns {
            let name = column.trim();
            if name.is_empty() || !names.insert(name) {
                return Err("列名が空欄または重複しています".into());
            }
        }
        self.fields(columns)
    }

    fn row(&mut self, fields: &[String], width: usize) -> Result<(), String> {
        if fields.len() != width {
            return Err("データの列数が見出しと一致しません".into());
        }
        self.rows += 1;
        if self.rows > 10_000 {
            return Err("データ行の合計が10,000行を超えています".into());
        }
        self.fields(fields)
    }

    fn fields(&mut self, fields: &[String]) -> Result<(), String> {
        self.cells += fields.len();
        if self.cells > 250_000 {
            return Err("セルの合計が250,000個を超えています".into());
        }
        for value in fields {
            self.bytes += value.len();
            if self.bytes > 16 * 1024 * 1024 {
                return Err("セルの文字列の合計が16 MiBを超えています".into());
            }
            if value.contains('\0') || value.encode_utf16().count() > MAX_CELL {
                return Err("セルにNUL文字が含まれているか、32,767文字を超えています".into());
            }
        }
        Ok(())
    }

    fn sheet(&mut self, sheet: &Sheet) -> Result<(), String> {
        self.header(&sheet.columns)?;
        for row in &sheet.rows {
            self.row(row, sheet.columns.len())?;
        }
        Ok(())
    }
}

pub fn read(filename: &str, bytes: &[u8]) -> Result<Vec<Sheet>, String> {
    if bytes.len() > MAX_INPUT {
        return Err("ファイルの上限は8 MiBです".into());
    }
    let filename = filename.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, extension) = filename.rsplit_once('.').unwrap_or_default();
    let sheets = match extension.to_ascii_lowercase().as_str() {
        "sqlite" | "sqlite3" | "db" | "db3" => {
            sqlite::read(bytes).map_err(|e| format!("SQLite を読み込めませんでした（{e}）"))?
        }
        "xlsx" => excel::read(bytes)
            .map_err(|e| format!("Excel ファイルを読み込めませんでした（{e}）"))?,
        "csv" => vec![read_csv(stem, bytes)?],
        _ => return Err("CSV、Excel（.xlsx）、SQLite のファイルを選択してください".into()),
    };
    if sheets.is_empty() {
        return Err("読み込めるシートまたはテーブルがありません".into());
    }
    Ok(sheets)
}

// The csv reader accepts unfinished quotes. Check those and cap the number
// of fields before it allocates a record for a long run of delimiters.
fn check_csv(bytes: &[u8]) -> Result<(), String> {
    enum Field {
        Start,
        Text,
        Quoted,
        Closing,
    }
    use Field::*;
    let mut state = Start;
    let mut width = 1;
    for byte in bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes) {
        state = match (state, byte) {
            (Quoted, b'"') => Closing,
            (Quoted, _) => Quoted,
            (Start | Closing, b'"') => Quoted,
            (_, b',') => {
                width += 1;
                if width > MAX_COLUMNS {
                    return Err(format!("列数の上限は{MAX_COLUMNS}列です"));
                }
                Start
            }
            (_, b'\r' | b'\n') => {
                width = 1;
                Start
            }
            (Closing, _) | (Text, b'"') => return Err("CSVの引用符の位置が不正です".into()),
            _ => Text,
        };
    }
    if matches!(state, Quoted) {
        return Err("CSVの引用符が閉じていません".into());
    }
    Ok(())
}

fn read_csv(stem: &str, bytes: &[u8]) -> Result<Sheet, String> {
    check_csv(bytes)?;
    let mut reader = csv::Reader::from_reader(bytes);
    let mut budget = Budget::default();
    let invalid = |e| format!("UTF-8のCSVとして読み込めませんでした（{e}）");
    let headers = reader.headers().map_err(invalid)?;
    let columns: Vec<_> = headers.iter().map(String::from).collect();
    budget.header(&columns)?;
    let mut rows = Vec::new();
    for record in reader.records() {
        let row: Vec<_> = record.map_err(invalid)?.iter().map(String::from).collect();
        budget.row(&row, columns.len())?;
        rows.push(row);
    }
    Ok(Sheet {
        name: if stem.trim().is_empty() { "CSV" } else { stem }.into(),
        columns,
        rows,
    })
}

fn csv_field(value: &str) -> String {
    let trimmed = value.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if trimmed.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        && !value
            .strip_prefix('-')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

pub fn csv(sheet: &Sheet) -> Result<Vec<u8>, String> {
    Budget::default().sheet(sheet)?;
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(b"\xef\xbb\xbf".to_vec());
    for row in std::iter::once(&sheet.columns).chain(&sheet.rows) {
        let fields = row.iter().map(|value| csv_field(value));
        writer.write_record(fields).map_err(|e| e.to_string())?;
    }
    writer.into_inner().map_err(|e| e.to_string())
}

pub fn xlsx(sheets: &[Sheet]) -> Result<Vec<u8>, String> {
    excel::write(sheets).map_err(|e| format!("Excel ファイルを作成できませんでした（{e}）"))
}
