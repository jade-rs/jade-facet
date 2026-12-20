mod input;
use std::{env, process::ExitCode};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [mode, paths @ ..] = args.as_slice() else {
        return Err(
            "usage: jade-facet <run|suggest|report|verify> (JOB.json | CONFIG.json SALES.csv PAYMENTS.csv)"
                .into(),
        );
    };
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
        _ => return Err("expected run, suggest, report or verify".into()),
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
