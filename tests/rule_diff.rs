use serde_json::{Value, json};
use std::{fs, process::Command};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_jade-facet"))
}

#[test]
fn csv_and_json_identify_the_same_short_payment() {
    let run = |paths: &[&str]| {
        let result = cli()
            .args(["diff-rule", "examples/proposed-rule.json"])
            .args(paths)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let report = run(&["examples/settlement.json"]);
    assert_eq!(
        report,
        run(&[
            "examples/csv/config.json",
            "examples/csv/sales.csv",
            "examples/csv/payments.csv"
        ])
    );
    assert_eq!(
        report,
        json!({
            "current":{"executive_at":1000000},
            "proposed":{"executive_at":1000001},
            "changes":[{"from_yen":1000000,"through_yen":1000000,"before":true,"after":false}],
            "affected":[{"group":"G2","payment":"B02","due":1000000,"before":true,"after":false}]
        })
    );
}

#[test]
fn missing_solver_never_reports_agreement() {
    let output = cli()
        .args([
            "diff-rule",
            "examples/proposed-rule.json",
            "examples/settlement.json",
        ])
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("z3"));
}

#[test]
fn latest_book_comparison_does_not_write_a_revision() {
    let dir = tempfile::tempdir().unwrap();
    let run = |action, args: &[&str]| {
        cli()
            .args(["book", action])
            .arg(dir.path())
            .args(args)
            .output()
            .unwrap()
    };
    assert!(
        run("init", &["examples/confirmation.json"])
            .status
            .success()
    );
    assert!(
        run("confirm", &["0", "examples/choices.json"])
            .status
            .success()
    );
    let path = dir.path().join("book.json");
    let before = fs::read(&path).unwrap();
    let latest = run("diff-rule", &["examples/proposed-rule.json"]);
    assert!(latest.status.success());
    let output: Value = serde_json::from_slice(&latest.stdout).unwrap();
    assert_eq!(output["revision"], 1);
    assert_eq!(output["affected"].as_array().unwrap().len(), 2);
    let invalid = run("diff-rule", &["examples/proposed-rule.json", "2"]);
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert_eq!(fs::read(path).unwrap(), before);
}
