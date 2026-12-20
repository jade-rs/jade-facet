mod input;
mod storage;
use std::{env, process::ExitCode};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (mode, paths) = args.split_first().ok_or(
        "usage: jade-facet book ... | jade-facet <run|suggest|report|verify|diff-rule RULE.json|confirm CHOICES.json> (JOB.json | CONFIG.json SALES.csv PAYMENTS.csv)",
    )?;
    if mode == "book" {
        println!("{}", storage::run(paths)?);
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
    if mode == "confirm" {
        let (selections, inputs) = paths
            .split_first()
            .ok_or("expected CHOICES.json and job input")?;
        let choices: Vec<jade_facet::Choice> = input::json(selections)?;
        let result = input::load(inputs)?.confirm(&choices)?;
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }
    let job = input::load(paths)?;
    match mode.as_str() {
        "run" => println!("{}", serde_json::to_string_pretty(&job.run()?)?),
        "suggest" => {
            let suggestions = facet_match::suggest(&job.query, &job.sales, &job.payments)?;
            println!("{}", serde_json::to_string_pretty(&suggestions)?);
        }
        "report" => println!("{}", facet_report::html(&job.run()?)),
        "verify" => match facet_verify::counterexample(job.rule, 1_000_000)? {
            Some(yen) => return Err(format!("missing executive approval at {yen} yen").into()),
            None => println!("unsat: executive approval required for all amounts >= 1000000 yen"),
        },
        _ => {
            return Err("expected run, suggest, report, verify, diff-rule, confirm or book".into());
        }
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
