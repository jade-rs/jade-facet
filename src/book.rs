use crate::{Choice, Confirmation, Job};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Operation {
    Confirm,
    Cancel,
    Restore { source_revision: u64 },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    revision: u64,
    operation: Operation,
    previous: Vec<Choice>,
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
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    job: Job,
    revision: u64,
    choices: Vec<Choice>,
    #[serde(default)]
    history: Vec<Change>,
}

#[derive(Serialize)]
pub struct View {
    pub revision: u64,
    #[serde(flatten)]
    pub state: Confirmation,
}

impl Book {
    pub fn new(job: Job) -> Result<Self, String> {
        job.confirm(&[])?;
        Ok(Self {
            job,
            revision: 0,
            choices: Vec::new(),
            history: Vec::new(),
        })
    }

    pub fn view(&self) -> Result<View, String> {
        self.at(self.revision)
    }

    pub fn at(&self, revision: u64) -> Result<View, String> {
        self.history()?;
        Ok(View {
            revision,
            state: self.job.confirm(self.snapshot(revision)?)?,
        })
    }

    fn snapshot(&self, revision: u64) -> Result<&[Choice], String> {
        let distance = self
            .revision
            .checked_sub(revision)
            .filter(|&d| d <= self.history.len() as u64)
            .ok_or_else(|| format!("revision {revision} is unavailable"))?;
        Ok(self
            .history
            .get(self.history.len() - distance as usize)
            .map_or(&self.choices, |change| &change.previous))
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
        if base_revision == 0 && !previous.is_empty() {
            return Err("revision zero must be empty".into());
        }
        let mut entries = Vec::with_capacity(self.history.len());
        for revision in base_revision..=self.revision {
            let choices = self.snapshot(revision)?;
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
            let valid = match change.operation {
                Operation::Confirm => choices.len() > previous.len() && includes(choices, previous),
                Operation::Cancel => {
                    choices.len() + 1 == previous.len() && includes(previous, choices)
                }
                Operation::Restore { source_revision } => {
                    source_revision < revision
                        && choices != previous
                        && self.snapshot(source_revision)? == choices
                }
            };
            if change.revision != revision || !valid {
                return Err(format!("invalid history at revision {revision}"));
            }
            entries.push(Entry {
                revision,
                operation: change.operation,
                choices,
            });
            previous = choices;
        }
        Ok(History {
            base_revision,
            entries,
        })
    }

    pub fn restore(&mut self, expected: u64, target: u64) -> Result<View, String> {
        self.validate_current(expected)?;
        let next = self.snapshot(target)?.to_vec();
        self.apply(
            next,
            Operation::Restore {
                source_revision: target,
            },
        )
    }

    pub fn confirm(&mut self, expected: u64, choices: &[Choice]) -> Result<View, String> {
        self.validate_current(expected)?;
        if choices.is_empty() {
            return Err("expected at least one choice".into());
        }
        let mut next = self.choices.clone();
        next.extend_from_slice(choices);
        self.apply(next, Operation::Confirm)
    }

    pub fn cancel(&mut self, expected: u64, payment: &str) -> Result<View, String> {
        self.validate_current(expected)?;
        let mut next = self.choices.clone();
        next.retain(|choice| choice.payment != payment);
        if next.len() == self.choices.len() {
            return Err(format!("payment {payment} is not confirmed"));
        }
        self.apply(next, Operation::Cancel)
    }

    fn validate_current(&self, expected: u64) -> Result<(), String> {
        if expected != self.revision {
            return Err(format!(
                "expected revision {expected}, current revision is {}",
                self.revision
            ));
        }
        self.history()?;
        Ok(())
    }

    fn apply(&mut self, next: Vec<Choice>, operation: Operation) -> Result<View, String> {
        let state = self.job.confirm(&next)?;
        let choices: Vec<_> = state
            .confirmed
            .iter()
            .map(|row| Choice {
                payment: row.settlement.payment.clone().expect("confirmed payment"),
                sales: row.settlement.sales.clone(),
            })
            .collect();
        if choices != self.choices {
            let revision = self.revision.checked_add(1).ok_or("revision overflow")?;
            self.history.push(Change {
                revision,
                operation,
                previous: std::mem::replace(&mut self.choices, choices),
            });
            self.revision = revision;
        }
        Ok(View {
            revision: self.revision,
            state,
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
}
