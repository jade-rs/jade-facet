use facet_query::{Entry, Query};
use facet_rules::Rule;
use jade_facet::Job;
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    first: u64,
    second: u64,
    payment: u64,
    minimum: u64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cases: Vec<Case> = serde_json::from_reader(std::io::stdin())?;
    let entry = |id: &str, yen| Entry {
        id: id.into(),
        group: "G1".into(),
        yen,
    };
    let mut observations = Vec::new();
    for case in cases {
        let rows = Job {
            query: Query {
                min_yen: case.minimum,
            },
            sales: vec![entry("A01", case.first), entry("A02", case.second)],
            payments: vec![entry("B01", case.payment)],
            rule: Rule {
                executive_at: 1_000_000,
            },
        }
        .run()?;
        let [row] = <[_; 1]>::try_from(rows).map_err(|_| "expected one group")?;
        observations.push(row);
    }
    serde_json::to_writer(std::io::stdout(), &observations)?;
    Ok(())
}
