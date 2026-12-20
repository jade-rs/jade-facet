use facet_query::{Entry, Query};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Suggestion {
    pub group: String,
    pub payment: String,
    pub paid: u64,
    pub candidates: Vec<Vec<String>>,
}

#[derive(Default)]
struct Sales<'a> {
    rows: Vec<&'a Entry>,
    positions: HashMap<u64, Vec<usize>>,
}

impl Sales<'_> {
    fn candidates(&self, payment: &Entry) -> Result<Vec<Vec<String>>, String> {
        let mut found = Vec::new();
        let mut complete = |prefix: &[usize], remaining: u64| {
            if let Some(indices) = self.positions.get(&remaining) {
                let start =
                    indices.partition_point(|i| prefix.last().is_some_and(|last| i <= last));
                for i in &indices[start..] {
                    if found.len() == 100 {
                        return Err(format!(
                            "more than 100 candidates for payment {}",
                            payment.id
                        ));
                    }
                    let ids = prefix
                        .iter()
                        .chain([i])
                        .map(|&n| self.rows[n].id.clone())
                        .collect();
                    found.push(ids);
                }
            }
            Ok(())
        };
        complete(&[], payment.yen)?;
        for (i, sale) in self.rows.iter().enumerate() {
            if let Some(rest) = payment.yen.checked_sub(sale.yen) {
                complete(&[i], rest)?;
            }
        }
        for (i, first) in self.rows.iter().enumerate() {
            let Some(rest) = payment.yen.checked_sub(first.yen) else {
                continue;
            };
            for (j, second) in self.rows.iter().enumerate().skip(i + 1) {
                if let Some(last) = rest.checked_sub(second.yen) {
                    complete(&[i, j], last)?;
                }
            }
        }
        Ok(found)
    }
}

pub fn suggest(
    query: &Query,
    sales: &[Entry],
    payments: &[Entry],
) -> Result<Vec<Suggestion>, String> {
    super::validate_payments(payments)?;
    let mut groups = HashMap::<&str, Sales>::new();
    for sale in query.select(sales)? {
        let group = groups.entry(&sale.group).or_default();
        group
            .positions
            .entry(sale.yen)
            .or_default()
            .push(group.rows.len());
        group.rows.push(sale);
    }
    payments
        .iter()
        .map(|payment| {
            let candidates = match groups.get(payment.group.as_str()) {
                Some(group) => group.candidates(payment)?,
                None => Vec::new(),
            };
            Ok(Suggestion {
                group: payment.group.clone(),
                payment: payment.id.clone(),
                paid: payment.yen,
                candidates,
            })
        })
        .collect()
}
