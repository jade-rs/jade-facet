use facet_query::{Entry, Query};
use facet_rules::Rule;
use jade_facet::Job;
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    a: u64,
    b: u64,
    x: u64,
    y: u64,
    minimum: u64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cases: Vec<Case> = serde_json::from_reader(std::io::stdin())?;
    let entry = |id: &str, yen| Entry {
        id: id.into(),
        group: "G".into(),
        yen,
    };
    let mut observations = Vec::new();
    for case in cases {
        let job = Job {
            query: Query {
                min_yen: case.minimum,
            },
            sales: vec![entry("A", case.a), entry("B", case.b)],
            payments: vec![entry("X", case.x), entry("Y", case.y)],
            rule: Rule {
                executive_at: 1_000_000,
            },
        };
        let [row] = <[_; 1]>::try_from(job.balances(None)?).map_err(|_| "expected one group")?;
        observations.push(row);
    }
    serde_json::to_writer(std::io::stdout(), &observations)?;
    Ok(())
}
