use crate::{Choice, Confirmation, Job};
use facet_rules::table::Table;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const REQUIRED_AT: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Audit {
    pub actor: Option<String>,
    pub recorded_at_ms: u64,
}

impl Audit {
    fn validate(&self) -> Result<(), String> {
        if self
            .actor
            .as_ref()
            .is_some_and(|name| name.trim().is_empty() || name.chars().any(char::is_control))
        {
            return Err("actor must be nonblank and contain no control characters".into());
        }
        Ok(())
    }
}

pub enum Update<'a> {
    Confirm(&'a [Choice]),
    Cancel(&'a str),
    Restore(u64),
    Policy(&'a Table),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Operation {
    Confirm,
    Cancel,
    Restore { source_revision: u64 },
    Policy,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    revision: u64,
    operation: Operation,
    previous: Vec<Choice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous_table: Option<Table>,
    #[serde(skip_serializing_if = "Option::is_none")]
    audit: Option<Audit>,
}

#[derive(Serialize)]
pub struct History<'a> {
    pub base_revision: u64,
    pub entries: Vec<Entry<'a>>,
}

#[derive(Serialize)]
pub struct Entry<'a> {
    pub revision: u64,
    #[serde(flatten)]
    pub operation: Operation,
    pub choices: &'a [Choice],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<&'a Table>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit: Option<&'a Audit>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    job: Job,
    revision: u64,
    choices: Vec<Choice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    table: Option<Table>,
    #[serde(default)]
    history: Vec<Change>,
}

#[derive(Serialize)]
pub struct View {
    pub revision: u64,
    #[serde(flatten)]
    pub state: Confirmation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<Table>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Snapshot<'a> {
    choices: &'a [Choice],
    table: Option<&'a Table>,
}

impl Book {
    pub fn new(job: Job) -> Result<Self, String> {
        job.confirm(&[])?;
        Ok(Self {
            job,
            revision: 0,
            choices: Vec::new(),
            table: None,
            history: Vec::new(),
        })
    }

    pub fn job(&self) -> &Job {
        &self.job
    }

    pub fn table_at(&self, revision: u64) -> Result<Option<&Table>, String> {
        self.history()?;
        Ok(self.snapshot(revision)?.table)
    }

    pub fn view(&self) -> Result<View, String> {
        self.at(self.revision)
    }

    pub fn at(&self, revision: u64) -> Result<View, String> {
        self.history()?;
        let snapshot = self.snapshot(revision)?;
        Ok(View {
            revision,
            state: self.evaluate(snapshot.choices, snapshot.table)?,
            table: snapshot.table.cloned(),
        })
    }

    fn evaluate(&self, choices: &[Choice], table: Option<&Table>) -> Result<Confirmation, String> {
        let mut state = self.job.confirm(choices)?;
        if let Some(table) = table {
            let compiled = table.compile()?;
            for row in &mut state.confirmed {
                let settlement = &row.settlement;
                row.executive = compiled
                    .decide(settlement.due, settlement.matched)
                    .executive;
            }
        }
        Ok(state)
    }

    fn snapshot(&self, revision: u64) -> Result<Snapshot<'_>, String> {
        let distance = self
            .revision
            .checked_sub(revision)
            .filter(|&d| d <= self.history.len() as u64)
            .ok_or_else(|| format!("revision {revision} is unavailable"))?;
        let index = self.history.len() - distance as usize;
        Ok(match self.history.get(index) {
            Some(change) => Snapshot {
                choices: &change.previous,
                table: change.previous_table.as_ref(),
            },
            None => Snapshot {
                choices: &self.choices,
                table: self.table.as_ref(),
            },
        })
    }

    pub fn history(&self) -> Result<History<'_>, String> {
        let base_revision = self
            .revision
            .checked_sub(self.history.len() as u64)
            .ok_or("invalid history length")?;
        let rows = self.job.confirm(&[])?.remaining;
        let candidates: HashMap<_, _> = rows
            .iter()
            .enumerate()
            .map(|(i, row)| (row.payment.as_str(), (i, &row.candidates)))
            .collect();
        let mut previous = self.snapshot(base_revision)?;
        if previous.table.is_some() {
            return Err("base revision must use the job rule".into());
        }
        if base_revision == 0 && !previous.choices.is_empty() {
            return Err("revision zero must be empty".into());
        }
        let mut entries = Vec::with_capacity(self.history.len());
        for revision in base_revision..=self.revision {
            let current = self.snapshot(revision)?;
            let Snapshot { choices, table } = current;
            let mut used = HashSet::new();
            let mut last = None;
            for choice in choices {
                let &(index, options) = candidates
                    .get(choice.payment.as_str())
                    .ok_or("unknown saved payment")?;
                if last >= Some(index)
                    || !options.contains(&choice.sales)
                    || !choice.sales.iter().all(|id| used.insert(id))
                {
                    return Err(format!("invalid saved choices at revision {revision}"));
                }
                last = Some(index);
            }
            if revision == base_revision {
                continue;
            }
            let change = &self.history[(revision - base_revision - 1) as usize];
            if let Some(audit) = &change.audit {
                audit.validate()?;
            }
            let valid = match change.operation {
                Operation::Confirm => {
                    table == previous.table
                        && choices.len() > previous.choices.len()
                        && includes(choices, previous.choices)
                }
                Operation::Cancel => {
                    table == previous.table
                        && choices.len() + 1 == previous.choices.len()
                        && includes(previous.choices, choices)
                }
                Operation::Policy => {
                    let policy = table.ok_or("missing saved approval table")?;
                    policy.compile()?;
                    choices == previous.choices
                        && table != previous.table
                        && policy
                            .rows
                            .iter()
                            .all(|row| row.executive || row.through_yen < REQUIRED_AT)
                }
                Operation::Restore { source_revision } => {
                    source_revision < revision
                        && current != previous
                        && self.snapshot(source_revision)? == current
                }
            };
            if change.revision != revision || !valid {
                return Err(format!("invalid history at revision {revision}"));
            }
            entries.push(Entry {
                revision,
                operation: change.operation,
                audit: change.audit.as_ref(),
                choices,
                table,
            });
            previous = current;
        }
        Ok(History {
            base_revision,
            entries,
        })
    }

    pub fn diff_rule(
        &self,
        proposed: facet_rules::Rule,
        revision: Option<u64>,
    ) -> Result<crate::rule_diff::RuleDiff, String> {
        let view = self.at(revision.unwrap_or(self.revision))?;
        if view.table.is_some() {
            return Err("this revision uses an approval table. Use book diff-table".into());
        }
        crate::rule_diff::compare(
            self.job.rule,
            proposed,
            Some(view.revision),
            view.state.confirmed,
        )
    }

    pub fn check_against(&self, trusted: &Book) -> Result<u64, String> {
        if self.job != trusted.job {
            return Err("job differs from the trusted book".into());
        }
        let base = trusted.history()?.base_revision;
        if self.history()?.base_revision != base || !self.history.starts_with(&trusted.history) {
            return Err(format!(
                "history differs through revision {}",
                trusted.revision
            ));
        }
        let retained = self.snapshot(trusted.revision)?;
        if retained.table != trusted.table.as_ref() {
            return Err(format!("table differs at revision {}", trusted.revision));
        }
        if retained.choices != trusted.choices {
            return Err(format!("choices differ at revision {}", trusted.revision));
        }
        Ok(trusted.revision)
    }

    pub fn restore(&mut self, expected: u64, target: u64) -> Result<View, String> {
        self.update(expected, Update::Restore(target), None)
    }

    pub fn confirm(&mut self, expected: u64, choices: &[Choice]) -> Result<View, String> {
        self.update(expected, Update::Confirm(choices), None)
    }

    pub fn cancel(&mut self, expected: u64, payment: &str) -> Result<View, String> {
        self.update(expected, Update::Cancel(payment), None)
    }

    pub fn update(
        &mut self,
        expected: u64,
        update: Update<'_>,
        audit: Option<Audit>,
    ) -> Result<View, String> {
        if expected != self.revision {
            return Err(format!(
                "expected revision {expected}, current revision is {}",
                self.revision
            ));
        }
        if let Some(record) = &audit {
            record.validate()?;
        }
        self.history()?;
        let mut table = self.table.as_ref();
        let (next, operation) = match update {
            Update::Confirm(choices) => {
                if choices.is_empty() {
                    return Err("expected at least one choice".into());
                }
                let mut next = self.choices.clone();
                next.extend_from_slice(choices);
                (next, Operation::Confirm)
            }
            Update::Cancel(payment) => {
                let mut next = self.choices.clone();
                next.retain(|choice| choice.payment != payment);
                if next.len() == self.choices.len() {
                    return Err(format!("payment {payment} is not confirmed"));
                }
                (next, Operation::Cancel)
            }
            Update::Restore(source_revision) => {
                let source = self.snapshot(source_revision)?;
                table = source.table;
                (
                    source.choices.to_vec(),
                    Operation::Restore { source_revision },
                )
            }
            Update::Policy(proposal) => {
                if table != Some(proposal)
                    && !facet_verify::check_table(proposal, REQUIRED_AT)?.passed()
                {
                    return Err(
                        "approval table failed validation. Run check-table for details".into(),
                    );
                }
                table = Some(proposal);
                (self.choices.clone(), Operation::Policy)
            }
        };
        let state = self.evaluate(&next, table)?;
        let table = table.cloned();
        let choices: Vec<_> = state
            .confirmed
            .iter()
            .map(|row| Choice {
                payment: row.settlement.payment.clone().expect("confirmed payment"),
                sales: row.settlement.sales.clone(),
            })
            .collect();
        if choices != self.choices || table != self.table {
            let revision = self.revision.checked_add(1).ok_or("revision overflow")?;
            self.history.push(Change {
                revision,
                operation,
                audit,
                previous: std::mem::replace(&mut self.choices, choices),
                previous_table: std::mem::replace(&mut self.table, table.clone()),
            });
            self.revision = revision;
        }
        Ok(View {
            revision: self.revision,
            state,
            table,
        })
    }
}

fn includes(rows: &[Choice], subset: &[Choice]) -> bool {
    let mut iter = rows.iter();
    subset
        .iter()
        .all(|row| iter.any(|candidate| candidate == row))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Book, Vec<Choice>) {
        let job = serde_json::from_str(include_str!("../examples/confirmation.json")).unwrap();
        let choices = serde_json::from_str(include_str!("../examples/choices.json")).unwrap();
        (Book::new(job).unwrap(), choices)
    }

    #[test]
    fn stale_cancel_cannot_remove_a_new_confirmation_after_restart() {
        let (mut book, mut choices) = fixture();
        assert_eq!(book.confirm(0, &choices).unwrap().revision, 1);
        choices[0].sales.reverse();
        assert_eq!(book.confirm(1, &choices).unwrap().revision, 1);
        assert!(book.confirm(0, &choices).is_err());
        let released = book.cancel(1, "B01").unwrap();
        assert_eq!(released.revision, 2);
        assert_eq!(released.state.remaining[0].candidates, [["A01", "A02"]]);
        assert_eq!(released.state.confirmed.len(), 1);
        assert!(book.cancel(2, "B01").is_err());
        assert_eq!(book.confirm(2, &choices).unwrap().revision, 3);
        let saved = serde_json::to_value(&book).unwrap();
        let mut restored: Book = serde_json::from_value(saved.clone()).unwrap();
        assert!(restored.cancel(1, "B01").is_err());
        assert_eq!(serde_json::to_value(&restored).unwrap(), saved);
        assert_eq!(restored.view().unwrap().state.confirmed.len(), 2);
    }

    #[test]
    fn failed_batches_and_overflow_leave_the_snapshot_unchanged() {
        let (mut book, mut choices) = fixture();
        let saved = serde_json::to_value(&book).unwrap();
        choices[1].sales = choices[0].sales.clone();
        assert!(book.confirm(0, &[]).is_err());
        assert!(book.confirm(0, &choices).is_err());
        assert_eq!(serde_json::to_value(&book).unwrap(), saved);
        let mut exhausted = saved;
        exhausted["revision"] = u64::MAX.into();
        let mut book: Book = serde_json::from_value(exhausted.clone()).unwrap();
        assert!(book.confirm(u64::MAX, &choices[..1]).is_err());
        assert_eq!(serde_json::to_value(&book).unwrap(), exhausted);
    }

    #[test]
    fn cannot_cancel_invalid_saved_choices_to_hide_corruption() {
        let (mut book, choices) = fixture();
        book.confirm(0, &choices).unwrap();
        let mut saved = serde_json::to_value(&book).unwrap();
        saved["choices"][0]["sales"] = serde_json::json!(["missing"]);
        let mut book: Book = serde_json::from_value(saved.clone()).unwrap();
        assert!(book.view().is_err());
        assert!(book.cancel(1, "B01").is_err());
        assert_eq!(serde_json::to_value(&book).unwrap(), saved);
    }

    #[test]
    fn restoring_equal_counts_preserves_both_branches_after_reload() {
        let (mut book, choices) = fixture();
        book.confirm(0, &choices[..1]).unwrap();
        book.cancel(1, "B01").unwrap();
        book.confirm(2, &choices[1..]).unwrap();
        assert_eq!(book.restore(3, 1).unwrap().revision, 4);
        let saved = serde_json::to_value(&book).unwrap();
        let mut book: Book = serde_json::from_value(saved.clone()).unwrap();
        let history = serde_json::to_value(book.history().unwrap()).unwrap();
        assert_eq!(
            history,
            serde_json::json!({
                "base_revision":0,
                "entries":[
                    {"revision":1,"action":"confirm","choices":choices[..1]},
                    {"revision":2,"action":"cancel","choices":[]},
                    {"revision":3,"action":"confirm","choices":choices[1..]},
                    {"revision":4,"action":"restore","source_revision":1,"choices":choices[..1]}
                ]
            })
        );
        assert_eq!(book.restore(4, 1).unwrap().revision, 4);
        assert!(book.restore(3, 0).is_err());
        assert!(book.restore(4, 5).is_err());
        assert_eq!(serde_json::to_value(&book).unwrap(), saved);
        assert_eq!(
            book.at(3).unwrap().state.confirmed[0]
                .settlement
                .payment
                .as_deref(),
            Some("B02")
        );
        assert_eq!(book.restore(4, 3).unwrap().revision, 5);
        assert!(book.restore(5, 0).unwrap().state.confirmed.is_empty());
    }

    #[test]
    fn legacy_snapshot_is_the_first_available_version() {
        let (mut book, choices) = fixture();
        book.confirm(0, &choices).unwrap();
        let mut saved = serde_json::to_value(&book).unwrap();
        saved.as_object_mut().unwrap().remove("history");
        let mut book: Book = serde_json::from_value(saved).unwrap();
        assert!(book.at(0).is_err());
        book.cancel(1, "B02").unwrap();
        assert_eq!(book.history().unwrap().base_revision, 1);
        assert!(book.restore(2, 0).is_err());
        assert_eq!(book.restore(2, 1).unwrap().state.confirmed.len(), 2);
    }

    #[test]
    fn inconsistent_history_cannot_be_read_or_extended() {
        let (mut book, choices) = fixture();
        book.confirm(0, &choices).unwrap();
        book.restore(1, 0).unwrap();
        for (path, value) in [
            ("/history/0/revision", serde_json::json!(5)),
            ("/history/1/operation/source_revision", serde_json::json!(1)),
            ("/history/1/previous/0/sales", serde_json::json!(["A03"])),
        ] {
            let mut saved = serde_json::to_value(&book).unwrap();
            *saved.pointer_mut(path).unwrap() = value;
            let mut invalid: Book = serde_json::from_value(saved.clone()).unwrap();
            assert!(invalid.view().is_err());
            assert!(invalid.confirm(2, &choices).is_err());
            assert_eq!(serde_json::to_value(&invalid).unwrap(), saved);
        }
    }

    #[test]
    fn audit_tracks_changes_only_and_preserves_legacy_entries() {
        let (mut book, choices) = fixture();
        book.confirm(0, &choices).unwrap();
        let legacy = serde_json::to_value(&book).unwrap();
        assert!(legacy["history"][0].get("audit").is_none());
        let mut book: Book = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(serde_json::to_value(&book).unwrap(), legacy);
        let audit = |actor: Option<&str>, recorded_at_ms| {
            Some(Audit {
                actor: actor.map(str::to_owned),
                recorded_at_ms,
            })
        };
        book.update(1, Update::Cancel("B01"), audit(Some("A"), 123))
            .unwrap();
        book.update(2, Update::Restore(1), audit(None, 456))
            .unwrap();
        let saved = serde_json::to_vec(&book).unwrap();
        let mut book: Book = serde_json::from_slice(&saved).unwrap();
        book.update(3, Update::Confirm(&choices), audit(Some("B"), 789))
            .unwrap();
        assert!(
            book.update(2, Update::Cancel("B02"), audit(Some("B"), 888))
                .is_err()
        );
        assert_eq!(serde_json::to_vec(&book).unwrap(), saved);
        let log = serde_json::to_value(book.history().unwrap()).unwrap();
        assert!(log["entries"][0].get("audit").is_none());
        assert_eq!(
            log["entries"][1]["audit"],
            serde_json::json!({"actor":"A","recorded_at_ms":123})
        );
        assert_eq!(
            log["entries"][2]["audit"],
            serde_json::json!({"actor":null,"recorded_at_ms":456})
        );
    }

    #[test]
    fn invalid_actors_cannot_enter_or_extend_history() {
        let (mut book, choices) = fixture();
        book.confirm(0, &choices).unwrap();
        for name in ["", "　 ", "a\nb", "abc\0"] {
            let audit = Audit {
                actor: Some(name.into()),
                recorded_at_ms: 100,
            };
            assert!(
                book.update(1, Update::Cancel("B01"), Some(audit.clone()))
                    .is_err()
            );
            let mut saved = serde_json::to_value(&book).unwrap();
            saved["history"][0]["audit"] = serde_json::json!(audit);
            let mut invalid: Book = serde_json::from_value(saved).unwrap();
            assert!(invalid.history().is_err());
            assert!(invalid.cancel(1, "B01").is_err());
        }
    }
}
