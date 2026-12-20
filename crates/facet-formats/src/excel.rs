use std::error::Error;
use std::io::{self, Cursor, Read};

use calamine::{Data, DataRef, Reader, Xlsx};
use rust_xlsxwriter::{Format, FormatAlign, Workbook};

use super::{Budget, MAX_CELL, MAX_COLUMNS, MAX_SHEETS, Sheet};

fn check_archive(bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > 1024 {
        return Err("Excel ファイルの構成要素が多すぎます".into());
    }
    // Count actual expanded bytes before handing the archive to the XML reader.
    let mut remaining = 32 * 1024 * 1024;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let size = entry.size();
        if size > remaining {
            return Err("展開後のサイズが32 MiBを超えています".into());
        }
        if io::copy(&mut entry.take(size + 1), &mut io::sink())? != size {
            return Err("展開後のサイズが不正です".into());
        }
        remaining -= size;
    }
    Ok(())
}

fn cell_text(cell: &DataRef<'_>) -> Result<String, String> {
    Ok(match cell {
        DataRef::SharedString(s) if s.len() > MAX_CELL * 3 => {
            return Err("セルの文字列が長すぎます".into());
        }
        DataRef::SharedString(s) => (*s).to_owned(),
        DataRef::String(s) => s.clone(),
        DataRef::DateTime(date) if date.is_datetime() && date.as_f64() >= 1.0 => {
            let (year, month, day, hour, min, sec, ms) = date.to_ymd_hms_milli();
            let date = format!("{year:04}-{month:02}-{day:02}");
            match (hour, min, sec, ms) {
                (0, 0, 0, 0) => date,
                (_, _, _, 0) => format!("{date} {hour:02}:{min:02}:{sec:02}"),
                _ => format!("{date} {hour:02}:{min:02}:{sec:02}.{ms:03}"),
            }
        }
        value => Data::from(value.clone()).to_string(),
    })
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Sheet>, Box<dyn Error>> {
    check_archive(bytes)?;
    let mut book = Xlsx::new(Cursor::new(bytes))?;
    let mut sheets = Vec::new();
    let mut budget = Budget::default();
    let names = book.sheet_names();
    if names.len() > MAX_SHEETS {
        return Err(format!("シート数の上限は{MAX_SHEETS}です").into());
    }
    for name in names {
        let mut cells = book.worksheet_cells_reader(&name)?;
        let mut columns = Vec::new();
        let mut rows = Vec::new();
        let mut finish = |mut row: Vec<String>| -> Result<(), String> {
            if columns.is_empty() {
                budget.header(&row)?;
                columns = row;
            } else {
                if row.len() < columns.len() {
                    row.resize(columns.len(), String::new());
                }
                budget.row(&row, columns.len())?;
                rows.push(row);
            }
            Ok(())
        };

        // A dense range can be huge even when the workbook contains only two cells.
        let mut row = Vec::new();
        let mut current = None;
        let mut start = None;
        while let Some(cell) = cells.next_cell()? {
            let (y, x) = cell.get_position();
            let value = cell_text(cell.get_value())?;
            if value.is_empty() {
                continue;
            }
            if current.is_some_and(|prev| y < prev) {
                return Err("行の順序が不正です".into());
            }
            if current != Some(y) && !row.is_empty() {
                finish(std::mem::take(&mut row))?;
            }
            current = Some(y);
            let offset = x
                .checked_sub(*start.get_or_insert(x))
                .ok_or("見出しの左に値があります")? as usize;
            if offset >= MAX_COLUMNS || offset < row.len() {
                return Err(format!("列の位置が不正か、{MAX_COLUMNS}列を超えています").into());
            }
            row.resize(offset, String::new());
            row.push(value);
        }
        if !row.is_empty() {
            finish(row)?;
            sheets.push(Sheet {
                name,
                columns,
                rows,
            });
        }
    }
    Ok(sheets)
}

fn yen_column(label: &str) -> bool {
    let label = label.trim();
    label.eq_ignore_ascii_case("yen")
        || label.ends_with("_yen")
        || label.ends_with("（円）")
        || label.ends_with("(円)")
        || label.ends_with("金額")
        || matches!(
            label,
            "円" | "入金額" | "売上額" | "差額" | "残額" | "合計額"
        )
}

fn yen_value(value: &str) -> Option<f64> {
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.len() > 15
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || (digits.starts_with('0') && value != "0")
    {
        return None;
    }
    value.parse().ok()
}

fn width(value: &str) -> usize {
    value
        .chars()
        .take(48)
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum()
}

pub(super) fn write(sheets: &[Sheet]) -> Result<Vec<u8>, Box<dyn Error>> {
    if sheets.is_empty() || sheets.len() > MAX_SHEETS {
        return Err(format!("シート数は1〜{MAX_SHEETS}にしてください").into());
    }
    let mut budget = Budget::default();
    let mut workbook = Workbook::new();
    let teal = 0x0F766E;
    let header = Format::new()
        .set_bold()
        .set_background_color(teal)
        .set_font_color(0xFFFFFF)
        .set_align(FormatAlign::VerticalCenter);
    let yen = Format::new().set_num_format("#,##0;[Red]-#,##0;0");
    for sheet in sheets {
        budget.sheet(sheet)?;
        let ws = workbook.add_worksheet();
        ws.set_name(&sheet.name)?
            .set_tab_color(teal)
            .set_freeze_panes(1, 0)?
            .set_row_height(0, 25)?
            .autofilter(
                0,
                0,
                sheet.rows.len() as u32,
                sheet.columns.len() as u16 - 1,
            )?;
        for (index, label) in sheet.columns.iter().enumerate() {
            let col = index as u16;
            ws.write_string_with_format(0, col, label, &header)?;
            let money = yen_column(label);
            let mut chars = width(label) + 5;
            for (i, row) in sheet.rows.iter().enumerate() {
                let y = i as u32 + 1;
                let value = &row[index];
                if money && let Some(amount) = yen_value(value) {
                    ws.write_number_with_format(y, col, amount, &yen)?;
                    chars = chars.max(value.len() + 6);
                } else {
                    ws.write_string(y, col, value)?;
                    chars = chars.max(width(value) + 3);
                }
            }
            ws.set_column_width(col, chars.clamp(14, 48) as f64)?;
        }
    }
    Ok(workbook.save_to_buffer()?)
}
