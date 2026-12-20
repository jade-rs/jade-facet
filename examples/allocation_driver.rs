use facet_query::{Entry, Query};
use facet_verify::{Allocation, check_allocations};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    query: Query,
    sales: Vec<Entry>,
    payments: Vec<Entry>,
    choices: Vec<Allocation>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cases: Vec<Case> = serde_json::from_reader(std::io::stdin())?;
    let mut observations = Vec::new();
    for case in cases {
        let result = check_allocations(&case.query, &case.sales, &case.payments, &case.choices)?;
        observations.push(
            result
                .issues
                .iter()
                .map(|issue| issue.code)
                .collect::<Vec<_>>(),
        );
    }
    serde_json::to_writer(std::io::stdout(), &observations)?;
    Ok(())
}
