use facet_match::Ledger;
use jade_facet::{Choice, Job};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let job: Job = serde_json::from_str(include_str!("confirmation.json"))?;
    let commands: Vec<Choice> = serde_json::from_reader(std::io::stdin())?;
    let mut ledger = Ledger::new(&job.query, &job.sales, &job.payments)?;
    let mut observations = Vec::new();
    for command in commands {
        let outcome = match ledger.confirm(&command.payment, &command.sales) {
            Ok(outcome) => json!(outcome),
            Err(_) => json!("rejected"),
        };
        observations.push(json!({
            "outcome": outcome,
            "confirmed": ledger.confirmed(),
            "remaining": ledger.remaining(),
        }));
    }
    serde_json::to_writer(std::io::stdout(), &observations)?;
    Ok(())
}
