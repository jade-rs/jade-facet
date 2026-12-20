use facet_query::{Entry, Query};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Allocation {
    pub payment: String,
    pub sales: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AllocationCheck {
    pub issues: Vec<AllocationIssue>,
}

#[derive(Debug, Serialize)]
pub struct AllocationIssue {
    pub code: &'static str,
    pub payment: String,
    pub sale: Option<String>,
    pub message: String,
}

struct Row {
    index: usize,
    group: usize,
    yen: u64,
}

fn index<'a>(
    kind: &str,
    entries: &'a [Entry],
    groups: &mut HashMap<&'a str, usize>,
) -> Result<HashMap<&'a str, Row>, String> {
    let mut rows = HashMap::new();
    for (i, entry) in entries.iter().enumerate() {
        if entry.id.trim().is_empty() || entry.group.trim().is_empty() {
            return Err(format!("{kind}のIDとグループを入力してください。"));
        }
        let next = groups.len();
        let row = Row {
            index: i + 1,
            group: *groups.entry(&entry.group).or_insert(next),
            yen: entry.yen,
        };
        if rows.insert(entry.id.as_str(), row).is_some() {
            return Err(format!("{kind}のID「{}」が重複しています。", entry.id));
        }
    }
    Ok(rows)
}

/// Check the entire proposal without enumerating candidates or changing the ledger.
pub fn check_allocations(
    query: &Query,
    sales: &[Entry],
    payments: &[Entry],
    choices: &[Allocation],
) -> Result<AllocationCheck, String> {
    let mut groups = HashMap::new();
    let sales = index("売上", sales, &mut groups)?;
    let payments = index("入金", payments, &mut groups)?;
    let mut used_payments = HashSet::new();
    let mut used_sales = HashSet::new();
    let mut issues = Vec::new();
    let mut smt = String::from("(set-logic QF_LIA)\n");
    // Known IDs start at 1. Including 0 in each distinct constraint rejects
    // unknown IDs as well as repeated references, even within a single choice.
    let mut payment_ids = String::from("0");
    let mut sale_ids = String::from("0");
    for choice in choices {
        let id = &choice.payment;
        let mut report = |code, sale: Option<&String>, message| {
            issues.push(AllocationIssue {
                code,
                payment: id.clone(),
                sale: sale.cloned(),
                message,
            });
        };
        let payment = payments.get(id.as_str());
        write!(payment_ids, " {}", payment.map_or(0, |p| p.index)).unwrap();
        if payment.is_none() {
            report(
                "unknown_payment",
                None,
                format!("入金「{id}」が見つかりません。"),
            );
        }
        if !used_payments.insert(id) {
            report(
                "reused_payment",
                None,
                format!("入金「{id}」が複数回指定されています。"),
            );
        }
        let n = choice.sales.len();
        writeln!(smt, "(assert (<= 1 {n} 3))").unwrap();
        if !(1..=3).contains(&n) {
            report(
                "size",
                None,
                format!("入金「{id}」に割り当てる売上は1〜3件です。現在は{n}件です。"),
            );
        }

        let mut sum = String::from("(+ 0 0");
        let mut total = Some(0_u128);
        for name in &choice.sales {
            let sale = sales.get(name.as_str());
            write!(sale_ids, " {}", sale.map_or(0, |s| s.index)).unwrap();
            if !used_sales.insert(name) {
                report(
                    "reused_sale",
                    Some(name),
                    format!("入金「{id}」の売上「{name}」はすでに割り当てられています。"),
                );
            }
            let Some(sale) = sale else {
                report(
                    "unknown_sale",
                    Some(name),
                    format!("入金「{id}」で指定した売上「{name}」が見つかりません。"),
                );
                total = None;
                continue;
            };
            write!(sum, " {}", sale.yen).unwrap();
            total = total.map(|v| v + u128::from(sale.yen));
            let min = query.min_yen;
            writeln!(smt, "(assert (>= {} {min}))", sale.yen).unwrap();
            if sale.yen < min {
                report(
                    "minimum",
                    Some(name),
                    format!("入金「{id}」の売上「{name}」は最低金額{min}円を下回ります。"),
                );
            }
            if let Some(p) = payment {
                writeln!(smt, "(assert (= {} {}))", p.group, sale.group).unwrap();
                if sale.group != p.group {
                    report(
                        "group",
                        Some(name),
                        format!("入金「{id}」と売上「{name}」のグループが異なります。"),
                    );
                }
            }
        }
        if let (Some(p), Some(total)) = (payment, total) {
            writeln!(smt, "(assert (= {sum}) {}))", p.yen).unwrap();
            if total != u128::from(p.yen) {
                report(
                    "amount",
                    None,
                    format!(
                        "入金「{id}」の金額{}円と売上合計{total}円が一致しません。",
                        p.yen
                    ),
                );
            }
        }
    }
    write!(
        smt,
        "(assert (distinct {payment_ids}))\n(assert (distinct {sale_ids}))\n(check-sat)"
    )
    .unwrap();
    if super::solve(&smt)? != issues.is_empty() {
        return Err("z3 disagrees with the reported allocation issues".into());
    }
    Ok(AllocationCheck { issues })
}
