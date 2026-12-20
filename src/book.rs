use crate::{Choice, Confirmation, Job};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    job: Job,
    revision: u64,
    choices: Vec<Choice>,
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
        })
    }

    pub fn view(&self) -> Result<View, String> {
        let state = self.job.confirm(&self.choices)?;
        if state.confirmed.len() != self.choices.len() {
            return Err("duplicate payment in saved choices".into());
        }
        Ok(View {
            revision: self.revision,
            state,
        })
    }

    pub fn confirm(&mut self, expected: u64, choices: &[Choice]) -> Result<View, String> {
        self.validate_current(expected)?;
        if choices.is_empty() {
            return Err("expected at least one choice".into());
        }
        let mut next = self.choices.clone();
        next.extend_from_slice(choices);
        self.apply(next)
    }

    pub fn cancel(&mut self, expected: u64, payment: &str) -> Result<View, String> {
        self.validate_current(expected)?;
        let mut next = self.choices.clone();
        next.retain(|choice| choice.payment != payment);
        if next.len() == self.choices.len() {
            return Err(format!("payment {payment} is not confirmed"));
        }
        self.apply(next)
    }

    fn validate_current(&self, expected: u64) -> Result<(), String> {
        if expected != self.revision {
            return Err(format!(
                "expected revision {expected}, current revision is {}",
                self.revision
            ));
        }
        self.view()?;
        Ok(())
    }

    fn apply(&mut self, next: Vec<Choice>) -> Result<View, String> {
        let state = self.job.confirm(&next)?;
        if state.confirmed.len() != self.choices.len() {
            let revision = self.revision.checked_add(1).ok_or("revision overflow")?;
            self.choices = state
                .confirmed
                .iter()
                .map(|row| Choice {
                    payment: row.settlement.payment.clone().expect("confirmed payment"),
                    sales: row.settlement.sales.clone(),
                })
                .collect();
            self.revision = revision;
        }
        Ok(View {
            revision: self.revision,
            state,
        })
    }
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
}
