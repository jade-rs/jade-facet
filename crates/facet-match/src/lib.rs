mod ledger;
pub use ledger::{Ledger, Outcome};

mod suggest;
pub use suggest::{Suggestion, suggest};

use facet_query::{Entry, Group};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Settlement {
    pub group: String,
    pub sales: Vec<String>,
    pub payment: Option<String>,
    pub due: u64,
    pub paid: u64,
    pub matched: bool,
}

pub fn reconcile(sales: &[Group], payments: &[Entry]) -> Result<Vec<Settlement>, String> {
    let mut groups: BTreeMap<&str, (Option<&Group>, Option<&Entry>)> = BTreeMap::new();
    let mut sale_ids = HashSet::new();
    for sale in sales {
        if sale.group.trim().is_empty() || sale.ids.is_empty() {
            return Err("sale group must have a key and at least one sale".into());
        }
        for id in &sale.ids {
            if id.trim().is_empty() || !sale_ids.insert(id) {
                return Err(format!("blank or duplicate sale id: {id}"));
            }
        }
        if groups.insert(&sale.group, (Some(sale), None)).is_some() {
            return Err(format!("duplicate sale group: {}", sale.group));
        }
    }
    validate_payments(payments)?;
    for payment in payments {
        let (_, slot) = groups.entry(&payment.group).or_default();
        if slot.replace(payment).is_some() {
            return Err(format!("multiple payments for group {}", payment.group));
        }
    }
    Ok(groups
        .into_iter()
        .map(|(group, (sale, payment))| Settlement {
            group: group.into(),
            sales: sale.map(|s| s.ids.clone()).unwrap_or_default(),
            payment: payment.map(|p| p.id.clone()),
            due: sale.map_or(0, |s| s.yen),
            paid: payment.map_or(0, |p| p.yen),
            matched: matches!((sale, payment), (Some(s), Some(p)) if s.yen == p.yen),
        })
        .collect())
}

fn validate_payments(payments: &[Entry]) -> Result<(), String> {
    let mut payment_ids = HashSet::new();
    for payment in payments {
        if payment.group.trim().is_empty() || payment.id.trim().is_empty() {
            return Err("payment id and group must be nonblank".into());
        }
        if !payment_ids.insert(&payment.id) {
            return Err(format!("duplicate payment id: {}", payment.id));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sales(group: &str, id: &str, yen: u64) -> Group {
        Group {
            group: group.into(),
            ids: vec![id.into()],
            yen,
        }
    }

    fn payment(group: &str, id: &str, yen: u64) -> Entry {
        Entry {
            group: group.into(),
            id: id.into(),
            yen,
        }
    }

    #[test]
    fn equal_amounts_require_both_sides_and_the_same_key() {
        let groups = [sales("c", "x", 0), sales("b", "y", 0), sales("d", "z", 20)];
        let payments = [
            payment("b", "1", 0),
            payment("a", "2", 0),
            payment("d", "3", 19),
        ];
        let rows = reconcile(&groups, &payments).unwrap();
        let results: Vec<_> = rows.iter().map(|r| (r.group.as_str(), r.matched)).collect();
        assert_eq!(
            results,
            [("a", false), ("b", true), ("c", false), ("d", false)]
        );
        assert_eq!(rows[0].payment.as_deref(), Some("2"));
        assert!(rows[0].sales.is_empty());
        assert_eq!(rows[2].payment, None);
        assert_eq!(rows[2].sales, ["x"]);
        assert_eq!((rows[3].due, rows[3].paid), (20, 19));
    }

    #[test]
    fn refuses_ambiguous_or_reused_evidence() {
        assert!(reconcile(&[], &[payment("a", "1", 1), payment("a", "2", 2)]).is_err());
        assert!(reconcile(&[], &[payment("a", "1", 1), payment("b", "1", 2)]).is_err());
        assert!(reconcile(&[sales("a", "1", 1), sales("a", "2", 2)], &[]).is_err());
        assert!(reconcile(&[sales("a", "1", 1), sales("b", "1", 2)], &[]).is_err());
        assert!(
            reconcile(
                &[Group {
                    ids: vec![],
                    ..sales("a", "1", 0)
                }],
                &[]
            )
            .is_err()
        );
    }
}
