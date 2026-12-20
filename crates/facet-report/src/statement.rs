use super::{Column, Filter, Layout, Rendered, escape};
use serde::Serialize;
use std::fmt::Write;

#[derive(Debug, Serialize)]
pub struct Line {
    pub group: String,
    pub sales: Vec<String>,
    pub payments: Vec<String>,
    pub due: u64,
    pub paid: u64,
    pub matched: bool,
    pub executive: bool,
    pub rule_id: String,
}

pub const COLUMNS: [&str; 9] = [
    "グループ",
    "売上ID",
    "入金ID",
    "売上額（円）",
    "入金額（円）",
    "差額（円）",
    "照合",
    "役員承認",
    "ルールID",
];

impl Line {
    pub fn cells(&self) -> Vec<String> {
        vec![
            self.group.clone(),
            self.sales.join("、"),
            self.payments.join("、"),
            self.due.to_string(),
            self.paid.to_string(),
            (i128::from(self.paid) - i128::from(self.due)).to_string(),
            if self.matched { "一致" } else { "要確認" }.into(),
            if self.executive { "必要" } else { "不要" }.into(),
            self.rule_id.clone(),
        ]
    }
}

pub fn statement(title: &str, caption: &str, rows: &[Line]) -> String {
    Layout {
        title: title.into(),
        columns: Column::ALL.to_vec(),
        filter: Filter::All,
        note: "差額は入金額から売上額を引いた値です。役員承認は要否を示します。".into(),
    }
    .project(rows)
    .html(caption)
}

impl Rendered {
    pub fn html(&self, caption: &str) -> String {
        let title = escape(&self.title);
        let caption = escape(caption);
        let mut out = format!(
            r#"<!doctype html><html lang="ja"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title} | {caption}</title><style>{}</style></head>
<body><header><b>JADE FACET</b><span>{caption}</span></header>
<section><h1>{title}</h1><span>合計　{}件</span></section>
<table><thead><tr>"#,
            include_str!("statement.css"),
            self.rows.len()
        );
        for (label, total) in self.columns.iter().zip(&self.totals) {
            let class = if total.is_empty() {
                ""
            } else {
                " class=\"amount\""
            };
            write!(out, "<th{class}>{}</th>", escape(label)).unwrap();
        }
        out.push_str("</tr></thead><tbody>");
        for row in &self.rows {
            out.push_str("<tr>");
            for ((value, label), total) in row.iter().zip(&self.columns).zip(&self.totals) {
                let class = if !total.is_empty() {
                    ""
                } else if label == COLUMNS[Column::Matched as usize] && value == "要確認" {
                    " class=\"warn\""
                } else {
                    " class=\"text\""
                };
                write!(out, "<td{class}>{}</td>", escape(value)).unwrap();
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody>");
        if self.totals.iter().any(|v| !v.is_empty()) {
            out.push_str("<tbody class=\"total\"><tr>");
            for (label, total) in self.columns.iter().zip(&self.totals) {
                let text = if label == COLUMNS[Column::Group as usize] {
                    "合計"
                } else {
                    total
                };
                write!(out, "<td>{}</td>", escape(text)).unwrap();
            }
            out.push_str("</tr></tbody>");
        }
        out.push_str("</table>");
        if !self.note.is_empty() {
            write!(out, "<footer>{}</footer>", escape(&self.note)).unwrap();
        }
        out.push_str("</body></html>");
        out
    }
}
