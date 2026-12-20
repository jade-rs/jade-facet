use std::error::Error;

use rusqlite::{Connection, MAIN_DB, config::DbConfig, limits::Limit, types::ValueRef};

use super::{Budget, MAX_COLUMNS, MAX_INPUT, MAX_SHEETS, Sheet};

fn identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Sheet>, Box<dyn Error>> {
    let mut db = Connection::open_in_memory()?;
    db.deserialize_read_exact(MAIN_DB, bytes, bytes.len(), true)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)?;
    db.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
    db.set_limit(Limit::SQLITE_LIMIT_COLUMN, MAX_COLUMNS as i32)?;
    db.set_limit(Limit::SQLITE_LIMIT_LENGTH, MAX_INPUT as i32)?;

    let mut tables = db.prepare("PRAGMA main.table_list")?;
    let mut records = tables.query([])?;
    let mut names = Vec::new();
    while let Some(record) = records.next()? {
        let name: String = record.get("name")?;
        if record.get::<_, String>("type")? == "table" && !name.starts_with("sqlite_") {
            names.push(name);
            if names.len() > MAX_SHEETS {
                return Err(format!("テーブル数の上限は{MAX_SHEETS}です").into());
            }
        }
    }
    names.sort();
    let mut budget = Budget::default();
    let mut sheets = Vec::new();
    for name in names {
        let table = identifier(&name);
        // table_info excludes hidden and generated columns.
        let mut info = db.prepare(&format!("PRAGMA main.table_info({table})"))?;
        let columns = info
            .query_map([], |row| row.get::<_, String>("name"))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        budget.header(&columns)?;
        let projection = columns
            .iter()
            .map(|c| identifier(c))
            .collect::<Vec<_>>()
            .join(",");
        let mut select = db.prepare(&format!("SELECT {projection} FROM main.{table}"))?;
        let mut records = select.query([])?;
        let mut rows = Vec::new();
        while let Some(record) = records.next()? {
            let mut row = Vec::with_capacity(columns.len());
            for (index, column) in columns.iter().enumerate() {
                row.push(match record.get_ref(index)? {
                    ValueRef::Null => String::new(),
                    ValueRef::Integer(n) => n.to_string(),
                    ValueRef::Real(n) => n.to_string(),
                    ValueRef::Text(text) => std::str::from_utf8(text)?.to_owned(),
                    ValueRef::Blob(_) => {
                        return Err(format!(
                            "{name} の {column} 列にバイナリデータが含まれています"
                        )
                        .into());
                    }
                });
            }
            budget.row(&row, columns.len())?;
            rows.push(row);
        }
        sheets.push(Sheet {
            name,
            columns,
            rows,
        });
    }
    Ok(sheets)
}
