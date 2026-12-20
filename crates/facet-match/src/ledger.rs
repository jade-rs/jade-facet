use crate::{Settlement, Suggestion, suggest};
use facet_query::{Entry, Query};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Confirmed,
    Replayed,
}

pub struct Ledger {
    payments: Vec<Suggestion>,
    positions: HashMap<String, usize>,
    chosen: HashMap<usize, usize>,
    consumed: HashSet<String>,
}

impl Ledger {
    pub fn new(query: &Query, sales: &[Entry], payments: &[Entry]) -> Result<Self, String> {
        let payments = suggest(query, sales, payments)?;
        let positions = payments
            .iter()
            .enumerate()
            .map(|(i, row)| (row.payment.clone(), i))
            .collect();
        Ok(Self {
            payments,
            positions,
            chosen: HashMap::new(),
            consumed: HashSet::new(),
        })
    }

    pub fn confirm(&mut self, payment: &str, sales: &[String]) -> Result<Outcome, String> {
        let &index = self
            .positions
            .get(payment)
            .ok_or_else(|| format!("unknown payment: {payment}"))?;
        let candidates = &self.payments[index].candidates;
        let choice = candidates
            .iter()
            .position(|ids| ids.len() == sales.len() && ids.iter().all(|id| sales.contains(id)))
            .ok_or_else(|| format!("invalid sale selection for payment {payment}"))?;

        if let Some(&previous) = self.chosen.get(&index) {
            return if previous == choice {
                Ok(Outcome::Replayed)
            } else {
                Err(format!("payment {payment} is already confirmed"))
            };
        }
        if let Some(id) = sales.iter().find(|id| self.consumed.contains(*id)) {
            return Err(format!("sale {id} is already assigned"));
        }
        self.consumed.extend(sales.iter().cloned());
        self.chosen.insert(index, choice);
        Ok(Outcome::Confirmed)
    }

    pub fn confirmed(&self) -> Vec<Settlement> {
        self.payments
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let &choice = self.chosen.get(&i)?;
                Some(Settlement {
                    group: row.group.clone(),
                    sales: row.candidates[choice].clone(),
                    payment: Some(row.payment.clone()),
                    due: row.paid,
                    paid: row.paid,
                    matched: true,
                })
            })
            .collect()
    }

    pub fn remaining(&self) -> Vec<Suggestion> {
        self.payments
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.chosen.contains_key(i))
            .map(|(_, row)| {
                let mut available = row.clone();
                available
                    .candidates
                    .retain(|ids| ids.iter().all(|id| !self.consumed.contains(id)));
                available
            })
            .collect()
    }
}
