use facet_query::{Entry, Query};
use facet_report::Row;
use facet_rules::Rule;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub query: Query,
    pub sales: Vec<Entry>,
    pub payments: Vec<Entry>,
    pub rule: Rule,
}

impl Job {
    pub fn run(&self) -> Result<Vec<Row>, String> {
        let groups = self.query.execute(&self.sales)?;
        let settlements = facet_match::reconcile(&groups, &self.payments)?;
        Ok(facet_report::decide(settlements, self.rule))
    }
}
