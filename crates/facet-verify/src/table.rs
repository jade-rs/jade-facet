use facet_rules::table::{Issue, Table};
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
        let status = row
            .matched
            .map_or_else(|| "true".into(), |v| format!("(= matched {v})"));
        let condition = format!(
            "(and {status} (<= {} yen {}))",
            row.from_yen, row.through_yen
        );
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
    let domain = format!(
        "(set-logic QF_LIA)
        (declare-const yen Int)
        (declare-const matched Bool)
        (assert (<= 0 yen {}))",
        u64::MAX
    );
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
