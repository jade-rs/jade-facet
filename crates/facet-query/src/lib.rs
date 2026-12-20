pub mod pipeline;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub group: String,
    pub yen: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub min_yen: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Group {
    pub group: String,
    pub ids: Vec<String>,
    pub yen: u64,
}

impl Query {
    pub fn select<'a>(
        &self,
        sales: &'a [Entry],
    ) -> Result<impl Iterator<Item = &'a Entry>, String> {
        let mut seen = HashSet::new();
        for sale in sales {
            if sale.id.trim().is_empty() || sale.group.trim().is_empty() {
                return Err("sale id and group must be nonblank".into());
            }
            if !seen.insert(&sale.id) {
                return Err(format!("duplicate sale id: {}", sale.id));
            }
        }
        let minimum = self.min_yen;
        Ok(sales.iter().filter(move |sale| sale.yen >= minimum))
    }

    pub fn execute(&self, sales: &[Entry]) -> Result<Vec<Group>, String> {
        let mut groups = BTreeMap::new();
        for sale in self.select(sales)? {
            let group = groups.entry(&sale.group).or_insert_with(|| Group {
                group: sale.group.clone(),
                ids: Vec::new(),
                yen: 0,
            });
            group.yen = group
                .yen
                .checked_add(sale.yen)
                .ok_or_else(|| format!("total exceeds u64 for group {}", sale.group))?;
            group.ids.push(sale.id.clone());
        }
        Ok(groups.into_values().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sale(id: &str, group: &str, yen: u64) -> Entry {
        Entry {
            id: id.into(),
            group: group.into(),
            yen,
        }
    }

    #[test]
    fn filters_before_summing_and_preserves_source_order_within_sorted_groups() {
        let sales = [
            sale("z", "b", 11),
            sale("x", "a", 10),
            sale("y", "b", 9),
            sale("a", "b", 10),
        ];
        assert_eq!(
            Query { min_yen: 10 }.execute(&sales).unwrap(),
            [
                Group {
                    group: "a".into(),
                    ids: vec!["x".into()],
                    yen: 10
                },
                Group {
                    group: "b".into(),
                    ids: vec!["z".into(), "a".into()],
                    yen: 21
                },
            ]
        );
    }

    #[test]
    fn rejects_overflow_and_invalid_filtered_rows() {
        let query = Query { min_yen: 1 };
        assert!(
            query
                .execute(&[sale("x", "a", u64::MAX), sale("y", "a", 1)])
                .is_err()
        );
        assert!(
            query
                .execute(&[sale("x", "a", 0), sale("x", "b", 1)])
                .is_err()
        );
        assert!(query.execute(&[sale(" ", "a", 0)]).is_err());
        assert!(query.execute(&[sale("x", "", 0)]).is_err());
    }
}
