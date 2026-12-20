use facet_query::{
    Entry, Query,
    pipeline::{Grid, Plan},
};
use facet_rules::Rule;
use jade_facet::Job;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub sources: BTreeMap<String, Grid>,
    sales: Mapping,
    payments: Mapping,
    query: Query,
    rule: Rule,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    plan: Plan,
    id: String,
    group: String,
    yen: String,
}

impl Mapping {
    fn entries(&self, sources: &BTreeMap<String, Grid>) -> Result<Vec<Entry>, String> {
        let grid = self.plan.execute(sources)?;
        let column = |name: &str| {
            grid.columns
                .iter()
                .position(|h| h == name)
                .ok_or_else(|| format!("「{name}」列がありません"))
        };
        let id = column(&self.id)?;
        let group = column(&self.group)?;
        let yen = column(&self.yen)?;
        grid.rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let amount = &row[yen];
                let yen = amount
                    .parse::<u64>()
                    .map_err(|_| format!("{}行目「{amount}」を0以上の整数にしてください", i + 2))?;
                Ok(Entry {
                    id: row[id].clone(),
                    group: row[group].clone(),
                    yen,
                })
            })
            .collect()
    }
}

impl Recipe {
    pub fn execute(&self) -> Result<Job, String> {
        for (name, grid) in &self.sources {
            if name.trim().is_empty() {
                return Err("データ名が空です".into());
            }
            grid.validate().map_err(|e| format!("{name}：{e}"))?;
        }
        Ok(Job {
            sales: self
                .sales
                .entries(&self.sources)
                .map_err(|e| format!("売上：{e}"))?,
            payments: self
                .payments
                .entries(&self.sources)
                .map_err(|e| format!("入金：{e}"))?,
            query: self.query.clone(),
            rule: self.rule,
        })
    }

    pub fn from_job(job: &Job) -> Self {
        let source = |entries: &[Entry]| Grid {
            columns: vec!["id".into(), "group".into(), "yen".into()],
            rows: entries
                .iter()
                .map(|e| vec![e.id.clone(), e.group.clone(), e.yen.to_string()])
                .collect(),
        };
        let mapping = |name: &str| Mapping {
            plan: Plan {
                source: name.into(),
                steps: Vec::new(),
            },
            id: "id".into(),
            group: "group".into(),
            yen: "yen".into(),
        };
        Self {
            sources: BTreeMap::from([
                ("売上".into(), source(&job.sales)),
                ("入金".into(), source(&job.payments)),
            ]),
            sales: mapping("売上"),
            payments: mapping("入金"),
            query: job.query.clone(),
            rule: job.rule,
        }
    }
}
