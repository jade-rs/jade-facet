mod input;
mod recipe;
mod storage;
mod studio;
use std::{env, process::ExitCode};

use jade_facet::book::REQUIRED_AT;

const USAGE: &str = r#"Jade Facet

  jade-facet studio [DIR] [--port PORT] [--open]
  jade-facet transform PLAN.json SOURCES.json
  jade-facet <run|balances|suggest|report|verify> INPUT
  jade-facet <check-allocations|confirm> CHOICES.json INPUT
  jade-facet check-table TABLE.json
  jade-facet decide TABLE.json INPUT
  jade-facet diff-table OLD.json NEW.json INPUT
  jade-facet diff-rule RULE.json INPUT
  jade-facet book --help

INPUT is JOB.json or CONFIG.json SALES.csv PAYMENTS.csv.
Studio stores books in DIR (default facet-data) and prints a loopback URL.
--open opens that URL in your browser. Use --port 0 for a free port (default).
Verification and applying an approval table require z3 on PATH."#;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (mode, paths) = args.split_first().ok_or(USAGE)?;
    if matches!(mode.as_str(), "--help" | "-h" | "help")
        || matches!(paths, [arg] if arg == "--help" || arg == "-h")
    {
        println!(
            "{}",
            if mode == "book" {
                storage::USAGE
            } else {
                USAGE
            }
        );
        return Ok(());
    }
    if mode == "transform" {
        let [plan, sources] = paths else {
            return Err("expected PLAN.json SOURCES.json".into());
        };
        let plan: facet_query::pipeline::Plan = input::json(plan)?;
        let grid = plan.execute(&input::json(sources)?)?;
        println!("{}", serde_json::to_string_pretty(&grid)?);
        return Ok(());
    }
    if mode == "studio" {
        return studio::run(paths);
    }
    if mode == "book" {
        println!("{}", storage::run(paths)?);
        return Ok(());
    }
    if mode == "check-table" {
        let [table] = paths else {
            return Err("expected TABLE.json".into());
        };
        let check = facet_verify::check_table(&input::json(table)?, REQUIRED_AT)?;
        println!("{}", serde_json::to_string_pretty(&check)?);
        if !check.passed() {
            return Err("approval table failed validation".into());
        }
        return Ok(());
    }
    if mode == "decide" {
        let (table, inputs) = paths
            .split_first()
            .ok_or("expected TABLE.json and job input")?;
        let rows = input::load(inputs)?.decide(&input::json(table)?)?;
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(());
    }
    if mode == "diff-table" {
        let [old, new, inputs @ ..] = paths else {
            return Err("expected OLD.json NEW.json and job input".into());
        };
        let diff = input::load(inputs)?.diff_table(&input::json(old)?, &input::json(new)?)?;
        println!("{}", serde_json::to_string_pretty(&diff)?);
        return Ok(());
    }
    if mode == "diff-rule" {
        let (rule, inputs) = paths
            .split_first()
            .ok_or("expected RULE.json and job input")?;
        let diff = input::load(inputs)?.diff_rule(input::json(rule)?)?;
        println!("{}", serde_json::to_string_pretty(&diff)?);
        return Ok(());
    }
    if mode == "check-allocations" {
        let (selections, inputs) = paths
            .split_first()
            .ok_or("expected CHOICES.json and job input")?;
        let choices: Vec<jade_facet::Choice> = input::json(selections)?;
        let job = input::load(inputs)?;
        let result =
            facet_verify::check_allocations(&job.query, &job.sales, &job.payments, &choices)?;
        println!("{}", serde_json::to_string_pretty(&result)?);
        if !result.issues.is_empty() {
            return Err("invalid payment allocations".into());
        }
        return Ok(());
    }
    if mode == "confirm" {
        let (selections, inputs) = paths
            .split_first()
            .ok_or("expected CHOICES.json and job input")?;
        let choices: Vec<jade_facet::Choice> = input::json(selections)?;
        let result = input::load(inputs)?.confirm(&choices)?;
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }
    let job = || input::load(paths);
    match mode.as_str() {
        "balances" => println!("{}", serde_json::to_string_pretty(&job()?.balances(None)?)?),
        "run" => println!("{}", serde_json::to_string_pretty(&job()?.run()?)?),
        "suggest" => {
            let job = job()?;
            let suggestions = facet_match::suggest(&job.query, &job.sales, &job.payments)?;
            println!("{}", serde_json::to_string_pretty(&suggestions)?);
        }
        "report" => println!("{}", facet_report::html(&job()?.run()?)),
        "verify" => match facet_verify::counterexample(job()?.rule, REQUIRED_AT)? {
            Some(yen) => return Err(format!("missing executive approval at {yen} yen").into()),
            None => println!("unsat: executive approval required for all amounts >= 1000000 yen"),
        },
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
