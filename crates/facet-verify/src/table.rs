use facet_rules::table::{Issue, Row, Table, TableChange};
use serde::Serialize;
use std::fmt::Write;

#[derive(Serialize)]
pub struct TableCheck {
    pub issues: Vec<Issue>,
    pub violations: Vec<Violation>,
}

#[derive(Serialize)]
pub struct Violation {
    pub row: String,
    pub yen: u64,
    pub matched: bool,
}

impl TableCheck {
    pub fn passed(&self) -> bool {
        self.issues.is_empty() && self.violations.is_empty()
    }
}

pub fn check_table(table: &Table, required_at: u64) -> Result<TableCheck, String> {
    let issues = table.issues()?;
    let mut violations = Vec::new();
    let mut count = String::from("(+ 0 0");
    let mut unsafe_rows = String::from("(or false false");
    for row in &table.rows {
        let condition = row_condition(row);
        write!(count, " (ite {condition} 1 0)").unwrap();
        if !row.executive {
            write!(unsafe_rows, " {condition}").unwrap();
            if row.through_yen >= required_at {
                violations.push(Violation {
                    row: row.id.clone(),
                    yen: row.from_yen.max(required_at),
                    matched: row.matched.unwrap_or(false),
                });
            }
        }
    }
    let mut reported = String::from("(or false false");
    for issue in &issues {
        write!(
            reported,
            " (and (= matched {}) (<= {} yen {}))",
            issue.matched, issue.from_yen, issue.through_yen
        )
        .unwrap();
    }
    count.push(')');
    reported.push(')');
    unsafe_rows.push(')');
    let domain = domain();
    let mismatch = format!(
        "{domain}
        (assert (distinct (distinct {count} 1) {reported}))
        (check-sat)"
    );
    if super::solve(&mismatch)? {
        return Err("z3 disagrees with the reported table gaps or overlaps".into());
    }
    let policy = format!(
        "{domain}
        (assert (and (>= yen {required_at}) {unsafe_rows}))
        (check-sat)"
    );
    if super::solve(&policy)? == violations.is_empty() {
        return Err("z3 disagrees with the reported approval violations".into());
    }
    Ok(TableCheck { issues, violations })
}

fn domain() -> String {
    format!(
        "(set-logic QF_LIA)
        (declare-const yen Int)
        (declare-const matched Bool)
        (assert (<= 0 yen {}))",
        u64::MAX
    )
}

fn row_condition(row: &Row) -> String {
    let status = row
        .matched
        .map_or_else(|| "true".into(), |v| format!("(= matched {v})"));
    format!(
        "(and {status} (<= {} yen {}))",
        row.from_yen, row.through_yen
    )
}

/// Prove that each changed decision has exactly one reported interval with
/// the right direction, and that no interval covers an unchanged decision.
pub fn verify_table_changes(
    current: &Table,
    proposed: &Table,
    changes: &[TableChange],
) -> Result<(), String> {
    let mut query = domain();
    for (name, table) in [("before", current), ("after", proposed)] {
        table.compile()?;
        write!(query, "\n(define-fun {name} () Bool (or false false").unwrap();
        for row in table.rows.iter().filter(|r| r.executive) {
            write!(query, " {}", row_condition(row)).unwrap();
        }
        query.push_str("))");
    }
    let mut count = String::from("(+ 0 0");
    let mut wrong = String::from("(or false false");
    for change in changes {
        let TableChange {
            matched,
            from_yen,
            through_yen,
            before,
            after,
        } = *change;
        if from_yen > through_yen || before == after {
            return Err(format!("invalid table change: {change:?}"));
        }
        let covers = format!("(and (= matched {matched}) (<= {from_yen} yen {through_yen}))");
        write!(count, " (ite {covers} 1 0)").unwrap();
        write!(
            wrong,
            " (and {covers} (or (distinct before {before}) (distinct after {after})))"
        )
        .unwrap();
    }
    count.push(')');
    wrong.push(')');
    write!(
        query,
        "
        (assert (or {wrong} (distinct {count} (ite (distinct before after) 1 0))))
        (check-sat)"
    )
    .unwrap();
    if !super::solve(&query)? {
        return Ok(());
    }

    query.push_str("\n(get-value (yen matched))");
    let model = super::run_z3(&query)?;
    let fields: Vec<_> = model
        .split(['(', ')', ' ', '\n', '\t', '\r'])
        .filter(|s| !s.is_empty())
        .collect();
    match fields.as_slice() {
        ["sat", "yen", yen, "matched", matched] => Err(format!(
            "z3 found a table change mismatch at matched={matched}, yen={yen}"
        )),
        _ => Err(format!("unexpected z3 counterexample: {model:?}")),
    }
}
