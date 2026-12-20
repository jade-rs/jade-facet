use facet_match::Settlement;
use facet_rules::Rule;
use serde::Serialize;
use std::fmt::Write;

#[derive(Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub settlement: Settlement,
    pub executive: bool,
}

pub fn decide(settlements: Vec<Settlement>, rule: Rule) -> Vec<Row> {
    settlements
        .into_iter()
        .map(|settlement| Row {
            executive: rule.requires_executive(settlement.due),
            settlement,
        })
        .collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn html(rows: &[Row]) -> String {
    let mut out = String::from(
        r#"<!doctype html><html lang="ja"><meta charset="utf-8"><title>入金照合表</title>
<style>body{font:16px system-ui;margin:5%;color:#153635}table{width:100%;border-collapse:collapse}th,td{padding:.75em;text-align:left;border-bottom:1px solid #bdd3cd;overflow-wrap:anywhere}th{background:#e4f3ed}td:nth-child(4),td:nth-child(5){text-align:right;font-variant-numeric:tabular-nums}tr{break-inside:avoid}</style>
<h1>入金照合表</h1><table><thead><tr><th>グループ</th><th>売上ID</th><th>入金ID</th><th>売上額（円）</th><th>入金額（円）</th><th>照合</th><th>役員承認</th></tr></thead><tbody>
"#,
    );
    for row in rows {
        let s = &row.settlement;
        let sales = s
            .sales
            .iter()
            .map(|id| escape(id))
            .collect::<Vec<_>>()
            .join("<br>");
        writeln!(out,"<tr><td>{}</td><td>{sales}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(&s.group),escape(s.payment.as_deref().unwrap_or("—")),s.due,s.paid,
            if s.matched {"一致"} else {"要確認"}, if row.executive {"必要"} else {"不要"}).unwrap();
    }
    out.push_str("</tbody></table></html>");
    out
}

mod statement;
pub use statement::{COLUMNS, Line, statement};

mod layout;
pub use layout::{Column, Filter, Layout, Rendered};
