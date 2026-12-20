use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub rows: Vec<Row>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub id: String,
    pub from_yen: u64,
    pub through_yen: u64,
    pub matched: Option<bool>,
    pub executive: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Issue {
    pub matched: bool,
    pub from_yen: u64,
    pub through_yen: u64,
    pub rows: Vec<String>,
}

#[derive(Debug)]
pub struct CompiledTable<'a> {
    by_match: [Vec<&'a Row>; 2],
}

impl CompiledTable<'_> {
    pub fn decide(&self, yen: u64, matched: bool) -> &Row {
        let rows = &self.by_match[matched as usize];
        rows[rows.partition_point(|row| row.through_yen < yen)]
    }
}

impl Table {
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        for row in &self.rows {
            if row.id.trim().is_empty() || !ids.insert(&row.id) {
                return Err(format!("blank or duplicate rule id: {}", row.id));
            }
            if row.from_yen > row.through_yen {
                return Err(format!("inverted amount range for rule {}", row.id));
            }
        }
        Ok(())
    }

    pub fn issues(&self) -> Result<Vec<Issue>, String> {
        let mut issues = Vec::new();
        self.scan(|issue| {
            issues.push(issue);
            Ok(())
        })?;
        Ok(issues)
    }

    pub fn compile(&self) -> Result<CompiledTable<'_>, String> {
        let by_match = self.scan(|issue| {
            Err(format!(
                "expected one rule at matched={}, yen={}..={}, found {:?}",
                issue.matched, issue.from_yen, issue.through_yen, issue.rows
            ))
        })?;
        Ok(CompiledTable { by_match })
    }

    fn scan(
        &self,
        mut report: impl FnMut(Issue) -> Result<(), String>,
    ) -> Result<[Vec<&Row>; 2], String> {
        self.validate()?;
        let mut by_match = [Vec::new(), Vec::new()];
        for matched in [false, true] {
            let mut events = BTreeMap::from([(0, Vec::new())]);
            for (index, row) in self.rows.iter().enumerate() {
                if row.matched.is_some_and(|m| m != matched) {
                    continue;
                }
                events.entry(row.from_yen).or_default().push(index);
                if let Some(end) = row.through_yen.checked_add(1) {
                    events.entry(end).or_default().push(index);
                }
            }
            let mut active = BTreeSet::new();
            let mut events = events.into_iter().peekable();
            while let Some((from_yen, indices)) = events.next() {
                for index in indices {
                    if self.rows[index].from_yen == from_yen {
                        active.insert(index);
                    } else {
                        active.remove(&index);
                    }
                }
                if active.len() == 1 {
                    by_match[matched as usize].push(&self.rows[*active.first().unwrap()]);
                } else {
                    report(Issue {
                        matched,
                        from_yen,
                        through_yen: events.peek().map_or(u64::MAX, |(next, _)| next - 1),
                        rows: active.iter().map(|&i| self.rows[i].id.clone()).collect(),
                    })?;
                }
            }
        }
        Ok(by_match)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, from_yen: u64, through_yen: u64, matched: Option<bool>) -> Row {
        Row {
            id: id.into(),
            from_yen,
            through_yen,
            matched,
            executive: true,
        }
    }

    fn issue(matched: bool, from_yen: u64, through_yen: u64, ids: &[&str]) -> Issue {
        Issue {
            matched,
            from_yen,
            through_yen,
            rows: ids.iter().map(|id| id.to_string()).collect(),
        }
    }

    #[test]
    fn executes_unsorted_rows_at_inclusive_boundaries() {
        let table = Table {
            rows: vec![
                row("high", 10, u64::MAX, None),
                row("unmatched", 0, 9, Some(false)),
                Row {
                    executive: false,
                    ..row("matched", 0, 9, Some(true))
                },
            ],
        };
        assert!(table.issues().unwrap().is_empty());
        let compiled = table.compile().unwrap();
        for yen in [0, 9] {
            assert!(compiled.decide(yen, false).executive);
            assert!(!compiled.decide(yen, true).executive);
        }
        for matched in [false, true] {
            for yen in [10, u64::MAX] {
                assert_eq!(compiled.decide(yen, matched).id, "high");
            }
        }
    }

    #[test]
    fn reports_gaps_and_same_decision_overlaps_in_source_order() {
        let table = Table {
            rows: vec![
                row("z", 4, 7, Some(false)),
                row("a", 1, u64::MAX - 1, None),
                row("b", 7, u64::MAX, Some(false)),
            ],
        };
        assert_eq!(
            table.issues().unwrap(),
            vec![
                issue(false, 0, 0, &[]),
                issue(false, 4, 6, &["z", "a"]),
                issue(false, 7, 7, &["z", "a", "b"]),
                issue(false, 8, u64::MAX - 1, &["a", "b"]),
                issue(true, 0, 0, &[]),
                issue(true, u64::MAX, u64::MAX, &[]),
            ]
        );
        assert!(table.compile().is_err());
    }

    #[test]
    fn empty_table_is_uncovered_in_both_states() {
        let table = Table { rows: vec![] };
        assert_eq!(
            table.issues().unwrap(),
            vec![
                issue(false, 0, u64::MAX, &[]),
                issue(true, 0, u64::MAX, &[]),
            ]
        );
        assert!(table.compile().is_err());
    }

    #[test]
    fn rejects_invalid_rows_before_coverage_analysis() {
        for rows in [
            vec![row(" ", 0, u64::MAX, None)],
            vec![row("x", 0, 9, None), row("x", 10, u64::MAX, None)],
            vec![row("x", 1, 0, None)],
        ] {
            let table = Table { rows };
            assert!(table.validate().is_err());
            assert!(table.issues().is_err());
            assert!(table.compile().is_err());
        }
    }
}
