use crate::{Decision, Job, book::View, decide_rows};
use facet_match::Settlement;
use facet_rules::table::{Table, TableChange};
use serde::Serialize;

#[derive(Serialize)]
pub struct TableDiff {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    pub changes: Vec<TableChange>,
    pub affected: Vec<TableImpact>,
}

#[derive(Serialize)]
pub struct TableImpact {
    pub group: String,
    pub payment: Option<String>,
    pub due: u64,
    pub matched: bool,
    pub before: bool,
    pub after: bool,
    pub before_id: String,
    pub after_id: String,
}

impl Job {
    pub fn diff_table(&self, current: &Table, proposed: &Table) -> Result<TableDiff, String> {
        compare(current, proposed, None, self.settlements()?)
    }
}

impl View {
    fn confirmed(self) -> impl Iterator<Item = Settlement> {
        self.state.confirmed.into_iter().map(|row| row.settlement)
    }

    pub fn decide(self, table: &Table) -> Result<Vec<Decision>, String> {
        decide_rows(table, self.confirmed())
    }

    pub fn diff_table(self, current: &Table, proposed: &Table) -> Result<TableDiff, String> {
        compare(current, proposed, Some(self.revision), self.confirmed())
    }
}

fn compare(
    current: &Table,
    proposed: &Table,
    revision: Option<u64>,
    rows: impl IntoIterator<Item = Settlement>,
) -> Result<TableDiff, String> {
    let old = current
        .compile()
        .map_err(|e| format!("current table: {e}"))?;
    let new = proposed
        .compile()
        .map_err(|e| format!("proposed table: {e}"))?;
    let mut affected = Vec::new();
    for row in rows {
        let before = old.decide(row.due, row.matched);
        let after = new.decide(row.due, row.matched);
        if before.executive != after.executive {
            affected.push(TableImpact {
                group: row.group,
                payment: row.payment,
                due: row.due,
                matched: row.matched,
                before: before.executive,
                after: after.executive,
                before_id: before.id.clone(),
                after_id: after.id.clone(),
            });
        }
    }
    Ok(TableDiff {
        revision,
        changes: old.changes(&new),
        affected,
    })
}
