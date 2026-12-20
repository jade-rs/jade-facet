use crate::Job;
use facet_query::{Group, Query};
use facet_report::Line;
use facet_rules::{
    Rule,
    table::{Row, Table},
};
use std::collections::BTreeMap;

pub fn threshold_table(rule: Rule) -> Table {
    let mut rows = vec![];
    if let Some(end) = rule.executive_at.checked_sub(1) {
        rows.push(Row {
            id: "below".into(),
            from_yen: 0,
            through_yen: end,
            matched: None,
            executive: false,
        });
    }
    rows.push(Row {
        id: "threshold".into(),
        from_yen: rule.executive_at,
        through_yen: u64::MAX,
        matched: None,
        executive: true,
    });
    Table { rows }
}

impl Job {
    /// Group totals are independent of which sales a person has assigned to a payment.
    pub fn balances(&self, table: Option<&Table>) -> Result<Vec<Line>, String> {
        let threshold = threshold_table(self.rule);
        let table = table.unwrap_or(&threshold);
        let rules = table.compile()?;
        let mut groups = BTreeMap::<String, (Option<Group>, Option<Group>)>::new();
        for sale in self.query.execute(&self.sales)? {
            groups.insert(sale.group.clone(), (Some(sale), None));
        }
        for payment in (Query { min_yen: 0 }).execute(&self.payments)? {
            let group = payment.group.clone();
            groups.entry(group).or_default().1 = Some(payment);
        }
        Ok(groups
            .into_iter()
            .map(|(group, (sales, payments))| {
                let due = sales.as_ref().map_or(0, |s| s.yen);
                let paid = payments.as_ref().map_or(0, |p| p.yen);
                let matched = sales.is_some() && payments.is_some() && due == paid;
                let rule = rules.decide(due, matched);
                Line {
                    group,
                    sales: sales.map(|s| s.ids).unwrap_or_default(),
                    payments: payments.map(|p| p.ids).unwrap_or_default(),
                    due,
                    paid,
                    matched,
                    executive: rule.executive,
                    rule_id: rule.id.clone(),
                }
            })
            .collect())
    }
}
