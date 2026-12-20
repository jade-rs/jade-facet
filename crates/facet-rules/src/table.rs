use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub id: String,
    pub from_yen: u64,
    pub through_yen: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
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

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct TableChange {
    pub matched: bool,
    pub from_yen: u64,
    pub through_yen: u64,
    pub before: bool,
    pub after: bool,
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

    /// Return maximal inclusive ranges where the executive approval decision changes.
    pub fn changes(&self, proposed: &CompiledTable<'_>) -> Vec<TableChange> {
        let mut changes: Vec<TableChange> = Vec::new();
        for matched in [false, true] {
            let mut current = self.by_match[matched as usize].as_slice();
            let mut next = proposed.by_match[matched as usize].as_slice();
            while let (Some(old), Some(new)) = (current.first(), next.first()) {
                let through_yen = old.through_yen.min(new.through_yen);
                if old.executive != new.executive {
                    let from_yen = old.from_yen.max(new.from_yen);
                    if let Some(last) = changes.last_mut()
                        && last.matched == matched
                        && last.before == old.executive
                        && last.after == new.executive
                        && last.through_yen.checked_add(1) == Some(from_yen)
                    {
                        last.through_yen = through_yen;
                    } else {
                        changes.push(TableChange {
                            matched,
                            from_yen,
                            through_yen,
                            before: old.executive,
                            after: new.executive,
                        });
                    }
                }
                if old.through_yen == through_yen {
                    current = &current[1..];
                }
                if new.through_yen == through_yen {
                    next = &next[1..];
                }
            }
        }
        changes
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
    fn ignores_renames_and_splits_with_the_same_decision() {
        let current = Table {
            rows: vec![row("all", 0, u64::MAX, None)],
        };
        let proposed = Table {
            rows: vec![row("high", 10, u64::MAX, None), row("low", 0, 9, None)],
        };
        assert!(
            current
                .compile()
                .unwrap()
                .changes(&proposed.compile().unwrap())
                .is_empty()
        );
    }

    #[test]
    fn merges_changes_across_splits_but_preserves_gaps_direction_and_match_state() {
        let current = Table {
            rows: vec![
                row("low", 0, 4, None),
                row("mid", 5, 9, None),
                Row {
                    executive: false,
                    ..row("high", 10, u64::MAX, None)
                },
            ],
        };
        let proposed = Table {
            rows: vec![
                Row {
                    executive: false,
                    ..row("a", 0, 6, Some(false))
                },
                Row {
                    executive: false,
                    ..row("b", 7, 9, Some(false))
                },
                row("c", 10, 10, Some(false)),
                Row {
                    executive: false,
                    ..row("d", 11, u64::MAX - 1, Some(false))
                },
                row("e", u64::MAX, u64::MAX, Some(false)),
                row("f", 0, u64::MAX, Some(true)),
            ],
        };
        assert_eq!(
            current
                .compile()
                .unwrap()
                .changes(&proposed.compile().unwrap()),
            vec![
                TableChange {
                    matched: false,
                    from_yen: 0,
                    through_yen: 9,
                    before: true,
                    after: false
                },
                TableChange {
                    matched: false,
                    from_yen: 10,
                    through_yen: 10,
                    before: false,
                    after: true
                },
                TableChange {
                    matched: false,
                    from_yen: u64::MAX,
                    through_yen: u64::MAX,
                    before: false,
                    after: true
                },
                TableChange {
                    matched: true,
                    from_yen: 10,
                    through_yen: u64::MAX,
                    before: false,
                    after: true
                },
            ]
        );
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
