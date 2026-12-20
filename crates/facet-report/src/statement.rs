use super::escape;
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
    let title = escape(title);
    let caption = escape(caption);
    let mut out = format!(
        r#"<!doctype html><html lang="ja"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title} | {caption}</title><style>{}</style></head>
<body><header><b>JADE FACET</b><span>{caption}</span></header><h1>{title}</h1>
<table><thead><tr>"#,
        include_str!("statement.css")
    );
    for label in COLUMNS {
        write!(out, "<th>{label}</th>").unwrap();
    }
    out.push_str("</tr></thead><tbody>");
    let mut due = 0u128;
    let mut paid = 0u128;
    for row in rows {
        due += u128::from(row.due);
        paid += u128::from(row.paid);
        out.push_str(if row.matched {
            "<tr>"
        } else {
            "<tr class=\"warn\">"
        });
        for value in row.cells() {
            write!(out, "<td>{}</td>", escape(&value)).unwrap();
        }
        out.push_str("</tr>");
    }
    write!(out, r#"</tbody><tbody class="total"><tr><td colspan="3">合計　{}件</td><td>{due}</td><td>{paid}</td><td>{}</td><td colspan="3"></td></tr></tbody></table>
<footer>差額は入金額から売上額を引いた値です。役員承認は要否を示します。</footer></body></html>"#,
        rows.len(), paid as i128 - due as i128).unwrap();
    out
}
