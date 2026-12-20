pub mod balances;
pub mod book;
pub mod rule_diff;
pub mod table_diff;
use facet_match::{Ledger, Settlement, Suggestion};
use facet_query::{Entry, Query};
use facet_report::Row;
use facet_rules::Rule;
use facet_rules::table::Table;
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

#[derive(Serialize)]
pub struct Decision {
    #[serde(flatten)]
    pub settlement: Settlement,
    pub rule_id: String,
    pub executive: bool,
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

    fn settlements(&self) -> Result<Vec<Settlement>, String> {
        let groups = self.query.execute(&self.sales)?;
        facet_match::reconcile(&groups, &self.payments)
    }

    pub fn decide(&self, table: &Table) -> Result<Vec<Decision>, String> {
        decide_rows(table, self.settlements()?)
    }

    pub fn run(&self) -> Result<Vec<Row>, String> {
        Ok(facet_report::decide(self.settlements()?, self.rule))
    }
}

fn decide_rows(
    table: &Table,
    rows: impl IntoIterator<Item = Settlement>,
) -> Result<Vec<Decision>, String> {
    let compiled = table.compile()?;
    Ok(rows
        .into_iter()
        .map(|settlement| {
            let rule = compiled.decide(settlement.due, settlement.matched);
            Decision {
                settlement,
                rule_id: rule.id.clone(),
                executive: rule.executive,
            }
        })
        .collect())
}
