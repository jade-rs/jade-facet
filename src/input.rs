use facet_query::{Entry, Query};
use facet_rules::Rule;
use jade_facet::Job;
use serde::{Deserialize, de::DeserializeOwned};
use std::{error::Error, fs};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    query: Query,
    rule: Rule,
}

pub fn load(paths: &[String]) -> Result<Job, Box<dyn Error>> {
    match paths {
        [job] => json(job),
        [config, sales, payments] => {
            let Config { query, rule } = json(config)?;
            Ok(Job {
                query,
                rule,
                sales: entries(sales)?,
                payments: entries(payments)?,
            })
        }
        _ => Err("expected JOB.json or CONFIG.json SALES.csv PAYMENTS.csv".into()),
    }
}

pub fn json<T: DeserializeOwned>(path: &str) -> Result<T, Box<dyn Error>> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))?)
}

fn entries(path: &str) -> Result<Vec<Entry>, Box<dyn Error>> {
    let context = |e: csv::Error| format!("{path}: {e}");
    let mut reader = csv::Reader::from_path(path).map_err(context)?;
    let mut headers: Vec<_> = reader.headers().map_err(context)?.iter().collect();
    headers.sort_unstable();
    if headers != ["group", "id", "yen"] {
        return Err(format!("{path}: expected exactly the columns id, group, yen").into());
    }
    Ok(reader
        .deserialize()
        .collect::<Result<_, _>>()
        .map_err(context)?)
}
