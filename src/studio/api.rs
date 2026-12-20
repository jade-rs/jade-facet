use super::{
    Result, content, json,
    workspace::{self, directory, read},
};
use crate::{recipe::Recipe, storage};
use axum::response::Response;
use facet_formats::Sheet;
use facet_query::pipeline::{Grid, Plan};
use facet_report::{Column, Filter, Layout, Line};
use facet_rules::{Rule, table::Table};
use jade_facet::{
    Choice, Job,
    balances::threshold_table,
    book::{Book, REQUIRED_AT, Update, View},
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Home,
    Load {
        id: String,
        revision: Option<u64>,
    },
    Recipe {
        id: String,
    },
    ExampleRecipe,
    FromJob {
        job: Job,
    },
    Transform {
        sources: BTreeMap<String, Grid>,
        plan: Plan,
    },
    Preview {
        recipe: Recipe,
    },
    Create {
        name: String,
        recipe: Recipe,
    },
    Recover {
        name: String,
        book: Book,
    },
    Backup {
        id: String,
    },
    InputWorkbook {
        id: String,
    },
    Check {
        id: String,
        book: Book,
    },
    Update {
        id: String,
        revision: u64,
        actor: Option<String>,
        change: Change,
    },
    Allocations {
        id: String,
        choices: Vec<Choice>,
    },
    Verify {
        table: Table,
    },
    VerifyRule {
        current: Rule,
        proposed: Rule,
    },
    Compare {
        id: String,
        revision: u64,
        table: Table,
    },
    Evaluate {
        table: Table,
        yen: u64,
        matched: bool,
    },
    Export {
        id: String,
        revision: u64,
        scope: Scope,
        format: Format,
        layout: Option<Layout>,
    },
    DownloadGrid {
        grid: Grid,
        format: Format,
    },
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Confirm { choices: Vec<Choice> },
    Cancel { payment: String },
    Restore { target: u64 },
    Policy { table: Table },
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Groups,
    Confirmed,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Format {
    Csv,
    Xlsx,
    Html,
    Preview,
}

fn check_table_size(table: &Table) -> Result<()> {
    if table.rows.len() > 256 {
        return Err("決定表は256行までです".into());
    }
    Ok(())
}

pub(super) fn handle(root: &Path, body: &[u8]) -> Result<Response> {
    let request: Request = serde_json::from_slice(body)?;
    match request {
        Request::Home => {
            let books = workspace::list(root)?
                .into_iter()
                .map(|(id, s)| json!({"id":id,"name":s.name,"created":s.created}))
                .collect::<Vec<_>>();
            let sample: Job = serde_json::from_str(include_str!("../../examples/studio.json"))?;
            let table: Table =
                serde_json::from_str(include_str!("../../examples/approval-table.json"))?;
            json(
                &json!({"books":books,"sample": Recipe::from_job(&sample), "table":table,"required_at":REQUIRED_AT}),
            )
        }
        Request::Load { id, revision } => {
            let dir = directory(root, &id)?;
            let summary: workspace::Summary = read(&dir, "summary.json")?;
            let book: Book = read(&dir, "book.json")?;
            let view = match revision {
                Some(rev) => book.at(rev)?,
                None => book.view()?,
            };
            let history = book.history()?;
            let latest = history
                .entries
                .last()
                .map_or(history.base_revision, |entry| entry.revision);
            let groups = book.job().balances(view.table.as_ref())?;
            let table = view
                .table
                .clone()
                .unwrap_or_else(|| threshold_table(book.job().rule));
            let confirmed = confirmed_lines(&view, &table)?;
            json(
                &json!({"id":id,"name":summary.name,"job":book.job(),"view":view,
                "history":history,"groups":groups,"confirmed":confirmed,"latest":latest,"active":table}),
            )
        }
        Request::Recipe { id } => {
            let dir = directory(root, &id)?;
            if dir.join("recipe.json").try_exists()? {
                json(&read::<Recipe>(&dir, "recipe.json")?)
            } else {
                json(&Recipe::from_job(read::<Book>(&dir, "book.json")?.job()))
            }
        }
        Request::ExampleRecipe => json(&serde_json::from_str::<Recipe>(include_str!(
            "../../examples/recipe.json"
        ))?),
        Request::FromJob { job } => json(&Recipe::from_job(&job)),
        Request::Transform { sources, plan } => json(&plan.execute(&sources)?),
        Request::Preview { recipe } => {
            let job = recipe.execute()?;
            workspace::validate_job(&job)?;
            let groups = job.balances(None)?;
            let remaining = job.confirm(&[])?.remaining;
            json(&json!({"job":job,"groups":groups,"remaining":remaining}))
        }
        Request::Create { name, recipe } => {
            let job = recipe.execute()?;
            workspace::validate_job(&job)?;
            let id = workspace::create(root, &name, Book::new(job)?, Some(&recipe))?;
            json(&json!({"id":id}))
        }
        Request::Recover { name, book } => {
            let id = workspace::create(root, &name, book, None)?;
            json(&json!({"id":id}))
        }
        Request::Backup { id } => {
            let book: Book = read(&directory(root, &id)?, "book.json")?;
            book.history()?;
            json(&book)
        }
        Request::InputWorkbook { id } => {
            let book: Book = read(&directory(root, &id)?, "book.json")?;
            let sheets = Recipe::from_job(book.job())
                .sources
                .into_iter()
                .map(|(name, grid)| Sheet {
                    name,
                    columns: grid.columns,
                    rows: grid.rows,
                })
                .collect::<Vec<_>>();
            workbook(&sheets)
        }
        Request::Check { id, book } => {
            workspace::validate_job(book.job())?;
            let saved: Book = read(&directory(root, &id)?, "book.json")?;
            json(&json!({"checked_through":saved.check_against(&book)?}))
        }
        Request::Update {
            id,
            revision,
            actor,
            change,
        } => {
            let update = match &change {
                Change::Confirm { choices } => Update::Confirm(choices),
                Change::Cancel { payment } => Update::Cancel(payment),
                Change::Restore { target } => Update::Restore(*target),
                Change::Policy { table } => {
                    check_table_size(table)?;
                    Update::Policy(table)
                }
            };
            let result = storage::commit(&directory(root, &id)?, revision, update, actor)?;
            json(&json!({"revision":result.revision}))
        }
        Request::Allocations { id, choices } => {
            if choices.len() > 10_000
                || choices.iter().map(|r| r.sales.len()).sum::<usize>() > 30_000
            {
                return Err("一度に検証できる割当は入金10,000件・売上30,000件までです".into());
            }
            let book: Book = read(&directory(root, &id)?, "book.json")?;
            let job = book.job();
            json(&facet_verify::check_allocations(
                &job.query,
                &job.sales,
                &job.payments,
                &choices,
            )?)
        }
        Request::Verify { table } => {
            check_table_size(&table)?;
            json(&facet_verify::check_table(&table, REQUIRED_AT)?)
        }
        Request::VerifyRule { current, proposed } => {
            let counterexample = facet_verify::counterexample(proposed, REQUIRED_AT)?;
            let change = facet_verify::verified_difference(current, proposed)?;
            json(
                &json!({"counterexample":counterexample,"change":change,"table":threshold_table(proposed)}),
            )
        }
        Request::Evaluate {
            table,
            yen,
            matched,
        } => {
            check_table_size(&table)?;
            json(table.compile()?.decide(yen, matched))
        }
        Request::Compare {
            id,
            revision,
            table,
        } => {
            check_table_size(&table)?;
            let book: Book = read(&directory(root, &id)?, "book.json")?;
            let view = book.at(revision)?;
            let old = view
                .table
                .clone()
                .unwrap_or_else(|| threshold_table(book.job().rule));
            let confirmed = view.diff_table(&old, &table)?;
            facet_verify::verify_table_changes(&old, &table, &confirmed.changes)?;
            let new = table.compile()?;
            let mut affected = Vec::new();
            for row in book.job().balances(Some(&old))? {
                let after = new.decide(row.due, row.matched);
                if after.executive != row.executive {
                    affected.push(json!({"group":row.group,"due":row.due,"matched":row.matched,
                        "before":row.executive,"after":after.executive,"before_id":row.rule_id,"after_id":after.id}));
                }
            }
            json(
                &json!({"changes":confirmed.changes,"confirmed":confirmed.affected,"groups":affected}),
            )
        }
        Request::Export {
            id,
            revision,
            scope,
            format,
            layout,
        } => {
            let dir = directory(root, &id)?;
            let summary: workspace::Summary = read(&dir, "summary.json")?;
            let book: Book = read(&dir, "book.json")?;
            let view = book.at(revision)?;
            let (title, rows) = match scope {
                Scope::Groups => ("入金照合表", book.job().balances(view.table.as_ref())?),
                Scope::Confirmed => {
                    let table = view
                        .table
                        .clone()
                        .unwrap_or_else(|| threshold_table(book.job().rule));
                    ("消込確定一覧", confirmed_lines(&view, &table)?)
                }
            };
            let layout = layout.unwrap_or_else(|| Layout {
                title: title.into(),
                columns: Column::ALL.to_vec(),
                filter: Filter::All,
                note: String::new(),
            });
            let report = layout.render(&rows)?;
            if matches!(format, Format::Preview) {
                return json(&report);
            }
            if matches!(format, Format::Html) {
                let caption = format!("{}　版 {revision}", summary.name);
                return Ok(content("text/html; charset=utf-8", report.html(&caption)));
            }
            let sheet = Sheet {
                name: title.into(),
                columns: report.columns,
                rows: report.rows,
            };
            download(sheet, format)
        }
        Request::DownloadGrid { grid, format } => {
            grid.validate()?;
            download(
                Sheet {
                    name: "変換結果".into(),
                    columns: grid.columns,
                    rows: grid.rows,
                },
                format,
            )
        }
    }
}

fn confirmed_lines(view: &View, table: &Table) -> Result<Vec<Line>> {
    let compiled = table.compile()?;
    Ok(view
        .state
        .confirmed
        .iter()
        .map(|row| {
            let s = &row.settlement;
            Line {
                group: s.group.clone(),
                sales: s.sales.clone(),
                payments: s.payment.iter().cloned().collect(),
                due: s.due,
                paid: s.paid,
                matched: s.matched,
                executive: row.executive,
                rule_id: compiled.decide(s.due, s.matched).id.clone(),
            }
        })
        .collect())
}

fn download(sheet: Sheet, format: Format) -> Result<Response> {
    match format {
        Format::Csv => Ok(content(
            "text/csv; charset=utf-8",
            facet_formats::csv(&sheet)?,
        )),
        Format::Xlsx => workbook(&[sheet]),
        Format::Html | Format::Preview => Err("変換結果はCSVまたはExcelで保存してください".into()),
    }
}

fn workbook(sheets: &[Sheet]) -> Result<Response> {
    Ok(content(
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        facet_formats::xlsx(sheets)?,
    ))
}
