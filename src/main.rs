use jade_facet::Job;
use std::{env, fs, process::ExitCode};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [mode, path] = args.as_slice() else {
        return Err("usage: jade-facet <run|report|verify> JOB.json".into());
    };
    let job: Job = serde_json::from_slice(&fs::read(path)?)?;
    match mode.as_str() {
        "run" => println!("{}", serde_json::to_string_pretty(&job.run()?)?),
        "report" => println!("{}", facet_report::html(&job.run()?)),
        "verify" => match facet_verify::counterexample(job.rule, 1_000_000)? {
            Some(yen) => return Err(format!("missing executive approval at {yen} yen").into()),
            None => println!("unsat: executive approval required for all amounts >= 1000000 yen"),
        },
        _ => return Err("expected run, report or verify".into()),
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
