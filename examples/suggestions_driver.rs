use facet_query::{Entry, Query};
use serde::Deserialize;

#[derive(Deserialize)]
struct Search {
    amounts: [u64; 3],
    payment: u64,
    minimum: u64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cases: Vec<Search> = serde_json::from_reader(std::io::stdin())?;
    let mut observations = Vec::new();
    for case in cases {
        let sales = case
            .amounts
            .into_iter()
            .enumerate()
            .map(|(i, yen)| Entry {
                id: format!("A{:02}", i + 1),
                group: "G1".into(),
                yen,
            })
            .collect::<Vec<_>>();
        let payment = Entry {
            id: "B01".into(),
            group: "G1".into(),
            yen: case.payment,
        };
        let query = Query {
            min_yen: case.minimum,
        };
        observations.extend(facet_match::suggest(&query, &sales, &[payment])?);
    }
    serde_json::to_writer(std::io::stdout(), &observations)?;
    Ok(())
}
