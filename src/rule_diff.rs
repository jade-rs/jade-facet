use crate::Job;
use facet_report::Row;
use facet_rules::{Change, Rule};
use serde::Serialize;

#[derive(Serialize)]
pub struct RuleDiff {
    pub current: Rule,
    pub proposed: Rule,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    pub changes: Vec<Change>,
    pub affected: Vec<Impact>,
}

#[derive(Serialize)]
pub struct Impact {
    pub group: String,
    pub payment: Option<String>,
    pub due: u64,
    pub before: bool,
    pub after: bool,
}

impl Job {
    pub fn diff_rule(&self, proposed: Rule) -> Result<RuleDiff, String> {
        compare(self.rule, proposed, None, self.run()?)
    }
}

pub(crate) fn compare(
    current: Rule,
    proposed: Rule,
    revision: Option<u64>,
    rows: Vec<Row>,
) -> Result<RuleDiff, String> {
    let change = facet_verify::verified_difference(current, proposed)?;
    let mut affected = Vec::new();
    for row in rows {
        let due = row.settlement.due;
        let before = row.executive;
        let after = proposed.requires_executive(due);
        if before != after {
            affected.push(Impact {
                group: row.settlement.group,
                payment: row.settlement.payment,
                due,
                before,
                after,
            });
        }
    }
    Ok(RuleDiff {
        current,
        proposed,
        revision,
        changes: change.into_iter().collect(),
        affected,
    })
}
