pub mod book;
pub mod rule_diff;
use facet_match::{Ledger, Suggestion};
use facet_query::{Entry, Query};
use facet_report::Row;
use facet_rules::Rule;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub payment: String,
    pub sales: Vec<String>,
}

#[derive(Serialize)]
pub struct Confirmation {
    pub confirmed: Vec<Row>,
    pub remaining: Vec<Suggestion>,
}

#[derive(PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub query: Query,
    pub sales: Vec<Entry>,
    pub payments: Vec<Entry>,
    pub rule: Rule,
}

impl Job {
    pub fn confirm(&self, choices: &[Choice]) -> Result<Confirmation, String> {
        let mut ledger = Ledger::new(&self.query, &self.sales, &self.payments)?;
        for (index, choice) in choices.iter().enumerate() {
            ledger
                .confirm(&choice.payment, &choice.sales)
                .map_err(|e| format!("choice {} ({}): {e}", index + 1, choice.payment))?;
        }
        Ok(Confirmation {
            confirmed: facet_report::decide(ledger.confirmed(), self.rule),
            remaining: ledger.remaining(),
        })
    }

    pub fn run(&self) -> Result<Vec<Row>, String> {
        let groups = self.query.execute(&self.sales)?;
        let settlements = facet_match::reconcile(&groups, &self.payments)?;
        Ok(facet_report::decide(settlements, self.rule))
    }
}
